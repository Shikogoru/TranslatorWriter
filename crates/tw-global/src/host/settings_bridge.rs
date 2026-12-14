use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use tw_core::{CandidateSet, Language, TranslateError};
use tw_provider::{CachedTranslator, GoogleTranslator, Worker};

use super::HostState;
use crate::emit_log;
use crate::ffi::{register_hotkey, unregister_hotkey, Handle};
use crate::rate_gate::NOTICE_COOLDOWN_SECS;
use crate::settings::{self, validate_settings, SettingsSnapshot};
use crate::{WorkerChannels, WorkerFactory};

pub(super) fn format_hotkey(mods: u32, vk: u32) -> String {
    let mut parts: Vec<String> = [
        (0x0002, "Ctrl"),
        (0x0001, "Alt"),
        (0x0004, "Shift"),
        (0x0008, "Win"),
    ]
    .iter()
    .filter(|&&(flag, _)| (mods & flag) != 0)
    .map(|&(_, name)| name.to_string())
    .collect();
    let key = match vk {
        0x20 => "Space".to_string(),
        0x70..=0x7B => format!("F{}", vk - 0x70 + 1),
        b if (0x30..=0x39).contains(&b) || (0x41..=0x5A).contains(&b) => {
            char::from(b as u8).to_string()
        }
        other => format!("0x{other:02X}"),
    };
    parts.push(key);
    parts.join("+")
}

pub(super) fn register_optional_hotkey(
    hwnd: Handle,
    id: i32,
    combo: (u32, u32),
    label: &str,
    log: Option<fn(&str)>,
) -> bool {
    let ok = register_hotkey(hwnd, id, combo.0, combo.1).is_ok();
    emit_log(
        log,
        &format!(
            "global {label} registered={ok} combo={}",
            format_hotkey(combo.0, combo.1)
        ),
    );
    ok
}

pub(super) fn unregister_all(hwnd: Handle, hotkeys: &[(i32, bool)]) {
    for &(id, ok) in hotkeys {
        if ok {
            unregister_hotkey(hwnd, id);
        }
    }
}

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
    pub(super) fn accept_worker_result(
        &mut self,
        result: &Result<CandidateSet, TranslateError>,
    ) -> bool {
        let now = Instant::now();
        match result {
            Ok(_) => {
                self.rate_gate.on_success();
                self.last_rate_notice = None;
                true
            }
            Err(TranslateError::RateLimited { retry_after_secs }) => {
                if !self.rate_gate.blocked(now) {
                    let wait = self.rate_gate.on_rate_limited(now, *retry_after_secs);
                    emit_log(self.log, &format!("rate limited wait={wait}"));
                    true
                } else {
                    emit_log(self.log, "rate limited suppressed");
                    false
                }
            }
            Err(err) => {
                emit_log(self.log, &format!("translate error: {err}"));
                true
            }
        }
    }

    pub(super) fn block_hotkey_if_rate_limited(
        &mut self,
        host: Handle,
        anchor: (i32, i32),
        now: Instant,
    ) -> bool {
        if !self.rate_gate.blocked(now) {
            return false;
        }
        emit_log(self.log, "hotkey blocked rate gate");
        let allow_notice = self.last_rate_notice.is_none_or(|prev| {
            now.saturating_duration_since(prev) > Duration::from_secs(NOTICE_COOLDOWN_SECS)
        });
        if allow_notice {
            let rem = self.rate_gate.remaining_secs(now).max(1);
            let target = self.flow.my_lang();
            self.flow.show_notice_at(
                host,
                &mut self.bar,
                target,
                anchor,
                &format!("Tạm nghỉ {rem}s"),
            );
            self.last_rate_notice = Some(now);
        }
        true
    }

    pub(super) fn settings_snapshot(&self) -> SettingsSnapshot {
        SettingsSnapshot {
            my_lang: self.flow.my_lang(),
            partner_lang: self.flow.partner_lang(),
            read_source: self.flow.read_source(),
            auto_on_select: self.auto_on_select,
            always_on_top: self.always_on_top,
            autostart: crate::autostart::is_enabled(),
            fallback_enabled: self.fallback_enabled,
            bar_font_pt: self.flow.bar_font_pt(),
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
        self.flow.set_bar_font_pt(&mut self.bar, snap.bar_font_pt);
        self.auto_on_select = snap.auto_on_select;
        self.always_on_top = snap.always_on_top;
        self.fallback_enabled = snap.fallback_enabled;
        if matches!(source, ApplySource::Dialog) && snap.autostart != self.autostart {
            match crate::autostart::set_enabled(snap.autostart) {
                Ok(()) => {
                    self.autostart = snap.autostart;
                    emit_log(self.log, &format!("autostart enabled={}", snap.autostart));
                }
                Err(code) => {
                    emit_log(self.log, &format!("autostart failed code={code}"));
                }
            }
        }
        self.sync_mouse_hook(host);
        if matches!(source, ApplySource::Dialog | ApplySource::Tray) {
            if let Some(cb) = self.persist_settings.as_ref() {
                cb(snap);
            }
        }
        let read_code = snap.read_source.map_or("auto", Language::google_code);
        let msg = format!(
            "settings applied source={} my={} partner={} read={} auto={} topmost={} autostart={} fallback={} bar_pt={}",
            source.as_str(),
            snap.my_lang.google_code(),
            snap.partner_lang.google_code(),
            read_code,
            snap.auto_on_select,
            snap.always_on_top,
            self.autostart,
            self.fallback_enabled,
            self.flow.bar_font_pt()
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
