//! El idioma de la app: lo que se lee en la ventana, en el instalador y en los errores.
//!
//! El texto original es el español que hay en el código. Los demás idiomas están en
//! `core/idiomas/*.json`, con ese texto como clave. Para añadir una frase basta con escribirla
//! dentro de `tr`, `tf!`, `tn!` o `mark`: una prueba avisa del idioma en que falte.
//!
//! No confundir con `lang`, que son los idiomas a los que se traducen los subtítulos.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

/// Un idioma de la interfaz.
#[derive(Debug, PartialEq, Eq)]
pub struct Speech {
    pub code: &'static str,
    /// Su nombre en ese mismo idioma.
    pub label: &'static str,
    /// El idioma de subtítulos que se propone a quien lo habla.
    pub subs: &'static str,
    json: &'static str,
}

pub const SPEECHES: [Speech; 7] = [
    Speech { code: "en", label: "English", subs: "es-419", json: include_str!("../idiomas/en.json") },
    Speech { code: "es", label: "Español", subs: "es-419", json: "{}" },
    Speech { code: "pt", label: "Português", subs: "pt-BR", json: include_str!("../idiomas/pt.json") },
    Speech { code: "fr", label: "Français", subs: "fr", json: include_str!("../idiomas/fr.json") },
    Speech { code: "de", label: "Deutsch", subs: "de", json: include_str!("../idiomas/de.json") },
    Speech { code: "it", label: "Italiano", subs: "it", json: include_str!("../idiomas/it.json") },
    Speech { code: "ar", label: "العربية", subs: "ar", json: include_str!("../idiomas/ar.json") },
];

const SPANISH: usize = 1;

static NOW: AtomicUsize = AtomicUsize::new(SPANISH);

type Table = HashMap<String, String>;

fn table(k: usize) -> &'static Table {
    static ALL: [OnceLock<Table>; SPEECHES.len()] = [const { OnceLock::new() }; SPEECHES.len()];
    ALL[k].get_or_init(|| serde_json::from_str(SPEECHES[k].json).unwrap_or_default())
}

/// El idioma con ese código. Vale también uno del sistema, como "pt-BR" o "de_AT".
pub fn find(code: &str) -> Option<&'static Speech> {
    let base = code.trim().split(['-', '_', '.']).next()?.to_lowercase();
    SPEECHES.iter().find(|s| s.code == base)
}

/// El de este PC, o inglés si AniSub no lo habla.
pub fn of_system() -> &'static Speech {
    sys_locale::get_locales().find_map(|l| find(&l)).unwrap_or(&SPEECHES[0])
}

/// Cambia el idioma de toda la app. Un código que no conozca no cambia nada.
pub fn set(code: &str) {
    if let Some(k) = find(code).and_then(|s| SPEECHES.iter().position(|x| x == s)) {
        NOW.store(k, Ordering::Relaxed);
    }
}

pub fn now() -> &'static Speech {
    &SPEECHES[NOW.load(Ordering::Relaxed)]
}

/// Señala una frase que se guarda en español y se traduce al enseñarla.
pub const fn mark(es: &'static str) -> &'static str {
    es
}

fn look_up(k: usize, es: &'static str) -> &'static str {
    table(k).get(es).map_or(es, String::as_str)
}

/// La frase en el idioma de la app. Si faltara, sale en español.
pub fn tr(es: &'static str) -> &'static str {
    look_up(NOW.load(Ordering::Relaxed), es)
}

/// La misma frase en todos los idiomas.
pub fn everywhere(es: &'static str) -> impl Iterator<Item = &'static str> {
    (0..SPEECHES.len()).map(move |k| look_up(k, es))
}

/// Rellena los huecos: `{}` en orden, o `{0}`, `{1}`… si el idioma los pide en otro orden.
pub fn fill(text: &str, with: &[String]) -> String {
    let (mut out, mut rest, mut next) = (String::with_capacity(text.len() + 16), text, 0);
    while let Some((a, z)) = rest.find('{').and_then(|a| Some((a, a + rest[a..].find('}')?))) {
        out.push_str(&rest[..a]);
        let which = &rest[a + 1..z];
        let k = which.parse().unwrap_or(next);
        next += which.is_empty() as usize;
        out.push_str(with.get(k).map_or("", String::as_str));
        rest = &rest[z + 1..];
    }
    out + rest
}

/// Qué forma toca de las que trae la frase, separadas con `|`: una y varias; en árabe, una, dos,
/// de tres a diez, de once a noventa y nueve, y las demás.
fn form(code: &str, n: usize, forms: usize) -> usize {
    let k = match code {
        "ar" => match (n, n % 100) {
            (1, _) => 0,
            (2, _) => 1,
            (_, 3..=10) => 2,
            (_, 11..=99) => 3,
            _ => 4,
        },
        "fr" | "pt" => (n > 1) as usize,
        _ => (n != 1) as usize,
    };
    k.min(forms.saturating_sub(1))
}

/// La forma que toca para `n`. El primer hueco es el número.
pub fn count(es: &'static str, n: usize, more: &[String]) -> String {
    let k = NOW.load(Ordering::Relaxed);
    let forms: Vec<&str> = look_up(k, es).split('|').collect();
    let mut with = vec![thousands(n)];
    with.extend_from_slice(more);
    fill(forms[form(SPEECHES[k].code, n, forms.len())], &with)
}

/// 12 345, con el separador del idioma. Los números cortos van sin él.
pub fn thousands(n: usize) -> String {
    let mut s = n.to_string();
    if n >= 10_000 {
        let mut at = s.len() as i32 - 3;
        while at > 0 {
            s.insert(at as usize, if now().code == "en" { ',' } else { '\u{202f}' });
            at -= 3;
        }
    }
    s
}

/// Un número con un decimal, con punto o con coma.
pub fn decimal(v: f64, digits: usize) -> String {
    let s = format!("{v:.digits$}");
    if matches!(now().code, "en" | "ar") { s } else { s.replace('.', ",") }
}

/// `tf!("Quedan unos {} minutos", m)`: como `format!`, en el idioma de la app.
#[macro_export]
macro_rules! tf {
    ($es:literal $(, $v:expr)* $(,)?) => {
        $crate::i18n::fill($crate::i18n::tr($es), &[$($v.to_string()),*])
    };
}

/// `tn!("{} línea|{} líneas", n)`: el singular o el plural que toque.
#[macro_export]
macro_rules! tn {
    ($es:literal, $n:expr $(, $v:expr)* $(,)?) => {
        $crate::i18n::count($es, $n, &[$($v.to_string()),*])
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    /// Las frases que hay en el código, leídas de los propios archivos.
    fn written() -> BTreeSet<String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let re = regex::Regex::new(r#"(?s)\b(?:tr|mark|tf!|tn!)\(\s*"((?:[^"\\]|\\.)*)""#).unwrap();
        let (mut out, mut dirs) = (BTreeSet::new(), ["core/src", "ui/src", "cli/src"].map(|d| root.join(d)).to_vec());
        while let Some(d) = dirs.pop() {
            for p in std::fs::read_dir(d).unwrap().map(|e| e.unwrap().path()) {
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|e| e == "rs") && !p.ends_with("i18n.rs") {
                    let text = std::fs::read_to_string(&p).unwrap();
                    out.extend(re.captures_iter(&text).map(|c| c[1].replace("\\\"", "\"").replace("\\\\", "\\").replace("\\n", "\n")));
                }
            }
        }
        out
    }

    fn holes(s: &str) -> usize {
        s.matches('{').count()
    }

    #[test]
    fn no_falta_ni_sobra_ninguna_frase() {
        let all = written();
        assert!(all.len() > 200, "solo encontré {}", all.len());
        let mut bad = Vec::new();
        for s in SPEECHES.iter().filter(|s| s.code != "es") {
            let t: Table = serde_json::from_str(s.json).unwrap_or_else(|e| panic!("{}.json: {e}", s.code));
            for es in &all {
                match t.get(es) {
                    None => bad.push(format!("{}: falta {es:?}", s.code)),
                    Some(x) => {
                        let forms = x.split('|').count();
                        let want = if !es.contains('|') { 1 } else if s.code == "ar" { 5 } else { 2 };
                        if x.trim().is_empty() || forms != want {
                            bad.push(format!("{}: {forms} formas en vez de {want} en {es:?}", s.code));
                        }
                        // En singular y en dual el número puede ir escrito con letras.
                        let most = es.split('|').map(holes).max().unwrap();
                        if x.split('|').any(|f| holes(f) > most) || x.split('|').next_back().map(holes) != Some(most) {
                            bad.push(format!("{}: los huecos no cuadran en {es:?}", s.code));
                        }
                    }
                }
            }
            bad.extend(t.keys().filter(|k| !all.contains(*k)).map(|k| format!("{}: ya no se usa {k:?}", s.code)));
        }
        assert!(bad.is_empty(), "{} fallos:\n{}", bad.len(), bad.join("\n"));
    }

    #[test]
    fn rellena_los_huecos_en_el_orden_que_pida_la_frase() {
        let v = ["a".to_string(), "b".to_string()];
        assert_eq!(fill("{} y {}", &v), "a y b");
        assert_eq!(fill("{1} de {0}", &v), "b de a");
        assert_eq!((fill("sin huecos", &v), fill("{} {} {}", &v), fill("a { b", &v)), ("sin huecos".into(), "a b ".into(), "a { b".into()));
    }

    #[test]
    fn cada_idioma_con_su_plural() {
        let f = |c: &str, n: [usize; 6], of: usize| n.map(|n| form(c, n, of));
        assert_eq!(f("en", [0, 1, 2, 5, 11, 100], 2), [1, 0, 1, 1, 1, 1]);
        assert_eq!(f("fr", [0, 1, 2, 5, 11, 100], 2), [0, 0, 1, 1, 1, 1]);
        assert_eq!(f("ar", [1, 2, 3, 11, 100, 103], 5), [0, 1, 2, 3, 4, 2]);
        assert_eq!(f("ar", [0, 1, 2, 3, 11, 100], 1), [0; 6]);
    }

    #[test]
    fn entiende_los_codigos_del_sistema() {
        let code = |s: &str| find(s).map(|s| s.code);
        assert_eq!((code("pt-BR"), code("de_AT.UTF-8"), code("ES"), code("ja-JP"), code("")), (Some("pt"), Some("de"), Some("es"), None, None));
        for s in &SPEECHES {
            assert!(crate::LANGS.iter().any(|l| l.code == s.subs), "{}", s.code);
        }
    }

    #[test]
    fn separa_los_miles() {
        assert_eq!((thousands(9999), thousands(12345), thousands(1234567)), ("9999".into(), "12\u{202f}345".into(), "1\u{202f}234\u{202f}567".into()));
    }
}
