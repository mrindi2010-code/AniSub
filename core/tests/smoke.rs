use anisub_core::{ass, glossary::*, srt, tags, translate::TranslateScope};

#[test]
fn srt_roundtrip_preserva_tiempos() {
    let input = "1\r\n00:00:01,000 --> 00:00:02,500\r\nHello there\r\n\r\n2\r\n00:00:03,000 --> 00:00:04,000\r\nGeneral Kenobi\r\n";
    let cues = srt::parse(input);
    assert_eq!(cues.len(), 2);
    let out = srt::build(&cues);
    // Los tiempos deben seguir intactos.
    let times: Vec<&str> = out.lines().filter(|l| l.contains("-->")).collect();
    assert_eq!(times.len(), 2);
    assert!(times[0].contains("00:00:01,000 --> 00:00:02,500"));
}

#[test]
fn ass_roundtrip_identico() {
    let input = "\u{feff}[Script Info]\r\nTitle: X\r\n\r\n[V4+ Styles]\r\nFormat: Name, Fontname\r\nStyle: Dialogos,Montara Gothic\r\n\r\n[Events]\r\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\nDialogue: 0,0:00:00.85,0:00:05.74,Dialogos,CURSIVAS,0,0,0,,{\\i1}Hello, world{\\i0}\r\nComment: 0,0:00:00.00,0:00:00.00,Dialogos,,0,0,0,,nota\r\n";
    let f = ass::AssFile::parse(input);
    let out = f.build();
    assert_eq!(out, input, "el .ass reconstruido debe ser byte a byte igual");
}

#[test]
fn ass_traducibles_y_estilos() {
    let input = "[V4+ Styles]\nStyle: Dialogos,Font\nStyle: OP Romaji,Font\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Dialogos,,0,0,0,,Hola\nDialogue: 0,0:00:01.00,0:00:02.00,OP Romaji,,0,0,0,,{\\k20}ka{\\k20}ze\n";
    let f = ass::AssFile::parse(input);
    assert_eq!(f.style_names(), vec!["Dialogos", "OP Romaji"]);
    // Karaoke (\k) se excluye; solo queda la línea de Dialogos.
    let idx = f.translatable(&TranslateScope::AllDialogue);
    assert_eq!(idx.len(), 1);
    assert_eq!(f.text_at(idx[0]), Some("Hola"));
}

#[test]
fn tags_protege_y_restaura() {
    let t = "{\\i1}Hola{\\i0}\\Nqué tal";
    let (masked, tg) = tags::protect(t);
    assert!(!masked.contains('{'));
    assert!(!masked.contains("\\N"));
    assert_eq!(tg.len(), 3);
    assert_eq!(tags::restore(&masked, &tg), t);
}

#[test]
fn glosario_arma_prompt() {
    let g = Glossary {
        title: Some("Higurashi".into()),
        characters: vec![Character {
            name: "Rika".into(),
            aliases: vec!["Rika-chan".into()],
            gender: Some("mujer".into()),
            note: Some("a veces habla como una anciana".into()),
            ja: None,
        }],
        terms: vec![Term { en: "Watanagashi".into(), es: "Watanagashi".into(), more: Default::default() }],
    };
    let block = g.prompt_block(&LANGS[0], Source::English);
    assert!(block.contains("Rika"));
    assert!(block.contains("mujer"));
    assert!(block.contains("Watanagashi"));
    // Serializa y vuelve a leer.
    let json = g.to_json();
    let back = Glossary::from_json(&json).unwrap();
    assert_eq!(back.characters.len(), 1);
}

// --- Documento completo: lo que usan la app y la CLI ---

use anisub_core::ass::{StyleEdit, StyleLook};
use anisub_core::document::decode;
use anisub_core::{store, Document, Glossary, Item, Lang, Look, Source, LANGS};

const SRT: &str = "\u{feff}1\r\n00:00:01,120 --> 00:00:03,480\r\n<i>Hello,\r\nmy friend</i>\r\n\r\n2\r\n00:00:03,900 --> 00:00:06,250\r\n- Who?\r\n- Me!\r\n\r\n3\r\n00:00:07,000 --> 00:00:08,000\r\n♪\r\n";
const ASS: &str = "\u{feff}[Script Info]\r\nPlayResY: 720\r\n\r\n[V4+ Styles]\r\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, Bold\r\nStyle: Main, Montara Gothic,48,&H1000FFFF,&H000000FF,0\r\nStyle: Top Text,Arial,30,&H00FFFFFF,&H000000FF,0\r\nStyle: OP Romaji,Arial,30,&H00FFFFFF,&H000000FF,0\r\n\r\n[Events]\r\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\nDialogue: 0,0:00:05.00,0:00:06.00,Main,Rika,0,0,0,,{\\i1}Hello, world{\\i0}\r\nDialogue: 0,0:00:01.00,0:00:02.00,Top Text,,0,0,0,,{\\pos(1,2)}Shop\\NSign\r\nDialogue: 0,0:00:01.00,0:00:02.00,OP Romaji,,0,0,0,,kaze no\r\nDialogue: 0,0:00:01.00,0:00:02.00,Top Text,,0,0,0,,{\\p1}m 0 0 l 9 9{\\p0}\r\n";

fn times(s: &str) -> Vec<String> {
    s.lines().filter(|l| l.contains("-->") || l.starts_with("Dialogue:"))
        .map(|l| if l.contains("-->") { l.to_string() } else { l.split(',').skip(1).take(2).collect::<Vec<_>>().join(",") })
        .collect()
}

fn fill(items: &mut [Item]) {
    for i in items {
        i.target = Some(format!("ES {}", i.source));
    }
}

#[test]
fn srt_con_bom_se_traduce_entero_y_conserva_tiempos() {
    let mut d = Document::parse("a.srt", SRT);
    let mut it = d.items(&d.default_scope());
    assert_eq!(it.len(), 2, "el primer cue no se pierde y la nota musical se salta");
    assert_eq!(it[0].source, "Hello, my friend");
    assert_eq!(it[1].source, "- Who?\\N- Me!");
    fill(&mut it);
    d.apply(&it);
    let (ext, out) = d.render(None);
    assert_eq!(ext, "srt");
    assert_eq!(times(&out), times(SRT));
    assert!(out.contains("<i>ES Hello, my friend</i>\r\n"), "{out}");
    assert!(out.contains("ES - Who?\r\n- Me!\r\n"), "{out}");
    assert!(out.starts_with('\u{feff}') && !out.replace("\r\n", "").contains('\n'));
}

#[test]
fn ass_sin_cambios_es_identico_y_traducido_solo_cambia_el_texto() {
    let mut d = Document::parse("a.ass", ASS);
    assert_eq!(d.render(None).1, ASS);
    let mut it = d.items(&d.default_scope());
    // Canción y dibujo fuera; "Top Text" dentro. En orden de pantalla.
    assert_eq!(it.iter().map(|i| i.source.as_str()).collect::<Vec<_>>(), ["Shop\\NSign", "Hello, world"]);
    assert_eq!(it[1].speaker.as_deref(), Some("Rika"));
    fill(&mut it);
    d.apply(&it);
    let out = d.render(None).1;
    assert_eq!(out, ASS.replace("Hello, world", "ES Hello, world").replace("Shop\\N", "ES Shop\\N"));
}

#[test]
fn estilo_cambia_solo_fuente_tamano_y_color() {
    let mut f = ass::AssFile::parse(ASS);
    assert_eq!(f.style_look("Main"), Some(StyleLook { font: "Montara Gothic".into(), size: 48.0, color: [255, 255, 0] }));
    assert!(f.set_style("Main", &StyleEdit { color: Some([0xFF, 0x8F, 0xB8]), ..Default::default() }));
    // BGR, y conserva la transparencia original (10).
    assert_eq!(f.build(), ASS.replace("&H1000FFFF", "&H10B88FFF"));
    assert!(!f.set_style("No existe", &StyleEdit::default()));

    // El tamaño se pide sobre 1080 líneas y se adapta al PlayResY del archivo (720).
    let look = Look { font: "Verdana".into(), size_1080: 60.0, color: [255, 0, 0] };
    let d = Document::parse("a.ass", ASS);
    let out = d.render(Some((&look, &["Main".to_string()]))).1;
    assert_eq!(out, ASS.replace(" Montara Gothic,48,&H1000FFFF", "Verdana,40,&H100000FF"));
}

#[test]
fn srt_con_estilo_sale_como_ass_valido() {
    let look = Look { font: "Verdana".into(), size_1080: 60.0, color: [0xFF, 0x8F, 0xB8] };
    let (ext, out) = Document::parse("a.srt", SRT).render(Some((&look, &[])));
    assert_eq!(ext, "ass");
    let f = ass::AssFile::parse(&out);
    assert_eq!(f.style_look("Dialogo"), Some(StyleLook { font: "Verdana".into(), size: 60.0, color: look.color }));
    assert!(out.contains("Dialogue: 0,0:00:01.12,0:00:03.48,Dialogo,,0,0,0,,{\\i1}Hello,\\Nmy friend{\\i0}"), "{out}");
}

#[test]
fn lee_archivos_antiguos_que_no_son_utf8() {
    assert_eq!(decode(b"Se\xf1or"), "Señor");
    assert_eq!(decode(&[0xFF, 0xFE, b'H', 0, b'i', 0]), "Hi");
    assert_eq!(decode("ñ".as_bytes()), "ñ");
}

#[test]
fn el_avance_se_guarda_y_se_recupera() {
    let dir = std::env::temp_dir().join(format!("anisub_store_{}", std::process::id()));
    let d = Document::parse("a.srt", SRT);
    let mut it = d.items(&d.default_scope());
    it[0].target = Some("Hola".into());
    store::save(&dir, "ep", &LANGS[0], &it).unwrap();
    let mut again = d.items(&d.default_scope());
    assert_eq!(store::restore(&dir, "ep", &LANGS[0], &mut again), 1);
    assert_eq!(again[0].target.as_deref(), Some("Hola"));
    assert!(again[1].target.is_none());
    assert_eq!(store::restore(&dir, "otro", &LANGS[0], &mut again), 0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn vtt_se_abre_como_srt() {
    let v = "WEBVTT - prueba\r\n\r\nSTYLE\r\n::cue { color: red }\r\n\r\nNOTE nada\r\n\r\nintro\r\n00:01.000 --> 00:02.500 line:90% align:middle\r\n<v Rika>I'm <i.fuerte>tired</i> &amp; sad.\r\nReally.\r\n\r\n01:02:03.004 --> 01:02:05.006\r\n<c.a>Bye.</c>\r\n\r\n00:09.000 --> 00:10.000\r\n&nbsp;\r\n";
    let mut d = Document::parse("ep.vtt", v);
    let mut it = d.items(&d.default_scope());
    assert_eq!(it.len(), 2);
    assert_eq!((it[0].start_ms, it[0].end_ms, it[1].start_ms), (1000, 2500, 3_723_004));
    it[0].target = Some("Estoy <i>cansada</i> y triste.".into());
    it[1].target = Some("Adiós.".into());
    d.apply(&it);
    let (ext, out) = d.render(None);
    assert_eq!(ext, "srt");
    assert_eq!(out.replace("\r\n", "\n").trim_end(), "1\n00:00:01,000 --> 00:00:02,500\nEstoy <i>cansada</i> y triste.\n\n2\n01:02:03,004 --> 01:02:05,006\nAdiós.");
}

#[test]
fn reconoce_el_ingles_por_el_texto() {
    let doc = |t: &str| Document::parse("a.srt", &format!("1\n00:00:01,000 --> 00:00:02,000\n{t}\n"));
    assert!(doc("What is that? I don't think the girl was with you.").is_english());
    assert!(!doc("¿Qué es eso? No creo que la chica estuviera con los demás.").is_english());
    assert!(!doc("Ich weiß nicht, was das ist, und der Mann auch nicht.").is_english());
    assert!(!doc("anata wa naraku no hana ja nai").is_english());
}

#[test]
fn reconoce_el_idioma_por_sus_letras() {
    let of = |t: &str| Document::parse("a.srt", &format!("1\n00:00:01,000 --> 00:00:02,000\n{t}\n")).language();
    assert_eq!(of("今の音、聞こえた？ドアの向こうで何か動いたよ。"), Source::Japanese);
    assert_eq!(of("大丈夫、Renがいるから。"), Source::Japanese);
    assert_eq!(of("你听到了吗？门后面有东西在动。"), Source::Chinese);
    assert_eq!(of("방금 소리 들었어? 문 뒤에서 뭔가 움직였어."), Source::Korean);
    assert_eq!(of("Did you hear that? Something moved behind the door."), Source::English);
    assert_eq!(of("¿Escuchaste eso? Algo se movió detrás de la puerta."), Source::Other);
}

#[test]
fn el_glosario_se_adapta_al_idioma() {
    let g = Glossary::from_json(
        r#"{"characters":[{"name":"Rika Furude","gender":"mujer","ja":"古手梨花"}],
            "terms":[{"en":"Hinamizawa","es":"Hinamizawa","ja":"雛見沢"},{"en":"curse","es":"maldición","fr":"malédiction"}]}"#,
    )
    .unwrap();
    let es = g.prompt_block(&LANGS[0], Source::English);
    assert!(es.contains("\"curse\" -> \"maldición\"") && !es.contains("古手"));
    assert!(g.prompt_block(Lang::get("fr"), Source::English).contains("malédiction"));
    // En alemán no hay palabra fija: que no se cuele la española.
    let de = g.prompt_block(Lang::get("de"), Source::Japanese);
    assert!(!de.contains("maldición") && de.contains("\"雛見沢\" -> \"Hinamizawa\"") && de.contains("[古手梨花]"));
    // Al inglés solo sirven las que dicen cómo se escriben en japonés.
    let en = g.prompt_block(Lang::get("en"), Source::Japanese);
    assert!(en.contains("\"雛見沢\" -> \"Hinamizawa\"") && !en.contains("curse") && !en.contains("maldición"), "{en}");
    assert_eq!(g.describe("rika furude").as_deref(), Some("Rika Furude, mujer"));
    // Guardar y volver a abrir no pierde nada.
    let again = Glossary::from_json(&g.to_json()).unwrap();
    assert_eq!(again.terms[1].more["fr"], "malédiction");
}

#[test]
fn lo_escuchado_se_reparte_al_guardar() {
    let long = "Ella investigaba la historia de una extraña leyenda de demonios que se cuenta en Hinamizawa, y quería saber qué significaba de verdad esa leyenda.";
    let mut d = Document::from_speech(&[(0, 9000, "タカノミオ".into()), (9000, 10_000, "はい".into())]);
    let mut it = d.items(&d.default_scope());
    it[0].target = Some(long.into());
    it[1].target = Some("Sí.".into());
    d.apply(&it);
    let out = Document::parse("x.srt", &d.render(None).1);
    let v = out.items(&out.default_scope());
    assert_eq!(v.len(), 3);
    assert_eq!((v[0].start_ms, v[1].end_ms, v[2].start_ms), (0, 9000, 9000));
    assert_eq!(v[0].end_ms, v[1].start_ms);
    assert_eq!(format!("{} {}", v[0].source, v[1].source), long);
    assert!(v.iter().all(|i| i.source.chars().count() <= 84), "{v:?}");
    // Corta de texto pero larga de tiempo: también se reparte.
    let mut d = Document::from_speech(&[(0, 12_000, "x".into())]);
    let mut it = d.items(&d.default_scope());
    it[0].target = Some("La investigadora llegó al pueblo, y nadie quiso hablar.".into());
    d.apply(&it);
    let out = Document::parse("x.srt", &d.render(None).1);
    assert!(out.items(&out.default_scope()).iter().all(|i| i.end_ms - i.start_ms <= 8000));
}
