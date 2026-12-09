#![windows_subsystem = "windows"]

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};

use tw_app::autosave;
use tw_app::config::{self, parse_hotkey, AppConfig};
use tw_app::logging;
use tw_app::{log_error, log_info, log_warn};
use tw_core::{CandidateSet, Epoch, LanguagePair, TranslateError, TranslationRequest};
use tw_provider::{
    BingTranslator, CachedTranslator, FallbackTranslator, GoogleTranslator, TranslationResult,
    Worker,
};
use tw_ui_win::{AppHooks, RunConfig, TranslationWorker};

struct ProviderWorker {
    tx: Option<Sender<TranslationRequest>>,
    rx: Receiver<TranslationResult>,
}

impl TranslationWorker for ProviderWorker {
    fn send(&mut self, req: TranslationRequest) -> bool {
        self.tx
            .as_ref()
            .is_some_and(|sender| sender.send(req).is_ok())
    }

    fn try_recv(&mut self) -> Result<(Epoch, Result<CandidateSet, TranslateError>), TryRecvError> {
        self.rx.try_recv().map(|item| (item.epoch, item.result))
    }
}

impl Drop for ProviderWorker {
    fn drop(&mut self) {
        // Thả tx để worker thread tự thoát khi rỗi; không join trên UI thread.
        drop(self.tx.take());
    }
}

struct GuiHooks {
    cfg: AppConfig,
    cfg_path: Option<PathBuf>,
}

impl GuiHooks {
    fn save_config(&self) {
        if let Some(path) = &self.cfg_path {
            if let Err(err) = config::save(path, &self.cfg) {
                log_warn!("config save failed: {err}");
            }
        }
    }
}

impl AppHooks for GuiHooks {
    fn on_pair_change(&mut self, pair: LanguagePair) {
        self.cfg.source = pair.source;
        self.cfg.target = pair.target;
        self.save_config();
        log_info!(
            "pair changed: {}->{}",
            pair.source.google_code(),
            pair.target.google_code()
        );
    }

    fn on_file_change(&mut self, old_path: Option<&Path>, new_path: &Path) {
        if let Some(sidecar) = autosave::default_sidecar_path(old_path) {
            autosave::delete_sidecar(&sidecar);
        }
        if let Some(sidecar) = autosave::default_sidecar_path(Some(new_path)) {
            autosave::delete_sidecar(&sidecar);
        }
        self.cfg.last_file = Some(new_path.to_path_buf());
        self.save_config();
        log_info!("file changed");
    }

    fn on_autosave(&mut self, path: Option<&Path>, text: &str) {
        let Some(sidecar) = autosave::default_sidecar_path(path) else {
            return;
        };
        match autosave::atomic_write(&sidecar, text) {
            Ok(()) => log_info!("autosave ok"),
            Err(err) => log_warn!("autosave failed: {err}"),
        }
    }

    fn check_recovery(&mut self, path: Option<&Path>) -> Option<String> {
        let sidecar = autosave::default_sidecar_path(path)?;
        if !autosave::should_recover(path, &sidecar) {
            return None;
        }
        log_info!("autosave recovery available");
        autosave::read_sidecar(&sidecar)
    }

    fn discard_autosave(&mut self, path: Option<&Path>) {
        if let Some(sidecar) = autosave::default_sidecar_path(path) {
            autosave::delete_sidecar(&sidecar);
            log_info!("autosave discarded");
        }
    }

    fn log_info(&mut self, msg: &str) {
        log_info!("{msg}");
    }

    fn log_warn(&mut self, msg: &str) {
        log_warn!("{msg}");
    }
}

fn parse_file_arg() -> Result<Option<PathBuf>, ()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return Ok(None);
    }
    if let [flag, path] = args.as_slice() {
        if flag == "--file" && !path.is_empty() {
            return Ok(Some(PathBuf::from(path)));
        }
    }
    Err(())
}

fn spawn_real_worker(
    fallback_enabled: bool,
) -> (Option<Box<dyn TranslationWorker>>, Option<String>) {
    match GoogleTranslator::new() {
        Ok(google) => {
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
            (Some(Box::new(ProviderWorker { tx: Some(tx), rx })), None)
        }
        Err(err) => {
            let translated = TranslateError::from(err);
            log_warn!("translator init failed: {translated}");
            (None, Some(translated.to_string()))
        }
    }
}

fn main() {
    logging::init();
    log_info!("startup");

    let Ok(arg_file) = parse_file_arg() else {
        log_error!("invalid cli arguments");
        return;
    };
    let (cfg, cfg_path, cfg_warnings) = config::load_or_create_with_warnings();
    for warn in cfg_warnings {
        log_warn!("config: {warn}");
    }

    let initial_file = arg_file.or_else(|| {
        cfg.last_file
            .as_ref()
            .filter(|path| path.is_file())
            .cloned()
    });
    let settings = cfg.to_settings();
    let font_pt = cfg.font_pt;
    let always_on_top = cfg.always_on_top;
    let hotkey = parse_hotkey(&cfg.hotkey);
    let hotkey_label = cfg.hotkey.clone();
    let (worker, startup_error) = spawn_real_worker(cfg.fallback_enabled);

    let run_cfg = RunConfig {
        initial_file,
        settings,
        font_pt,
        always_on_top,
        hotkey,
        hotkey_label,
        worker,
        startup_error,
        hooks: Some(Box::new(GuiHooks { cfg, cfg_path })),
    };

    if let Err(err) = tw_ui_win::run(run_cfg) {
        log_error!("ui run failed: {err}");
        std::process::exit(1);
    }
    log_info!("shutdown");
}
