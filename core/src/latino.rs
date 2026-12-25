//! Español neutro de América. A los modelos pequeños se les escapa el de España ("sois",
//! "llevaros", "vale") y a veces el voseo, aunque se les pida lo contrario. Aquí se pasa a
//! "ustedes" y "tú" con reglas, sin preguntar otra vez al modelo.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::{Captures, Regex};

/// Formas que no salen de la regla general: verbos que cambian la raíz, órdenes y pronombres.
const FORMS: &[(&str, &str)] = &[
    ("vosotros", "ustedes"), ("vosotras", "ustedes"), ("vuestro", "su"), ("vuestra", "su"), ("vuestros", "sus"), ("vuestras", "sus"),
    // Presente y otros con raíz propia.
    ("sois", "son"), ("estáis", "están"), ("vais", "van"), ("dais", "dan"), ("veis", "ven"), ("habéis", "han"), ("tenéis", "tienen"), ("queréis", "quieren"), ("podéis", "pueden"),
    ("pensáis", "piensan"), ("entendéis", "entienden"), ("sentís", "sienten"), ("perdéis", "pierden"), ("empezáis", "empiezan"), ("comenzáis", "comienzan"),
    ("cerráis", "cierran"), ("mentís", "mienten"), ("preferís", "prefieren"), ("despertáis", "despiertan"), ("defendéis", "defienden"), ("volvéis", "vuelven"),
    ("encontráis", "encuentran"), ("recordáis", "recuerdan"), ("contáis", "cuentan"), ("morís", "mueren"), ("dormís", "duermen"), ("jugáis", "juegan"),
    ("movéis", "mueven"), ("mostráis", "muestran"), ("pedís", "piden"), ("seguís", "siguen"), ("repetís", "repiten"), ("elegís", "eligen"), ("decís", "dicen"),
    ("venís", "vienen"), ("oís", "oyen"), ("reís", "ríen"), ("vivís", "viven"), ("salís", "salen"), ("escribís", "escriben"), ("abrís", "abren"), ("sufrís", "sufren"),
    ("queráis", "quieran"), ("podáis", "puedan"), ("penséis", "piensen"), ("entendáis", "entiendan"), ("perdáis", "pierdan"), ("volváis", "vuelvan"),
    ("encontréis", "encuentren"), ("recordéis", "recuerden"), ("contéis", "cuenten"), ("mováis", "muevan"), ("juguéis", "jueguen"), ("estéis", "estén"), ("deis", "den"),
    ("estabais", "estaban"), ("erais", "eran"), ("ibais", "iban"), ("fuerais", "fueran"), ("fueseis", "fueran"),
    ("fuisteis", "fueron"), ("dijisteis", "dijeron"), ("trajisteis", "trajeron"), ("visteis", "vieron"), ("disteis", "dieron"),
    // Órdenes.
    ("venid", "vengan"), ("id", "vayan"), ("mirad", "miren"), ("esperad", "esperen"), ("corred", "corran"), ("escuchad", "escuchen"), ("oíd", "oigan"),
    ("haced", "hagan"), ("dejad", "dejen"), ("tened", "tengan"), ("salid", "salgan"), ("decid", "digan"), ("parad", "paren"), ("volved", "vuelvan"),
    ("traed", "traigan"), ("huid", "huyan"), ("perdonad", "perdonen"), ("ayudad", "ayuden"), ("tomad", "tomen"), ("poned", "pongan"), ("seguid", "sigan"),
    ("entrad", "entren"), ("comed", "coman"), ("bebed", "beban"), ("dad", "den"), ("subid", "suban"), ("bajad", "bajen"), ("buscad", "busquen"),
    ("pensad", "piensen"), ("recordad", "recuerden"), ("ved", "vean"), ("abrid", "abran"), ("cerrad", "cierren"), ("matad", "maten"), ("disculpad", "disculpen"),
    ("morid", "mueran"), ("callad", "callen"), ("hablad", "hablen"), ("luchad", "luchen"), ("creed", "crean"), ("olvidad", "olviden"), ("cuidad", "cuiden"),
    ("intentad", "intenten"), ("aguantad", "aguanten"), ("continuad", "continúen"), ("ganad", "ganen"), ("usad", "usen"), ("llamad", "llamen"), ("romped", "rompan"),
    ("atacad", "ataquen"), ("disparad", "disparen"), ("llevad", "lleven"), ("contad", "cuenten"), ("preguntad", "pregunten"), ("levantad", "levanten"),
    ("jugad", "jueguen"), ("empezad", "empiecen"), ("creedme", "créanme"), ("cuidaos", "cuídense"), ("rendíos", "ríndanse"), ("uníos", "únanse"),
    // Aquí "coger" no se dice en una conversación normal.
    ("coged", "tomen"), ("coger", "tomar"), ("cogerlo", "tomarlo"), ("cogerla", "tomarla"), ("cogió", "tomó"), ("cogí", "tomé"), ("cogido", "tomado"), ("cojo", "tomo"), ("cogeré", "tomaré"),
    // "Perdón por haberos hecho esperar": el "os" pegado al verbo.
    ("presentaros", "presentarles"), ("prometeros", "prometerles"), ("hablaros", "hablarles"), ("advertiros", "advertirles"), ("ofreceros", "ofrecerles"), ("desearos", "desearles"), ("recordaros", "recordarles"), ("haberos", "haberlos"), ("avisaros", "avisarlos"), ("encontraros", "encontrarlos"), ("interrumpiros", "interrumpirlos"), ("asustaros", "asustarlos"), ("engañaros", "engañarlos"), ("invitaros", "invitarlos"), ("perdonaros", "perdonarlos"), ("castigaros", "castigarlos"), ("venceros", "vencerlos"), ("derrotaros", "derrotarlos"), ("necesitaros", "necesitarlos"), ("entenderos", "entenderlos"),
    ("quitad", "quiten"), ("matad", "maten"), ("salvad", "salven"), ("devolved", "devuelvan"),
    ("apuntad", "apunten"), ("invertid", "inviertan"), ("invirtid", "inviertan"), ("conseguís", "consiguen"), ("subís", "suben"), ("servís", "sirven"), ("permitís", "permiten"), ("existís", "existen"), ("huís", "huyen"),
    ("coño", "carajo"), ("gilipollas", "imbécil"), ("gilipollez", "estupidez"), ("gilipolleces", "estupideces"), ("capullo", "imbécil"),
    ("reuníos", "reúnanse"), ("callaos", "cállense"), ("quedaos", "quédense"), ("sentaos", "siéntense"), ("preparaos", "prepárense"), ("moveos", "muévanse"),
    ("daos", "dense"), ("fijaos", "fíjense"), ("poneos", "pónganse"), ("levantaos", "levántense"), ("calmaos", "cálmense"), ("marchaos", "váyanse"), ("apartaos", "apártense"),
    ("tranquilizaos", "tranquilícense"), ("divertíos", "diviértanse"), ("despertaos", "despiértense"), ("acercaos", "acérquense"), ("alejaos", "aléjense"),
    ("dadme", "denme"), ("decidme", "díganme"), ("ayudadme", "ayúdenme"), ("dejadme", "déjenme"), ("escuchadme", "escúchenme"), ("esperadme", "espérenme"),
    ("seguidme", "síganme"), ("perdonadme", "perdónenme"), ("contadme", "cuéntenme"), ("miradme", "mírenme"), ("dejadlo", "déjenlo"), ("hacedlo", "háganlo"),
    // Pronombre pegado al verbo.
    ("deciros", "decirles"), ("daros", "darles"), ("contaros", "contarles"), ("pediros", "pedirles"), ("explicaros", "explicarles"), ("enseñaros", "enseñarles"),
    ("mostraros", "mostrarles"), ("preguntaros", "preguntarles"), ("haceros", "hacerles"), ("traeros", "traerles"), ("agradeceros", "agradecerles"),
    ("llevaros", "llevarlos"), ("veros", "verlos"), ("ayudaros", "ayudarlos"), ("mataros", "matarlos"), ("protegeros", "protegerlos"), ("dejaros", "dejarlos"),
    ("acompañaros", "acompañarlos"), ("conoceros", "conocerlos"), ("molestaros", "molestarlos"), ("salvaros", "salvarlos"), ("esperaros", "esperarlos"),
    ("quedaros", "quedarse"), ("iros", "irse"), ("marcharos", "irse"), ("preocuparos", "preocuparse"), ("reuniros", "reunirse"), ("prepararos", "prepararse"),
    ("sentaros", "sentarse"), ("uniros", "unirse"), ("moveros", "moverse"), ("sentiros", "sentirse"), ("acercaros", "acercarse"), ("divertiros", "divertirse"),
    // Voseo.
    ("sos", "eres"), ("tenés", "tienes"), ("querés", "quieres"), ("podés", "puedes"), ("sabés", "sabes"), ("hacés", "haces"), ("pensás", "piensas"),
    ("entendés", "entiendes"), ("creés", "crees"), ("debés", "debes"), ("vení", "ven"), ("mirá", "mira"), ("esperá", "espera"),
];

/// Con estos verbos, "os" es a quién ("los quiero"); con los demás, para quién ("les dije").
const WHOM: [&str; 30] = [
    "quiero", "queremos", "amo", "odio", "necesito", "necesitamos", "espero", "esperamos", "estoy", "estaba", "mataré", "mato", "mata", "matará", "matarán", "protegeré", "llevaré", "llevo",
    "ayudaré", "ayudo", "ayudaremos", "veo", "vi", "veré", "veremos", "vemos", "invito", "dejo", "dejaré", "acompaño",
];

fn forms() -> &'static HashMap<&'static str, &'static str> {
    static M: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    M.get_or_init(|| FORMS.iter().copied().collect())
}

/// Con la mayúscula del original.
fn like(old: &str, new: &str) -> String {
    let big = |s: &str| s.chars().filter(|c| c.is_alphabetic()).all(char::is_uppercase);
    if old.chars().count() > 1 && big(old) {
        return new.to_uppercase();
    }
    if old.starts_with(char::is_uppercase) {
        let mut c = new.chars();
        return c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
    }
    new.to_string()
}

fn word(w: &str) -> Option<String> {
    // SOS, la señal de socorro.
    if w == "SOS" {
        return None;
    }
    let low = w.to_lowercase();
    if let Some(n) = forms().get(low.as_str()) {
        return Some((*n).into());
    }
    if let Some(n) = order(&low) {
        return Some(n);
    }
    // De la más larga a la más corta: "hablaríais" no acaba solo en "-ais".
    const ENDS: [(&str, &str); 13] = [
        ("aríais", "arían"), ("eríais", "erían"), ("iríais", "irían"), ("asteis", "aron"), ("isteis", "ieron"), ("arais", "aran"), ("ierais", "ieran"),
        ("abais", "aban"), ("íais", "ían"), ("réis", "rán"), ("áis", "an"), ("éis", "en"), ("aseis", "aran"),
    ];
    let (end, new) = ENDS.iter().find(|(e, _)| low.ends_with(e) && low.chars().count() > e.chars().count())?;
    let stem = &low[..low.len() - end.len()];
    // "Miréis" es de "mirar", no un futuro como "iréis": ahí la erre es de la raíz.
    const ROOTS: [&str; 24] = [
        "mir", "tir", "retir", "respir", "gir", "esper", "prepar", "par", "compar", "separ", "dispar", "entr", "compr", "llor", "borr", "jur", "cur", "ador", "ignor", "explor", "recuper", "super",
        "admir", "agarr",
    ];
    if *end == "réis" && ROOTS.contains(&format!("{stem}r").as_str()) {
        return Some(format!("{stem}ren"));
    }
    Some(format!("{stem}{new}"))
}

/// "Atacadla", "contactadme": la orden con el pronombre pegado.
fn order(low: &str) -> Option<String> {
    let plain: String = low.chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' => 'u', c => c }).collect();
    let pron = ["las", "los", "les", "nos", "la", "lo", "le", "me"].into_iter().find(|p| plain.ends_with(p))?;
    let base = plain.strip_suffix(pron)?;
    if !base.ends_with('d') || base.len() < 4 {
        return None;
    }
    let verb = match (forms().get(base), base.strip_suffix("ad")) {
        (Some(v), _) => v.to_string(),
        (None, Some(stem)) => match stem.chars().last()? {
            'c' => format!("{}quen", &stem[..stem.len() - 1]),
            'g' => format!("{stem}uen"),
            'z' => format!("{}cen", &stem[..stem.len() - 1]),
            _ => format!("{stem}en"),
        },
        _ => return None,
    };
    // Al alargarse, la tilde cae en la vocal de antes: "ataquen" -> "atáquenla".
    let mut c: Vec<char> = verb.chars().collect();
    let vowel = |i: usize, c: &[char]| "aeiou".contains(c[i]) && !(c[i] == 'u' && i > 0 && "qg".contains(c[i - 1]));
    let last = (0..c.len()).rev().find(|&i| vowel(i, &c))?;
    if let Some(i) = (0..last).rev().find(|&i| vowel(i, &c)) {
        c[i] = match c[i] { 'a' => 'á', 'e' => 'é', 'i' => 'í', 'o' => 'ó', _ => 'ú' };
    }
    Some(c.into_iter().collect::<String>() + pron)
}

/// Pasa una frase al español neutro de América.
pub fn neutral(text: &str) -> String {
    static OK: OnceLock<Regex> = OnceLock::new();
    static HURRY: OnceLock<Regex> = OnceLock::new();
    static OS: OnceLock<Regex> = OnceLock::new();
    static VOS: OnceLock<Regex> = OnceLock::new();
    static FUCK: OnceLock<Regex> = OnceLock::new();
    static HOW: OnceLock<Regex> = OnceLock::new();
    static WORD: OnceLock<Regex> = OnceLock::new();
    let re = |c: &'static OnceLock<Regex>, p: &str| c.get_or_init(|| Regex::new(p).unwrap());
    // "Vale" suelto; "vale la pena" se queda.
    let t = re(&OK, r"(?i)(^[¡¿\s.…]*|[,.!?…]\s*[¡¿]?)(vale)([,.!?…]|$)").replace_all(text, |c: &Captures| format!("{}{}{}", &c[1], like(&c[2], "está bien"), &c[3]));
    let t = re(&HURRY, r"(?i)\b(daos prisa|daros prisa)\b").replace_all(&t, |c: &Captures| like(&c[1], if c[1].to_lowercase().starts_with("daos") { "apúrense" } else { "apurarse" }));
    let t = re(&OS, r"(?i)\b(os) (\p{L}+)").replace_all(&t, |c: &Captures| {
        let next = c[2].to_lowercase();
        // "Os vais", "os quedáis": la acción es de ustedes mismos.
        let own = word(&next).is_some();
        format!("{} {}", like(&c[1], if own { "se" } else if WHOM.contains(&next.as_str()) { "los" } else { "les" }), &c[2])
    });
    // Suelto es de España; "me vas a joder" se dice igual aquí.
    let t = re(&FUCK, r"(?i)(^[¡¿\s.…]*|[,.!?…]\s*[¡¿]?)(joder)([,.!?…]|$)").replace_all(&t, |c: &Captures| format!("{}{}{}", &c[1], like(&c[2], "carajo"), &c[3]));
    let t = re(&HOW, r"(?i)\b(qué) joder\b").replace_all(&t, "$1 mierda");
    let t = re(&VOS, r"(?i)\b(vos)\b").replace_all(&t, |c: &Captures| like(&c[1], "tú"));
    re(&WORD, r"\p{L}+").replace_all(&t, |c: &Captures| word(&c[0]).map_or(c[0].to_string(), |n| like(&c[0], &n))).into_owned()
}

/// Pone en mayúscula la letra que empieza en `at`.
pub fn capital_at(s: &str, at: usize) -> String {
    let mut c = s[at..].chars();
    match c.next() {
        Some(f) => format!("{}{}{}", &s[..at], f.to_uppercase(), c.as_str()),
        None => s.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasa_a_ustedes_y_tu() {
        for (a, b) in [
            ("¡Sois tan adorables!", "¡Son tan adorables!"),
            ("¡Quiero llevaros a casa!", "¡Quiero llevarlos a casa!"),
            ("¡Estáis libres de hacer lo que queráis!", "¡Están libres de hacer lo que quieran!"),
            ("¡Miembros del club, reuníos!", "¡Miembros del club, reúnanse!"),
            ("¡Ya sabéis lo que viene, verdad!", "¡Ya saben lo que viene, verdad!"),
            ("¡Vosotros sois aterradores!", "¡Ustedes son aterradores!"),
            ("¡Vale!", "¡Está bien!"),
            ("Bueno, vale. Vamos.", "Bueno, está bien. Vamos."),
            ("¿Vos otra vez?", "¿Tú otra vez?"),
            ("Os dije que no hablarais.", "Les dije que no hablaran."),
            ("Os quiero a todos.", "Los quiero a todos."),
            ("¿Os vais ya?", "¿Se van ya?"),
            ("Mañana iréis y lo veréis.", "Mañana irán y lo verán."),
            ("No lo miréis.", "No lo miren."),
            ("Podréis verlo si no disparéis.", "Podrán verlo si no disparen."),
            ("¡Daos prisa!", "¡Apúrense!"),
            ("Perdón por haberos hecho esperar.", "Perdón por haberlos hecho esperar."),
            ("Los primeros compañeros raros.", "Los primeros compañeros raros."),
            ("¡Atacadla!", "¡Atáquenla!"),
            ("¿Qué coño voy a saber yo?", "¿Qué carajo voy a saber yo?"),
            ("¡Joder!", "¡Carajo!"),
            ("Qué joder...", "Qué mierda..."),
            ("Me quieren joder la vida.", "Me quieren joder la vida."),
            ("...¡contáctadme!", "...¡contáctenme!"),
            ("Decidme, ¿de verdad?", "Díganme, ¿de verdad?"),
            ("Salidas y entradas.", "Salidas y entradas."),
            ("¡Dejad de respirar y morid!", "¡Dejen de respirar y mueran!"),
            ("Vuestra madre y vuestros amigos.", "Su madre y sus amigos."),
            ("SOIS UNOS IDIOTAS", "SON UNOS IDIOTAS"),
            ("Cuando llegasteis, comisteis mucho.", "Cuando llegaron, comieron mucho."),
        ] {
            assert_eq!(neutral(a), b);
        }
    }

    #[test]
    fn no_toca_lo_que_ya_esta_bien() {
        for s in [
            "Vale la pena.", "¿Cuánto vale?", "Mi país es París.", "Seis después del inglés.", "Son claros, compañeros.", "Tengo sed.", "Los museos y los ríos.",
            "La verdad es que usted y David están en la ciudad.", "Esos dos niños.", "Dios los vio.", "Rika-chan, ¿estás bien?", "Jamás volveré atrás.", "¿Qué idea, eh?", "Manden un SOS.",
        ] {
            let same = neutral(s);
            assert_eq!(same, s);
        }
    }
}
