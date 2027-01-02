//! AniSub sin ventana: traduce un .srt, .vtt o .ass a ocho idiomas con Ollama y un glosario.
//!
//! Ejemplos:
//!   anisub --in "Ep01.ass" --glossary higurashi.json --lang fr
//!   anisub --in "Ep01.srt" -o "Ep01.es.srt" -g higurashi.json

use std::{path::Path, sync::atomic::AtomicBool};

use anisub_core::pipeline::{translate_items, Options};
use anisub_core::i18n::{self, tr};
use anisub_core::{engine, tf, Document, Glossary, Lang, TranslateScope, Translator, LANGS};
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
    let options = [
        ("-i, --in", tr("Subtítulo de entrada: .srt, .vtt o .ass (obligatorio)")),
        ("-o, --out", tr("Archivo de salida (si no se dice, <entrada>.<idioma>.<ext>)")),
        ("-g, --glossary", tr("Glosario del anime, en .json")),
        ("-l, --lang", tr("Idioma al que se traduce: es-419, es-ES, en, pt-BR, fr, ar, it o de (si no se dice, es-419)")),
        ("-m, --model", tr("Modelo de Ollama (si no se dice, translategemma:4b)")),
        ("    --url", tr("Dirección de Ollama (si no se dice, http://localhost:11434)")),
        ("-b, --batch", tr("Líneas por lote (si no se dice, 20)")),
        ("    --styles", tr("Solo estos estilos del .ass, separados por comas (si no se dice, el diálogo sin canciones)")),
        ("    --ui", tr("Idioma de los mensajes: en, es, pt, fr, de, it o ar (si no se dice, el del sistema)")),
        ("-h, --help", tr("Esta ayuda")),
    ];
    eprintln!("AniSub: {}\n\n  anisub --in Ep01.srt --lang fr\n", tr("traduce subtítulos de anime en tu PC, con Ollama"));
    for (flag, what) in options {
        eprintln!("  {flag:<16} {what}");
    }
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
            "-i" | "--in" => a.input = it.next().with_context(|| tf!("falta el valor de {}", "--in"))?,
            "-o" | "--out" => a.output = Some(it.next().with_context(|| tf!("falta el valor de {}", "--out"))?),
            "-g" | "--glossary" => a.glossary = Some(it.next().with_context(|| tf!("falta el valor de {}", "--glossary"))?),
            "-m" | "--model" => a.model = it.next().with_context(|| tf!("falta el valor de {}", "--model"))?,
            "-l" | "--lang" => {
                let v = it.next().with_context(|| tf!("falta el valor de {}", "--lang"))?;
                a.lang = LANGS.iter().find(|l| l.code.eq_ignore_ascii_case(&v)).with_context(|| {
                    tf!("idioma desconocido: {} (hay {})", v, LANGS.map(|l| l.code).join(", "))
                })?;
            }
            "--url" => a.url = it.next().with_context(|| tf!("falta el valor de {}", "--url"))?,
            "-b" | "--batch" => {
                a.batch = it
                    .next()
                    .with_context(|| tf!("falta el valor de {}", "--batch"))?
                    .parse()
                    .context(tr("--batch debe ser un número"))?
            }
            "--styles" => {
                a.styles = Some(
                    it.next()
                        .with_context(|| tf!("falta el valor de {}", "--styles"))?
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .collect(),
                )
            }
            // Ya se ha leído al empezar: hasta los avisos de esta función dependen de él.
            "--ui" => drop(it.next()),
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            other => bail!(tf!("argumento desconocido: {} (usa --help)", other)),
        }
    }
    if a.input.is_empty() {
        print_help();
        bail!(tr("falta --in <archivo>"));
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
fn translate(to: &Translator, doc: &mut Document, batch: usize, scope: TranslateScope) -> Result<()> {
    let mut items = doc.items(&scope);
    let total = items.len();
    eprintln!("{}", tf!("Líneas por traducir: {}", total));
    let (snapshot, mut n) = (items.clone(), 0);
    let opts = Options { batch, ..Default::default() };
    translate_items(to, doc.format(), &snapshot, opts, &AtomicBool::new(false), &mut |i, d| {
        items[i].target = d.target;
        items[i].issue = d.issue;
        n += 1;
        if n % batch == 0 || n == total {
            eprintln!("  {}", tf!("traducidas {} de {}", n, total));
        }
    })?;
    for it in items.iter().filter(|i| i.issue.is_some()) {
        eprintln!("  {}: {}", it.issue.unwrap().label(), it.plain_source());
    }
    doc.apply(&items);
    Ok(())
}

fn run() -> Result<()> {
    let args = parse_args()?;
    let mut doc = Document::load(Path::new(&args.input))?;
    let source = doc.source_for(args.lang);
    if args.lang.is_same(source) {
        bail!(tr("ese subtítulo ya está en inglés"));
    }

    let glossary = match &args.glossary {
        Some(p) => Glossary::from_json(
            &std::fs::read_to_string(p).with_context(|| tf!("no pude leer {}", p))?,
        )
        .with_context(|| tf!("{} no es un glosario válido", p))?,
        None => {
            eprintln!("{}", tr("Sin glosario: la traducción no sabrá quién es cada personaje."));
            Glossary::default()
        }
    };

    let mut to = Translator::new(args.url.clone(), args.model.clone(), glossary).to(args.lang, source);
    match to.ping() {
        Ok(models) => eprintln!("{}", tf!("Ollama responde. Modelos: {}", models.join(", "))),
        Err(e) => bail!(tf!("no pude hablar con Ollama en {}: {}. Ábrelo y ejecuta: ollama pull {}", args.url, e, args.model)),
    }

    let size = to.chat_models()?.iter().find(|m| m.name == args.model).map_or(0, |m| m.size);
    to.gpu_layers = engine::gpu_layers(size);

    eprintln!("{}", tf!("Formato: {}", format!("{:?}", doc.format())));
    let scope = match args.styles {
        Some(s) => TranslateScope::OnlyStyles(s),
        None => doc.default_scope(),
    };
    translate(&to, &mut doc, args.batch, scope)?;
    let out_text = doc.render(None).1;

    let out_path = args.output.unwrap_or_else(|| default_out(&args.input, args.lang.tag));
    std::fs::write(&out_path, out_text).with_context(|| tf!("no pude guardar {}", out_path))?;
    eprintln!("{}", tf!("Listo: {}", out_path));
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let asked = args.iter().position(|a| a == "--ui").and_then(|k| args.get(k + 1));
    i18n::set(asked.map_or(i18n::of_system().code, String::as_str));
    if let Err(e) = run() {
        eprintln!("\nError: {e:#}");
        std::process::exit(1);
    }
}
