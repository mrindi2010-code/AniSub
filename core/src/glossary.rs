//! Glosario por anime: personajes (con género y trato) y términos fijos.
//! Es lo que le da CONTEXTO al modelo para que el español salga coherente.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::lang::{Lang, Source, Voice};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Character {
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Texto libre para el prompt: "mujer", "hombre", "no binario"…
    #[serde(default)]
    pub gender: Option<String>,
    /// Notas de trato/registro: "habla en tercera persona", "formal", etc.
    #[serde(default)]
    pub note: Option<String>,
    /// Nombre en japonés ("古手梨花"): ayuda a reconocerlo cuando se traduce de oído.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ja: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Term {
    pub en: String,
    #[serde(default)]
    pub es: String,
    /// Lo mismo en otros idiomas, por código: "fr", "pt-BR", "ja"…
    #[serde(flatten)]
    pub more: BTreeMap<String, String>,
}

impl Term {
    /// Cómo se escribe en `lang`. `None` = que lo traduzca el modelo: forzar una palabra
    /// española en un subtítulo francés sería peor que no decir nada.
    pub fn in_lang(&self, lang: &Lang) -> Option<&str> {
        if lang.is_english() {
            return Some(self.en.trim()).filter(|s| !s.is_empty());
        }
        let own = self.more.get(lang.code).or_else(|| self.more.get(lang.base())).map(String::as_str);
        let same = self.es.trim().eq_ignore_ascii_case(self.en.trim());
        own.or((lang.is_spanish() || same).then_some(self.es.as_str())).map(str::trim).filter(|s| !s.is_empty())
    }

    pub fn japanese(&self) -> Option<&str> {
        self.more.get("ja").map(|s| s.trim()).filter(|s| !s.is_empty())
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Glossary {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub characters: Vec<Character>,
    #[serde(default)]
    pub terms: Vec<Term>,
}

impl Character {
    pub fn voice(&self) -> Option<Voice> {
        Voice::from_gender(self.gender.as_deref()?)
    }
}

impl Glossary {
    pub fn from_json(s: &str) -> anyhow::Result<Glossary> {
        Ok(serde_json::from_str(s)?)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Busca un personaje por nombre o alias, sin distinguir mayúsculas.
    pub fn find(&self, who: &str) -> Option<&Character> {
        let w = who.trim().to_lowercase();
        self.characters
            .iter()
            .find(|c| std::iter::once(&c.name).chain(&c.aliases).any(|n| n.trim().to_lowercase() == w))
    }

    /// La etiqueta de quien habla: "Rika Furude, mujer". `None` si no es del glosario: los
    /// .ass usan el campo Name para cualquier cosa ("CURSIVAS") y solo confundiría al modelo.
    pub fn describe(&self, who: &str) -> Option<String> {
        self.find(who).map(|c| match c.voice() {
            Some(v) => format!("{}, {}", c.name, v.word()),
            None => c.name.clone(),
        })
    }

    /// Bloque en español que se inyecta en el prompt del sistema.
    pub fn prompt_block(&self, lang: &Lang, source: Source) -> String {
        let mut s = String::new();
        if let Some(t) = &self.title {
            s.push_str(&format!("Anime: {t}\n"));
        }
        if !self.characters.is_empty() {
            s.push_str("Personajes (respeta su género al conjugar y en pronombres):\n");
            for c in &self.characters {
                s.push_str("- ");
                s.push_str(&c.name);
                if let (Some(ja), true) = (&c.ja, source != Source::English) {
                    s.push_str(&format!(" [{ja}]"));
                }
                if !c.aliases.is_empty() {
                    s.push_str(&format!(" (alias: {})", c.aliases.join(", ")));
                }
                if let Some(g) = &c.gender {
                    s.push_str(&format!(" — {g}"));
                }
                if let Some(n) = &c.note {
                    s.push_str(&format!("; {n}"));
                }
                s.push('\n');
            }
        }
        let terms: Vec<String> = self
            .terms
            .iter()
            .filter_map(|t| {
                let to = t.in_lang(lang)?;
                let from = match t.japanese().filter(|_| source != Source::English) {
                    Some(ja) => ja,
                    // Al inglés, sin la palabra original, sería decir que "curse" es "curse".
                    None if lang.is_english() => return None,
                    None => &t.en,
                };
                Some(format!("- \"{from}\" -> \"{to}\"\n"))
            })
            .collect();
        if !terms.is_empty() {
            s.push_str("Términos fijos (tradúcelos SIEMPRE así):\n");
            s.extend(terms);
        }
        s
    }
}
