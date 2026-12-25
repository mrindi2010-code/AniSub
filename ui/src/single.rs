//! Una sola ventana de AniSub: abrir un archivo con la app ya abierta se lo pasa a esa.

use std::path::PathBuf;

use anisub_core::media::data_dir;

fn inbox() -> PathBuf {
    data_dir().join("abrir.txt")
}

/// Lo que haya mandado otra apertura de AniSub. Se mira en cada cuadro: es una consulta barata.
pub fn pending() -> Vec<PathBuf> {
    let f = inbox();
    let Ok(text) = std::fs::read_to_string(&f) else { return Vec::new() };
    let _ = std::fs::remove_file(&f);
    text.lines().filter(|l| !l.is_empty()).map(PathBuf::from).filter(|p| p.exists()).collect()
}

/// `false` si ya había una ventana: se le pasan los archivos y se trae al frente.
#[cfg(windows)]
pub fn claim() -> bool {
    use std::hash::{Hash, Hasher};
    use windows::core::{w, HSTRING};
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    data_dir().hash(&mut h);
    // SAFETY: los nombres son cadenas válidas. Los dos mutex se quedan abiertos hasta que termina
    // la app, que es lo que se busca.
    unsafe {
        // Este lo mira el instalador para no cambiar el programa mientras está abierto.
        let _ = CreateMutexW(None, false, w!("AniSub"));
        let ours = CreateMutexW(None, false, &HSTRING::from(format!("AniSub-{:x}", h.finish())));
        if ours.is_err() || GetLastError() != ERROR_ALREADY_EXISTS {
            let _ = std::fs::remove_file(inbox());
            return true;
        }
        let paths: Vec<String> = std::env::args_os()
            .skip(1)
            .filter_map(|a| std::path::absolute(a).ok())
            .map(|p| p.display().to_string())
            .collect();
        if !paths.is_empty() {
            let _ = std::fs::write(inbox(), paths.join("\n"));
        }
        // "Window Class" es la de winit: con solo el título valdría una carpeta llamada AniSub.
        if let Ok(win) = FindWindowW(w!("Window Class"), w!("AniSub")) {
            if IsIconic(win).as_bool() {
                let _ = ShowWindow(win, SW_RESTORE);
            }
            let _ = SetForegroundWindow(win);
        }
    }
    false
}

#[cfg(not(windows))]
pub fn claim() -> bool {
    true
}
