pub mod about;
pub mod autostart;
mod ffi;
pub mod flow;
pub mod hook;
mod host;
mod inject;
pub mod mouse;
pub mod rate_gate;
pub mod selection;
pub mod settings;
mod tray;

use tw_core::Language;

pub use settings::SettingsSnapshot;

pub type WorkerChannels = (
    std::sync::mpsc::Sender<tw_core::TranslationRequest>,
    std::sync::mpsc::Receiver<tw_provider::TranslationResult>,
);
pub type WorkerFactory = Box<dyn FnOnce() -> Result<WorkerChannels, String>>;

pub struct GlobalConfig {
    pub my_lang: Language,
    pub partner_lang: Language,
    pub read_source: Option<Language>,
    pub bar_font_pt: u32,
    pub hotkey: (u32, u32),
    pub quit_hotkey: (u32, u32),
    pub auto_on_select: bool,
    pub always_on_top: bool,
    pub fallback_enabled: bool,
    pub config_dir: std::path::PathBuf,
    pub persist_partner: Option<Box<dyn Fn(Language)>>,
    pub persist_settings: Option<Box<dyn Fn(SettingsSnapshot)>>,
    pub reload: Option<Box<dyn Fn() -> Option<SettingsSnapshot>>>,
    pub spawn_worker: Option<WorkerFactory>,
    pub log: Option<fn(&str)>,
}

pub(crate) fn emit_log(log: Option<fn(&str)>, msg: &str) {
    if let Some(logger) = log {
        logger(msg);
    }
}

pub fn run(cfg: GlobalConfig) -> Result<(), String> {
    host::run(cfg)
}
