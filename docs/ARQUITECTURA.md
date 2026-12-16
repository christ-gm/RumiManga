# Cómo funciona la app

La app es una **cáscara en Rust** (Tauri 2) que muestra pantallas web y guarda tu biblioteca. Por debajo maneja
un **programa Java** (Suwayomi-Server) que sabe ejecutar las extensiones de Mihon. Esas extensiones son las
únicas que hablan con los sitios de manga.

```mermaid
flowchart TD
    UI["Interfaz Svelte<br/><small>pantallas dentro de WebView2</small>"]
    subgraph Rust["Núcleo Rust (Tauri)"]
        CMD["commands.rs<br/><small>puente con la UI</small>"]
        SIDE["sidecar.rs<br/><small>arranca y apaga Java</small>"]
        DB[("SQLite<br/><small>biblioteca y repos</small>")]
    end
    SW["Suwayomi-Server (Java)<br/><small>ejecuta las extensiones</small>"]
    WEB["Sitios de manga<br/><small>HTML, APIs, imágenes</small>"]
    UI -- "invoke()" --> CMD
    CMD --> DB
    CMD -- "GraphQL en 127.0.0.1" --> SW
    SIDE -. "lanza / mata" .-> SW
    SW -- "extensiones (APK)" --> WEB
```

Cada capa habla solo con la de abajo. La interfaz nunca toca un sitio de manga y el código Rust no hace scraping.

## Un viaje completo: buscar "one piece" y leer el capítulo 1

1. **Escribes en el buscador.** [`source/+page.svelte`](../apps/desktop/src/routes/source/+page.svelte) llama a
   `api.browse(...)` ([`api.ts`](../apps/desktop/src/lib/api.ts)). Eso es un `invoke()` de Tauri, que funciona como
   una llamada a una función de Rust.
2. **Rust lo recibe** en el comando `browse` de [`commands.rs`](../apps/desktop/src-tauri/src/commands.rs). Ahí no
   hay lógica de sitios: delega en el *proveedor*.
3. **El proveedor** ([`provider-suwayomi/src/lib.rs`](../crates/provider-suwayomi/src/lib.rs)) convierte el
   pedido en una consulta GraphQL (`fetchSourceManga`, ver [`gql.rs`](../crates/provider-suwayomi/src/gql.rs)) y la
   manda a `http://127.0.0.1:<puerto>/api/graphql`, que es el Java local.
4. **Suwayomi** carga el APK de la extensión (por ejemplo MangaPill) y ejecuta su código Kotlin. La extensión
   descarga el HTML del sitio, lo parsea y devuelve títulos y portadas.
5. **El resultado vuelve por el mismo camino.** El proveedor lo traduce a nuestros modelos (`Manga`, `Chapter`,
   `Page`, en [`models.rs`](../crates/core/src/models.rs)) y la UI los pinta.
6. **Al leer**, el lector pide las páginas: URLs de imágenes servidas por Suwayomi, que ya llevan los headers y
   las cookies que el sitio exige.

## Las piezas y por qué están separadas

| Pieza | Dónde | Qué hace |
|---|---|---|
| `manga-core` | [`crates/core`](../crates/core) | Modelos, el trait `SourceProvider`, validación de URLs de repos y base SQLite. No sabe que existe Java. |
| `provider-suwayomi` | [`crates/provider-suwayomi`](../crates/provider-suwayomi) | Implementa `SourceProvider` hablando GraphQL con Suwayomi. Limpia errores, corrige URLs relativas y reintenta. |
| App Tauri | [`apps/desktop/src-tauri`](../apps/desktop/src-tauri/src) | `lib.rs` arranca todo, `sidecar.rs` maneja el proceso Java y `commands.rs` expone funciones a la UI. |
| UI | [`apps/desktop/src/routes`](../apps/desktop/src/routes) | Una carpeta por pantalla: biblioteca, explorar, extensiones, repos, manga y lector. |
| Suwayomi | `sidecar/bin/` | Un `.jar` que descarga [`sidecar/fetch.ps1`](../sidecar/fetch.ps1). No es código nuestro (licencia MPL-2.0). |

**Por qué existe `SourceProvider`.** El trait es el "contrato" de lo que sabe hacer un motor de fuentes:
listar e instalar extensiones, populares, búsqueda, capítulos y páginas. En el celular no habrá Java, porque
Android ejecuta los APK de forma nativa. Ahí habrá otro proveedor que cumpla el mismo contrato, y la biblioteca,
la base de datos y las pantallas se reutilizan tal cual.

## Al abrir y cerrar la app

- **Al abrir**, `lib.rs` hace lo siguiente:
  1. Busca un puerto libre.
  2. Lanza `java -jar suwayomi-server.jar`, que escucha solo en `127.0.0.1`, sin su interfaz web ni ícono en la
     bandeja.
  3. Espera a que responda (hasta 120 s).
  4. Le pasa **los repos que tú agregaste**, guardados en SQLite.

  Mientras tanto, la barra lateral muestra "Iniciando motor…" y luego "Motor listo" (evento `engine-status`).
- **Instancia única**: si la app ya está abierta, abrirla otra vez solo trae su ventana al frente
  (`tauri-plugin-single-instance`). Dos copias lanzarían dos motores sobre la misma carpeta y su
  base de datos se desincroniza.
- **Al cerrar**, se detiene el proceso Java. Además, en Windows el proceso queda dentro de un *Job Object* con
  `KILL_ON_JOB_CLOSE`: si la app se cierra a la fuerza o se cae, Windows mata igual el Java.

## La regla de "viene vacía"

Igual que Mihon, la app no trae fuentes ni repos, y ni el código ni la configuración contienen URLs de repos.
El recorrido es este:

1. Pegas una URL que termina en `index.min.json`, o un link `tachiyomi://add-repo?url=…`, en **Repositorios**.
2. Rust la valida con `normalize_repo_input` ([`repo.rs`](../crates/core/src/repo.rs)): solo acepta `https` y
   rechaza las URLs con query o fragmento.
3. Rust descarga el `repo.json` y te muestra el nombre y la huella de firma.
4. Recién cuando confirmas, la guarda y se la pasa a Suwayomi.

Desde ese momento, las extensiones que instales son las que hacen scraping. La app solo las ejecuta.

## Dónde quedan tus datos

Todo queda en `%APPDATA%\com.mangareader.desktop`:

- `library.db`: tu biblioteca, tus repos y el **progreso de lectura** (SQLite, migraciones con
  `user_version`, ver [`db.rs`](../crates/core/src/db.rs)). El progreso se guarda por fuente + URL
  del capítulo: página actual y si está leído. El lector lo guarda mientras lees y marca el
  capítulo como leído al llegar a la última página.
- `engine\`: datos de Suwayomi, es decir, las extensiones instaladas y la caché.

Y en `%LOCALAPPDATA%\com.mangareader.desktop\EBWebView` (perfil de WebView2), en `localStorage`,
las preferencias de apariencia: modo claro/oscuro, tema de color, fondo negro, tamaño de portadas y
modo de lectura ([`settings.svelte.ts`](../apps/desktop/src/lib/settings.svelte.ts)).

## Identidad de los mangas

Lo que identifica a un manga es su **fuente + URL**, no el número que le pone el motor: ese número
cambia si el motor rehace su base de datos. Por eso la biblioteca y el historial guardan fuente + URL
y, al mostrarse, le piden al motor la clave y la portada actuales (`SourceProvider::locate`). El
historial vuelve a abrir el capítulo buscándolo por su URL (`/reader?chapterUrl=`).

El motor usa su propia carpeta temporal (`engine\tmp`). Suwayomi guarda ahí las portadas con el
número de manga como nombre; en el temp compartido del sistema se cruzaban con las de otras
instancias. La carpeta se conserva entre sesiones y se vacía solo cuando la base del motor es nueva
(los números ya no coinciden). Se borra a mano, archivo por archivo: `fs::remove_dir_all` falla si
AppData pasa por un punto de reparación (os error 4395).

El detalle de un manga muestra primero lo que el motor tiene guardado (`stored_manga`, sin red) y
después pide a la fuente los datos y capítulos nuevos, una vez por sesión o con "Actualizar".

## Filtros e historial

- Cada fuente declara sus filtros (géneros, orden, estado…). La app los pide con
  `source_filters`, los muestra en un panel y manda solo los cambios al buscar (`FilterChange`,
  mismo formato que la API de Suwayomi).
- El historial es una tabla propia (`history`): una fila por manga con el último capítulo abierto;
  la página se toma del progreso de lectura.

## Temas

Cada tema es solo un tono (`--hue`) y una saturación (`--chroma`) en
[`app.css`](../apps/desktop/src/app.css). Todos los colores se calculan en OKLCH, con versión clara y
oscura vía `light-dark()`. Claro/oscuro sigue al sistema salvo que se elija otro en Ajustes; el
`<script>` de [`app.html`](../apps/desktop/src/app.html) lo aplica antes de pintar para que no
parpadee.

## Pendiente

- Si el motor pierde un manga (se desinstaló su extensión o se rehízo su base), la biblioteca lo
  muestra como "No disponible" y deja quitarlo, pero no lo recupera solo: habría que volver a
  pedírselo a la fuente.
- Descargas en CBZ, categorías, historial y backups de Mihon (`.tachibk`).
- Incluir un JRE en el instalador. Hoy usa el Java del sistema.
- La versión para celular, con un proveedor nativo de Android.
