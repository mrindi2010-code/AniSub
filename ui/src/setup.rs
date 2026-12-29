//! Lo que piden el instalador y el desinstalador de AniSub: `AniSub.exe --estado`, `--instalar`,
//! `--quitar` e `--idioma`. Las tres primeras contestan en el idioma que diga `--idioma`. Sin ventana; contesta con una línea por aviso: por la salida o, con `--avisos`, en un
//! archivo que el instalador va leyendo (así su ventana no se queda congelada).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anisub_core::engine::{self, Installed, NeedsRestart, CHOICES};
use anisub_core::i18n::{self, decimal, tr};
use anisub_core::listen::{self, Listener};
use anisub_core::media::{data_dir, nvidia_memory, Cancelled, InstallStep, Tools};
use anisub_core::{tf, Glossary, Translator};

use crate::app::{OLLAMA, SUGGESTED_MODEL};
use crate::jobs::{install, Part};
use crate::views::part_size;

/// Código de salida cuando se ha cancelado.
const CANCELLED: i32 = 2;

/// `None` si no es una orden del instalador: la app se abre como siempre.
pub fn command(args: &[String]) -> Option<i32> {
    let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(String::as_str);
    if let Some(code) = after("--idioma").filter(|_| args[0].starts_with("--")) {
        i18n::set(code);
    }
    match args.first()?.as_str() {
        "--idioma" => first_speech(),
        "--estado" => state(),
        "--instalar" => {
            if let Some(f) = after("--avisos") {
                let _ = std::fs::write(f, "\u{feff}");
                let _ = NOTES.set(PathBuf::from(f));
            }
            alive();
            let parts = parts(after("--instalar")?);
            let own = after("--gguf").map(|g| (PathBuf::from(g), after("--modelfile").map(PathBuf::from)));
            let code = install_all(parts, own, after("--cancelar").map(PathBuf::from));
            say(&format!("F|{code}"));
            return Some(code);
        }
        "--quitar" => return Some(remove(after("--quitar")?)),
        _ => return None,
    }
    Some(0)
}

static NOTES: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Mientras exista este mutex, el instalador sabe que se sigue trabajando.
fn alive() {
    #[cfg(windows)]
    // SAFETY: el nombre es una cadena fija y el mutex dura lo que dure este proceso.
    unsafe {
        let _ = windows::Win32::System::Threading::CreateMutexW(None, false, windows::core::w!("AniSub-instalando"));
    }
}

/// Escribe un aviso. `false` si ya no hay nadie escuchando.
fn say(line: &str) -> bool {
    if let Some(f) = NOTES.get() {
        return std::fs::OpenOptions::new().append(true).open(f).and_then(|mut o| o.write_all(format!("{line}\r\n").as_bytes())).is_ok();
    }
    let mut o = std::io::stdout();
    writeln!(o, "{line}").and_then(|_| o.flush()).is_ok()
}

fn state() {
    let yes = |b: bool| if b { 1 } else { 0 };
    say(&format!("ffmpeg={}", yes(Tools::find().is_some())));
    say(&format!("voz={}", yes(Listener::find().is_some())));
    say(&format!("ollama={}", yes(engine::ollama_exe().is_some())));
    say(&format!("ffmpeg_mb={}", part_size(&Part::Ffmpeg) / 1_000_000));
    say(&format!("ollama_mb={}", part_size(&Part::Ollama) / 1_000_000));
    say(&format!("voz_mb={}", listen::install_size() / 1_000_000));
    say(&format!("herramientas_mb={}", TOOLS.iter().map(|d| size(&data_dir().join(d))).sum::<u64>() / 1_000_000));
    let gpu = nvidia_memory().unwrap_or(0);
    say(&format!("grafica_mb={gpu}"));
    // La 12B solo compensa si cabe entera en la gráfica.
    let best = CHOICES.iter().find(|c| gpu >= 11_000 && c.name == "translategemma:12b").map_or(SUGGESTED_MODEL, |c| c.name);
    for c in &CHOICES {
        say(&format!("opcion={}|{}|{}|{}|{}", c.name, c.title, c.bytes / 1_000_000, yes(c.name == best), tr(c.why)));
    }
    if let Some(o) = Installed::find() {
        for m in o.stored() {
            say(&format!("modelo={}|{}", m.name, m.bytes / 1_000_000));
        }
    }
}

fn parts(list: &str) -> Vec<Part> {
    list.split(',')
        .filter_map(|p| match p.trim() {
            "ffmpeg" => Some(Part::Ffmpeg),
            "voz" => Some(Part::Listener),
            "ollama" => Some(Part::Ollama),
            p => p.strip_prefix("modelo=").map(|m| Part::Model(m.into())),
        })
        .collect()
}

fn title(p: &Part) -> &str {
    match p {
        Part::Ffmpeg => "ffmpeg",
        Part::Ollama => "Ollama",
        Part::Listener => tr("el reconocedor de voz"),
        Part::Model(m) => CHOICES.iter().find(|c| c.name == m).map_or(m, |c| c.title),
    }
}

fn install_all(parts: Vec<Part>, own: Option<(PathBuf, Option<PathBuf>)>, stop: Option<PathBuf>) -> i32 {
    let cancel = Arc::new(AtomicBool::new(false));
    if let Some(f) = stop {
        let c = cancel.clone();
        std::thread::spawn(move || {
            // Sin la carpeta es que el instalador ya no está.
            while !f.exists() && f.parent().is_some_and(Path::is_dir) {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            c.store(true, Ordering::Relaxed);
        });
    }
    crate::jobs::keep_awake(true);
    let (mut failed, mut no_ollama) = (false, false);
    let needs_ollama = own.is_some() || parts.iter().any(|p| matches!(p, Part::Model(_)));
    let stored: Vec<String> = Installed::find().map(|o| o.stored()).unwrap_or_default().into_iter().map(|m| m.name).collect();
    for part in &parts {
        let name = title(part);
        let here = match part {
            Part::Ffmpeg => Tools::find().is_some(),
            Part::Listener => Listener::find().is_some(),
            Part::Ollama => engine::ollama_exe().is_some(),
            Part::Model(m) => stored.contains(m),
        };
        if !here {
            let mut last = None::<std::time::Instant>;
            let r = if matches!(part, Part::Model(_)) && no_ollama {
                Err(anyhow::anyhow!(tr("primero hace falta Ollama")))
            } else {
                ready(part).and_then(|_| {
                    install(part, OLLAMA, &cancel, &mut |s| {
                        if last.is_some_and(|t| t.elapsed().as_millis() < 500) && s != InstallStep::Unpack {
                            return;
                        }
                        last = Some(std::time::Instant::now());
                        if !say(&progress(name, s)) {
                            cancel.store(true, Ordering::Relaxed);
                        }
                    })
                })
            };
            match r {
                Err(e) if e.is::<Cancelled>() || cancel.load(Ordering::Relaxed) => return CANCELLED,
                Err(e) => {
                    failed = true;
                    no_ollama |= *part == Part::Ollama;
                    restart(&e);
                    say(&format!("E|{}: {}", capital(name), short(e)));
                    continue;
                }
                Ok(()) => {}
            }
        }
        if let Part::Model(m) = part {
            remember(m);
        }
        say(&format!("L|{}", capital(name)));
    }
    if let Some((gguf, file)) = own.filter(|_| needs_ollama && !no_ollama) {
        say(&format!("P|-1|{}", tr("Registrando tu modelo…")));
        let name = engine::model_name(&gguf.file_stem().unwrap_or_default().to_string_lossy());
        let r = ready(&Part::Model(name.clone())).and_then(|_| {
            engine::import(&gguf, file.as_deref(), &name, &cancel, &mut |s| {
                say(&format!("P|-1|{}", tf!("Registrando tu modelo: {}", s)));
            })
        });
        match r {
            Ok(n) => {
                remember(&format!("{n}:latest"));
                say(&format!("L|{}", tr("Tu modelo")));
            }
            Err(_) if cancel.load(Ordering::Relaxed) => return CANCELLED,
            Err(e) => {
                failed = true;
                restart(&e);
                say(&format!("E|{}: {}", tr("Tu modelo"), short(e)));
            }
        }
    }
    crate::jobs::keep_awake(false);
    failed as i32
}

/// Para bajar o registrar un modelo, Ollama tiene que estar abierto.
fn ready(part: &Part) -> anyhow::Result<()> {
    if matches!(part, Part::Model(_)) && Translator::new(OLLAMA, "", Glossary::default()).ping().is_err() {
        engine::open(OLLAMA)?;
    }
    Ok(())
}

/// Avisa al instalador (`R|`) si lo que falta se arregla reiniciando.
fn restart(e: &anyhow::Error) {
    if e.is::<NeedsRestart>() {
        say("R|");
    }
}

/// Lo que ha pasado, sin la cadena de causas: en el instalador sobra.
fn short(e: anyhow::Error) -> String {
    e.to_string().lines().next().unwrap_or_default().replace('|', "/")
}

fn capital(s: &str) -> String {
    // ffmpeg se escribe siempre en minúsculas.
    if s == "ffmpeg" { s.into() } else { anisub_core::latino::capital_at(s, 0) }
}

/// `P|<de 0 a 1000, o -1 si no se sabe>|<texto>`
fn progress(name: &str, s: InstallStep) -> String {
    let mb = |b: u64| if b >= 1_000_000_000 { format!("{} GB", decimal(b as f64 / 1e9, 2)) } else { format!("{} MB", b / 1_000_000) };
    match s {
        InstallStep::Download { done, total } if total > 0 => format!("P|{}|{}", done * 1000 / total, tf!("Descargando {}: {} de {}", name, mb(done), mb(total))),
        InstallStep::Download { done, .. } => format!("P|-1|{}", tf!("Descargando {}: {}", name, mb(done))),
        InstallStep::Unpack => format!("P|-1|{}", tf!("Instalando {}…", name)),
    }
}

/// Deja elegido el modelo que se ha pedido en el instalador.
fn remember(model: &str) {
    settle(|j| j["model"] = model.into());
}

/// La app se abre la primera vez en el idioma del instalador. Si ya tiene uno elegido, se respeta.
fn first_speech() {
    settle(|j| {
        if j["speech"].as_str().is_none_or(str::is_empty) {
            j["speech"] = i18n::now().code.into();
            if j["lang"].is_null() {
                j["lang"] = i18n::now().subs.into();
            }
        }
    });
}

/// Cambia un ajuste sin tocar los demás.
fn settle(change: impl FnOnce(&mut serde_json::Value)) {
    let file = data_dir().join("ajustes.json");
    let mut j = match std::fs::read_to_string(&file) {
        Ok(t) => match serde_json::from_str::<serde_json::Value>(&t) {
            Ok(j) if j.is_object() => j,
            // No se entiende: mejor no pisarlo.
            _ => return,
        },
        Err(_) => serde_json::json!({}),
    };
    change(&mut j);
    let _ = std::fs::create_dir_all(data_dir());
    let _ = std::fs::write(&file, serde_json::to_vec_pretty(&j).unwrap());
}

/// Lo que AniSub descarga para él dentro de su carpeta de datos.
const TOOLS: [&str; 2] = ["ffmpeg", "voz"];

fn size(p: &Path) -> u64 {
    std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| match e.metadata() {
        Ok(m) if m.is_dir() => size(&e.path()),
        Ok(m) => m.len(),
        Err(_) => 0,
    }).sum()
}

/// `lista`: herramientas, datos, ollama. Lo que no se nombra no se toca.
fn remove(list: &str) -> i32 {
    let has = |w: &str| list.split(',').any(|p| p.trim() == w);
    let mut failed = false;
    let mut check = |what: &str, r: anyhow::Result<()>| {
        if let Err(e) = r {
            failed = true;
            say(&format!("E|{what}: {}", short(e)));
        }
    };
    if has("ollama") {
        if let Some(o) = Installed::find() {
            say(&format!("P|-1|{}", tr("Quitando Ollama y sus modelos…")));
            check("Ollama", o.remove());
        }
    }
    let ours: Vec<PathBuf> = std::fs::read_dir(data_dir()).into_iter().flatten().flatten().map(|e| e.path()).collect();
    for p in ours {
        let tool = p.file_name().is_some_and(|n| TOOLS.iter().any(|t| n == *t));
        if has(if tool { "herramientas" } else { "datos" }) {
            say(&format!("P|-1|{}", tr("Quitando lo que guardaba AniSub…")));
            let r = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
            check(&p.display().to_string(), r.map_err(Into::into));
        }
    }
    // Solo se va si ha quedado vacía.
    let _ = std::fs::remove_dir(data_dir());
    failed as i32
}
