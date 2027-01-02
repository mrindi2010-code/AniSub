//! Video: pistas de subtítulos (ffprobe), extracción y fotogramas (ffmpeg), e
//! instalación automática de ambos programas si faltan.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde_json::Value;

use crate::i18n::tr;
use crate::lang::Source;

pub const FFMPEG_URL: &str =
    "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip";

/// Subtítulos que son imágenes: necesitan OCR y no se pueden pasar a texto.
const IMAGE_CODECS: [&str; 5] =
    ["hdmv_pgs_subtitle", "pgssub", "dvd_subtitle", "dvb_subtitle", "xsub"];

/// Carpeta de datos de la app: `%LOCALAPPDATA%\AniSub`.
pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("AniSub")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tools {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

impl Tools {
    /// Busca en `%LOCALAPPDATA%\AniSub\ffmpeg` y luego en el PATH.
    pub fn find() -> Option<Tools> {
        let path = std::env::var_os("PATH").unwrap_or_default();
        std::iter::once(data_dir().join("ffmpeg"))
            .chain(std::env::split_paths(&path))
            .find_map(|d| Tools::in_dir(&d))
    }

    pub fn in_dir(dir: &Path) -> Option<Tools> {
        let exe = |n: &str| dir.join(format!("{n}{}", std::env::consts::EXE_SUFFIX));
        let t = Tools { ffmpeg: exe("ffmpeg"), ffprobe: exe("ffprobe") };
        (t.ffmpeg.is_file() && t.ffprobe.is_file()).then_some(t)
    }
}

/// Un proceso sin ventana de consola (si no, parpadearía una negra en cada llamada).
pub fn quiet_command(program: &Path) -> Command {
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c.stdin(Stdio::null());
    c
}

/// Error que indica que el usuario pulsó Cancelar (no es un fallo).
#[derive(Debug)]
pub struct Cancelled;
impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(tr("Cancelado"))
    }
}
impl std::error::Error for Cancelled {}

/// Ejecuta, lee stdout/stderr a la vez (para no bloquearse) y respeta la cancelación.
pub(crate) fn run(mut cmd: Command, cancel: &AtomicBool) -> Result<Vec<u8>> {
    let name = Path::new(cmd.get_program())
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| crate::tf!("no pude ejecutar {}", name))?;
    fn slurp(mut r: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = r.read_to_end(&mut b);
            b
        })
    }
    let out = slurp(child.stdout.take().unwrap());
    let err = slurp(child.stderr.take().unwrap());
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Cancelled.into());
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    if !status.success() {
        let e = String::from_utf8_lossy(&err);
        let last = e.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(tr("sin detalles"));
        bail!("{name}: {}", last.trim());
    }
    Ok(out)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubTrack {
    /// Índice absoluto del stream, el que usa `-map 0:<index>`.
    pub index: u32,
    pub codec: String,
    pub language: String,
    pub title: String,
    pub forced: bool,
}

impl SubTrack {
    pub fn is_image(&self) -> bool {
        IMAGE_CODECS.contains(&self.codec.as_str())
    }
    pub fn is_ass(&self) -> bool {
        matches!(self.codec.as_str(), "ass" | "ssa")
    }
    fn speaks(&self, codes: &[&str], names: &[&str]) -> bool {
        let lang = self.language.to_lowercase();
        let title = self.title.to_lowercase();
        // El título manda: hay archivos con el idioma mal puesto o sin poner.
        let base = lang.split(['-', '_']).next().unwrap_or("");
        codes.contains(&base) || names.iter().any(|n| title.contains(n))
    }
    pub fn is_spanish(&self) -> bool {
        self.speaks(&["spa", "es", "esp", "spanish"], &["español", "espanol", "spanish", "castellano", "latino"])
    }
    pub fn is_japanese(&self) -> bool {
        self.speaks(&["jpn", "ja", "jp", "japanese"], &["日本", "japanese", "japonés", "japones"])
    }
    pub fn is_english(&self) -> bool {
        let title = self.title.to_lowercase();
        title.contains("english")
            || title.contains("inglés")
            || (self.speaks(&["eng", "en", "english"], &[]) && !self.title_says_spanish())
    }
    fn title_says_spanish(&self) -> bool {
        SubTrack { language: String::new(), ..self.clone() }.is_spanish()
    }
    /// Pistas que solo traen carteles o canciones, no el diálogo.
    fn is_signs_only(&self) -> bool {
        let t = self.title.to_lowercase();
        t.contains("sign") || t.contains("song") || t.contains("forced")
    }
    /// Nombre legible: "Sub English · inglés".
    pub fn label(&self) -> String {
        let mut parts = Vec::new();
        if !self.title.is_empty() {
            parts.push(self.title.clone());
        }
        parts.push(match self.language.to_lowercase().split(['-', '_']).next().unwrap_or("") {
            "" => tr("no dice el idioma").into(),
            "eng" | "en" => tr("inglés").into(),
            "spa" | "es" => tr("español").into(),
            "jpn" | "ja" => tr("japonés").into(),
            _ => self.language.clone(),
        });
        if self.is_image() {
            parts.push(tr("imagen, no se puede leer").into());
        }
        if self.forced {
            parts.push(tr("forzada").into());
        }
        let s = parts.join(" · ");
        s.chars().take(1).flat_map(char::to_uppercase).chain(s.chars().skip(1)).collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AudioTrack {
    pub index: u32,
    pub language: String,
    pub title: String,
}

#[derive(Clone, Debug, Default)]
pub struct MediaInfo {
    pub tracks: Vec<SubTrack>,
    pub audio: Vec<AudioTrack>,
    pub duration_secs: f64,
}

pub fn parse_probe(json: &str) -> Result<MediaInfo> {
    let v: Value = serde_json::from_str(json).context(tr("ffprobe devolvió algo ilegible"))?;
    let tag = |s: &Value, key: &str| -> String {
        s["tags"]
            .as_object()
            .and_then(|m| m.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)))
            .and_then(|(_, v)| v.as_str())
            .filter(|v| !v.eq_ignore_ascii_case("und"))
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let streams = |kind: &'static str| {
        v["streams"].as_array().into_iter().flatten().filter(move |s| s["codec_type"].as_str().unwrap_or("subtitle") == kind)
    };
    let audio = streams("audio")
        .filter_map(|s| Some(AudioTrack { index: s["index"].as_u64()? as u32, language: tag(s, "language"), title: tag(s, "title") }))
        .collect();
    let tracks = streams("subtitle")
        .filter_map(|s| {
            Some(SubTrack {
                index: s["index"].as_u64()? as u32,
                codec: s["codec_name"].as_str().unwrap_or("desconocido").to_string(),
                language: tag(s, "language"),
                title: tag(s, "title"),
                forced: s["disposition"]["forced"].as_i64() == Some(1),
            })
        })
        .collect();
    let duration_secs =
        v["format"]["duration"].as_str().and_then(|d| d.parse().ok()).unwrap_or(0.0);
    Ok(MediaInfo { tracks, audio, duration_secs })
}

pub fn probe(tools: &Tools, video: &Path) -> Result<MediaInfo> {
    let mut c = quiet_command(&tools.ffprobe);
    c.args(["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams"]).arg(video);
    let out = run(c, &AtomicBool::new(false))
        .with_context(|| tr("no pude leer el video (¿está dañado o en uso?)"))?;
    parse_probe(&String::from_utf8_lossy(&out))
}

/// El audio en japonés si está marcado; si no, el primero.
pub fn choose_audio(tracks: &[AudioTrack]) -> Option<&AudioTrack> {
    let japanese = |t: &&AudioTrack| {
        let name = t.title.to_lowercase();
        Source::from_code(&t.language) == Some(Source::Japanese) || ["japon", "japan", "日本"].iter().any(|w| name.contains(w))
    };
    tracks.iter().find(japanese).or(tracks.first())
}

/// Elige la pista en inglés: de texto, no forzada y con el diálogo completo si se puede.
/// Con `fallback_first`, si no hay inglés cae a la primera pista de texto.
pub fn choose_english(tracks: &[SubTrack], fallback_first: bool) -> Option<&SubTrack> {
    let text = || tracks.iter().filter(|t| !t.is_image());
    text()
        .filter(|t| t.is_english())
        .min_by_key(|t| (t.forced, t.is_signs_only(), t.index))
        .or_else(|| if fallback_first { text().next() } else { None })
}

/// La pista con el diálogo entero en inglés, si la hay: los carteles o las canciones no cuentan.
pub fn full_english(tracks: &[SubTrack]) -> Option<&SubTrack> {
    choose_english(tracks, false).filter(|t| !t.forced && !t.is_signs_only())
}

/// Elige la pista en japonés, que es de la que se parte para traducir al inglés.
pub fn choose_japanese(tracks: &[SubTrack]) -> Option<&SubTrack> {
    tracks.iter().filter(|t| !t.is_image() && t.is_japanese() && !t.is_english()).min_by_key(|t| (t.forced, t.is_signs_only(), t.index))
}

/// Extrae una pista a `out_stem` + extensión y devuelve la ruta. Las pistas .ass se
/// copian tal cual para conservar estilos y personajes; el resto se convierte a .srt.
pub fn extract(
    tools: &Tools,
    video: &Path,
    track: &SubTrack,
    out_stem: &Path,
    cancel: &AtomicBool,
) -> Result<PathBuf> {
    if track.is_image() {
        bail!(crate::tf!("esa pista son imágenes ({}): haría falta OCR", track.codec));
    }
    let (ext, codec) = if track.is_ass() { ("ass", "copy") } else { ("srt", "srt") };
    let mut out = out_stem.as_os_str().to_owned();
    out.push(format!(".{ext}"));
    let out = PathBuf::from(out);
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut c = quiet_command(&tools.ffmpeg);
    c.args(["-loglevel", "error", "-nostdin", "-y", "-i"])
        .arg(video)
        .args(["-map", &format!("0:{}", track.index), "-c:s", codec])
        .arg(&out);
    if let Err(e) = run(c, cancel) {
        let _ = std::fs::remove_file(&out);
        return Err(e);
    }
    if std::fs::metadata(&out).map_or(true, |m| m.len() == 0) {
        let _ = std::fs::remove_file(&out);
        bail!(crate::tf!("la pista «{}» está vacía", track.label()));
    }
    Ok(out)
}

/// Fotograma con los subtítulos dibujados por libass, el mismo motor que usa VLC.
/// Sin video, dibuja sobre un fondo liso. Devuelve RGBA de `w`×`h`.
pub fn render_frame(
    tools: &Tools,
    video: Option<(&Path, f64)>,
    ass_text: &str,
    (w, h): (u32, u32),
) -> Result<Vec<u8>> {
    // La ruta va relativa a la carpeta de trabajo: así no hay que escapar "C:\" en el filtro.
    let dir = std::env::temp_dir().join("AniSub").join("preview");
    std::fs::create_dir_all(&dir)?;
    let name = format!("p{:?}.ass", std::thread::current().id()).replace(['(', ')'], "");
    std::fs::write(dir.join(&name), ass_text)?;
    let mut c = quiet_command(&tools.ffmpeg);
    c.current_dir(&dir).args(["-loglevel", "error", "-nostdin"]);
    match video {
        Some((v, at)) => {
            c.args(["-ss", &format!("{at:.3}"), "-i"]).arg(v);
        }
        None => {
            c.args(["-f", "lavfi", "-i", &format!("color=c=0x2a2233:s={w}x{h}:d=1")]);
        }
    }
    c.args(["-frames:v", "1", "-an", "-sn", "-vf"])
        .arg(format!(
            "scale={w}:{h}:force_original_aspect_ratio=decrease:force_divisible_by=2,setsar=1,\
             ass={name},pad={w}:{h}:(ow-iw)/2:(oh-ih)/2"
        ))
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"]);
    let out = run(c, &AtomicBool::new(false));
    let _ = std::fs::remove_file(dir.join(&name));
    let out = out?;
    if out.len() != (w * h * 4) as usize {
        bail!(tr("ffmpeg no devolvió un fotograma completo"));
    }
    Ok(out)
}

/// Miniatura de un episodio: el fotograma más representativo a partir de `at` segundos,
/// para no quedarse con un fundido a negro. Devuelve RGBA de `w`×`h`.
pub fn thumbnail(tools: &Tools, video: &Path, at: f64, (w, h): (u32, u32)) -> Result<Vec<u8>> {
    let mut c = quiet_command(&tools.ffmpeg);
    c.args(["-loglevel", "error", "-nostdin", "-ss", &format!("{at:.3}"), "-i"]).arg(video);
    c.args(["-frames:v", "1", "-an", "-sn", "-vf"])
        .arg(format!("thumbnail=30,scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}"))
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"]);
    let out = run(c, &AtomicBool::new(false))?;
    if out.len() != (w * h * 4) as usize {
        bail!(tr("ffmpeg no devolvió un fotograma completo"));
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InstallStep {
    Download { done: u64, total: u64 },
    Unpack,
}

/// Descarga `url` en `dest`. Con `sha256` comprueba que llegó intacta y es la que se espera.
/// Se escribe aparte y se renombra al final: nunca queda un archivo a medias.
pub fn download(url: &str, dest: &Path, sha256: Option<&str>, cancel: &AtomicBool, progress: &mut dyn FnMut(u64, u64)) -> Result<()> {
    use sha2::Digest;
    if let Some(d) = dest.parent() {
        std::fs::create_dir_all(d).with_context(|| crate::tf!("no pude crear {}", d.display()))?;
    }
    let mut part = dest.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let host = url.split('/').nth(2).unwrap_or(url).to_string();
    let result = (|| {
        let client = reqwest::blocking::Client::builder().connect_timeout(Duration::from_secs(15)).timeout(None).build()?;
        let mut resp = client
            .get(url)
            .send()
            .with_context(|| crate::tf!("no pude conectar con {}; revisa tu internet", host))?
            .error_for_status()
            .with_context(|| crate::tf!("{} no entregó la descarga", host))?;
        let total = resp.content_length().unwrap_or(0);
        let mut file = std::io::BufWriter::new(std::fs::File::create(&part)?);
        let (mut buf, mut done, mut sum) = (vec![0u8; 256 * 1024], 0u64, sha2::Sha256::new());
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Cancelled.into());
            }
            let n = resp.read(&mut buf).context(tr("se cortó la descarga"))?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n]).context(tr("no pude guardar la descarga (¿disco lleno?)"))?;
            sum.update(&buf[..n]);
            done += n as u64;
            progress(done, total);
        }
        file.flush()?;
        drop(file);
        if total != 0 && done != total {
            bail!(tr("la descarga llegó incompleta; inténtalo de nuevo"));
        }
        let got: String = sum.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if sha256.is_some_and(|s| !s.eq_ignore_ascii_case(&got)) {
            bail!(tr("la descarga no es la esperada (la huella no coincide); no la he usado"));
        }
        std::fs::rename(&part, dest).with_context(|| crate::tf!("no pude guardar {}", dest.display()))
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

/// Descarga ffmpeg y deja solo `ffmpeg.exe` y `ffprobe.exe` en `dest`.
pub fn install_ffmpeg(
    dest: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(InstallStep),
) -> Result<Tools> {
    let zip_path = dest.join("ffmpeg.zip");
    download(FFMPEG_URL, &zip_path, None, cancel, &mut |done, total| progress(InstallStep::Download { done, total }))?;
    progress(InstallStep::Unpack);
    let result = unpack_tools(&zip_path, dest);
    let _ = std::fs::remove_file(&zip_path);
    result
}

/// Memoria de la gráfica NVIDIA en MB, si hay una.
pub fn nvidia_memory() -> Option<u64> {
    static MB: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *MB.get_or_init(|| {
        let mut c = quiet_command(Path::new("nvidia-smi"));
        c.args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"]);
        let out = run(c, &AtomicBool::new(false)).ok()?;
        String::from_utf8_lossy(&out).lines().filter_map(|l| l.trim().parse().ok()).max()
    })
}

fn unpack_tools(zip_path: &Path, dest: &Path) -> Result<Tools> {
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(zip_path)?))
        .context(tr("el archivo descargado no es un .zip válido"))?;
    for exe in ["ffmpeg.exe", "ffprobe.exe"] {
        let inside = zip
            .file_names()
            .filter_map(|n| n.ok())
            .find(|n| n.ends_with(&format!("/bin/{exe}")))
            .map(|n| n.into_owned())
            .with_context(|| crate::tf!("la descarga no trae {}", exe))?;
        // Se escribe aparte y se renombra al final: nunca queda un .exe a medias.
        let part = dest.join(format!("{exe}.part"));
        let mut from = zip.by_name(&inside)?;
        let mut to = std::fs::File::create(&part)?;
        std::io::copy(&mut from, &mut to).with_context(|| crate::tf!("no pude descomprimir {}", exe))?;
        drop(to);
        std::fs::rename(&part, dest.join(exe))?;
    }
    let tools = Tools::in_dir(dest).context(tr("ffmpeg no quedó instalado"))?;
    let mut c = quiet_command(&tools.ffmpeg);
    c.arg("-version");
    run(c, &AtomicBool::new(false)).context(tr("ffmpeg se instaló pero no arranca"))?;
    Ok(tools)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(index: u32, codec: &str, language: &str, title: &str, forced: bool) -> SubTrack {
        SubTrack { index, codec: codec.into(), language: language.into(), title: title.into(), forced }
    }

    #[test]
    fn lee_json_de_ffprobe() {
        let j = r#"{"streams":[
          {"index":2,"codec_name":"subrip","disposition":{"forced":1},"tags":{"language":"spa","title":"Sub Español"}},
          {"index":3,"codec_name":"subrip","disposition":{"forced":0},"tags":{"LANGUAGE":"eng","title":"Sub English"}},
          {"index":4,"codec_name":"hdmv_pgs_subtitle","disposition":{"forced":0}}],
          "format":{"duration":"1420.5"}}"#;
        let m = parse_probe(j).unwrap();
        assert_eq!(m.tracks.len(), 3);
        assert_eq!(m.duration_secs, 1420.5);
        assert!(m.tracks[0].is_spanish() && m.tracks[0].forced);
        assert_eq!(choose_english(&m.tracks, false).unwrap().index, 3);
        assert!(m.tracks[2].is_image());
        assert!(parse_probe("{}").unwrap().tracks.is_empty());
    }

    #[test]
    fn elige_la_pista_correcta() {
        // Prefiere la no forzada, y el diálogo completo antes que "Signs & Songs".
        let v = [
            t(2, "ass", "eng", "Signs & Songs", false),
            t(3, "ass", "eng", "Forced", true),
            t(4, "ass", "en-US", "Full", false),
        ];
        assert_eq!(choose_english(&v, false).unwrap().index, 4);
        // Solo forzada: mejor esa que nada.
        assert_eq!(choose_english(&v[1..2], false).unwrap().index, 3);
        // Imagen en inglés: se salta.
        let v = [t(2, "hdmv_pgs_subtitle", "eng", "", false), t(3, "subrip", "jpn", "", false)];
        assert!(choose_english(&v, false).is_none());
        assert_eq!(choose_english(&v, true).unwrap().index, 3);
        // Etiqueta "eng" por defecto, pero el título dice español.
        assert!(!t(2, "subrip", "eng", "Español (Latino)", false).is_english());
        assert!(t(2, "subrip", "", "Sub English", false).is_english());
        // Para traducir al inglés se parte del japonés; unos carteles en inglés no son tenerlo ya.
        let v = [t(2, "ass", "eng", "Signs & Songs", false), t(3, "ass", "jpn", "", false), t(4, "subrip", "jpn", "Forced", true), t(5, "hdmv_pgs_subtitle", "jpn", "", false)];
        assert_eq!(choose_japanese(&v).unwrap().index, 3);
        assert!(full_english(&v).is_none() && choose_japanese(&v[3..]).is_none());
        assert_eq!(full_english(&[t(7, "ass", "eng", "Full", false)]).unwrap().index, 7);
    }
}
