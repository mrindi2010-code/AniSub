//! Guarda el avance de cada episodio, para que cerrar la app (o un corte de luz) a
//! mitad de una temporada no obligue a empezar de nuevo.

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::document::{Issue, Item};
use crate::lang::{Lang, Voice, LANGS};

#[derive(Serialize, Deserialize)]
struct Saved {
    line: usize,
    source: String,
    target: Option<String>,
    issue: Option<Issue>,
    edited: bool,
    speaker: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    voice: Option<Voice>,
}

/// El archivo depende del nombre del episodio, de su texto original y del idioma de destino.
fn file_for(dir: &Path, name: &str, lang: &Lang, items: &[Item]) -> PathBuf {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325; // FNV-1a
    for b in name.bytes().chain(items.iter().flat_map(|i| i.source.bytes().chain([0]))) {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    // El español latino se guardaba sin apellido cuando era el único idioma.
    let tail = if lang == &LANGS[0] { String::new() } else { format!("-{}", lang.code) };
    dir.join(format!("{h:016x}{tail}.json"))
}

pub fn save(dir: &Path, name: &str, lang: &Lang, items: &[Item]) -> Result<()> {
    let v: Vec<Saved> = items
        .iter()
        .filter(|i| i.target.is_some() || i.issue.is_some() || i.voice.is_some())
        .map(|i| Saved {
            line: i.line,
            source: i.source.clone(),
            target: i.target.clone(),
            issue: i.issue,
            edited: i.edited,
            speaker: i.speaker.clone(),
            voice: i.voice,
        })
        .collect();
    crate::export::write(&file_for(dir, name, lang, items), &serde_json::to_string(&v)?)
}

/// Recupera el avance guardado. Devuelve cuántas líneas ya estaban traducidas.
pub fn restore(dir: &Path, name: &str, lang: &Lang, items: &mut [Item]) -> usize {
    let Some(v) = std::fs::read_to_string(file_for(dir, name, lang, items))
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<Saved>>(&s).ok())
    else {
        return 0;
    };
    let mut n = 0;
    for s in v {
        if let Some(i) = items.iter_mut().find(|i| i.line == s.line && i.source == s.source) {
            n += s.target.is_some() as usize;
            i.target = s.target;
            i.issue = s.issue;
            i.edited = s.edited;
            i.speaker = s.speaker;
            i.voice = s.voice.or(i.voice);
        }
    }
    n
}
