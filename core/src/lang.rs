//! Idiomas: los ocho a los que se traduce y aquellos desde los que se parte.

use crate::i18n::mark;

#[derive(Debug, PartialEq, Eq)]
pub struct Lang {
    pub code: &'static str,
    /// Nombre en su propio idioma, para el selector.
    pub label: &'static str,
    /// Cómo se le pide al modelo.
    pub target: &'static str,
    /// Lo mismo en inglés, el idioma en que mejor entienden órdenes los modelos de traducir.
    pub english: &'static str,
    /// Va en el nombre del archivo: "Episodio 01.fr.srt".
    pub tag: &'static str,
    pub rtl: bool,
}

pub const LANGS: [Lang; 8] = [
    Lang { code: "es-419", label: "Español latino", target: mark("español latinoamericano neutro"), english: "neutral Latin American Spanish", tag: "es", rtl: false },
    Lang { code: "es-ES", label: "Español (España)", target: mark("español de España (castellano)"), english: "European Spanish", tag: "es-ES", rtl: false },
    Lang { code: "en", label: "English", target: mark("inglés"), english: "English", tag: "en", rtl: false },
    Lang { code: "pt-BR", label: "Português (Brasil)", target: mark("português do Brasil"), english: "Brazilian Portuguese", tag: "pt-BR", rtl: false },
    Lang { code: "fr", label: "Français", target: mark("francés"), english: "French", tag: "fr", rtl: false },
    Lang { code: "ar", label: "العربية", target: mark("árabe estándar moderno (fusha)"), english: "Modern Standard Arabic", tag: "ar", rtl: true },
    Lang { code: "it", label: "Italiano", target: mark("italiano"), english: "Italian", tag: "it", rtl: false },
    Lang { code: "de", label: "Deutsch", target: mark("alemán"), english: "German", tag: "de", rtl: false },
];

impl Lang {
    /// El idioma con ese código, o español latino si no se reconoce.
    pub fn get(code: &str) -> &'static Lang {
        LANGS.iter().find(|l| l.code.eq_ignore_ascii_case(code.trim())).unwrap_or(&LANGS[0])
    }

    /// "pt" para "pt-BR".
    pub fn base(&self) -> &'static str {
        self.code.split('-').next().unwrap_or(self.code)
    }

    pub fn is_spanish(&self) -> bool {
        self.base() == "es"
    }

    pub fn is_english(&self) -> bool {
        self.base() == "en"
    }

    /// ¿Ya está en este idioma? Entonces no hay nada que traducir.
    pub fn is_same(&self, from: Source) -> bool {
        self.is_english() && from == Source::English
    }

    /// ¿Cambian las palabras según hable una mujer o un hombre? En inglés, "I'm tired" es igual.
    pub fn marks_speaker(&self) -> bool {
        !self.is_english()
    }

    /// ¿Es una letra que no pinta nada en un texto de este idioma?
    pub fn is_foreign(&self, c: char) -> bool {
        let c = c as u32;
        let arabic = matches!(c, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF);
        !(self.rtl && arabic) && matches!(c, 0x0370..=0x1DFF | 0x2E80..=0xD7FF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF)
    }
}

/// Idioma del que se parte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Source {
    #[default]
    English,
    Japanese,
    Chinese,
    Korean,
    Other,
}

impl Source {
    /// Desde un código como "ja", "jpn" o "en-US".
    pub fn from_code(code: &str) -> Option<Source> {
        Some(match code.to_lowercase().split(['-', '_']).next()? {
            "en" | "eng" => Source::English,
            "ja" | "jpn" | "jp" => Source::Japanese,
            "zh" | "zho" | "chi" => Source::Chinese,
            "ko" | "kor" => Source::Korean,
            "" | "und" => return None,
            _ => Source::Other,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Source::English => "inglés",
            Source::Japanese => "japonés",
            Source::Chinese => "chino",
            Source::Korean => "coreano",
            Source::Other => "idioma original",
        }
    }

    pub fn english(self) -> &'static str {
        match self {
            Source::English => "English",
            Source::Japanese => "Japanese",
            Source::Chinese => "Chinese",
            Source::Korean => "Korean",
            Source::Other => "original",
        }
    }

    /// Se escribe sin separar las palabras con espacios.
    pub fn is_dense(self) -> bool {
        matches!(self, Source::Japanese | Source::Chinese)
    }
}

/// Quién habla, por su voz.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Voice {
    Female,
    Male,
}

impl Voice {
    pub fn word(self) -> &'static str {
        match self {
            Voice::Female => "mujer",
            Voice::Male => "hombre",
        }
    }

    /// Del texto libre del glosario: "mujer (niña)", "hombre", "no binario"… La app escribe en español,
    /// pero quien edite el archivo a mano puede usar su idioma.
    pub fn from_gender(g: &str) -> Option<Voice> {
        let g = g.trim().to_lowercase();
        let is = |v: &[&str]| v.iter().any(|w| g.starts_with(w));
        if is(&["mujer", "chica", "niña", "femenin", "female", "woman", "girl", "mulher", "femme", "donna", "frau", "امرأة", "f "]) || g == "f" {
            Some(Voice::Female)
        } else if is(&["hombre", "chico", "niño", "masculin", "male", "man", "boy", "homem", "homme", "uomo", "رجل", "m "]) || g == "m" {
            Some(Voice::Male)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_genero_del_glosario_en_cualquier_idioma() {
        for w in ["mujer (niña)", "Female", "woman", "mulher", "femme", "donna", "Frau", "امرأة", "f"] {
            assert_eq!(Voice::from_gender(w), Some(Voice::Female), "{w}");
        }
        for w in ["hombre", "male", "Man", "homem", "homme", "uomo", "Mann", "رجل", "M"] {
            assert_eq!(Voice::from_gender(w), Some(Voice::Male), "{w}");
        }
        assert_eq!(Voice::from_gender("no binario"), None);
    }
}
