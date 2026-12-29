//! Lo que Windows enseña de la app: el icono de la barra de tareas, el de sus accesos directos y
//! la barra de título. El icono sigue a la plantilla.

use std::path::{Path, PathBuf};

use anisub_core::i18n::tr;
use image::{imageops::FilterType, RgbaImage};

/// Tamaños que Windows pide según dónde lo enseñe.
const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

fn png(img: &RgbaImage, side: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    let small = if img.width() == side { img.clone() } else { image::imageops::resize(img, side, side, FilterType::Lanczos3) };
    let _ = small.write_to(&mut out, image::ImageFormat::Png);
    out.into_inner()
}

/// Un tamaño del icono a la manera clásica: de abajo arriba, en azul, verde, rojo y transparencia,
/// y con una máscara vacía detrás. Hay programas que no leen los pequeños en PNG.
fn bitmap(img: &RgbaImage, side: u32) -> Vec<u8> {
    let small = image::imageops::resize(img, side, side, FilterType::Lanczos3);
    let mut out = Vec::new();
    out.extend([40, side, side * 2].iter().flat_map(|v: &u32| v.to_le_bytes()));
    out.extend([1u16, 32].iter().flat_map(|v| v.to_le_bytes()));
    out.extend([0u8; 24]);
    for y in (0..side).rev() {
        out.extend((0..side).flat_map(|x| {
            let [r, g, b, a] = small.get_pixel(x, y).0;
            [b, g, r, a]
        }));
    }
    out.extend(vec![0u8; (side.div_ceil(32) * 4 * side) as usize]);
    out
}

/// Un `.ico` con todos los tamaños, cada uno reducido desde el grande.
pub fn ico(img: &RgbaImage) -> Vec<u8> {
    let all = SIZES.map(|s| (s, if s < 256 { bitmap(img, s) } else { png(img, s) }));
    let mut out = Vec::new();
    out.extend([0u16, 1, SIZES.len() as u16].iter().flat_map(|v| v.to_le_bytes()));
    let mut at = 6 + 16 * SIZES.len() as u32;
    for (side, data) in &all {
        // En este formato, 256 se escribe 0.
        let s = *side as u8;
        out.extend([s, s, 0, 0]);
        out.extend([1u16, 32].iter().flat_map(|v| v.to_le_bytes()));
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        at += data.len() as u32;
    }
    all.iter().for_each(|(_, data)| out.extend(data));
    out
}

/// Guarda el icono con un nombre propio de su dibujo: Windows recuerda los iconos por su ruta, y
/// con la misma seguiría enseñando el de antes.
fn keep(img: &RgbaImage) -> std::io::Result<PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    img.as_raw().hash(&mut h);
    let dir = anisub_core::media::data_dir().join("iconos");
    let to = dir.join(format!("{:016x}.ico", h.finish()));
    if !to.is_file() {
        std::fs::create_dir_all(&dir)?;
        std::fs::write(&to, ico(img))?;
        // Solo los últimos: probar plantillas no debe llenar el disco.
        let mut old: Vec<_> = std::fs::read_dir(&dir)?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "ico")).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        old.sort();
        let extra = old.len().saturating_sub(12);
        old.into_iter().take(extra).filter(|(_, p)| *p != to).for_each(|(_, p)| drop(std::fs::remove_file(p)));
    }
    Ok(to)
}

/// Pone el icono en los accesos directos que ya haya a esta app.
pub fn update_links(img: &RgbaImage) {
    #[cfg(windows)]
    win::update(img);
    #[cfg(not(windows))]
    let _ = img;
}

/// Crea un acceso directo en el escritorio, o actualiza el que hubiera.
pub fn desktop_link(img: &RgbaImage, name: &str) -> Result<String, String> {
    #[cfg(windows)]
    return win::create(img, name);
    #[cfg(not(windows))]
    {
        let _ = (img, name);
        Err(tr("Solo en Windows.").into())
    }
}

/// El icono de la ventana: el grande sale en la barra de tareas y al cambiar de ventana.
pub fn window_icon(hwnd: isize, img: &RgbaImage) {
    #[cfg(windows)]
    if hwnd != 0 {
        win::window_icon(hwnd, img);
    }
    #[cfg(not(windows))]
    let _ = (hwnd, img);
}

/// Quita el icono y el texto de la barra de título: la app ya lleva los suyos justo debajo. El
/// nombre sigue saliendo en la barra de tareas.
pub fn bare_title(hwnd: isize) {
    #[cfg(windows)]
    win::bare_title(hwnd);
    #[cfg(not(windows))]
    let _ = hwnd;
}

fn same(a: &Path, b: &Path) -> bool {
    let full = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().to_lowercase();
    full(a) == full(b)
}

#[cfg(windows)]
mod win {
    use super::*;
    use anisub_core::tf;
    use std::sync::Mutex;
    use windows::core::{Interface, GUID, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READWRITE};
    use windows::Win32::UI::Controls::{SetWindowThemeAttribute, WTA_NONCLIENT, WTA_OPTIONS, WTNCA_NODRAWCAPTION, WTNCA_NODRAWICON};
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_UserPinned, IShellLinkW, SHChangeNotify, SHGetKnownFolderPath, ShellLink, KNOWN_FOLDER_FLAG, SHCNE_UPDATEITEM, SHCNF_PATHW};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIconFromResourceEx, DestroyIcon, GetSystemMetrics, SendMessageW, HICON, ICON_BIG, ICON_SMALL, LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON, WM_SETICON,
    };

    /// Los dos iconos puestos, para soltarlos al cambiarlos.
    static NOW: Mutex<[isize; 2]> = Mutex::new([0; 2]);

    pub fn window_icon(hwnd: isize, img: &RgbaImage) {
        let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
        for (k, (metric, kind)) in [(SM_CXICON, ICON_BIG), (SM_CXSMICON, ICON_SMALL)].into_iter().enumerate() {
            // SAFETY: la ventana vive tanto como la app; el icono anterior se suelta cuando ya no se usa.
            unsafe {
                let side = GetSystemMetrics(metric).max(16);
                let Ok(icon) = CreateIconFromResourceEx(&png(img, side as u32), true, 0x0003_0000, side, side, LR_DEFAULTCOLOR) else { continue };
                SendMessageW(HWND(hwnd as _), WM_SETICON, Some(WPARAM(kind as usize)), Some(LPARAM(icon.0 as isize)));
                let old = std::mem::replace(&mut now[k], icon.0 as isize);
                if old != 0 {
                    let _ = DestroyIcon(HICON(old as _));
                }
            }
        }
    }

    pub fn bare_title(hwnd: isize) {
        let hide = WTNCA_NODRAWCAPTION | WTNCA_NODRAWICON;
        let o = WTA_OPTIONS { dwFlags: hide, dwMask: hide };
        // SAFETY: el puntero y el tamaño son los de `o`, que vive hasta el final de la llamada.
        unsafe {
            let _ = SetWindowThemeAttribute(HWND(hwnd as _), WTA_NONCLIENT, (&raw const o).cast(), size_of::<WTA_OPTIONS>() as u32);
        }
    }

    fn folder(id: &GUID) -> Option<PathBuf> {
        // SAFETY: la cadena la reserva Windows y se libera aquí tras copiarla.
        unsafe {
            let p = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0.cast()));
            s.map(PathBuf::from)
        }
    }

    /// Un hilo con COM listo mientras dure el trabajo.
    fn com<R>(work: impl FnOnce() -> R) -> R {
        // SAFETY: se cierra en el mismo hilo que se abre, y solo si se abrió.
        let on = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let r = work();
        if on {
            unsafe { CoUninitialize() };
        }
        r
    }

    fn notify(path: &Path) {
        let p = HSTRING::from(path.as_os_str());
        // SAFETY: Windows solo lee la ruta durante la llamada.
        unsafe { SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(p.as_ptr().cast()), None) };
    }

    fn links(dir: &Path, deep: usize, out: &mut Vec<PathBuf>) {
        for p in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                out.push(p);
            } else if deep > 0 && p.is_dir() {
                links(&p, deep - 1, out);
            }
        }
    }

    /// Cambia el icono de un acceso directo, si lleva a esta app.
    fn repaint(path: &Path, exe: &Path, icon: &mut dyn FnMut() -> Option<PathBuf>) -> windows::core::Result<bool> {
        // SAFETY: objetos COM usados en el hilo que los creó; el búfer mide lo que se declara.
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let file: IPersistFile = link.cast()?;
            file.Load(&HSTRING::from(path.as_os_str()), STGM_READWRITE)?;
            let mut buf = [0u16; 1024];
            link.GetPath(&mut buf, std::ptr::null_mut(), 0)?;
            let to = String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(0)]);
            if to.is_empty() || !same(Path::new(&to), exe) {
                return Ok(false);
            }
            let Some(ico) = icon() else { return Ok(false) };
            link.SetIconLocation(&HSTRING::from(ico.as_os_str()), 0)?;
            file.Save(PCWSTR::null(), true)?;
        }
        notify(path);
        Ok(true)
    }

    pub fn update(img: &RgbaImage) {
        let Ok(exe) = std::env::current_exe() else { return };
        com(|| {
            let mut all = Vec::new();
            for (id, deep) in [(&FOLDERID_Desktop, 0), (&FOLDERID_Programs, 2), (&FOLDERID_UserPinned, 1)] {
                if let Some(d) = folder(id) {
                    links(&d, deep, &mut all);
                }
            }
            // El archivo del icono solo se escribe si hay algún acceso que lo necesite.
            let mut made: Option<Option<PathBuf>> = None;
            let mut icon = || made.get_or_insert_with(|| keep(img).ok()).clone();
            for p in all {
                let _ = repaint(&p, &exe, &mut icon);
            }
        });
    }

    pub fn create(img: &RgbaImage, name: &str) -> Result<String, String> {
        let err = |e: &dyn std::fmt::Display| tf!("No pude crear el acceso directo: {}", e);
        let exe = std::env::current_exe().map_err(|e| err(&e))?;
        let ico = keep(img).map_err(|e| err(&e))?;
        com(|| {
            let desk = folder(&FOLDERID_Desktop).ok_or(tr("No encuentro tu escritorio."))?;
            // Si ya hay uno a esta app, basta con cambiarle el icono.
            let mut all = Vec::new();
            links(&desk, 0, &mut all);
            if let Some(p) = all.iter().find(|p| repaint(p, &exe, &mut || Some(ico.clone())).unwrap_or(false)) {
                return Ok(tf!("El acceso directo «{}» ya tiene este icono.", p.file_stem().unwrap_or_default().to_string_lossy()));
            }
            let clean: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).collect();
            let clean = if clean.trim().is_empty() { "AniSub" } else { clean.trim() };
            // Nunca se pisa un acceso a otra cosa que se llame igual.
            let to = (1..).map(|n| desk.join(if n == 1 { format!("{clean}.lnk") } else { format!("{clean} {n}.lnk") })).find(|p| !p.exists()).unwrap();
            // SAFETY: objetos COM usados en el hilo que los creó.
            let made = unsafe {
                CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER).and_then(|link| {
                    link.SetPath(&HSTRING::from(exe.as_os_str()))?;
                    if let Some(d) = exe.parent() {
                        link.SetWorkingDirectory(&HSTRING::from(d.as_os_str()))?;
                    }
                    link.SetDescription(&HSTRING::from(tr("Traduce subtítulos de anime")))?;
                    link.SetIconLocation(&HSTRING::from(ico.as_os_str()), 0)?;
                    link.cast::<IPersistFile>()?.Save(&HSTRING::from(to.as_os_str()), true)
                })
            };
            made.map_err(|e| err(&e))?;
            notify(&to);
            Ok(tf!("«{}» ya está en tu escritorio, y su icono cambiará con la plantilla.", clean))
        })
    }

    #[cfg(test)]
    pub fn try_link(dir: &Path, img: &RgbaImage) -> (bool, bool) {
        let exe = std::env::current_exe().unwrap();
        com(|| {
            let make = |name: &str, target: &Path| unsafe {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                link.SetPath(&HSTRING::from(target.as_os_str())).unwrap();
                link.cast::<IPersistFile>().unwrap().Save(&HSTRING::from(dir.join(name).as_os_str()), true).unwrap();
                dir.join(name)
            };
            let (mine, other) = (make("mío.lnk", &exe), make("otro.lnk", Path::new("C:\\Windows\\notepad.exe")));
            let ico = dir.join("a.ico");
            std::fs::write(&ico, super::ico(img)).unwrap();
            let mut icon = || Some(ico.clone());
            (repaint(&mine, &exe, &mut icon).unwrap(), repaint(&other, &exe, &mut icon).unwrap())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_ico_lleva_todos_los_tamanos() {
        let img = RgbaImage::from_fn(256, 256, |x, _| image::Rgba([x as u8, 90, 140, 255]));
        let b = ico(&img);
        assert_eq!(&b[..6], &[0, 0, 1, 0, SIZES.len() as u8, 0]);
        for (k, side) in SIZES.iter().enumerate() {
            let e = &b[6 + 16 * k..22 + 16 * k];
            let n = |i: usize| u32::from_le_bytes(e[i..i + 4].try_into().unwrap()) as usize;
            let data = &b[n(12)..n(12) + n(8)];
            assert_eq!(e[0], *side as u8);
            if *side == 256 {
                assert_eq!(image::load_from_memory(data).unwrap().width(), 256);
            } else {
                // Cabecera, color y máscara; el primer punto es el de abajo a la izquierda.
                assert_eq!(data.len() as u32, 40 + side * side * 4 + side.div_ceil(32) * 4 * side);
                assert!(data[40] == 140 && data[41] == 90 && data[42] < 20 && data[43] == 255);
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn solo_toca_sus_accesos_directos() {
        let dir = std::env::temp_dir().join(format!("anisub_lnk_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(win::try_link(&dir, &RgbaImage::from_pixel(64, 64, image::Rgba([9, 9, 9, 255]))), (true, false));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
