# Rumi (escritorio)

Lector de manga de escritorio inspirado en Mihon, hecho en Rust + Tauri 2.

La app **no trae fuentes ni repositorios**. Cada usuario agrega en *Repositorios* la URL de un
repositorio de extensiones compatible con Mihon (`…/index.min.json` o un link
`tachiyomi://add-repo?url=…`) y después instala las extensiones que quiera.

## Arquitectura

| Parte | Qué hace |
|---|---|
| `crates/core` | Modelos, trait `SourceProvider`, validación de URLs de repos y biblioteca SQLite. No depende de la plataforma (se reutilizará en el celular). |
| `crates/provider-suwayomi` | Implementa `SourceProvider` contra la API GraphQL de Suwayomi-Server. |
| `apps/desktop` | App Tauri 2 (Rust) + interfaz SvelteKit. Lanza y cierra el motor. |
| `sidecar/` | `fetch.ps1` descarga Suwayomi-Server (versión fijada, con SHA-256 verificado). |

Las extensiones son APKs de Android (Kotlin + OkHttp + Jsoup). En escritorio las ejecuta
Suwayomi-Server (MPL-2.0) en una JVM, escuchando solo en `127.0.0.1`, en un puerto libre y con
datos en `%APPDATA%\com.mangareader.desktop\engine`.

La explicación completa, con el recorrido de una búsqueda de punta a punta, está en
[docs/ARQUITECTURA.md](docs/ARQUITECTURA.md).

## Requisitos

- Rust (stable), Node.js 20+ y Java 21+ (`java` en el PATH o `JAVA_HOME`).

## Ejecutar

```powershell
./sidecar/fetch.ps1          # una vez: descarga el motor (~180 MB)
cd apps/desktop
npm install
npm run tauri dev
```

`tauri dev` abre la app en su ventana con recarga en caliente: es para programar. Para
obtener el `.exe` final:

```powershell
cd apps/desktop
npm run tauri build -- --bundles nsis
```

- `target/release/desktop.exe`: la app, ejecutable directo (necesita la carpeta `sidecar/` que
  queda a su lado).
- `target/release/bundle/nsis/Rumi_<versión>_x64-setup.exe`: el instalador, que incluye el motor.

Por ahora el instalador **no incluye Java**: el equipo necesita Java 21+ instalado.

## Pruebas

```powershell
cargo test --workspace
```

Prueba de punta a punta contra un motor real (se omite si faltan las variables):

```powershell
$env:SUWAYOMI_URL = "http://127.0.0.1:4567"
$env:MANGA_TEST_REPO = "<url de un index.min.json>"
$env:MANGA_TEST_EXT = "<pkgName de una extensión>"
$env:MANGA_TEST_SOURCE = "<parte del nombre de la fuente>"
cargo test -p provider-suwayomi --test live -- --nocapture
```

## Licencia y créditos

Rumi se distribuye bajo la licencia [Apache-2.0](LICENSE). Copyright 2026 christ-gm.

- **[Suwayomi-Server](https://github.com/Suwayomi/Suwayomi-Server)** (MPL-2.0) es el motor que
  ejecuta las extensiones. Rumi lo usa sin modificarlo: `sidecar/fetch.ps1` descarga la versión
  oficial y el instalador la incluye tal cual.
- **[Mihon](https://github.com/mihonapp/mihon)** es la inspiración de la app. Rumi no usa su
  código; solo es compatible con el mismo formato de repositorios y extensiones.

Rumi no trae ni recomienda fuentes. Cada usuario es responsable de los repositorios que agrega
y del contenido al que accede con ellos.
