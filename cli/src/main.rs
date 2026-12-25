//! AniSub CLI — traduce un .srt, .vtt o .ass a siete idiomas usando Ollama + glosario de contexto.
//!
//! Ejemplos:
//!   anisub --in "Ep01.ass" --glossary higurashi.json --lang fr
//!   anisub --in "Ep01.srt" -o "Ep01.es.srt" -g higurashi.json

use std::{path::Path, sync::atomic::AtomicBool};

use anisub_core::pipeline::{translate_items, Options};
use anisub_core::{engine, Document, Glossary, Lang, Source, TranslateScope, Translator, LANGS};
use anyhow::{bail, Context, Result};

struct Args {
    input: String,
    output: Option<String>,
    glossary: Option<String>,
    model: String,
    url: String,
    batch: usize,
    styles: Option<Vec<String>>,
    lang: &'static Lang,
}

fn print_help() {
    eprintln!(
        "AniSub CLI — traductor de subtítulos de anime (Ollama + contexto)\n\n\
         USO:\n  anisub --in <archivo.srt|.ass> [opciones]\n\n\
         OPCIONES:\n\
         \x20 -i, --in <ruta>        Subtítulo de entrada (.srt, .vtt o .ass)  [obligatorio]\n\
         \x20 -o, --out <ruta>       Salida (por defecto: <entrada>.<idioma>.<ext>)\n\
         \x20 -g, --glossary <json>  Glosario del anime (personajes/género/términos)\n\
         \x20 -l, --lang <código>    es-419, es-ES, pt-BR, fr, ar, it o de (def: es-419)\n\
         \x20 -m, --model <nombre>   Modelo de Ollama (def: translategemma:4b)\n\
         \x20     --url <url>        URL de Ollama (def: http://localhost:11434)\n\
         \x20 -b, --batch <n>        Líneas por lote (def: 20)\n\
         \x20     --styles <a,b>     Solo estos estilos .ass (def: diálogo, sin canciones)\n\
         \x20 -h, --help            Esta ayuda"
    );
}

fn parse_args() -> Result<Args> {
    let mut a = Args {
        input: String::new(),
        output: None,
        glossary: None,
        model: "translategemma:4b".into(),
        url: "http://localhost:11434".into(),
        batch: 20,
        styles: None,
        lang: &LANGS[0],
    };
    let mut it = std::env::args().skip(1).peekable();
    // Permite un subcomando opcional "translate".
    if it.peek().map(|s| s.as_str()) == Some("translate") {
        it.next();
    }
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "-i" | "--in" => a.input = it.next().context("falta valor de --in")?,
            "-o" | "--out" => a.output = Some(it.next().context("falta valor de --out")?),
            "-g" | "--glossary" => a.glossary = Some(it.next().context("falta valor de --glossary")?),
            "-m" | "--model" => a.model = it.next().context("falta valor de --model")?,
            "-l" | "--lang" => {
                let v = it.next().context("falta valor de --lang")?;
                a.lang = LANGS.iter().find(|l| l.code.eq_ignore_ascii_case(&v)).with_context(|| {
                    format!("idioma desconocido: {v} (hay {})", LANGS.map(|l| l.code).join(", "))
                })?;
            }
            "--url" => a.url = it.next().context("falta valor de --url")?,
            "-b" | "--batch" => {
                a.batch = it
                    .next()
                    .context("falta valor de --batch")?
                    .parse()
                    .context("--batch debe ser un número")?
            }
            "--styles" => {
                a.styles = Some(
                    it.next()
                        .context("falta valor de --styles")?
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .collect(),
                )
            }
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            other => bail!("argumento desconocido: {other} (usa --help)"),
        }
    }
    if a.input.is_empty() {
        print_help();
        bail!("falta --in <archivo>");
    }
    if a.batch == 0 {
        a.batch = 20;
    }
    Ok(a)
}

fn default_out(input: &str, tag: &str) -> String {
    match input.rsplit_once('.') {
        Some((stem, ext)) => format!("{stem}.{tag}.{ext}"),
        None => format!("{input}.{tag}"),
    }
}

/// Traduce el documento con el mismo motor que usa la app.
fn translate(tr: &Translator, doc: &mut Document, batch: usize, scope: TranslateScope) -> Result<()> {
    let mut items = doc.items(&scope);
    let total = items.len();
    eprintln!("Líneas a traducir: {total}");
    let (snapshot, mut n) = (items.clone(), 0);
    let opts = Options { batch, ..Default::default() };
    translate_items(tr, doc.format(), &snapshot, opts, &AtomicBool::new(false), &mut |i, d| {
        items[i].target = d.target;
        items[i].issue = d.issue;
        n += 1;
        if n % batch == 0 || n == total {
            eprintln!("  traducidas {n}/{total}");
        }
    })?;
    for it in items.iter().filter(|i| i.issue.is_some()) {
        eprintln!("  revisa: {} — {}", it.issue.unwrap().label(), it.plain_source());
    }
    doc.apply(&items);
    Ok(())
}

fn run() -> Result<()> {
    let args = parse_args()?;
    let mut doc = Document::load(Path::new(&args.input))?;

    let glossary = match &args.glossary {
        Some(p) => Glossary::from_json(
            &std::fs::read_to_string(p).with_context(|| format!("no pude leer el glosario {p}"))?,
        )
        .with_context(|| format!("glosario {p} con formato inválido"))?,
        None => {
            eprintln!("(sin glosario: la traducción no tendrá contexto de personajes)");
            Glossary::default()
        }
    };

    let mut tr = Translator::new(args.url.clone(), args.model.clone(), glossary).to(args.lang, Source::English);
    match tr.ping() {
        Ok(models) => eprintln!("Ollama OK. Modelos disponibles: {}", models.join(", ")),
        Err(e) => bail!(
            "No pude hablar con Ollama en {}.\n  {e}\n  → Abre Ollama y ejecuta: ollama pull {}",
            args.url,
            args.model
        ),
    }

    let size = tr.chat_models()?.iter().find(|m| m.name == args.model).map_or(0, |m| m.size);
    tr.gpu_layers = engine::gpu_layers(size);

    eprintln!("Formato detectado: {:?}", doc.format());
    let scope = match args.styles {
        Some(s) => TranslateScope::OnlyStyles(s),
        None => doc.default_scope(),
    };
    translate(&tr, &mut doc, args.batch, scope)?;
    let out_text = doc.render(None).1;

    let out_path = args.output.unwrap_or_else(|| default_out(&args.input, args.lang.tag));
    std::fs::write(&out_path, out_text).with_context(|| format!("no pude escribir {out_path}"))?;
    eprintln!("✅ Listo: {out_path}");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("\nError: {e:#}");
        std::process::exit(1);
    }
}
