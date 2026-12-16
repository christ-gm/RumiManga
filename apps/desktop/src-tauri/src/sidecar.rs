//! Ciclo de vida del motor de extensiones (Suwayomi-Server en una JVM).
//!
//! Se lanza escuchando solo en 127.0.0.1, en un puerto libre y con un
//! directorio de datos propio de la app. Se cierra cuando la app termina.

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::process::{Child, Command};

#[derive(Debug, thiserror::Error)]
pub enum SidecarError {
    #[error("no se encontró Java. Instala un JRE 21+ o define JAVA_HOME")]
    JavaNotFound,
    #[error("no se encontró suwayomi-server.jar (ejecuta sidecar/fetch.ps1)")]
    JarNotFound,
    #[error("no se pudo iniciar el motor: {0}")]
    Spawn(#[from] std::io::Error),
    #[error("el motor no respondió a tiempo")]
    Timeout,
    #[error("el motor terminó inesperadamente ({0})")]
    Exited(String),
}

pub struct Sidecar {
    child: Child,
    pub base_url: String,
}

pub struct SidecarPaths {
    pub java: PathBuf,
    pub jar: PathBuf,
    pub data_dir: PathBuf,
}

impl SidecarPaths {
    /// Busca Java y el jar: primero junto a la app (recursos empaquetados),
    /// después en el repo (modo desarrollo) y por último en el sistema.
    pub fn resolve(resource_dir: Option<&Path>, data_dir: PathBuf) -> Result<Self, SidecarError> {
        let dev_bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../sidecar/bin");
        let jar = std::env::var_os("MANGA_SIDECAR_JAR")
            .map(PathBuf::from)
            .into_iter()
            .chain(resource_dir.map(|d| d.join("sidecar/suwayomi-server.jar")))
            .chain(std::iter::once(dev_bin.join("suwayomi-server.jar")))
            .find(|p| p.is_file())
            .ok_or(SidecarError::JarNotFound)?;

        let exe = if cfg!(windows) { "java.exe" } else { "java" };
        let java = resource_dir
            .map(|d| d.join("sidecar/jre/bin").join(exe))
            .into_iter()
            .chain(std::env::var_os("JAVA_HOME").map(|h| PathBuf::from(h).join("bin").join(exe)))
            .find(|p| p.is_file())
            .or_else(|| which(exe))
            .ok_or(SidecarError::JavaNotFound)?;

        Ok(Self {
            java: plain_path(java),
            jar: plain_path(jar),
            data_dir: plain_path(data_dir),
        })
    }
}

/// En la app empaquetada Tauri entrega rutas "verbatim" de Windows
/// (`\\?\C:\...`). Java no las entiende en `-jar` (falla con
/// ClassNotFoundException), así que se convierten a rutas normales.
fn plain_path(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p
    }
}

fn which(exe: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|d| d.join(exe))
            .find(|p| p.is_file())
    })
}

/// Vacía el temp del motor. Primero las portadas, que es lo que importa: si
/// la app se cerró de golpe, el motor anterior puede seguir vivo unos segundos
/// y tener archivos abiertos (y en Windows un archivo abierto no se borra), así
/// que se reintenta un rato. El resto del temp se borra si se puede.
fn clear_tmp(tmp: &Path) {
    let thumbs = tmp.join("Tachidesk");
    for attempt in 1..=40 {
        match remove_tree(&thumbs) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                if attempt == 40 {
                    eprintln!("[motor] no se pudieron borrar las portadas en caché ({}): {e}", thumbs.display());
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            _ => break,
        }
    }
    if let Ok(entries) = std::fs::read_dir(tmp) {
        for e in entries.flatten() {
            let _ = remove_tree(&e.path());
        }
    }
}

/// Borra un archivo o una carpeta con todo su contenido. No usa
/// `fs::remove_dir_all`: en Windows esa función se niega a pasar por puntos de
/// reparación (os error 4395), y AppData puede estar redirigida por uno.
/// Los enlaces dentro de la carpeta se borran sin seguirlos.
fn remove_tree(path: &Path) -> std::io::Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.is_dir() {
        for entry in std::fs::read_dir(path)? {
            remove_tree(&entry?.path())?;
        }
        std::fs::remove_dir(path)
    } else {
        // Un enlace a una carpeta se borra en Windows como carpeta.
        std::fs::remove_file(path).or_else(|e| std::fs::remove_dir(path).map_err(|_| e))
    }
}

fn free_port() -> std::io::Result<u16> {
    Ok(TcpListener::bind("127.0.0.1:0")?.local_addr()?.port())
}

impl Sidecar {
    pub async fn start(paths: &SidecarPaths) -> Result<Self, SidecarError> {
        std::fs::create_dir_all(&paths.data_dir)?;
        let port = free_port()?;
        let cfg = |k: &str, v: &str| format!("-Dsuwayomi.tachidesk.config.server.{k}={v}");

        // La salida del motor queda en engine.log (se reemplaza en cada arranque)
        // para poder diagnosticar si no arranca.
        let log = std::fs::File::create(paths.data_dir.join("engine.log"))?;

        // Suwayomi guarda las portadas en <tmpdir>/Tachidesk/thumbnails con el
        // número de manga como nombre. El temp del sistema es compartido con
        // cualquier otra instancia de Suwayomi (otra base de datos con otros
        // números), así que el motor usa su propio temp. Se conserva entre
        // sesiones (las portadas no se vuelven a descargar) y se vacía solo si la
        // base de datos es nueva, porque entonces los números ya no coinciden.
        let tmp = paths.data_dir.join("tmp");
        if !paths.data_dir.join("database.mv.db").exists() {
            let tmp = tmp.clone();
            // Puede esperar unos segundos: fuera del hilo del runtime.
            let _ = tokio::task::spawn_blocking(move || clear_tmp(&tmp)).await;
        }
        std::fs::create_dir_all(&tmp)?;

        let mut cmd = Command::new(&paths.java);
        cmd.arg(format!("-Djava.io.tmpdir={}", tmp.to_string_lossy()))
            .arg(cfg("rootDir", &paths.data_dir.to_string_lossy()))
            .arg(cfg("ip", "127.0.0.1"))
            .arg(cfg("port", &port.to_string()))
            // Nuestra UI reemplaza a la de Suwayomi.
            .arg(cfg("webUIEnabled", "false"))
            .arg(cfg("initialOpenInBrowserEnabled", "false"))
            .arg(cfg("systemTrayEnabled", "false"))
            .arg("-jar")
            .arg(&paths.jar)
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .kill_on_drop(true);
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let child = cmd.spawn()?;
        #[cfg(windows)]
        kill_with_parent(&child)?;

        let mut sidecar = Self {
            child,
            base_url: format!("http://127.0.0.1:{port}"),
        };
        sidecar.wait_ready(Duration::from_secs(120)).await?;
        Ok(sidecar)
    }

    async fn wait_ready(&mut self, timeout: Duration) -> Result<(), SidecarError> {
        let http = reqwest::Client::new();
        let url = format!("{}/api/graphql", self.base_url);
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait()? {
                return Err(SidecarError::Exited(status.to_string()));
            }
            let ok = http
                .post(&url)
                .json(&serde_json::json!({ "query": "{ aboutServer { version } }" }))
                .timeout(Duration::from_secs(3))
                .send()
                .await
                .is_ok_and(|r| r.status().is_success());
            if ok {
                return Ok(());
            }
            if start.elapsed() > timeout {
                return Err(SidecarError::Timeout);
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }

    pub async fn stop(mut self) {
        let _ = self.child.kill().await;
    }
}

/// Mete al proceso del motor en un Job Object de Windows con
/// KILL_ON_JOB_CLOSE: cuando la app termina, de la forma que sea (cierre
/// normal, cierre forzado o caída), Windows cierra el handle del job y mata
/// al motor. Así nunca queda un Java huérfano ocupando memoria.
#[cfg(windows)]
fn kill_with_parent(child: &Child) -> std::io::Result<()> {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    let process = child
        .raw_handle()
        .ok_or_else(|| std::io::Error::other("el motor ya terminó"))?;
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const core::ffi::c_void,
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        if ok == 0 || AssignProcessToJobObject(job, process as _) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        // El handle del job se deja abierto a propósito: se cierra solo cuando
        // termina este proceso, y eso es lo que dispara el cierre del motor.
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{clear_tmp, plain_path};
    use std::path::PathBuf;

    #[test]
    fn clear_tmp_empties_the_folder() {
        let tmp = std::env::temp_dir().join(format!("rumi-tmp-test-{}", std::process::id()));
        let thumbs = tmp.join("Tachidesk").join("thumbnails");
        std::fs::create_dir_all(&thumbs).unwrap();
        std::fs::write(thumbs.join("4.jpg"), b"vieja").unwrap();
        std::fs::write(tmp.join("zstd.tmp"), b"x").unwrap();
        clear_tmp(&tmp);
        assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 0);
        std::fs::remove_dir(&tmp).unwrap();
    }

    #[test]
    fn strips_windows_verbatim_prefix() {
        let p = |s: &str| plain_path(PathBuf::from(s));
        assert_eq!(p(r"\\?\C:\app\x.jar"), PathBuf::from(r"C:\app\x.jar"));
        assert_eq!(p(r"\\?\UNC\srv\share\x.jar"), PathBuf::from(r"\\srv\share\x.jar"));
        assert_eq!(p(r"C:\app\x.jar"), PathBuf::from(r"C:\app\x.jar"));
    }
}
