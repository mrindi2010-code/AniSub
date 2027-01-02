//! Que un insulto siga siendo un insulto. Los modelos suavizan por su cuenta ("Shut the fuck
//! up!" les sale "¡Cállate!"): aquí se nota cuándo ha pasado, para volver a pedir la línea.

use std::sync::OnceLock;

use regex::Regex;

use crate::lang::{Lang, Source};

/// Ejemplos para el modelo, en el idioma de destino: "Shut the fuck up!" y "I don't give a shit".
pub fn examples(lang: &Lang) -> (&'static str, &'static str) {
    match lang.base() {
        "es" => ("¡Cierra la puta boca!", "Me importa una mierda"),
        "pt" => ("Cala a porra da boca!", "Tô cagando pra isso"),
        "fr" => ("Ferme ta putain de gueule !", "J'en ai rien à foutre"),
        "it" => ("Chiudi quella cazzo di bocca!", "Non me ne frega un cazzo"),
        "ar" => ("اخرس أيها اللعين!", "لا أهتم بهذا الهراء اللعين"),
        "en" => ("Shut the fuck up!", "I don't give a shit"),
        _ => ("Halt deine verdammte Fresse!", "Das ist mir scheißegal"),
    }
}

/// Palabras con la fuerza que toca, según lo que dice el original. Pedirle a un modelo pequeño
/// "que sea fuerte" no basta; darle con qué, sí.
pub fn words_for(src: &str, lang: &Lang) -> &'static str {
    let s = src.to_lowercase();
    let has = |v: &[&str]| v.iter().any(|w| s.contains(w));
    // 0 = a una persona, 1 = a una mujer, 2 = "shit", 3 = "ass", 4 = "fuck" y lo demás.
    let kind = if has(&["bitch", "whore", "slut", "cunt", "アマ", "くそ女", "クソ女", "ビッチ"]) {
        1
    } else if has(&["asshole", "arsehole", "bastard", "dumbass", "jackass", "prick", "puss", "little shit", "piece of shit", "shithead", "fucker", "fucking moron", "fuckin' moron", "fucking brat", "fucking idiot", "smart ass", "野郎", "ったれ", "ガキ", "がき", "クズ", "ババア", "ジジイ"]) {
        0
    } else if has(&["shit"]) {
        2
    } else if has(&[" ass"]) {
        3
    } else {
        4
    };
    let t: [&str; 5] = match lang.base() {
        "es" => ["cabrón, hijo de puta, desgraciado, imbécil de mierda", "perra, hija de puta", "mierda", "culo", "puta, carajo, mierda"],
        "pt" => ["filho da puta, desgraçado, babaca de merda", "vadia, filha da puta", "merda", "cu, bunda", "porra, caralho, merda"],
        "fr" => ["connard, enfoiré, salaud", "salope, connasse", "merde", "cul", "putain, merde, foutre"],
        "it" => ["stronzo, bastardo, figlio di puttana", "stronza, puttana", "merda", "culo", "cazzo, merda, vaffanculo"],
        "en" => ["bastard, asshole, piece of shit", "bitch", "shit", "ass", "fuck, damn, shit"],
        "ar" => ["وغد، حقير، ابن الكلب", "عاهرة، حقيرة", "هراء، قذارة", "مؤخرة", "لعين، اللعنة، تبًا"],
        _ => ["Arschloch, Mistkerl, Wichser", "Schlampe, Miststück", "Scheiße", "Arsch", "verdammt, Scheiße, verfickt"],
    };
    t[kind]
}

/// ¿El original lleva una grosería fuerte? En japonés hay pocas y casi todo lo dice el tono: aquí
/// van solo las que no tienen otra lectura. "ふざけるな" o "ちくしょう" las dice cualquiera.
pub fn is_rough(src: &str, from: Source) -> bool {
    // Palabras enteras: "toshitemo", "doushite" o "Miyashita" no son lo que parecen.
    static EN: OnceLock<Regex> = OnceLock::new();
    let en = EN.get_or_init(|| {
        Regex::new(r"(?i)\b(?:(?:mother)?fuck(?:s|ers?|ed|ing|in|wits?)?|(?:bull|horse|dip)?shit(?:s|ty|ting|heads?|holes?|load)?|bitch(?:es|y)?|assholes?|arseholes?|bastards?|jackass(?:es)?|cunts?|pricks?|pussy|pussies|piss(?:ed)? off|whores?|sluts?|(?:your|their|my|his|her|our|the) ass(?:es)?|smart ass)\b").unwrap()
    });
    static JA: OnceLock<Regex> = OnceLock::new();
    let ja = JA.get_or_init(|| {
        Regex::new(r"(?:クソ|くそ|糞)(?:野郎|ったれ|ガキ|がき|アマ|女|ババア|ジジイ)|クズ野郎|この(?:クソ|くそ|糞|クズ|アマ)|ふ?ざけんな|ビッチ|ファック").unwrap()
    });
    match from {
        Source::English => en.is_match(src),
        Source::Japanese => ja.is_match(src),
        _ => false,
    }
}

/// ¿Se ha perdido por el camino?
pub fn softened(src: &str, tgt: &str, lang: &Lang, from: Source) -> bool {
    static ALL: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let r = |s: &str| Regex::new(&format!("(?i){s}")).unwrap();
        vec![
            ("es", r(r"mierd|caraj|\bput[ao]s?\b|puñet|cabr[oó]n|\bculos?\b|hij[oa]s? de|bastard|malnacid|desgraciad|maldit|pendej|imb[eé]cil|jod[aeiío]|co[ñn]o\b|gilipoll|hostia|cojon|\bperras?\b|\bzorras?\b|cag[aóoué]|verga|chinga")),
            ("pt", r(r"merda|porra|caralh|\bput[ao]s?\b|foda|foder|fodid|filh[oa]s? da|desgraçad|maldit|cacete|\bcu\b|\bbunda|cagando|vadia|babaca|cuz[ãa]o|arrombad|imbecil|bastard")),
            ("fr", r(r"merd|putain|\bpute|foutre|foutu|\bcons?\b|conn(?:ard|asse|erie)|encul|salop|salaud|\bculs?\b|gueule|b[âa]tard|chier|ordure|enfoir|niqu")),
            ("it", r(r"merd|cazz|stronz|puttan|\bculo|fottut|fotter|bastard|vaffanc|coglion|figli[oa]? di|troia|maledett|incazz")),
            ("de", r(r"schei[sß]|verdammt|fick|arsch|fresse|hurens|schlampe|miststück|bastard|mistkerl|drecks|verpiss|wichser|kacke|beschissen")),
            ("en", r(r"fuck|shit|\bass(?:es|holes?)?\b|\barse|bastard|bitch|damn|\bhell\b|prick|piss|crap|\bdick|cunt|scum|son of a")),
            ("ar", r(r"لعين|اللعنة|تب[ًّا]|خراء|هراء|عاهر|حقير|وغد|كلب|مؤخر|قذ|سحق")),
        ]
    });
    is_rough(src, from) && all.iter().find(|(k, _)| *k == lang.base()).is_some_and(|(_, r)| !r.is_match(tgt))
}

/// Último recurso, cuando el modelo insiste en suavizar: en español hay sitios donde la grosería
/// cabe sin tocar el resto de la frase. `None` si aquí no hay ninguno claro.
pub fn strengthen(src: &str, tgt: &str, lang: &Lang) -> Option<String> {
    static RULES: OnceLock<[Regex; 6]> = OnceLock::new();
    if lang.base() != "es" {
        return None;
    }
    let [care, the_fuck, asks, fool, fucking, shout] = RULES.get_or_init(|| {
        [
            r"(?i)\bno (me|te|le|nos|les) importan?(?: nada| en absoluto)?\b",
            r"(?i)\b(?:what|who|when|where|why|how) the fuck|^the fuck\b",
            r"(?i)(^[¡¿\s.]*|[,.] ¿)(por qué|qué|quién(?:es)?|cuándo|dónde|cómo)\b",
            r"(?i)\b(idiotas?|imb[eé]cil(?:es)?|est[uú]pid[oa]s?|tont[oa]s?|in[uú]til(?:es)?|mocos[oa]s?|cobardes?)\b",
            r"(?i)\bfuckin|little shit|piece of shit",
            r#"([!?]+[»”"]?)$"#,
        ]
        .map(|r| Regex::new(r).unwrap())
    });
    let damn = if lang.code == "es-419" { "carajo" } else { "coño" };
    let s = src.to_lowercase();
    if s.contains("give a") && care.is_match(tgt) {
        let out = care.replace(tgt, "$1 importa una mierda").into_owned();
        // La mayúscula que tenía el "No".
        let upper = care.find(tgt).is_some_and(|m| m.as_str().starts_with('N'));
        return Some(if upper { crate::latino::capital_at(&out, care.find(tgt)?.start()) } else { out });
    }
    if the_fuck.is_match(src) && asks.is_match(tgt) {
        return Some(asks.replace(tgt, format!("$1$2 {damn}")).into_owned());
    }
    if fucking.is_match(src) && fool.is_match(tgt) {
        return Some(fool.replace(tgt, "$1 de mierda").into_owned());
    }
    (["fuck", "shit", " ass"].iter().any(|w| s.contains(w)) && shout.is_match(tgt)).then(|| shout.replace(tgt, format!(", {damn}$1")).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nota_cuando_se_suaviza() {
        let es = Lang::get("es-419");
        let off = |s: &str, t: &str| softened(s, t, es, Source::English);
        assert!(off("Shut the fuck up!", "¡Cállate!"));
        assert!(!off("Shut the fuck up!", "¡Cierra la puta boca!"));
        assert!(off("I'll kill that bastard!", "¡Lo mataré!"));
        assert!(!off("I'll kill that bastard!", "¡Mataré a ese desgraciado!"));
        // Palabras inocentes que se parecen.
        for s in ["What a mishap.", "The class passed.", "Dick is his name.", "Damn!", "The donkey is an ass.", "Assist me!", "I need some peace.", "sore ga kinjirareteita toshitemo", "doushite tsumi ga aru no darou", "nukedashitette", "Eiji Miyashita", "Dumbass!", "Assassins!"] {
            assert!(!is_rough(s, Source::English), "{s}");
        }
        assert!(!is_rough("Shut the fuck up!", Source::Japanese));
        for s in ["黙れ、このクソ野郎！", "ふざけんな！", "このクズが…", "くそガキ！"] {
            assert!(is_rough(s, Source::Japanese), "{s}");
        }
        // Lo que dice cualquiera enfadado, y lo que solo lo parece.
        for s in ["くそっ、間に合わなかったか。", "ふざけるな！", "黙れ！", "お前、本当に馬鹿だな。", "ぶっ殺すぞ！", "あまり知らない。"] {
            assert!(!is_rough(s, Source::Japanese), "{s}");
        }
        let en = Lang::get("en");
        assert!(softened("黙れ、このクソ野郎！", "Shut up, you idiot!", en, Source::Japanese));
        assert!(!softened("黙れ、このクソ野郎！", "Shut up, you piece of shit!", en, Source::Japanese));
        assert!(!softened("黙れ、このクソ野郎！", "¡Cállate, hijo de puta!", es, Source::Japanese));
        assert_eq!((words_for("このクソ野郎！", en), words_for("ふざけんな！", en)), ("bastard, asshole, piece of shit", "fuck, damn, shit"));
    }

    #[test]
    fn refuerza_lo_que_el_modelo_suaviza() {
        let es = Lang::get("es-419");
        for (s, t, want) in [
            ("Who the fuck are you?", "¿Quién eres tú?", "¿Quién carajo eres tú?"),
            ("When the fuck did you become our representative!?", "¿Cuándo te convertiste en nuestro representante?", "¿Cuándo carajo te convertiste en nuestro representante?"),
            ("You fucking moron!", "¡Eres un idiota!", "¡Eres un idiota de mierda!"),
            ("I'm above you little shits!", "¡Estoy por encima de ustedes, mocosos!", "¡Estoy por encima de ustedes, mocosos de mierda!"),
            ("We don't give a shit about that!", "¡No nos importa eso!", "¡Nos importa una mierda eso!"),
            ("Well, I don't give a shit.", "Pues no me importa.", "Pues me importa una mierda."),
            ("Quit fucking crying!", "¡Deja de llorar!", "¡Deja de llorar, carajo!"),
            ("Get your ass in here!", "¡Entra aquí!", "¡Entra aquí, carajo!"),
        ] {
            let got = strengthen(s, t, es).unwrap();
            assert_eq!(got, want);
            assert!(!softened(s, &got, es, Source::English));
        }
        assert_eq!(strengthen("Tell them to get their asses back.", "Diles que vuelvan.", es), None);
        assert_eq!(strengthen("Who the fuck are you?", "Qui es-tu ?", Lang::get("fr")), None);
    }

    #[test]
    fn cada_idioma_reconoce_sus_ejemplos() {
        for l in &crate::lang::LANGS {
            assert!(["Motherfucker!", "Bullshit!", "You shithead!", "Fuckin' hell"].iter().all(|s| is_rough(s, Source::English)));
            for src in ["You asshole!", "Little bitch!", "Holy shit!", "Move your ass!", "Fuck this..."] {
                for w in words_for(src, l).split([',', '،']) {
                    assert!(!softened(src, w.trim(), l, Source::English), "{src} {w}");
                }
            }
            let (a, b) = examples(l);
            assert!(!softened("Shut the fuck up!", a, l, Source::English), "{a}");
            assert!(!softened("I don't give a shit.", b, l, Source::English), "{b}");
        }
    }
}
