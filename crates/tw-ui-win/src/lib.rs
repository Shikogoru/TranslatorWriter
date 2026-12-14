pub mod bar_metrics;
mod bar_paint;
pub mod candidate_bar;
mod ffi;
pub mod file;
pub mod font;
mod help;
mod input;
pub mod placement;
mod render;
pub mod text_layout;
pub mod window;

pub use bar_paint::{wrap_cjk, wrap_words};
pub use ffi::{Hwnd, Rect};
pub use file::AppHooks;
pub use help::help_text;
pub use window::{run, RunConfig, TranslationWorker};

impl Hwnd {
    pub fn from_raw(raw: *mut std::ffi::c_void) -> Self {
        Self(raw)
    }
}
