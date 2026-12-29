//! Dónde se guardan los subtítulos y cómo se empaquetan.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use anyhow::{bail, Context, Result};

use crate::i18n::tr;
use crate::lang::Lang;
use crate::media::{quiet_command, run};

/// VLC busca subtítulos solo en unas pocas subcarpetas; "Subs" es una de ellas.
pub const SUBFOLDER: &str = "Subs";

/// Carpeta de salida por defecto: `Subs` junto al episodio.
pub fn default_dir(source: &Path) -> PathBuf {
    source.parent().unwrap_or(Path::new("")).join(SUBFOLDER)
}

/// "Episodio 01.fr.srt": el nombre del episodio, que es lo que mira VLC para cargarlo solo, y
/// el idioma, para que puedan convivir varios. Nunca apunta al propio archivo de origen.
pub fn output_path(source: &Path, dir: &Path, lang: &Lang, ext: &str) -> PathBuf {
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    let p = dir.join(format!("{stem}.{}.{ext}", lang.tag));
    let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    let same = norm(&p) == norm(source)
        || matches!((p.canonicalize(), source.canonicalize()), (Ok(a), Ok(b)) if a == b);
    if same { dir.join(format!("{stem}.{}.nuevo.{ext}", lang.tag)) } else { p }
}

/// Escribe el archivo completo o no lo toca: nunca deja uno a medias.
pub fn write(path: &Path, text: &str) -> Result<()> {
    let ctx = || crate::tf!("no pude guardar {}", path.display());
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).with_context(ctx)?;
    }
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    std::fs::write(&part, text).with_context(ctx)?;
    std::fs::rename(&part, path).with_context(ctx)
}

/// `Rar.exe` de WinRAR. Crear .rar solo es posible con el programa oficial.
pub fn find_rar() -> Option<PathBuf> {
    ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|p| PathBuf::from(p).join("WinRAR").join("Rar.exe"))
        .find(|p| p.is_file())
}

/// Empaqueta los archivos en `<base>.rar`, o en `<base>.zip` si no hay WinRAR.
pub fn pack(files: &[PathBuf], base: &Path) -> Result<PathBuf> {
    if files.is_empty() {
        bail!(tr("no hay archivos que empaquetar"));
    }
    let with = |ext: &str| {
        let mut p = base.as_os_str().to_owned();
        p.push(ext);
        PathBuf::from(p)
    };
    match find_rar() {
        Some(rar) => {
            let (out, tmp, list) = (with(".rar"), with(".part.rar"), with(".lista.txt"));
            let _ = std::fs::remove_file(&tmp);
            let names: Vec<String> = files.iter().map(|f| f.to_string_lossy().into_owned()).collect();
            // La lista va en un archivo UTF-8: 26 rutas largas no caben cómodas en la línea de comandos.
            std::fs::write(&list, names.join("\r\n")).context(tr("no pude preparar el .rar"))?;
            let mut c = quiet_command(&rar);
            let mut at = std::ffi::OsString::from("@");
            at.push(&list);
            c.args(["a", "-ep", "-idq", "-y", "-m5", "-scfl"]).arg(&tmp).arg(at);
            let r = run(c, &AtomicBool::new(false));
            let _ = std::fs::remove_file(&list);
            if let Err(e) = r {
                let _ = std::fs::remove_file(&tmp);
                return Err(e.context(tr("WinRAR no pudo crear el .rar")));
            }
            std::fs::rename(&tmp, &out).with_context(|| crate::tf!("no pude guardar {}", out.display()))?;
            Ok(out)
        }
        None => {
            let out = with(".zip");
            let mut z = zip::ZipWriter::new(std::fs::File::create(&out)?);
            for f in files {
                let name = f.file_name().unwrap_or_default().to_string_lossy();
                z.start_file(name, zip::write::SimpleFileOptions::default())?;
                std::io::copy(&mut std::fs::File::open(f)?, &mut z)?;
            }
            z.finish()?;
            Ok(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nunca_pisa_el_original() {
        let dir = Path::new("C:/anime/Subs");
        let out = |src: &str, lang: &str, ext: &str| output_path(Path::new(src), dir, Lang::get(lang), ext);
        assert_eq!(default_dir(Path::new("C:/anime/Ep 01.mkv")), dir);
        assert_eq!(out("C:/anime/Ep 01.mkv", "es-419", "srt"), Path::new("C:/anime/Subs/Ep 01.es.srt"));
        assert_eq!(out("C:/anime/Ep 01.mkv", "pt-BR", "ass"), Path::new("C:/anime/Subs/Ep 01.pt-BR.ass"));
        // Escrito en otro formato de ruta, pero es el mismo archivo.
        assert_eq!(output_path(Path::new("c:\\ANIME\\subs\\ep 01.x"), dir, Lang::get("fr"), "srt"), Path::new("C:/anime/Subs/ep 01.fr.srt"));
        assert_eq!(out("c:\\ANIME\\subs\\ep.es.srt", "es-419", "srt"), Path::new("C:/anime/Subs/ep.es.es.srt"));
        assert_eq!(output_path(Path::new("C:/anime/Subs/ep.es"), dir, Lang::get("es-419"), "x").extension().unwrap(), "x");
    }

    #[test]
    fn empaqueta_nombres_con_acentos() {
        let d = std::env::temp_dir().join(format!("anisub_pack_{}", std::process::id()));
        let f = d.join("Subs").join("Canción ñ 日本 - 01.srt");
        write(&f, "hola").unwrap();
        assert!(!d.join("Subs").join("Canción ñ 日本 - 01.srt.part").exists());
        let out = pack(&[f.clone()], &d.join("Subs").join("paquete")).unwrap();
        assert!(std::fs::metadata(&out).unwrap().len() > 20);
        // Repetir no acumula restos del anterior.
        assert_eq!(pack(&[f], &d.join("Subs").join("paquete")).unwrap(), out);
        assert_eq!(std::fs::read_dir(d.join("Subs")).unwrap().count(), 2);
        std::fs::remove_dir_all(d).unwrap();
    }
}
