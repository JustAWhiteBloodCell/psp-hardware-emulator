use gpui::{
    App, AppContext, Bounds, TitlebarOptions, Window, WindowBounds, WindowOptions, px, size,
};
use launcher::app::Launcher;
use launcher_core::place::Place;
use std::process::ExitCode;

fn main() -> ExitCode {
    let found = std::env::current_exe()
        .ok()
        .and_then(|file| Place::above(&file));
    let Some(place) = found else {
        eprintln!("The app must stay in the folder of the emulator, because it uses its files.");
        return ExitCode::FAILURE;
    };
    gpui_platform::application().run(|cx| open(place, cx));
    ExitCode::SUCCESS
}

fn open(place: Place, cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(960.0), px(640.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("PSP emulator".into()),
            ..TitlebarOptions::default()
        }),
        ..WindowOptions::default()
    };
    let window = cx.open_window(options, |_, cx| cx.new(|cx| Launcher::new(place, cx)));
    cx.spawn(async move |cx| {
        let shown = match window.await {
            Ok(window) => window.update(cx, |_, window, _| tell_graphics(window)),
            Err(error) => Err(error),
        };
        if let Err(error) = shown {
            eprintln!("The window cannot open: {error}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
    cx.on_window_closed(|cx, _| cx.quit()).detach();
}

/// A slow window can have this reason, so the terminal tells it.
fn tell_graphics(window: &Window) {
    if let Some(gpu) = window.gpu_specs() {
        let kind = if gpu.is_software_emulated {
            "software, without a GPU"
        } else {
            "GPU"
        };
        eprintln!(
            "The window uses {} ({kind}), driver {} {}",
            gpu.device_name, gpu.driver_name, gpu.driver_info
        );
    }
}
