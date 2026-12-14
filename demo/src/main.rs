#![forbid(unsafe_code)]

#[cfg(not(target_arch = "wasm32"))]
mod desktop;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), String> {
    use revive_graphics_demo::{pdf, ChartView};
    use std::path::Path;

    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let view = ChartView::new()?;
    match args.as_slice() {
        [] => desktop::run(view, None),
        [opt, path] if opt == "--export-pdf" => pdf::export(&view, Path::new(path)),
        [opt, dir] if opt == "--probe" => desktop::run(view, Some(Path::new(dir))),
        _ => Err("Usage: revive-graphics-demo [--export-pdf PATH | --probe DIRECTORY]".into()),
    }
}

// The web entry point lives in the demo library.
#[cfg(target_arch = "wasm32")]
fn main() {}
