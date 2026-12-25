//! Prueba real de media.rs: instala ffmpeg si falta y extrae la pista en inglés.
//! Uso: cargo run -p anisub_core --example media -- <video> <salida_sin_extension>
use anisub_core::media::{self, InstallStep, Tools};
use std::{path::Path, sync::atomic::AtomicBool, time::Instant};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let no = AtomicBool::new(false);
    let tools = match Tools::find() {
        Some(t) => t,
        None => {
            let (t0, mut last) = (Instant::now(), 0);
            let t = media::install_ffmpeg(&media::data_dir().join("ffmpeg"), &no, &mut |s| match s {
                InstallStep::Download { done, total } if total > 0 && done * 10 / total != last => {
                    last = done * 10 / total;
                    println!("descarga {}% de {} MB", last * 10, total / 1_000_000);
                }
                InstallStep::Unpack => println!("descomprimiendo"),
                _ => {}
            })?;
            println!("instalado en {:.0?}", t0.elapsed());
            t
        }
    };
    println!("{}", tools.ffmpeg.display());
    let info = media::probe(&tools, Path::new(&a[1]))?;
    println!("duración {:.0}s", info.duration_secs);
    for t in &info.tracks {
        println!("  #{} {}", t.index, t.label());
    }
    let t = media::choose_english(&info.tracks, false).expect("sin pista en inglés");
    let t0 = Instant::now();
    let out = media::extract(&tools, Path::new(&a[1]), t, Path::new(&a[2]), &no)?;
    println!("extraída #{} en {:.1?} -> {}", t.index, t0.elapsed(), out.display());
    Ok(())
}
