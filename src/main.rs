#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod ui;
#[cfg(windows)]
mod update;

use eframe::egui::{IconData, ViewportBuilder};

fn main() -> eframe::Result {
    #[cfg(feature = "standalone")]
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new("--verify-embedded-tools"))
    {
        if let Err(error) = nzn_trim::media::Tools::verify_embedded_tools() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let mark = ui::brand_mark();
    let icon = IconData {
        rgba: mark.as_raw().clone(),
        width: mark.width(),
        height: mark.height(),
    };
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([940.0, 730.0])
            .with_min_inner_size([640.0, 560.0])
            .with_icon(icon)
            .with_drag_and_drop(true),
        ..Default::default()
    };
    let result = eframe::run_native(
        "NZN-TRIM",
        options,
        Box::new(move |cc| Ok(Box::new(ui::App::new(&cc.egui_ctx, mark)))),
    );
    if let Err(error) = &result {
        rfd::MessageDialog::new().set_title("NZN-TRIM").set_level(rfd::MessageLevel::Error)
            .set_description(format!("The app could not open a window. Update your graphics driver and try again. {error}")).show();
    }
    result
}
