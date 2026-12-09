use std::cell::RefCell;
use std::rc::Rc;

use tw_core::{Language, TranslateError};
use tw_provider::{CachedTranslator, GoogleTranslator, Worker};

use super::HostState;
use crate::emit_log;
use crate::ffi::Handle;
use crate::settings::{self, validate_settings, SettingsSnapshot};
use crate::{WorkerChannels, WorkerFactory};

pub(super) fn spawn_default_worker(
    factory: Option<WorkerFactory>,
) -> Result<WorkerChannels, String> {
    if let Some(spawn) = factory {
        return spawn();
    }
    let google = GoogleTranslator::new().map_err(|err| TranslateError::from(err).to_string())?;
    let (tx, rx, _handle) = Worker::spawn(CachedTranslator::new(google));
    Ok((tx, rx))
}

#[derive(Clone, Copy)]
pub(super) enum ApplySource {
    Dialog,
    Tray,
    Reload,
}

impl ApplySource {
    fn as_str(self) -> &'static str {
        match self {
            Self::Dialog => "dialog-live",
            Self::Tray => "tray",
            Self::Reload => "reload",
        }
    }
}

impl HostState {
    pub(super) fn settings_snapshot(&self) -> SettingsSnapshot {
        SettingsSnapshot {
            my_lang: self.flow.my_lang(),
            partner_lang: self.flow.partner_lang(),
            read_source: self.flow.read_source(),
            auto_on_select: self.auto_on_select,
            always_on_top: self.always_on_top,
        }
    }

    pub(super) fn apply_settings(
        &mut self,
        host: Handle,
        snap: SettingsSnapshot,
        source: ApplySource,
    ) {
        if validate_settings(&snap).is_err() {
            return;
        }
        self.flow
            .set_languages(snap.my_lang, snap.partner_lang, snap.read_source);
        self.auto_on_select = snap.auto_on_select;
        self.always_on_top = snap.always_on_top;
        self.sync_mouse_hook(host);
        if matches!(source, ApplySource::Dialog | ApplySource::Tray) {
            if let Some(cb) = self.persist_settings.as_ref() {
                cb(snap);
            }
        }
        let read_code = snap.read_source.map_or("auto", Language::google_code);
        let msg = format!(
            "settings applied source={} my={} partner={} read={} auto={} topmost={}",
            source.as_str(),
            snap.my_lang.google_code(),
            snap.partner_lang.google_code(),
            read_code,
            snap.auto_on_select,
            snap.always_on_top
        );
        emit_log(self.log, &msg);
    }

    pub(super) fn poll_reload_config(&mut self, host: Handle) {
        if let Some(snap) = self.reload.as_ref().and_then(|f| f()) {
            self.apply_settings(host, snap, ApplySource::Reload);
        }
    }
}

pub(super) fn open_settings_dialog(
    shared: &Rc<RefCell<HostState>>,
    host: Handle,
    snap: SettingsSnapshot,
    log: Option<fn(&str)>,
) {
    let shared_cb = Rc::clone(shared);
    let on_apply = Rc::new(move |new_snap| {
        if let Ok(mut st) = shared_cb.try_borrow_mut() {
            st.apply_settings(host, new_snap, ApplySource::Dialog);
        }
    });
    settings::open_dialog(host, snap, on_apply, log);
}
