//! AniSub core: parseo de subtítulos, glosario de contexto y traducción con Ollama.
//!
//! La idea central (lo que arregla la traducción "sin contexto" de Google):
//! se le pasa al modelo local, junto a cada lote de líneas, un **glosario** del
//! anime (quién es quién, su género, trato) y las **líneas previas** ya traducidas,
//! para que el español quede coherente (p. ej. "conmigo misma" si habla una mujer).

pub mod agree;
pub mod ass;
pub mod document;
pub mod export;
pub mod engine;
pub mod glossary;
pub mod i18n;
pub mod lang;
pub mod latino;
pub mod listen;
pub mod media;
pub mod pipeline;
pub mod srt;
pub mod store;
pub mod tags;
pub mod tone;
pub mod translate;
pub mod voice;
mod voice_model;
pub mod vtt;

pub use document::{Document, Issue, Item, Look};
pub use glossary::{Character, Glossary, Term};
pub use lang::{Lang, Source, Voice, LANGS};
pub use translate::{ModelInfo, TranslateError, TranslateScope, Translator};

/// Formato de subtítulo detectado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Srt,
    Ass,
}

/// Detecta el formato por extensión o contenido.
pub fn detect_format(path: &str, content: &str) -> Format {
    let p = path.to_ascii_lowercase();
    if p.ends_with(".ass") || p.ends_with(".ssa") {
        return Format::Ass;
    }
    if p.ends_with(".srt") {
        return Format::Srt;
    }
    if content.contains("[Script Info]") || content.contains("[V4+ Styles]") {
        Format::Ass
    } else {
        Format::Srt
    }
}
