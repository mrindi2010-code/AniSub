//! Verifica que parse->build de un .ass real es idéntico byte a byte.
//! Uso: cargo run -p anisub_core --example roundtrip -- <archivo.ass>

use anisub_core::{ass, translate::TranslateScope};

fn main() {
    let path = std::env::args().nth(1).expect("pasa la ruta de un .ass");
    let data = std::fs::read_to_string(&path).expect("no pude leer el archivo");
    let f = ass::AssFile::parse(&data);
    let out = f.build();

    let suggested = f.suggested_dialogue_styles();
    let idx = f.translatable(&TranslateScope::OnlyStyles(suggested.clone()));
    let events = f
        .lines
        .iter()
        .filter(|l| matches!(l, ass::Line::Event(_)))
        .count();

    println!("estilos: {:?}", f.style_names());
    println!("estilos sugeridos para traducir: {:?}", suggested);
    println!("eventos totales: {events}");
    println!("líneas de diálogo a traducir (por defecto): {}", idx.len());
    println!(
        "reconstrucción idéntica byte a byte: {}",
        if out == data { "SÍ ✅" } else { "NO ❌" }
    );
    if out != data {
        println!("  len original = {}, len salida = {}", data.len(), out.len());
    }
}
