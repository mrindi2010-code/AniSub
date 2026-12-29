//! El motor de traducción: instalar Ollama, abrirlo, elegir modelo y usar uno propio (.gguf).

use std::ffi::{OsStr, OsString};
use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{bail, ensure, Context, Result};

use crate::i18n::{mark, tr};
use crate::media::{download, nvidia_memory, quiet_command, run, Cancelled, InstallStep};

const SETUP_URL: &str = "https://ollama.com/download/OllamaSetup.exe";

/// Un modelo recomendado.
pub struct Choice {
    pub name: &'static str,
    pub title: &'static str,
    pub bytes: u64,
    pub why: &'static str,
}

pub const CHOICES: [Choice; 5] = [
    Choice {
        name: "translategemma:4b",
        title: "TranslateGemma 4B",
        bytes: 3_300_000_000,
        why: mark("Hecho para traducir. Rápido y natural, incluso desde el japonés. Cabe en una gráfica de 4 GB."),
    },
    Choice {
        name: "qwen2.5:7b-instruct",
        title: "Qwen 2.5 7B",
        bytes: 4_700_000_000,
        why: mark("Obediente con el glosario, pero bastante más lento con 4 GB de gráfica."),
    },
    Choice {
        name: "aya-expanse:8b",
        title: "Aya Expanse 8B",
        bytes: 5_100_000_000,
        why: mark("Bueno en muchos idiomas, árabe incluido. Mejor con 6 GB de gráfica o más."),
    },
    Choice {
        name: "gemma2:9b",
        title: "Gemma 2 9B",
        bytes: 5_400_000_000,
        why: mark("Escribe muy bien. Pide unos 8 GB de gráfica para ir ligero."),
    },
    Choice {
        name: "translategemma:12b",
        title: "TranslateGemma 12B",
        bytes: 8_100_000_000,
        why: mark("El mejor de la lista. Solo para gráficas de 10 GB o más."),
    },
];

/// Carpeta donde Ollama se instala para este usuario.
fn home() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs").join("Ollama"))
}

/// `ollama.exe`, si está instalado.
pub fn ollama_exe() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    home().into_iter().chain(std::env::split_paths(&path)).map(|d| d.join("ollama.exe")).find(|p| p.is_file())
}

/// Ollama está instalado pero no arranca: queda reiniciar el PC.
#[derive(Debug)]
pub struct NeedsRestart;
impl std::fmt::Display for NeedsRestart {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(tr("Ollama no arranca; reinicia el PC y prueba otra vez"))
    }
}
impl std::error::Error for NeedsRestart {}

/// El PATH con la carpeta de Ollama delante. Recién instalado, el de este proceso es anterior a
/// Ollama, y su ventana busca ahí a `ollama.exe`: sin esto se abre, pero no contesta.
fn path_with(dir: &Path, path: &OsStr) -> OsString {
    // A mano: `join_paths` falla si alguna entrada lleva comillas.
    let mut p = dir.as_os_str().to_owned();
    if !path.is_empty() {
        p.push(if cfg!(windows) { ";" } else { ":" });
        p.push(path);
    }
    p
}

/// Espera a que Ollama responda.
fn answers(url: &str, wait: Duration) -> bool {
    let Ok(client) = reqwest::blocking::Client::builder().timeout(Duration::from_secs(2)).build() else { return false };
    let start = Instant::now();
    loop {
        if client.get(format!("{url}/api/version")).send().is_ok_and(|r| r.status().is_success()) {
            return true;
        }
        if start.elapsed() >= wait {
            return false;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Abre Ollama (su icono junto al reloj) y espera a que responda. Si su ventana no consigue
/// arrancar el servidor, lo arranca sin ella.
pub fn open(url: &str) -> Result<()> {
    if answers(url, Duration::ZERO) {
        return Ok(());
    }
    let exe = ollama_exe().context(tr("Ollama no está instalado"))?;
    let path = path_with(exe.parent().unwrap_or(Path::new("")), &std::env::var_os("PATH").unwrap_or_default());
    let start = |mut c: Command| {
        c.env("PATH", &path).stdout(Stdio::null()).stderr(Stdio::null());
        c.spawn().context(tr("no pude abrir Ollama"))
    };
    let tray = exe.with_file_name("ollama app.exe");
    if tray.is_file() {
        start(quiet_command(&tray))?;
        if answers(url, Duration::from_secs(30)) {
            return Ok(());
        }
    }
    let mut serve = quiet_command(&exe);
    serve.arg("serve");
    start(serve)?;
    if answers(url, Duration::from_secs(30)) {
        return Ok(());
    }
    Err(NeedsRestart.into())
}

/// Un modelo guardado en este PC.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub name: String,
    pub bytes: u64,
}

/// Lo que hay de Ollama en este PC, para poder quitarlo entero.
pub struct Installed {
    /// La carpeta del programa.
    pub app: PathBuf,
    /// `.ollama`: modelos, historial y claves.
    pub home: PathBuf,
    /// Dónde guarda los modelos, si el usuario eligió otro sitio.
    pub models: Option<PathBuf>,
    /// Registros de la ventana de Ollama.
    pub logs: Option<PathBuf>,
}

/// Lo que Ollama guarda dentro de su carpeta de modelos.
const MODEL_PARTS: [&str; 4] = ["blobs", "manifests", "manifests-v2", "metadata"];

impl Installed {
    pub fn find() -> Option<Installed> {
        let var = |v: &str| std::env::var_os(v).filter(|v| !v.is_empty()).map(PathBuf::from);
        Some(Installed {
            app: ollama_exe()?.parent()?.to_path_buf(),
            home: var("USERPROFILE")?.join(".ollama"),
            models: var("OLLAMA_MODELS"),
            logs: var("LOCALAPPDATA").map(|d| d.join("Ollama")),
        })
    }

    /// Los modelos, leídos del disco: vale con Ollama cerrado.
    pub fn stored(&self) -> Vec<Stored> {
        let root = self.models.clone().unwrap_or_else(|| self.home.join("models"));
        let dirs = |d: &Path| -> Vec<PathBuf> { std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect() };
        let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let mut out: Vec<Stored> = Vec::new();
        for host in ["manifests", "manifests-v2"].iter().flat_map(|m| dirs(&root.join(m))) {
            for user in dirs(&host) {
                for model in dirs(&user) {
                    for tag in dirs(&model) {
                        let Ok(text) = std::fs::read_to_string(&tag) else { continue };
                        let j: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
                        let layers = j["layers"].as_array().into_iter().flatten().chain([&j["config"]]);
                        let mut full = format!("{}:{}", name(&model), name(&tag));
                        if name(&user) != "library" {
                            full = format!("{}/{full}", name(&user));
                        }
                        if !["registry.ollama.ai", "ollama.com"].contains(&name(&host).as_str()) {
                            full = format!("{}/{full}", name(&host));
                        }
                        // Las versiones nuevas de Ollama guardan cada modelo en los dos sitios.
                        if !out.iter().any(|m| m.name == full) {
                            out.push(Stored { name: full, bytes: layers.filter_map(|l| l["size"].as_u64()).sum() });
                        }
                    }
                }
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// Desinstala Ollama con su propio desinstalador y borra sus modelos y ajustes.
    pub fn remove(&self) -> Result<()> {
        let tool = std::fs::read_dir(&self.app)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                n.starts_with("unins") && n.ends_with(".exe")
            })
            .max()
            .context(tr("no encuentro el desinstalador de Ollama; quítalo desde Configuración > Aplicaciones"))?;
        let mut c = quiet_command(&tool);
        c.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]);
        run(c, &AtomicBool::new(false)).context(tr("el desinstalador de Ollama no terminó bien; no he borrado sus modelos"))?;
        // El desinstalador se copia a otro sitio y sigue un momento desde allí.
        let exe = self.app.join("ollama.exe");
        for _ in 0..120 {
            if !exe.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        ensure!(!exe.exists(), tr("Ollama sigue instalado; no he borrado sus modelos"));
        let mut left = Vec::new();
        let mut gone = |d: &Path| {
            // Algún archivo puede seguir en uso unos segundos.
            for _ in 0..20 {
                if !d.exists() || std::fs::remove_dir_all(d).is_ok() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            left.push(d.display().to_string());
        };
        gone(&self.home);
        if let Some(l) = &self.logs {
            gone(l);
        }
        // La carpeta la eligió el usuario y puede tener más cosas: solo se quita lo de Ollama.
        if let Some(m) = &self.models {
            for p in MODEL_PARTS {
                gone(&m.join(p));
            }
        }
        ensure!(left.is_empty(), crate::tf!("no pude borrar del todo: {}", left.join(", ")));
        Ok(())
    }
}

/// Descarga el instalador oficial, comprueba quién lo firma y lo ejecuta sin preguntas.
pub fn install_ollama(url: &str, cancel: &AtomicBool, progress: &mut dyn FnMut(InstallStep)) -> Result<()> {
    let setup = std::env::temp_dir().join("AniSub").join("OllamaSetup.exe");
    download(SETUP_URL, &setup, None, cancel, &mut |done, total| progress(InstallStep::Download { done, total }))?;
    progress(InstallStep::Unpack);
    let result = (|| {
        ensure!(signed_by_ollama(&setup), tr("el instalador descargado no lleva la firma de Ollama; no lo he ejecutado"));
        let mut c = quiet_command(&setup);
        c.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]);
        run(c, cancel).context(tr("el instalador de Ollama no terminó bien"))?;
        ensure!(ollama_exe().is_some(), tr("Ollama no quedó instalado"));
        // Su instalador ya lo abre: abrirlo a la vez serían dos arrancando sobre los mismos archivos.
        if answers(url, Duration::from_secs(20)) {
            return Ok(());
        }
        open(url)
    })();
    let _ = std::fs::remove_file(&setup);
    result
}

fn signed_by_ollama(exe: &Path) -> bool {
    let mut c = quiet_command(Path::new("powershell"));
    // La ruta va en una variable para no tener que escaparla dentro del comando.
    c.env("ANISUB_FILE", exe).args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "$s = Get-AuthenticodeSignature -LiteralPath $env:ANISUB_FILE; if ($s.Status -eq 'Valid') { $s.SignerCertificate.Subject }",
    ]);
    run(c, &AtomicBool::new(false)).is_ok_and(|o| String::from_utf8_lossy(&o).contains("O=Ollama"))
}

/// Capas del modelo en la gráfica: todas si cabe entero. Ollama reserva de más y, con 4 GB,
/// dejaría medio modelo en la CPU, que va el doble de lento.
pub fn gpu_layers(model_bytes: u64) -> Option<u32> {
    let mb = nvidia_memory()?;
    (model_bytes > 0 && model_bytes / 1_048_576 + 700 <= mb).then_some(99)
}

/// Nombre válido para Ollama a partir de lo que escriba el usuario o del archivo.
pub fn model_name(s: &str) -> String {
    let s: String = s
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '-' })
        .collect();
    let s = s.trim_matches(['-', '.', '_']).to_string();
    if s.is_empty() { "mi-modelo".into() } else { s }
}

/// El Modelfile definitivo: el del usuario con su FROM apuntando al .gguf elegido, o uno
/// mínimo si no trae.
fn modelfile(gguf: &Path, own: Option<&str>) -> String {
    let from = format!("FROM \"{}\"", gguf.display());
    let Some(own) = own else { return from + "\n" };
    let mut placed = false;
    let mut lines: Vec<String> = Vec::new();
    for l in own.trim_start_matches('\u{feff}').lines() {
        let first = l.split_whitespace().next().unwrap_or("");
        if first.eq_ignore_ascii_case("FROM") && !placed {
            lines.push(from.clone());
            placed = true;
        } else {
            lines.push(l.to_string());
        }
    }
    if !placed {
        lines.insert(0, from);
    }
    lines.join("\n") + "\n"
}

/// Registra un .gguf propio en Ollama. `say` recibe lo que va haciendo.
pub fn import(gguf: &Path, own: Option<&Path>, name: &str, cancel: &AtomicBool, say: &mut dyn FnMut(&str)) -> Result<String> {
    let mut magic = [0u8; 4];
    std::fs::File::open(gguf).and_then(|mut f| f.read_exact(&mut magic)).with_context(|| crate::tf!("no pude leer {}", gguf.display()))?;
    ensure!(&magic == b"GGUF", tr("ese archivo no es un modelo .gguf"));
    let own = own.map(|p| std::fs::read_to_string(p).with_context(|| crate::tf!("no pude leer {}", p.display()))).transpose()?;
    let exe = ollama_exe().context(tr("Ollama no está instalado"))?;
    let name = model_name(name);
    let file = std::env::temp_dir().join("AniSub").join(format!("Modelfile-{name}"));
    crate::export::write(&file, &modelfile(gguf, own.as_deref()))?;
    let mut c = quiet_command(&exe);
    c.arg("create").arg(&name).arg("-f").arg(&file);
    c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    let mut child = c.spawn().context(tr("no pude abrir Ollama"))?;
    let err = child.stderr.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        // Ollama redibuja la misma línea con códigos de terminal: se queda solo el texto.
        let clean = regex::Regex::new(r"\x1b\[[0-9;?]*[A-Za-z]|[\u{2800}-\u{28FF}]").unwrap();
        for part in std::io::BufReader::new(err).split(b'\n').map_while(Result::ok) {
            for s in String::from_utf8_lossy(&part).split('\r') {
                let s = clean.replace_all(s, "").trim().rsplit("  ").next().unwrap_or("").to_string();
                if !s.is_empty() {
                    let _ = tx.send(s);
                }
            }
        }
    });
    let mut last = String::new();
    let status = loop {
        while let Ok(s) = rx.try_recv() {
            say(&s);
            last = s;
        }
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&file);
            return Err(Cancelled.into());
        }
        std::thread::sleep(Duration::from_millis(80));
    };
    let _ = std::fs::remove_file(&file);
    last = rx.iter().last().unwrap_or(last);
    if !status.success() {
        bail!(crate::tf!("Ollama no aceptó el modelo: {}", last.trim_start_matches("Error: ")));
    }
    Ok(name)
}

/// Saca el modelo de la gráfica, para dejarle sitio al reconocedor de voz.
pub fn unload(url: &str, model: &str) {
    if let Ok(c) = reqwest::blocking::Client::builder().timeout(Duration::from_secs(8)).build() {
        let _ = c.post(format!("{url}/api/generate")).json(&serde_json::json!({"model": model, "keep_alive": 0})).send();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un Ollama de mentira: nunca el de verdad.
    fn pretend(tag: &str) -> (PathBuf, Installed) {
        let d = std::env::temp_dir().join(format!("anisub_ollama_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let put = |p: &str, s: &str| {
            let p = d.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, s).unwrap();
        };
        let m = r#"{"config":{"size":500},"layers":[{"size":3000},{"size":41}]}"#;
        put("casa/.ollama/history", "hola");
        put("casa/.ollama/models/manifests/registry.ollama.ai/library/uno/4b", m);
        put("casa/.ollama/models/manifests-v2/ollama.com/library/uno/4b", m);
        put("casa/.ollama/models/manifests/registry.ollama.ai/ana/dos/latest", m);
        put("casa/otra cosa.txt", "no se toca");
        put("elegida/manifests/registry.ollama.ai/library/tres/latest", m);
        put("elegida/blobs/sha256-1", "x");
        put("elegida/mis fotos/a.txt", "no se toca");
        put("registros/server.log", "x");
        put("app/ollama.exe", "x");
        let i = Installed { app: d.join("app"), home: d.join("casa/.ollama"), models: None, logs: Some(d.join("registros")) };
        (d, i)
    }

    #[test]
    fn lee_los_modelos_del_disco() {
        let (d, mut o) = pretend("lee");
        let v = o.stored();
        assert_eq!(v, [Stored { name: "ana/dos:latest".into(), bytes: 3541 }, Stored { name: "uno:4b".into(), bytes: 3541 }]);
        o.models = Some(d.join("elegida"));
        assert_eq!(o.stored()[0].name, "tres:latest");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn sin_desinstalador_no_borra_modelos() {
        let (d, o) = pretend("sin");
        assert!(o.remove().is_err());
        assert_eq!(o.stored().len(), 2);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn el_modelfile_apunta_al_archivo_elegido() {
        let g = Path::new(r"C:\Mis modelos\kana.gguf");
        assert_eq!(modelfile(g, None), "FROM \"C:\\Mis modelos\\kana.gguf\"\n");
        let own = "# el mío\nfrom ./otro.gguf\nPARAMETER temperature 0.3\nTEMPLATE \"\"\"{{ .Prompt }}\"\"\"\n";
        let m = modelfile(g, Some(own));
        assert!(m.starts_with("# el mío\nFROM \"C:\\Mis modelos\\kana.gguf\"\nPARAMETER temperature 0.3\n"));
        assert!(!m.contains("otro.gguf"));
        assert!(modelfile(g, Some("PARAMETER top_p 1")).starts_with("FROM "));
    }

    #[test]
    fn la_carpeta_de_ollama_va_primero_en_el_path() {
        let sep = if cfg!(windows) { ";" } else { ":" };
        assert_eq!(path_with(Path::new("ollama"), OsStr::new("otra\"")), OsString::from(format!("ollama{sep}otra\"")));
        assert_eq!(path_with(Path::new("ollama"), OsStr::new("")), OsString::from("ollama"));
    }

    /// Un servidor de mentira que contesta a una petición.
    fn fake_server() -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            use std::io::Write;
            let (mut s, _) = l.accept().unwrap();
            let _ = s.read(&mut [0u8; 1024]);
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
        });
        url
    }

    #[test]
    fn si_ya_contesta_no_se_abre_otra_vez() {
        assert!(open(&fake_server()).is_ok());
        assert!(!answers("http://127.0.0.1:1", Duration::ZERO));
    }

    #[test]
    fn nombres_que_ollama_acepta() {
        assert_eq!(model_name("Mi Modelo Ñ v2.Q4_K_M"), "mi-modelo---v2.q4_k_m");
        assert_eq!(model_name("  ??  "), "mi-modelo");
    }
}
