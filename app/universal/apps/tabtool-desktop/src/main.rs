//! The TabTool desktop entry point.

use eframe::egui;
use tabtool_desktop::app::DesktopApp;
use tabtool_platform::{DesktopPlatform, load_settings, settings_path};

fn main() -> eframe::Result {
    if smoke_requested(std::env::args().skip(1)) {
        println!("tabtool {}", tabtool_core::VERSION);
        return Ok(());
    }

    let settings = settings_path()
        .map(|path| load_settings(&path))
        .unwrap_or_default();
    let launch = tabtool_desktop::files::launch_path(std::env::args().skip(1));
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("TabTool")
            .with_min_inner_size([640.0, 400.0]),
        // `install_fonts` adds the shared system font provider, so eframe must
        // not enumerate the system fonts a second time.
        system_font_fallback: false,
        ..Default::default()
    };
    // Wayland cannot hide a window (winit's `set_visible` is a no-op there),
    // so the hidden root viewport stayed on screen as an empty black window
    // next to every document. XWayland honours it, so use X11 whenever an X
    // server is reachable.
    #[cfg(target_os = "linux")]
    if std::env::var_os("DISPLAY").is_some() {
        options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::x11::EventLoopBuilderExtX11;
            builder.with_x11();
        }));
    }

    eframe::run_native(
        "TabTool",
        options,
        Box::new(move |creation| {
            if let Err(error) = tabtool_ui::install_fonts(&creation.egui_ctx) {
                eprintln!("tabtool: {error}");
                std::process::exit(1);
            }
            tabtool_ui::apply_themes(&creation.egui_ctx);
            let mut app = DesktopApp::new(settings, DesktopPlatform);
            match launch {
                Some(path) => {
                    app.open_path(&path);
                }
                None => app.new_document(),
            }
            Ok(Box::new(app))
        }),
    )
}

fn smoke_requested(args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter().any(|arg| arg == "--smoke")
}

#[cfg(test)]
mod tests {
    use super::smoke_requested;

    #[test]
    fn detects_smoke_flag_among_other_arguments() {
        let args = ["ignored".to_owned(), "--smoke".to_owned()];

        assert!(smoke_requested(args.into_iter()));
    }

    #[test]
    fn ignores_arguments_without_smoke_flag() {
        let args = ["--windowed".to_owned()];

        assert!(!smoke_requested(args.into_iter()));
    }
}
