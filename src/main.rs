#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod appearance;
mod canvas;
mod clipboard;
mod placement;

fn main() -> eframe::Result {
    let icon_pixels = image::load_from_memory(include_bytes!("../assets/umay-paint.png"))
        .expect("Embedded Umay Paint icon is valid")
        .to_rgba8();
    let icon = eframe::egui::IconData {
        width: icon_pixels.width(),
        height: icon_pixels.height(),
        rgba: icon_pixels.into_raw(),
    };
    let options = eframe::NativeOptions {
        clipboard_shortcuts: false,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1130.0, 780.0])
            .with_min_inner_size([560.0, 400.0])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "Umay Paint",
        options,
        Box::new(|creation| Ok(Box::new(app::PaintApp::new(creation)))),
    )
}
