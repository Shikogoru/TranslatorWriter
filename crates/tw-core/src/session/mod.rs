mod commit;
mod edit;
mod history;

use crate::candidate::CandidateSet;
use crate::command::Command;
use crate::document::Document;
use crate::effect::{CandidatesView, Effect, Epoch, StatusMessage, TranslationRequest};
use crate::event::KeyEvent;
use crate::keymap::{keymap, BarOpen, Mode};
use crate::language::{Language, LanguagePair};
use crate::ports::TranslateError;
use crate::settings::Settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Idle,
    Composing,
    Pending,
    Ready,
}

#[derive(Debug, Clone)]
pub struct Session {
    document: Document,
    state: SessionState,
    mode: Mode,
    epoch: Epoch,
    settings: Settings,
    candidates: Option<CandidateSet>,
    stale: bool,
    anchor: usize,
}

impl Session {
    pub fn new(settings: Settings) -> Self {
        Self {
            document: Document::new(),
            state: SessionState::Idle,
            mode: Mode::Translate,
            epoch: Epoch(0),
            settings,
            candidates: None,
            stale: false,
            anchor: 0,
        }
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    pub fn state(&self) -> SessionState {
        self.state
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn bar(&self) -> Option<CandidatesView> {
        self.candidates.as_ref().map(|cs| CandidatesView {
            items: cs.items.clone(),
            highlight: cs.highlight,
            stale: self.stale,
        })
    }

    pub fn epoch(&self) -> Epoch {
        self.epoch
    }

    pub fn pair(&self) -> LanguagePair {
        self.settings.pair
    }

    pub fn set_pair(&mut self, pair: LanguagePair) -> Vec<Effect> {
        self.settings.pair = LanguagePair::new(pair.source, pair.target);
        let mut effects = Vec::new();
        self.reset_pending_and_bar(&mut effects, false, true);
        effects
    }

    pub fn set_target_language(&mut self, target: Language) -> Vec<Effect> {
        let swapped = self.settings.pair.set_target(target);
        let mut effects = Vec::new();
        self.reset_pending_and_bar(&mut effects, true, true);
        if swapped {
            effects.push(Effect::Status(StatusMessage::PairSwapped));
        }
        effects
    }

    pub fn swap_languages(&mut self) -> Vec<Effect> {
        self.settings.pair.swap();
        let mut effects = Vec::new();
        self.reset_pending_and_bar(&mut effects, true, true);
        effects.push(Effect::Status(StatusMessage::PairSwapped));
        effects
    }

    pub fn on_deadline(&mut self, epoch: Epoch) -> Vec<Effect> {
        if self.mode != Mode::Translate
            || self.state != SessionState::Composing
            || epoch != self.epoch
        {
            return Vec::new();
        }
        let text = self
            .segment_range()
            .and_then(|r| self.document.text().get(r.start..r.end))
            .map(str::to_string);
        let Some(text) = text else {
            self.state = SessionState::Idle;
            self.document.set_preedit(None);
            if self.candidates.take().is_some() {
                self.stale = false;
                return vec![Effect::HideCandidates];
            }
            return Vec::new();
        };

        self.state = SessionState::Pending;
        vec![
            Effect::Translate(TranslationRequest {
                epoch: self.epoch,
                text,
                pair: self.settings.pair,
                detect_source: false,
            }),
            Effect::Status(StatusMessage::Translating),
        ]
    }

    pub fn on_translation(
        &mut self,
        epoch: Epoch,
        result: Result<CandidateSet, TranslateError>,
    ) -> Vec<Effect> {
        // Chỉ nhận kết quả khớp đúng epoch hiện hành (R23).
        if epoch != self.epoch || self.state != SessionState::Pending {
            return Vec::new();
        }
        match result {
            Ok(mut set) => {
                if set.is_empty() {
                    self.state = SessionState::Idle;
                    self.stale = false;
                    if self.candidates.take().is_some() {
                        return vec![Effect::HideCandidates];
                    }
                    return Vec::new();
                }
                set.highlight = 0;
                self.stale = false;
                let view = CandidatesView {
                    items: set.items.clone(),
                    highlight: 0,
                    stale: false,
                };
                self.candidates = Some(set);
                self.state = SessionState::Ready;
                vec![Effect::ShowCandidates(view)]
            }
            Err(err) => {
                let mut effects = Vec::new();
                if err == TranslateError::Unsupported && self.candidates.take().is_some() {
                    self.stale = false;
                    effects.push(Effect::HideCandidates);
                }
                self.state = if self.candidates.is_some() {
                    SessionState::Ready
                } else {
                    SessionState::Idle
                };
                effects.push(Effect::Status(StatusMessage::Error(err)));
                effects
            }
        }
    }

    pub fn on_key(&mut self, ev: KeyEvent) -> Vec<Effect> {
        let bar_open = if self.candidates.is_some() {
            BarOpen::Yes
        } else {
            BarOpen::No
        };
        let Some(cmd) = keymap(ev, self.mode, bar_open) else {
            return Vec::new();
        };
        self.apply_command(cmd)
    }

    pub fn apply_command(&mut self, cmd: Command) -> Vec<Effect> {
        match cmd {
            Command::InsertChar(ch) => self.on_char(ch),
            Command::InsertTab => self.insert_boundary_str("\t"),
            Command::Newline => self.insert_boundary_str("\n"),
            Command::Backspace => self.backspace(),
            Command::Delete => self.delete(),
            Command::Undo => self.apply_history(true),
            Command::Redo => self.apply_history(false),
            Command::MoveLeft => self.move_left(),
            Command::MoveRight => self.move_right(),
            Command::MoveUp => self.move_up(),
            Command::MoveDown => self.move_down(),
            Command::MoveHome => self.move_home(),
            Command::MoveEnd => self.move_end(),
            Command::SelectAll => self.select_all(),
            Command::Commit(index) => self.commit(index),
            Command::CommitHighlight => {
                let index = self.candidates.as_ref().map_or(0, |c| c.highlight);
                self.commit(index)
            }
            Command::NextCandidate => self.move_highlight(true),
            Command::PrevCandidate => self.move_highlight(false),
            Command::Dismiss => self.dismiss(),
            Command::ToggleMode => self.on_toggle_mode(),
        }
    }

    pub fn load_text(&mut self, text: &str) {
        self.document.load_text(text);
        self.anchor = 0;
        self.state = SessionState::Idle;
        self.candidates = None;
        self.stale = false;
        self.epoch = self.epoch.next();
        self.document.set_preedit(self.segment_range());
    }

    pub fn on_focus_lost(&mut self) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.reset_pending_and_bar(&mut effects, false, false);
        effects
    }

    pub fn on_toggle_mode(&mut self) -> Vec<Effect> {
        self.mode = match self.mode {
            Mode::Translate => Mode::Off,
            Mode::Off => Mode::Translate,
        };
        let mut effects = Vec::new();
        self.reset_pending_and_bar(&mut effects, false, false);
        effects
    }
}
