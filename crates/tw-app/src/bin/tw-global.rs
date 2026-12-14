#![windows_subsystem = "windows"]

use std::cell::Cell;
use std::rc::Rc;

use tw_app::config::{self, parse_hotkey, ConfigStamp, DEFAULT_QUIT_HOTKEY};
use tw_app::logging;
use tw_app::{log_error, log_info, log_warn};
use tw_core::{Language, TranslateError};
use tw_global::{GlobalConfig, SettingsSnapshot, WorkerChannels};
use tw_provider::{BingTranslator, CachedTranslator, FallbackTranslator, GoogleTranslator, Worker};

fn log_global(msg: &str) {
    log_info!("{msg}");
}

fn spawn_global_worker(fallback_enabled: bool) -> Result<WorkerChannels, String> {
    let google = GoogleTranslator::new().map_err(|err| TranslateError::from(err).to_string())?;
    let (tx, rx, _handle) = if fallback_enabled {
        match BingTranslator::new() {
            Ok(bing) => {
                log_info!("fallback bing enabled");
                Worker::spawn(CachedTranslator::new(FallbackTranslator::new(google, bing)))
            }
            Err(err) => {
                log_warn!("bing fallback init failed: {err}");
                Worker::spawn(CachedTranslator::new(google))
            }
        }
    } else {
        Worker::spawn(CachedTranslator::new(google))
    };
    Ok((tx, rx))
}

fn main() {
    logging::init();
    log_info!("global startup");

    let (cfg, cfg_path, warnings) = config::load_or_create_with_warnings();
    for warn in warnings {
        log_warn!("config: {warn}");
    }

    let config_dir = cfg_path
        .as_deref()
        .and_then(|p| p.parent())
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| {
            std::env::var_os("APPDATA")
                .filter(|v| !v.is_empty())
                .map(|base| std::path::PathBuf::from(base).join("TranslatorWriter"))
                .unwrap_or_else(|| std::path::PathBuf::from("."))
        });

    let stamp = Rc::new(Cell::new(
        cfg_path
            .as_deref()
            .and_then(|p| ConfigStamp::from_path(p).ok()),
    ));

    let hotkey = parse_hotkey(&cfg.global_hotkey).unwrap_or((0x0003, 0x20));
    let quit_hotkey = parse_hotkey(DEFAULT_QUIT_HOTKEY).unwrap_or((0x0003, b'Q' as u32));
    let persist_partner: Option<Box<dyn Fn(Language)>> = cfg_path.as_ref().map(|path| {
        let p = path.clone();
        let st = Rc::clone(&stamp);
        let cb: Box<dyn Fn(Language)> = Box::new(move |lang| {
            if let Err(err) = config::save_partner_lang(&p, lang) {
                log_warn!("config save partner_lang failed: {err}");
            } else {
                st.set(ConfigStamp::from_path(&p).ok());
            }
        });
        cb
    });
    let persist_settings: Option<Box<dyn Fn(SettingsSnapshot)>> = cfg_path.as_ref().map(|path| {
        let p = path.clone();
        let st = Rc::clone(&stamp);
        let cb: Box<dyn Fn(SettingsSnapshot)> = Box::new(move |snap| {
            if let Err(err) = config::save_global_settings(
                &p,
                snap.my_lang,
                snap.partner_lang,
                snap.read_source,
                snap.auto_on_select,
                snap.always_on_top,
                snap.fallback_enabled,
                snap.bar_font_pt,
            ) {
                log_warn!("config save settings failed: {err}");
            } else {
                st.set(ConfigStamp::from_path(&p).ok());
            }
        });
        cb
    });
    let reload: Option<Box<dyn Fn() -> Option<SettingsSnapshot>>> = cfg_path.map(|path| {
        let st = Rc::clone(&stamp);
        let cb: Box<dyn Fn() -> Option<SettingsSnapshot>> = Box::new(move || {
            let now = match ConfigStamp::from_path(&path) {
                Ok(now) => now,
                Err(err) => {
                    if st.get().is_some() {
                        st.set(None);
                        log_warn!("config reload failed: {err}");
                    }
                    return None;
                }
            };
            if st.get().is_some_and(|prev| !prev.changed(now)) {
                return None;
            }
            st.set(Some(now));
            let raw = match std::fs::read_to_string(&path) {
                Ok(raw) => raw,
                Err(err) => {
                    log_warn!("config reload failed: {err}");
                    return None;
                }
            };
            match config::parse_strict(&raw) {
                Ok(reloaded) => Some(SettingsSnapshot {
                    my_lang: reloaded.my_lang,
                    partner_lang: reloaded.partner_lang,
                    read_source: reloaded.read_source,
                    auto_on_select: reloaded.auto_on_select,
                    always_on_top: reloaded.always_on_top,
                    autostart: tw_global::autostart::is_enabled(),
                    fallback_enabled: reloaded.fallback_enabled,
                    bar_font_pt: reloaded.bar_font_pt,
                }),
                Err(err) => {
                    log_warn!("config reload failed: {err}");
                    None
                }
            }
        });
        cb
    });
    let fallback_enabled = cfg.fallback_enabled;
    let global_cfg = GlobalConfig {
        my_lang: cfg.my_lang,
        partner_lang: cfg.partner_lang,
        read_source: cfg.read_source,
        bar_font_pt: cfg.bar_font_pt,
        hotkey,
        quit_hotkey,
        auto_on_select: cfg.auto_on_select,
        always_on_top: cfg.always_on_top,
        fallback_enabled,
        config_dir,
        persist_partner,
        persist_settings,
        reload,
        spawn_worker: Some(Box::new(move || spawn_global_worker(fallback_enabled))),
        log: Some(log_global),
    };

    log_info!(
        "global hotkey={} my={} partner={} read={} auto={} bar_pt={}",
        cfg.global_hotkey,
        cfg.my_lang.google_code(),
        cfg.partner_lang.google_code(),
        cfg.read_source.map_or("auto", Language::google_code),
        cfg.auto_on_select,
        cfg.bar_font_pt
    );

    if let Err(err) = tw_global::run(global_cfg) {
        log_error!("global run failed: {err}");
        std::process::exit(1);
    }
    log_info!("global shutdown");
}
