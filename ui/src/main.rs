//! AniSub: extrae, personaliza y traduce subtítulos de anime.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod art;
mod bidi;
mod circle;
mod jobs;
mod layers;
#[cfg(test)]
mod manos;
mod setup;
mod shell;
mod single;
mod skins;
mod theme;
mod views;
mod widgets;

use eframe::egui;

impl eframe::App for app::App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tick(ctx);
    }

    fn ui(&mut self, root: &mut egui::Ui, frame: &mut eframe::Frame) {
        views::draw(self, root, frame);
    }

    fn on_exit(&mut self) {
        self.close();
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    if let Some(code) = setup::command(&args) {
        std::process::exit(code);
    }
    // Dos ventanas a la vez se pisarían los ajustes y el progreso.
    if !single::claim() {
        return Ok(());
    }
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AniSub")
            .with_app_id("AniSub")
            .with_icon(first_icon())
            .with_inner_size([1180.0, 710.0])
            .with_min_inner_size([980.0, 620.0]),
        centered: true,
        ..Default::default()
    };
    // Dibuja con la gráfica integrada: los 4 GB de la dedicada son para Ollama.
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(s) = &mut options.wgpu_options.wgpu_setup {
        s.power_preference = eframe::wgpu::PowerPreference::LowPower;
    }
    eframe::run_native(
        "AniSub",
        options,
        Box::new(|cc| {
            dark_title(cc);
            Ok(Box::new(app::App::new(cc)))
        }),
    )
}

/// La ventana, para volver a teñir su barra al cambiar de plantilla.
static WINDOW: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

fn dark_title(cc: &eframe::CreationContext<'_>) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(RawWindowHandle::Win32(h)) = cc.window_handle().map(|h| h.as_raw()) {
            WINDOW.store(h.hwnd.get(), std::sync::atomic::Ordering::Relaxed);
        }
        shell::bare_title(window());
        tint_title();
    }
    #[cfg(not(windows))]
    let _ = cc;
}

pub fn window() -> isize {
    WINDOW.load(std::sync::atomic::Ordering::Relaxed)
}

/// El de la app, mientras se lee la plantilla.
fn first_icon() -> egui::IconData {
    let i = image::imageops::thumbnail(&art::icon(theme::EXPLOSION), 128, 128);
    egui::IconData { width: 128, height: 128, rgba: i.into_raw() }
}

/// Tiñe la barra de título como el resto de la ventana. Se hace así, y no dibujando una propia,
/// para no perder los ajustes de ventana de Windows. En Windows 10 no hace nada.
pub fn tint_title() {
    #[cfg(windows)]
    {
        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmSetWindowAttribute(hwnd: isize, attribute: u32, value: *const u32, size: u32) -> i32;
        }
        let hwnd = window();
        if hwnd == 0 {
            return;
        }
        let bgr = |c: egui::Color32| u32::from_le_bytes([c.r(), c.g(), c.b(), 0]);
        // 34 = borde, 35 = fondo del título, 36 = su texto.
        for (attribute, color) in [(34, theme::pal().line), (35, theme::pal().bg), (36, theme::MUTED)] {
            // SAFETY: la ventana vive tanto como la app y el valor es un COLORREF de 4 bytes.
            unsafe { DwmSetWindowAttribute(hwnd, attribute, &bgr(color), 4) };
        }
    }
}

/// El idioma es uno para toda la app: las pruebas que lo miran o lo cambian van de una en una, y
/// empiezan en español.
#[cfg(test)]
fn in_spanish() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let turn = ONE.lock().unwrap_or_else(|e| e.into_inner());
    anisub_core::i18n::set("es");
    turn
}
