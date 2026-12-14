mod actions;
mod bar_bridge;
mod capture;
mod translate;

pub use actions::{resolve_action_is_replace, should_restore_after};
pub use bar_bridge::clamp_anchor;
pub use capture::{choose_auto_intent, choose_intent};
pub use translate::is_same_text;

use tw_core::{Epoch, Language, LanguagePair};

use crate::ffi;
use crate::selection::{PendingCapture, Selection};

pub(crate) const POLL_WORKER_TIMER_ID: usize = 4;
pub(crate) const POLL_CLIP_TIMER_ID: usize = 5;
pub(crate) const RESTORE_CLIP_TIMER_ID: usize = 6;
pub(crate) const HIDE_BAR_TIMER_ID: usize = 7;

pub(crate) const WORKER_POLL_MS: u32 = 30;
pub(crate) const RESTORE_CLIP_DELAY_MS: u32 = 500;
pub(crate) const BAR_AUTO_HIDE_MS: u32 = 10_000;
pub(crate) const ERROR_HIDE_MS: u32 = 4_000;
pub(crate) const AUTO_SKIP_HIDE_MS: u32 = 1_500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Read,
    Reply,
    Ask,
}

pub(crate) enum FlowState {
    Idle,
    Capturing {
        epoch: Epoch,
        pending: PendingCapture,
        intent: Intent,
        is_auto: bool,
        anchor: (i32, i32),
    },
    Translating {
        epoch: Epoch,
        selection: Selection,
        intent: Intent,
        anchor: (i32, i32),
    },
    Ready {
        selection: Selection,
        candidates: tw_core::CandidateSet,
        intent: Intent,
        anchor: (i32, i32),
    },
    ShowingError,
}

pub(crate) struct Flow {
    pub(super) state: FlowState,
    pub(super) epoch: Epoch,
    pub(super) my_lang: Language,
    pub(super) partner_lang: Language,
    pub(super) read_source: Option<Language>,
    pub(super) persist_partner: Option<Box<dyn Fn(Language)>>,
    pub(super) bar_font_pt: u32,
    pub(super) last_dpi: u32,
    pub(super) last_bar_pt: u32,
    pub(super) pending_restore: Option<Option<String>>,
    pub(super) log: Option<fn(&str)>,
}

impl Flow {
    pub(crate) fn new(
        my_lang: Language,
        partner_lang: Language,
        read_source: Option<Language>,
        persist_partner: Option<Box<dyn Fn(Language)>>,
        bar_font_pt: u32,
        log: Option<fn(&str)>,
    ) -> Self {
        Self {
            state: FlowState::Idle,
            epoch: Epoch::default(),
            my_lang,
            partner_lang,
            read_source,
            persist_partner,
            bar_font_pt,
            last_dpi: ffi::get_dpi_for_system(),
            last_bar_pt: 0,
            pending_restore: None,
            log,
        }
    }

    pub(crate) fn my_lang(&self) -> Language {
        self.my_lang
    }

    pub(crate) fn partner_lang(&self) -> Language {
        self.partner_lang
    }

    pub(crate) fn read_source(&self) -> Option<Language> {
        self.read_source
    }

    pub(crate) fn set_partner_lang(&mut self, lang: Language) {
        self.partner_lang = lang;
        if let Some(cb) = self.persist_partner.as_ref() {
            cb(lang);
        }
    }

    pub(crate) fn bar_font_pt(&self) -> u32 {
        self.bar_font_pt
    }

    pub(crate) fn set_bar_font_pt(
        &mut self,
        bar: &mut tw_ui_win::candidate_bar::CandidateBar,
        pt: u32,
    ) {
        let clamped = pt.clamp(8, 16);
        self.bar_font_pt = clamped;
        let (_, _, work, dpi) = bar_bridge::bar_geometry_for_anchor(ffi::get_cursor_pos());
        self.sync_bar_dpi(bar, dpi, work);
    }

    pub(crate) fn set_languages(
        &mut self,
        my: Language,
        partner: Language,
        read_source: Option<Language>,
    ) {
        self.my_lang = my;
        self.partner_lang = partner;
        self.read_source = read_source;
    }

    pub(crate) fn is_bar_visible(&self) -> bool {
        matches!(
            self.state,
            FlowState::Ready { .. } | FlowState::ShowingError
        )
    }

    pub(super) fn reply_pair(&self) -> LanguagePair {
        LanguagePair::new(self.my_lang, self.partner_lang)
    }

    pub(super) fn target_for_intent(&self, intent: Intent) -> Language {
        match intent {
            Intent::Read | Intent::Ask => self.my_lang,
            Intent::Reply => self.reply_pair().target,
        }
    }
}
