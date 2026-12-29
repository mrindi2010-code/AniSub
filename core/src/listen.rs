//! Subtítulos de oído: para videos que no traen ninguno. whisper.cpp escribe lo que se dice
//! (casi siempre en japonés) con sus tiempos, y luego se traduce como cualquier otro.
//!
//! Se corta el audio por las pausas y se transcribe cada intervención por separado. Del tirón es
//! más rápido, pero junta en una sola línea lo que dicen varios personajes, a veces medio minuto.

use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{bail, Context, Result};

use crate::document::Document;
use crate::glossary::Glossary;
use crate::i18n::tr;
use crate::lang::Source;
use crate::media::{data_dir, download, nvidia_memory, quiet_command, run, AudioTrack, Cancelled, InstallStep, Tools};

const BASE: &str = "https://github.com/ggml-org/whisper.cpp/releases/download/b5907";
/// (archivo, bytes, huella). La de NVIDIA trae dentro lo necesario para usar la gráfica.
const GPU: (&str, u64, &str) =
    ("whisper-bin-win-cuda-12.4.0-x64.zip", 735_571_214, "34f872ce724ca1ff0a4afca481853e5ee74250f8cb22153e499f953562846039");
const CPU: (&str, u64, &str) =
    ("whisper-bin-x64.zip", 9_168_428, "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b");
const MODEL: (&str, u64, &str) = (
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin",
    574_041_195,
    "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
);
const VAD: (&str, u64, &str) = (
    "https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin",
    885_098,
    "2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987",
);

/// El que transcribe y el que encuentra las pausas.
const PROGRAMS: [&str; 2] = ["whisper-cli.exe", "whisper-vad-speech-segments.exe"];
const RATE: usize = 16_000;

/// El reconocedor de voz instalado.
#[derive(Clone, Debug)]
pub struct Listener {
    exe: PathBuf,
    pauses: PathBuf,
    model: PathBuf,
    vad: PathBuf,
}

/// Los programas de whisper.cpp piden las librerías de Visual C++, que un Windows recién puesto no
/// trae: van junto a AniSub y solo se usan si el sistema no tiene las suyas.
fn program(exe: &Path) -> std::process::Command {
    let mut c = quiet_command(exe);
    let ours = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("runtime"))).filter(|d| d.is_dir());
    if let Some(d) = ours {
        let path = std::env::var_os("PATH").unwrap_or_default();
        if let Ok(p) = std::env::join_paths(std::env::split_paths(&path).chain([d])) {
            c.env("PATH", p);
        }
    }
    c
}

pub fn dir() -> PathBuf {
    data_dir().join("voz")
}

/// ¿Compensa la versión para NVIDIA? El modelo ocupa algo más de 1 GB.
fn wants_gpu() -> bool {
    nvidia_memory().is_some_and(|mb| mb >= 2500)
}

/// Lo que habrá que descargar, en bytes.
pub fn install_size() -> u64 {
    (if wants_gpu() { GPU.1 } else { CPU.1 }) + MODEL.1 + VAD.1
}

impl Listener {
    pub fn find() -> Option<Listener> {
        let d = dir();
        let [exe, pauses] = PROGRAMS.map(|p| d.join("bin").join(p));
        let l = Listener { exe, pauses, model: d.join("modelo.bin"), vad: d.join("vad.bin") };
        [&l.exe, &l.pauses, &l.model, &l.vad].iter().all(|p| p.is_file()).then_some(l)
    }

    /// Descarga el programa y su modelo. Lo que ya esté no se vuelve a bajar.
    pub fn install(cancel: &AtomicBool, progress: &mut dyn FnMut(InstallStep)) -> Result<Listener> {
        let (d, total) = (dir(), install_size());
        let mut before = 0;
        let mut get = |url: &str, to: &Path, size: u64, sha: &str| -> Result<()> {
            if !to.is_file() {
                download(url, to, Some(sha), cancel, &mut |done, _| progress(InstallStep::Download { done: before + done, total }))?;
            }
            before += size;
            Ok(())
        };
        get(VAD.0, &d.join("vad.bin"), VAD.1, VAD.2)?;
        get(MODEL.0, &d.join("modelo.bin"), MODEL.1, MODEL.2)?;
        let zip = d.join("whisper.zip");
        if !PROGRAMS.iter().all(|p| d.join("bin").join(p).is_file()) {
            let (name, size, sha) = if wants_gpu() { GPU } else { CPU };
            get(&format!("{BASE}/{name}"), &zip, size, sha)?;
            progress(InstallStep::Unpack);
            let r = unpack(&zip, &d);
            let _ = std::fs::remove_file(&zip);
            r?;
        }
        Listener::find().context(tr("el reconocedor de voz no quedó instalado"))
    }

    /// Escucha una pista y devuelve sus subtítulos y el idioma. `on` recibe de 0 a 1.
    pub fn transcribe(
        &self,
        tools: &Tools,
        video: &Path,
        audio: &AudioTrack,
        glossary: &Glossary,
        cancel: &AtomicBool,
        on: &mut dyn FnMut(f32),
    ) -> Result<(Document, Source)> {
        let tmp = std::env::temp_dir().join("AniSub").join(format!("voz_{}_{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')'], ""));
        std::fs::create_dir_all(&tmp)?;
        let r = self.transcribe_in(&tmp, tools, video, audio, glossary, cancel, on);
        let _ = std::fs::remove_dir_all(&tmp);
        r
    }

    #[allow(clippy::too_many_arguments)]
    fn transcribe_in(
        &self,
        tmp: &Path,
        tools: &Tools,
        video: &Path,
        audio: &AudioTrack,
        glossary: &Glossary,
        cancel: &AtomicBool,
        on: &mut dyn FnMut(f32),
    ) -> Result<(Document, Source)> {
        let wav = tmp.join("audio.wav");
        let pcm = crate::voice::decode(tools, video, audio.index, cancel).context(tr("no pude leer el audio del video"))?;
        write_wav(&wav, &pcm)?;
        on(0.02);
        let source = match Source::from_code(&audio.language) {
            Some(s) => s,
            None => self.detect(&wav, cancel).unwrap_or(Source::Japanese),
        };
        let code = match source {
            Source::Japanese => "ja",
            Source::English => "en",
            Source::Chinese => "zh",
            Source::Korean => "ko",
            Source::Other => "auto",
        };
        // Sin gráfica cada trozo cuesta lo mismo que medio minuto de audio: se agrupan.
        let fast = self.exe.with_file_name("ggml-cuda.dll").is_file();
        let pieces = gather(&self.speech(&wav, cancel)?, if fast { 0 } else { 22_000 });
        if pieces.is_empty() {
            bail!(tr("no se oye a nadie hablar en este video"));
        }
        on(0.04);

        let threads = std::thread::available_parallelism().map_or(4, |n| n.get() / 2 + 2).to_string();
        // Un poco de aire y de silencio alrededor: pegado al borde se come la primera sílaba.
        const AIR: (u64, u64) = (100, 150);
        const HUSH: u64 = 200;
        let mut names = Vec::new();
        for (k, &(a, b)) in pieces.iter().enumerate() {
            let at = |ms: u64| (ms as usize * RATE / 1000).min(pcm.len());
            let hush = vec![0.0; HUSH as usize * RATE / 1000];
            let name = format!("{k}.wav");
            write_wav(&tmp.join(&name), &[&hush, &pcm[at(a.saturating_sub(AIR.0))..at(b + AIR.1)], &hush].concat())?;
            names.push(name);
        }
        drop(pcm);
        // Por tandas: una orden de Windows no puede ser infinita.
        const TURN: usize = 1000;
        for (t, turn) in names.chunks(TURN).enumerate() {
            let mut c = program(&self.exe);
            c.current_dir(tmp).arg("-m").arg(&self.model).args(["-l", code, "-osrt", "-sns", "-np", "-bs", "1", "-bo", "1", "-t", &threads]);
            if source == Source::Japanese {
                // Ver los nombres antes de empezar le enseña a escribirlos bien.
                c.arg("--prompt").arg(hint(glossary));
            }
            turn.iter().for_each(|n| {
                c.arg("-f").arg(n);
            });
            listen(c, cancel, &mut |n| on(0.04 + 0.96 * (t * TURN + n) as f32 / names.len() as f32))?;
        }

        let mut lines = Vec::new();
        for (name, &(a, b)) in names.iter().zip(&pieces) {
            let Ok(srt) = std::fs::read(tmp.join(format!("{name}.srt"))) else { continue };
            // Sus tiempos cuentan desde el principio del trozo, con su silencio.
            let from = a.saturating_sub(AIR.0) as i64 - HUSH as i64;
            let real = |t: u64| (t as i64 + from).clamp(a as i64, b as i64) as u64;
            let heard: Vec<_> = crate::srt::parse(&String::from_utf8_lossy(&srt))
                .iter()
                .filter_map(|c| Some((c.time.as_deref().and_then(crate::document::parse_span)?, c.text.join(" "))))
                .map(|((x, y), t)| (real(x), real(y), t))
                .collect();
            let n = heard.len();
            // Dentro de un trozo se habla de principio a fin.
            lines.extend(heard.into_iter().enumerate().map(|(k, (x, y, t))| (if k == 0 { a } else { x }, if k + 1 == n { b } else { y }, t)));
        }
        let mut lines = tidy(lines, source);
        if source == Source::Japanese {
            lines = whole_sentences(lines);
        }
        let doc = Document::from_speech(&lines);
        if doc.items(&doc.default_scope()).is_empty() {
            bail!(tr("no se oye a nadie hablar en este video"));
        }
        Ok((doc, source))
    }

    /// Los momentos en que alguien habla, en milisegundos.
    fn speech(&self, wav: &Path, cancel: &AtomicBool) -> Result<Vec<(u64, u64)>> {
        let mut c = program(&self.pauses);
        c.arg("-vm").arg(&self.vad).arg("-f").arg(wav).args(["-vsd", "200", "-vp", "60", "-vmsd", "14"]);
        let out = run(c, cancel).context(tr("no pude buscar las pausas del audio"))?;
        Ok(spans(&String::from_utf8_lossy(&out)))
    }

    fn detect(&self, wav: &Path, cancel: &AtomicBool) -> Option<Source> {
        let mut c = program(&self.exe);
        // Desde el minuto 4: al principio suele haber música.
        c.arg("-m").arg(&self.model).arg("-f").arg(wav).args(["-l", "auto", "-dl", "-ot", "240000"]);
        c.stderr(std::process::Stdio::piped()).stdout(std::process::Stdio::null());
        let mut child = c.spawn().ok()?;
        let mut text = String::new();
        child.stderr.take()?.read_to_string(&mut text).ok()?;
        let _ = child.wait();
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let at = text.find("auto-detected language: ")? + 24;
        Source::from_code(text[at..].split_whitespace().next()?)
    }
}

fn unpack(zip_path: &Path, dest: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(zip_path)?))
        .context(tr("el archivo descargado no es un .zip válido"))?;
    let tmp = dest.join("bin.part");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        // Todo va junto en una sola carpeta; solo interesan el programa y sus librerías.
        let Some(name) = f.enclosed_name().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())) else { continue };
        if name.ends_with(".dll") || PROGRAMS.contains(&name.as_str()) {
            std::io::copy(&mut f, &mut std::fs::File::create(tmp.join(&name))?).with_context(|| crate::tf!("no pude descomprimir {}", name))?;
        }
    }
    let _ = std::fs::remove_dir_all(dest.join("bin"));
    std::fs::rename(&tmp, dest.join("bin")).context(tr("no pude terminar la instalación"))
}

fn write_wav(to: &Path, pcm: &[f32]) -> Result<()> {
    let n = pcm.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + n as usize);
    out.extend(b"RIFF");
    out.extend((36 + n).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    // PCM, un canal, frecuencia, bytes por segundo, bytes por muestra, bits.
    out.extend([1u16, 1].iter().flat_map(|v| v.to_le_bytes()));
    out.extend([RATE as u32, RATE as u32 * 2].iter().flat_map(|v| v.to_le_bytes()));
    out.extend([2u16, 16].iter().flat_map(|v| v.to_le_bytes()));
    out.extend(b"data");
    out.extend(n.to_le_bytes());
    out.extend(pcm.iter().flat_map(|s| ((s * 32768.0).clamp(-32768.0, 32767.0) as i16).to_le_bytes()));
    std::fs::write(to, out).context(tr("no pude guardar el audio para escucharlo"))
}

/// "Speech segment 0: start = 826.00, end = 937.00", en centésimas de segundo.
fn spans(text: &str) -> Vec<(u64, u64)> {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"start\s*=\s*([\d.]+),\s*end\s*=\s*([\d.]+)").unwrap());
    let ms = |s: &str| s.parse::<f64>().map_or(0, |v| (v * 10.0) as u64);
    re.captures_iter(text).map(|c| (ms(&c[1]), ms(&c[2]))).filter(|(a, b)| a < b).collect()
}

/// Un "¡Ah!" suelto va con lo que tiene al lado: solo, el reconocedor se inventa cualquier cosa.
/// Con `room`, además, se juntan trozos cercanos hasta ese largo.
fn gather(speech: &[(u64, u64)], room: u64) -> Vec<(u64, u64)> {
    let mut out: Vec<(u64, u64)> = Vec::new();
    for &(a, b) in speech {
        if let Some(p) = out.last_mut() {
            let (gap, all) = (a.saturating_sub(p.1), b - p.0);
            let tiny = gap < 350 && (b - a < 700 || p.1 - p.0 < 700) && all < 8000;
            if tiny || (gap < 2000 && all < room) {
                p.1 = b;
                continue;
            }
        }
        out.push((a, b));
    }
    out
}

/// Ejecuta whisper contando los trozos que termina, y se detiene si se cancela.
fn listen(mut c: std::process::Command, cancel: &AtomicBool, on: &mut dyn FnMut(usize)) -> Result<()> {
    c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    let mut child = c.spawn().context(tr("no pude abrir el reconocedor de voz"))?;
    let err = child.stderr.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        let mut last = String::new();
        for line in std::io::BufReader::new(err).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line).trim().to_string();
            if line.contains("saving output to") {
                let _ = tx.send(());
            } else if !line.is_empty() {
                last = line;
            }
        }
        last
    });
    let mut n = 0;
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Cancelled.into());
        }
        while rx.try_recv().is_ok() {
            n += 1;
            on(n);
        }
        std::thread::sleep(std::time::Duration::from_millis(60));
    };
    let last = reader.join().unwrap_or_default();
    if !status.success() {
        bail!(crate::tf!("el reconocedor de voz falló: {}", last));
    }
    Ok(())
}

/// Nombres del glosario en japonés. Pasados unos 75 caracteres el reconocedor los ignora.
fn hint(g: &Glossary) -> String {
    let terms = g.terms.iter().filter_map(|t| t.japanese());
    let people = g.characters.iter().filter_map(|c| c.ja.as_deref());
    let mut out = String::new();
    for (names, most) in [(terms.collect::<Vec<_>>(), 28), (people.collect(), 75)] {
        for n in names.into_iter().map(str::trim).filter(|n| !n.is_empty()) {
            if out.chars().count() + n.chars().count() < most {
                out += n;
                out.push('、');
            }
        }
    }
    out + "はい、そうですね。でも、どうして？"
}

/// ¿La frase sigue en el trozo siguiente? En japonés lo dice la última partícula.
fn goes_on(s: &str) -> bool {
    const LINKS: [&str; 14] =
        ["とはいえ", "そこで", "そして", "しかし", "だが", "でも", "だから", "それで", "つまり", "から", "けど", "ので", "のに", "その"];
    let Some(last) = s.chars().last() else { return false };
    if LINKS.iter().any(|l| s.ends_with(l)) {
        return true;
    }
    // "どうしたの", "いいの": ahí の cierra una pregunta.
    let asks = ["たの", "るの", "いの", "なの", "だの"].iter().any(|e| s.ends_with(e));
    !asks && "はがをにでとものへやてばしり、,".contains(last) && s.chars().count() > 1
}

/// Une los trozos de una misma frase y la puntúa: traducir medias frases sale mal.
fn whole_sentences(lines: Vec<(u64, u64, String)>) -> Vec<(u64, u64, String)> {
    let mut out: Vec<(u64, u64, String)> = Vec::new();
    for (a, b, t) in lines {
        let t = western_years(&t);
        if let Some(p) = out.last_mut() {
            let fits = p.2.chars().count() + t.chars().count() <= 60 && b - p.0 <= 11_000;
            // "…" suele ser una pausa a mitad de frase, si lo siguiente llega enseguida.
            let bare = p.2.trim_end_matches(['…', '.', '。']).to_string();
            let wait = if bare == p.2 { 700 } else { 450 };
            if goes_on(&bare) && a <= p.1 + wait && fits {
                p.2 = bare;
                if !p.2.ends_with(['、', ',']) {
                    p.2.push('、');
                }
                p.2 += &t;
                p.1 = b;
                continue;
            }
        }
        out.push((a, b, t));
    }
    for l in &mut out {
        l.1 = l.1.min(l.0 + 1500 + l.2.chars().count() as u64 * 190);
        if l.2.ends_with(|c: char| c.is_alphanumeric()) && !l.2.is_ascii() {
            l.2.push('。');
        }
    }
    out
}

/// "昭和58年" es 1983: el modelo suele contar mal las eras japonesas.
fn western_years(s: &str) -> String {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"(昭和|平成|令和|大正)(\d{1,2})年").unwrap());
    re.replace_all(s, |c: &regex::Captures| {
        let first = match &c[1] {
            "昭和" => 1925,
            "平成" => 1988,
            "令和" => 2018,
            _ => 1911,
        };
        format!("{}年", first + c[2].parse::<u32>().unwrap_or(0))
    })
    .into_owned()
}

/// Frases que whisper se inventa cuando solo hay música, sacadas de los videos con que aprendió.
const GHOSTS: [&str; 9] = [
    "ご視聴ありがとう", "ご清聴ありがとう", "チャンネル登録", "字幕作成", "字幕視聴", "最後までご覧", "Amara.org", "Thanks for watching", "Subtitles by",
];

/// Quita lo inventado y lo repetido, y acorta las líneas que se quedarían en pantalla de más.
fn tidy(lines: Vec<(u64, u64, String)>, source: Source) -> Vec<(u64, u64, String)> {
    static MARKS: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let marks = MARKS.get_or_init(|| regex::Regex::new(r"([!?！？])[!?！？]{2,}").unwrap());
    let mut out: Vec<(u64, u64, String)> = Vec::new();
    for (a, b, text) in lines {
        let text = marks.replace_all(text.trim(), "$1").into_owned();
        let real = text.chars().filter(|c| c.is_alphanumeric()).count();
        // Un grito lo escribe como "AHHHH!" o "Bye!": en japonés, nada solo con letras latinas.
        let scream = matches!(source, Source::Japanese | Source::Chinese | Source::Korean) && !text.chars().any(|c| c.is_alphabetic() && !c.is_ascii());
        if real == 0 || scream || GHOSTS.iter().any(|g| text.contains(g)) {
            continue;
        }
        if out.len() >= 2 && out[out.len() - 2..].iter().all(|o| o.2 == text) {
            continue; // en bucle
        }
        // Nadie tarda 10 s en decir "sí".
        let longest = 1500 + real as u64 * if text.is_ascii() { 110 } else { 260 };
        out.push((a, b.min(a + longest).max(a + 400), text));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junta_las_medias_frases() {
        let l = |a: u64, t: &str| (a * 1000, a * 1000 + 1000, t.to_string());
        let v = whole_sentences(vec![
            l(0, "そこで"), l(1, "地元の刑事だった大石と"), l(2, "出会った"), l(3, "どうしたの"), l(4, "昭和58年の6月に"), l(20, "何か?"),
        ]);
        let t: Vec<&str> = v.iter().map(|x| x.2.as_str()).collect();
        assert_eq!(t, ["そこで、地元の刑事だった大石と、出会った。", "どうしたの。", "1983年の6月に。", "何か?"]);
        assert_eq!((v[0].0, v[0].1), (0, 3000));
        assert_eq!(v[3].1, 20_000 + 1000);
    }

    #[test]
    fn une_tras_una_pausa_breve() {
        let v = |gap: u64| whole_sentences(vec![(0, 2000, "いつものこととはいえ…".into()), (2000 + gap, 5000, "慣れませんわね".into())]).len();
        assert_eq!((v(400), v(1000)), (1, 2));
    }

    #[test]
    fn limpia_lo_que_oye() {
        let l = |a: u64, b: u64, t: &str| (a * 1000, b * 1000, t.to_string());
        let heard = vec![l(0, 10, "はい。"), l(10, 12, "ご視聴ありがとうございました"), l(12, 13, "あ"), l(13, 14, "あ"), l(14, 15, "あ"), l(15, 16, "♪"), l(16, 17, "AHHHH!"), l(17, 18, "だめ!!!!!")];
        let t = tidy(heard, Source::Japanese);
        assert_eq!(t.iter().map(|x| x.2.as_str()).collect::<Vec<_>>(), ["はい。", "あ", "あ", "だめ!"]);
        assert_eq!((t[0].0, t[0].1), (0, 2020));
        assert_eq!(tidy(vec![l(0, 1, "Bye!")], Source::English).len(), 1);
    }

    #[test]
    fn corta_por_las_pausas() {
        let v = spans("Speech segment 0: start = 100.00, end = 250.50\nSpeech segment 1: start = 270.00, end = 300.00\nSpeech segment 2: start = 480.00, end = 700.00\n");
        assert_eq!(v, [(1000, 2505), (2700, 3000), (4800, 7000)]);
        assert_eq!(gather(&v, 0), [(1000, 3000), (4800, 7000)]);
        assert_eq!(gather(&v, 22_000), [(1000, 7000)]);
    }
}
