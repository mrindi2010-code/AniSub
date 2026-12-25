//! Prueba real sin ventana: un tramo de un video, con las voces, y las parejas a un archivo.
//! Uso: cargo run --release -p anisub_core --example video -- <video> <glosario> <idioma> <modelo> <desde> <cuantas> <salida> [oido]
use anisub_core::{engine, listen::Listener, media, pipeline::*, voice, Document, Glossary, Lang, Source, Translator};
use std::{io::Write, path::Path, sync::atomic::AtomicBool, time::Instant};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let (video, no) = (Path::new(&a[1]), AtomicBool::new(false));
    let g = Glossary::from_json(std::fs::read_to_string(&a[2])?.trim_start_matches('\u{feff}'))?;
    let tools = media::Tools::find().expect("falta ffmpeg");
    let info = media::probe(&tools, video)?;
    let audio = media::choose_audio(&info.audio).expect("sin audio");
    let url = "http://localhost:11434";
    let t = Instant::now();
    let (doc, source) = if a.get(8).is_some_and(|x| x == "oido") {
        engine::unload(url, &a[4]);
        Listener::find().expect("falta el reconocedor de voz").transcribe(&tools, video, audio, &g, &no, &mut |_| {})?
    } else {
        let track = media::choose_english(&info.tracks, true).expect("sin subtítulos");
        let tmp = std::env::temp_dir().join("AniSub").join("ejemplo");
        (Document::load(&media::extract(&tools, video, track, &tmp, &no)?)?, Source::English)
    };
    println!("texto ({source:?}): {:.0?}", t.elapsed());
    let mut items = doc.items(&doc.default_scope());
    let t = Instant::now();
    let pcm = voice::decode(&tools, video, audio.index, &no)?;
    let decoded = t.elapsed();
    let voices = voice::listen(&pcm, &items, &no);
    let known = voices.iter().flatten().count();
    println!("voces: audio {decoded:.1?}, análisis {:.1?}; {known} de {} claras", t.elapsed() - decoded, items.len());
    items.iter_mut().zip(voices).for_each(|(i, v)| i.voice = v);
    let (from, n): (usize, usize) = (a[5].parse()?, a[6].parse()?);
    let items = items[from.min(items.len())..(from + n).min(items.len())].to_vec();

    let mut tr = Translator::new(url, &a[4], g).to(Lang::get(&a[3]), source);
    let size = tr.chat_models()?.iter().find(|m| m.name == a[4]).map_or(0, |m| m.size);
    tr.gpu_layers = engine::gpu_layers(size);
    let mut out = vec![None; items.len()];
    let t = Instant::now();
    translate_items(&tr, doc.format(), &items, Options::default(), &no, &mut |i, d| out[i] = Some(d))?;
    let secs = t.elapsed().as_secs_f32();
    let mut f = std::fs::File::create(&a[7])?;
    let mut bad = 0;
    for (it, d) in items.iter().zip(&out) {
        let d = d.as_ref().unwrap();
        bad += d.issue.is_some() as usize;
        let who = it.voice.map_or("  ", |v| if v.word() == "mujer" { "♀ " } else { "♂ " });
        writeln!(f, "{who}{} => {}{}", it.plain_source(), d.target.as_deref().unwrap_or("(nada)").replace("\\N", " / "), d.issue.map_or(String::new(), |i| format!("  [[{}]]", i.label())))?;
    }
    println!("{} líneas en {secs:.0}s = {:.2}s/línea, {bad} marcadas (capas en la gráfica: {:?})", items.len(), secs / items.len().max(1) as f32, tr.gpu_layers);
    Ok(())
}
