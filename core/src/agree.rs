//! Concordancia de género cuando alguien habla de sí mismo. El modelo suele acertar si sabe
//! quién habla, pero a veces una mujer sigue "cansado". Aquí se corrige con las reglas de
//! cada idioma, y solo donde no hay duda de que la frase es en primera persona. "Estaba" vale
//! para "yo" y para "él": ahí se mira el original en inglés, que sí lo dice.

use std::sync::OnceLock;

use regex::{Captures, Regex};

use crate::lang::{Lang, Voice};

struct Rules {
    /// Grupos: 1 = lo de antes, 2 = raíz, 3 = "o" o "a", y opcionalmente lo mismo en 4, 5 y 6.
    vowel: Vec<Regex>,
    /// Lo mismo, con los verbos que valen para "yo" y para "él", y esos verbos a solas.
    maybe: Regex,
    maybe_verb: Regex,
}

fn rules(patterns: &[String], maybe: String, verbs: &str) -> Rules {
    let re = |p: &str| Regex::new(p).unwrap();
    Rules { vowel: patterns.iter().map(|p| re(p)).collect(), maybe: re(&maybe), maybe_verb: re(&format!(r"(?i)\b(?:{verbs})\b")) }
}

const ES_VERB: &str = "estoy|soy|fui|seré|estaré|estuve|me siento|me sentí|me sentía|me quedé|me quedo|me quedaré|me puse|me pongo|\
    me he quedado|he sido|he estado|me he sentido|me he vuelto|me volví|me volveré|me he puesto|voy a ser|voy a estar|voy a quedarme|voy a ponerme|quiero estar|quiero ser|tengo que ser|tengo que estar|no puedo estar";
const ES_MAYBE: &str = "había estado|habría estado|había sido|habría sido|estaba|estaría|era|sería|iba a ser|iba a estar|me había quedado|quedaría";
const ES_ADV: &str = "muy|tan|un poco|un poquito|algo|bastante|realmente|completamente|totalmente|absolutamente|ya|más|menos|siempre|también|tampoco|todavía|aún|bien|casi|demasiado|súper|super|verdaderamente|bastante más|aquí";
const ES_ADJ: &str = r"\w{2,}(?:ad|id)|\w{2,}os|muert|list|sol|solit|content|loc|seri|segur|enferm|tont|tranquil|dispuest|mal|buen|nuev|perfect|hart|viej|borrach|suci|limpi|rápid|lent|viv|pres|envuelt|vuelt|rot|absort|sincer|honest|san|cieg|sord|mud|exhaust|satisfech|expuest|puest|inquiet|quiet|atent|pequeñ|extrañ|rar|distint|únic|últim|primer|human|adult|expert|novat|complet|delgad|gord|flac|guap|bonit|fe|ingenu|egoíst|sospechos|desnud|descalz|agradecid|molest|contentísim|cansadísim|segurísim|idéntic|ajen|bienvenid|despiert|dormid|correct|incorrect|idiot";
/// Palabras que acaban igual pero no son adjetivos.
const NOT_ADJ: [&str; 18] =
    ["qualcosa", "cosa", "questo", "questa", "nada", "cada", "soldado", "jurado", "lado", "todo", "toda", "cuidado", "estado", "vida", "ida", "comida", "dos", "nosotros"];

const PT_VERB: &str = "estou|sou|fui|serei|estarei|estive|fiquei|fico|vou ficar|vou ser|vou estar|me sinto|me senti|tenho estado|quero ser|quero ficar";
const PT_MAYBE: &str = "tinha estado|teria estado|tinha sido|teria sido|tinha ficado|teria ficado|estava|estaria|era|seria|ficava|ficaria|ia ser|ia ficar";
const PT_ADV: &str = "muito|tão|um pouco|bem|mais|já|sempre|também|totalmente|realmente|completamente|meio|super|quase|ainda|bastante|aqui|mesmo";
const PT_ADJ: &str = r"\w{2,}(?:ad|id)|\w{2,}os|pront|sozinh|cert|louc|séri|mort|tont|bonit|velh|nov|exaust|satisfeit|brav|viv|suj|perfeit|sincer|ceg|quiet|estranh|adult|pequen|frac|lind|magr|gord|ric|segur|tranquil|dispost|honest|pres|expost|ansios|calm|sóbri|solt|human|únic|últim|primeir";

// Lo largo delante: "sono stato ucciso" no debe quedarse en "sono stato".
const IT_VERB: &str = "mi sono sentit[oa]|sono stat[oa]|ero stat[oa]|sarò stat[oa]|sarei stat[oa]|mi sono|sono|sarò|sarei|fui|ero|resto|rimango|divento|mi sento|mi sentivo";
const IT_MAYBE: &str = "fossi stat[oa]|fossi|mi fossi";
const IT_ADV: &str = "così|molto|un po'|un po’|davvero|proprio|già|sempre|più|troppo|quasi|ancora|anche|completamente|totalmente|veramente|tanto|appena|solo";
const IT_ADJ: &str = r"\p{Ll}{2,}(?:at|it|ut|ett|ott|ert|ort|ess|ers|es|is|os|us|ast|est|ist|unt|int|ent|ant|att)|pront|stanc|cert|sicur|pazz|seri|esaust|sincer|viv|brav|nuov|vecchi|piccol|tranquill|adult|malat|pien|complet|ricc|pover|cattiv|buon|stran|giust|sbagliat|uman|unic|ultim|prim|sol";

fn ready(lang: &Lang) -> Option<&'static Rules> {
    static ES: OnceLock<Rules> = OnceLock::new();
    static PT: OnceLock<Rules> = OnceLock::new();
    static IT: OnceLock<Rules> = OnceLock::new();
    let main = |verb: &str, adv: &str, adj: &str, and: &str| {
        // "estoy muy cansado", y también "cansado y solo".
        format!(r"(?i)(\b(?:{verb})(?: (?:{adv}))*? )({adj})([oa])\b(?:((?:,| {and}) (?:(?:{adv}) )*)({adj})([oa])\b)?")
    };
    Some(match lang.base() {
        "es" => ES.get_or_init(|| rules(&[
            main(ES_VERB, ES_ADV, ES_ADJ, "y"),
            r"(?i)(\b(?:yo|conmigo|a mí|por mí|para mí|de mí|en mí) )(mism)([oa])\b".into(),
            r"(?i)(^[¡¿.…\s]*)(encantad)([oa])\b".into(),
        ], main(ES_MAYBE, ES_ADV, ES_ADJ, "y"), ES_MAYBE)),
        "pt" => PT.get_or_init(|| rules(&[
            main(PT_VERB, PT_ADV, PT_ADJ, "e"),
            r"(?i)(\b)(obrigad)([oa])\b".into(),
            r"(?i)(\beu )(mesm)([oa])\b".into(),
        ], main(PT_MAYBE, PT_ADV, PT_ADJ, "e"), PT_MAYBE)),
        "it" => IT.get_or_init(|| rules(&[
            main(IT_VERB, IT_ADV, IT_ADJ, "e"),
            r"(\b(?:(?i:mi) sono|(?i:sono)|(?i:ero)|(?i:sarò)|(?i:sarei)) )(stat)([oa])\b".into(),
            r"(?i)(\b(?:me|io) )(stess)([oa])\b".into(),
        ], main(IT_MAYBE, IT_ADV, IT_ADJ, "e"), IT_MAYBE)),
        _ => return None,
    })
}

fn vowel(c: &str, v: Voice) -> char {
    let up = c.chars().all(char::is_uppercase);
    match (v, up) {
        (Voice::Female, false) => 'a',
        (Voice::Female, true) => 'A',
        (Voice::Male, false) => 'o',
        (Voice::Male, true) => 'O',
    }
}

/// Cuántas veces dice "I was", "I'd be"… el original, si no lo dice también de otros.
fn about_self(source: &str) -> usize {
    static ALL: OnceLock<Regex> = OnceLock::new();
    static MINE: OnceLock<Regex> = OnceLock::new();
    const VERB: &str = r"(?:was|were|wasn['’]t|weren['’]t|would|wouldn['’]t|had|hadn['’]t|could|might|used to)\b";
    let all = ALL.get_or_init(|| Regex::new(&format!(r"(?i)\b{VERB}|['’]d\b")).unwrap());
    let mine = MINE.get_or_init(|| Regex::new(&format!(r"\bI(?:['’]d\b| (?i:(?:really|just|only|still|always|never|once|also|already) )?(?i:{VERB}))")).unwrap());
    let n = mine.find_iter(source).count();
    if n == all.find_iter(source).count() { n } else { 0 }
}

/// "Estoy solo." es estar sin nadie; "soy solo un niño" es "solamente" y no cambia.
fn just(word: &str, rest: &str) -> bool {
    let next = rest.trim_start().split(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_lowercase();
    matches!(word, "solo" | "sola")
        && rest.starts_with(' ')
        && !["en", "aquí", "ahora", "otra", "y", "esta", "hoy", "todo", "desde", "cuando", "porque", "pero", "e", "qui", "adesso", "ora", "nel", "nella", "stasera"].contains(&next.as_str())
}

/// Pone en el género de `v` lo que quien habla dice de sí mismo. `source` es la frase original.
pub fn agree(lang: &Lang, v: Voice, source: &str, text: &str) -> String {
    if lang.base() == "fr" {
        return french(v, text);
    }
    let Some(r) = ready(lang) else { return text.to_string() };
    let mut t = text.to_string();
    let maybe = r.maybe_verb.find_iter(text).count();
    let sure = maybe > 0 && maybe <= about_self(source);
    if lang.is_spanish() {
        // "Soy el único": aquí también cambia el artículo.
        static ONLY: OnceLock<Regex> = OnceLock::new();
        let re = ONLY.get_or_init(|| Regex::new(r"(?i)\b((?:soy|fui|seré|ser|era|sería) )(?:el|la) (únic|primer|últim)[oa]\b").unwrap());
        let article = if v == Voice::Female { "la" } else { "el" };
        t = re
            .replace_all(&t, |c: &Captures| {
                if !sure && ["era ", "sería "].contains(&c[1].to_lowercase().as_str()) {
                    return c[0].to_string();
                }
                format!("{}{article} {}{}", &c[1], &c[2], vowel("a", v))
            })
            .into_owned();
    }
    for re in r.vowel.iter().chain(sure.then_some(&r.maybe)) {
        t = re
            .replace_all(&t, |c: &Captures| {
                let word = format!("{}{}", &c[2], &c[3]).to_lowercase();
                if NOT_ADJ.contains(&word.as_str()) || just(&word, &t[c.get(0).unwrap().end()..]) {
                    return c[0].to_string();
                }
                let mut s = format!("{}{}{}", &c[1], &c[2], vowel(&c[3], v));
                if let (Some(a), Some(b), Some(d)) = (c.get(4), c.get(5), c.get(6)) {
                    s += &format!("{}{}{}", a.as_str(), b.as_str(), vowel(d.as_str(), v));
                }
                s
            })
            .into_owned();
    }
    t
}

/// ¿Quien habla se nombra a sí mismo en masculino o femenino? Entonces importa quién es.
pub fn depends_on_speaker(lang: &Lang, source: &str, text: &str) -> bool {
    agree(lang, Voice::Female, source, text) != agree(lang, Voice::Male, source, text)
}

/// Adjetivos franceses que cambian algo más que una "e" final.
const FR_PAIRS: [(&str, &str); 26] = [
    ("fou", "folle"), ("nouveau", "nouvelle"), ("vieux", "vieille"), ("inquiet", "inquiète"), ("prêt", "prête"),
    ("seul", "seule"), ("sûr", "sûre"), ("content", "contente"), ("mort", "morte"), ("surpris", "surprise"),
    ("pris", "prise"), ("assis", "assise"), ("certain", "certaine"), ("distrait", "distraite"), ("vivant", "vivante"),
    ("gentil", "gentille"), ("idiot", "idiote"), ("humain", "humaine"), ("conscient", "consciente"), ("grand", "grande"),
    ("petit", "petite"), ("fort", "forte"), ("innocent", "innocente"), ("différent", "différente"), ("impatient", "impatiente"),
    ("satisfait", "satisfaite"),
];

fn french(v: Voice, text: &str) -> String {
    static MAIN: OnceLock<Regex> = OnceLock::new();
    static SORRY: OnceLock<Regex> = OnceLock::new();
    let re = MAIN.get_or_init(|| {
        Regex::new(
            r"(?i)(\b(?:je (?:ne )?(?:suis|serai|serais|reste|deviens|me sens|me suis|vais être)|j['’](?:étais|ai été|avais été|aurais été))(?: (?:pas|plus|très|si|tellement|trop|un peu|vraiment|déjà|toujours|complètement|totalement|aussi|bien|encore|presque|tout|toute|désormais))* )(\p{L}+)",
        )
        .unwrap()
    });
    let sorry = SORRY.get_or_init(|| Regex::new(r"(?i)(^|[.!?…] ?|\b(?:je suis|vraiment|sincèrement) )(désolée?)\b").unwrap());
    let t = re.replace_all(text, |c: &Captures| format!("{}{}", &c[1], french_word(v, &c[2])));
    sorry.replace_all(&t, |c: &Captures| format!("{}{}", &c[1], french_word(v, &c[2]))).into_owned()
}

fn french_word(v: Voice, word: &str) -> String {
    let w = word.to_lowercase();
    let new = match v {
        Voice::Female => FR_PAIRS.iter().find(|p| p.0 == w).map(|p| p.1.to_string()).or_else(|| {
            if w.ends_with("eux") {
                Some(format!("{}se", &w[..w.len() - 1]))
            } else if (w.ends_with('é') || w.ends_with("rdu") || w.ends_with("enu") || w.ends_with("çu")) && w != "été" {
                Some(format!("{w}e"))
            } else {
                None
            }
        }),
        Voice::Male => FR_PAIRS.iter().find(|p| p.1 == w).map(|p| p.0.to_string()).or_else(|| {
            if w.ends_with("euse") {
                Some(format!("{}x", &w[..w.len() - 2]))
            } else if w.ends_with("ée") || w.ends_with("rdue") || w.ends_with("enue") || w.ends_with("çue") {
                Some(w[..w.len() - 1].to_string())
            } else {
                None
            }
        }),
    };
    match new {
        // Respeta la mayúscula del principio.
        Some(n) if word.starts_with(char::is_uppercase) => {
            let mut c = n.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
        Some(n) => n,
        None => word.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn both(code: &str, male: &str, female: &str) {
        from(code, "", male, female);
    }

    fn from(code: &str, source: &str, male: &str, female: &str) {
        let l = Lang::get(code);
        assert_eq!(agree(l, Voice::Female, source, male), female);
        assert_eq!(agree(l, Voice::Male, source, female), male);
        assert_eq!(agree(l, Voice::Female, source, female), female);
        assert_eq!(agree(l, Voice::Male, source, male), male);
    }

    #[test]
    fn el_original_aclara_quien() {
        from("es-419", "I was tired.", "Estaba cansado.", "Estaba cansada.");
        from("es-419", "When I was little, I'd be scared of it.", "Cuando era pequeño, me asustaba.", "Cuando era pequeña, me asustaba.");
        from("es-ES", "If I'd known, I would be ready.", "Si lo supiera, estaría listo.", "Si lo supiera, estaría lista.");
        from("es-419", "I thought I was the only one.", "Creí que era el único.", "Creí que era la única.");
        from("pt-BR", "I was so tired.", "Eu estava tão cansado.", "Eu estava tão cansada.");
        from("fr", "I'd be ready.", "Je serais prêt.", "Je serais prête.");
        from("it", "I'd be ready.", "Sarei pronto.", "Sarei pronta.");
        // De otra persona, o sin saberlo: se queda como está.
        let es = Lang::get("es-419");
        for (source, s) in [
            ("He was tired.", "Estaba cansado."),
            ("疲れてた。", "Estaba cansado."),
            ("I was sure Rika was dead.", "Estaba seguro de que Rika estaba muerta."),
            ("When I was there, the room was empty.", "Cuando fui, el cuarto estaba vacío."),
            ("I was only kidding.", "Era solo una broma."),
        ] {
            assert_eq!(agree(es, Voice::Female, source, s), s);
            assert_eq!(agree(es, Voice::Male, source, s), s);
        }
    }

    #[test]
    fn solo_de_solamente() {
        both("es-419", "Estoy solo.", "Estoy sola.");
        both("es-419", "Estoy solo en casa.", "Estoy sola en casa.");
        both("it", "Sono solo.", "Sono sola.");
        for (l, s) in [("es-419", "Soy solo una estudiante."), ("es-419", "Estoy solo bromeando."), ("it", "Sono solo una ragazza.")] {
            assert_eq!(agree(Lang::get(l), Voice::Female, "", s), s);
        }
    }

    #[test]
    fn concuerda_quien_habla() {
        both("es-419", "Estoy muy cansado.", "Estoy muy cansada.");
        both("es-419", "Estoy listo. Vamos.", "Estoy lista. Vamos.");
        both("es-ES", "...también seré asesinado.", "...también seré asesinada.");
        both("es-419", "Solo hablo conmigo mismo.", "Solo hablo conmigo misma.");
        both("es-419", "Estoy cansado y solo.", "Estoy cansada y sola.");
        both("es-419", "Me quedé dormido.", "Me quedé dormida.");
        both("es-419", "No quiero ser el único.", "No quiero ser la única.");
        both("pt-BR", "Estou pronto. Obrigado!", "Estou pronta. Obrigada!");
        both("it", "Sono pronto. Mi sono distratto.", "Sono pronta. Mi sono distratta.");
        both("it", "Sono stato ucciso.", "Sono stata uccisa.");
        both("fr", "Je suis prêt. Je suis très fatigué.", "Je suis prête. Je suis très fatiguée.");
        both("fr", "Désolé, je suis heureux.", "Désolée, je suis heureuse.");
    }

    #[test]
    fn no_toca_lo_demas() {
        let es = Lang::get("es-419");
        for s in ["Estás cansado.", "Ella está cansada.", "No soy nada sin ti.", "Fui soldado.", "Estoy a tu lado.", "Fui al mercado.", "He terminado la comida.", "Estoy de acuerdo.", "Soy la maestra."] {
            assert_eq!(agree(es, Voice::Male, "", s), s);
            assert_eq!(agree(es, Voice::Female, "", s), s);
        }
        for s in ["Je suis là.", "Tu es fatiguée.", "Je suis médecin.", "J'ai été malade."] {
            assert_eq!(agree(Lang::get("fr"), Voice::Male, "", s), s);
        }
        assert!(depends_on_speaker(es, "", "Estoy cansado.") && !depends_on_speaker(es, "", "Tengo sueño."));
        assert_eq!(agree(Lang::get("de"), Voice::Female, "", "Ich bin müde."), "Ich bin müde.");
        assert_eq!(agree(Lang::get("it"), Voice::Female, "", "Sono Marco. Sono a casa."), "Sono Marco. Sono a casa.");
    }
}
