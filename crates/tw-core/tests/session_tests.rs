use tw_core::{
    Candidate, CandidateSet, CandidatesView, Effect, Epoch, KeyCode, KeyEvent, Language,
    LanguagePair, Mode, Origin, Range, Session, SessionState, Settings, StatusMessage,
    TranslationRequest, DEFAULT_DEBOUNCE_MS,
};

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent {
        ch: None,
        code,
        ctrl: false,
        alt: false,
        shift: false,
    }
}

fn ctrl_char(ch: char) -> KeyEvent {
    KeyEvent {
        ch: Some(ch),
        code: KeyCode::Char,
        ctrl: true,
        alt: false,
        shift: false,
    }
}

fn alt_digit(digit: u8) -> KeyEvent {
    KeyEvent {
        ch: None,
        code: KeyCode::Digit(digit),
        ctrl: false,
        alt: true,
        shift: false,
    }
}

fn type_text(session: &mut Session, text: &str) -> Vec<Effect> {
    let mut last = Vec::new();
    for ch in text.chars() {
        last = session.on_char(ch);
    }
    last
}

fn sample_candidates() -> CandidateSet {
    CandidateSet::new(vec![
        Candidate {
            text: "你好".to_string(),
            origin: Origin::Primary,
        },
        Candidate {
            text: "您好".to_string(),
            origin: Origin::Alternative,
        },
        Candidate {
            text: "喂".to_string(),
            origin: Origin::Alternative,
        },
    ])
}

fn open_bar(session: &mut Session, text: &str) {
    type_text(session, text);
    let ep = session.epoch();
    session.on_deadline(ep);
    session.on_translation(ep, Ok(sample_candidates()));
}

#[test]
fn idle_char_starts_composing() {
    let mut session = Session::new(Settings::default());
    assert_eq!(session.state(), SessionState::Idle);
    assert_eq!(session.mode(), Mode::Translate);
    assert_eq!(session.epoch(), Epoch(0));
    assert!(session.bar().is_none());

    let effects = session.on_char('a');
    assert_eq!(session.state(), SessionState::Composing);
    assert_eq!(session.document().text(), "a");
    assert_eq!(session.document().caret(), 1);
    assert_eq!(
        session.document().preedit(),
        Some(Range { start: 0, end: 1 })
    );
    assert_eq!(session.epoch(), Epoch(1));
    assert_eq!(
        effects,
        vec![
            Effect::Redraw { caret_moved: true },
            Effect::ScrollCaretIntoView,
            Effect::Deadline {
                epoch: Epoch(1),
                after_ms: DEFAULT_DEBOUNCE_MS,
            },
        ]
    );
}

#[test]
fn deadline_emits_translate_once() {
    let mut session = Session::new(Settings::default());
    type_text(&mut session, "Xin chào");
    let ep = session.epoch();

    assert!(session.on_deadline(Epoch(999)).is_empty());

    let effects = session.on_deadline(ep);
    assert_eq!(session.state(), SessionState::Pending);
    assert_eq!(
        effects,
        vec![
            Effect::Translate(TranslationRequest {
                epoch: ep,
                text: "Xin chào".to_string(),
                pair: session.settings().pair,
                detect_source: false,
            }),
            Effect::Status(StatusMessage::Translating),
        ]
    );
    assert!(session.on_deadline(ep).is_empty());
}

#[test]
fn stale_result_ignored() {
    let mut session = Session::new(Settings::default());
    type_text(&mut session, "Xin");
    let ep1 = session.epoch();
    session.on_deadline(ep1);

    type_text(&mut session, " c");
    let ep2 = session.epoch();
    assert_ne!(ep1, ep2);

    assert!(session
        .on_translation(ep1, Ok(sample_candidates()))
        .is_empty());
    assert!(session.bar().is_none());
    assert_eq!(session.state(), SessionState::Composing);

    session.on_deadline(ep2);
    assert!(session
        .on_translation(ep1, Ok(sample_candidates()))
        .is_empty());
    assert!(session.bar().is_none());
    assert_eq!(session.state(), SessionState::Pending);
}

#[test]
fn translation_shows_candidates() {
    let mut session = Session::new(Settings::default());
    type_text(&mut session, "Xin chào");
    let ep = session.epoch();
    session.on_deadline(ep);

    let set = sample_candidates();
    let expected = CandidatesView {
        items: set.items.clone(),
        highlight: 0,
        stale: false,
    };
    let effects = session.on_translation(ep, Ok(set));
    assert_eq!(session.state(), SessionState::Ready);
    assert_eq!(effects, vec![Effect::ShowCandidates(expected.clone())]);
    assert_eq!(session.bar(), Some(expected));
}

#[test]
fn tab_commits_first() {
    let mut session = Session::new(Settings::default());
    open_bar(&mut session, "Xin chào");

    let effects = session.on_key(key(KeyCode::Tab));
    assert_eq!(session.document().text(), "你好");
    assert_eq!(session.document().caret(), "你好".len());
    assert!(session.document().preedit().is_none());
    assert_eq!(session.state(), SessionState::Idle);
    assert!(session.bar().is_none());
    assert_eq!(
        effects,
        vec![
            Effect::Redraw { caret_moved: true },
            Effect::ScrollCaretIntoView,
            Effect::HideCandidates,
        ]
    );
}

#[test]
fn tab_when_closed_inserts_tab() {
    let mut session = Session::new(Settings::default());
    session.on_key(key(KeyCode::Tab));
    assert_eq!(session.document().text(), "\t");
    assert_eq!(session.document().caret(), 1);
    assert_eq!(session.state(), SessionState::Idle);
    assert!(session.bar().is_none());

    type_text(&mut session, "abc");
    assert_eq!(session.state(), SessionState::Composing);
    session.on_key(key(KeyCode::Tab));
    assert_eq!(session.document().text(), "\tabc\t");
    assert!(session.document().preedit().is_none());
    assert_eq!(session.state(), SessionState::Idle);
}

#[test]
fn undo_restores_source() {
    let mut session = Session::new(Settings::default());
    open_bar(&mut session, "Xin chào");
    session.on_key(key(KeyCode::Tab));
    assert_eq!(session.document().text(), "你好");

    session.on_key(ctrl_char('z'));
    assert_eq!(session.document().text(), "Xin chào");
    assert_eq!(session.document().caret(), "Xin chào".len());
    assert_eq!(session.state(), SessionState::Idle);
    assert!(session.bar().is_none());

    session.on_key(ctrl_char('y'));
    assert_eq!(session.document().text(), "你好");
    assert_eq!(session.document().caret(), "你好".len());
    assert!(session.bar().is_none());
}

#[test]
fn esc_keeps_text() {
    let mut session = Session::new(Settings::default());
    open_bar(&mut session, "Xin chào");

    let effects = session.on_key(key(KeyCode::Esc));
    assert_eq!(session.document().text(), "Xin chào");
    assert_eq!(session.state(), SessionState::Idle);
    assert!(session.document().preedit().is_none());
    assert!(session.bar().is_none());
    assert_eq!(effects, vec![Effect::HideCandidates]);
    assert!(session.on_deadline(session.epoch()).is_empty());
}

#[test]
fn empty_preedit_no_request() {
    let mut session = Session::new(Settings::default());
    assert!(session.on_deadline(session.epoch()).is_empty());

    for ch in "   ".chars() {
        let effects = session.on_char(ch);
        assert!(!effects.iter().any(|e| matches!(e, Effect::Deadline { .. })));
    }
    assert_eq!(session.state(), SessionState::Idle);
    assert!(session.document().preedit().is_none());
    assert!(session.bar().is_none());
    assert!(session.on_deadline(session.epoch()).is_empty());
}

#[test]
fn trailing_space_preserved() {
    let mut session = Session::new(Settings::default());
    type_text(&mut session, "Xin chào  ");
    let ep = session.epoch();
    let effects = session.on_deadline(ep);
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Translate(req) if req.text == "Xin chào" && req.epoch == ep
    )));

    session.on_translation(ep, Ok(sample_candidates()));
    session.on_key(key(KeyCode::Tab));
    assert_eq!(session.document().text(), "你好  ");
    assert_eq!(session.document().caret(), "你好".len());
}

#[test]
fn preedit_over_400_narrows() {
    let mut session = Session::new(Settings::default());
    let first = format!("{}. ", "a".repeat(250));
    let second = "b".repeat(180);
    type_text(&mut session, &first);
    type_text(&mut session, &second);

    let expected_range = Range {
        start: first.len(),
        end: first.len() + second.len(),
    };
    assert_eq!(session.document().preedit(), Some(expected_range));

    let ep = session.epoch();
    let effects = session.on_deadline(ep);
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Translate(req) if req.text == second && req.epoch == ep
    )));
}

#[test]
fn caret_move_reanchors_to_sentence() {
    let mut session = Session::new(Settings::default());
    open_bar(&mut session, "Xin chào");

    let effects = session.on_key(key(KeyCode::Left));
    assert_eq!(session.state(), SessionState::Composing);
    assert_eq!(
        session.document().preedit(),
        Some(Range {
            start: 0,
            end: session.document().caret(),
        })
    );
    assert!(session.bar().is_none());
    assert!(effects.contains(&Effect::HideCandidates));
    assert!(effects.contains(&Effect::Redraw { caret_moved: true }));
    assert!(effects.contains(&Effect::Deadline {
        epoch: session.epoch(),
        after_ms: DEFAULT_DEBOUNCE_MS,
    }));

    let pending_ep = session.epoch();
    session.on_deadline(pending_ep);
    let cancel_effects = session.on_caret_move(0);
    assert_eq!(session.state(), SessionState::Idle);
    assert!(session.document().preedit().is_none());
    assert!(cancel_effects.contains(&Effect::Cancel(pending_ep)));
}

#[test]
fn typing_while_pending_cancels() {
    let mut session = Session::new(Settings::default());
    type_text(&mut session, "Xin");
    let ep1 = session.epoch();
    session.on_deadline(ep1);
    assert_eq!(session.state(), SessionState::Pending);

    let effects = session.on_char('h');
    let ep2 = session.epoch();
    assert_ne!(ep1, ep2);
    assert_eq!(session.state(), SessionState::Composing);
    assert!(effects.contains(&Effect::Cancel(ep1)));
    assert!(effects.contains(&Effect::Deadline {
        epoch: ep2,
        after_ms: DEFAULT_DEBOUNCE_MS,
    }));
}

#[test]
fn alt_digit_commits_nth() {
    let mut session = Session::new(Settings::default());
    open_bar(&mut session, "Xin chào");

    session.on_key(alt_digit(2));
    assert_eq!(session.document().text(), "您好");
    assert_eq!(session.document().caret(), "您好".len());
    assert_eq!(session.state(), SessionState::Idle);
    assert!(session.bar().is_none());
}

#[test]
fn arrows_move_highlight_without_commit() {
    let mut session = Session::new(Settings::default());
    open_bar(&mut session, "Xin chào");
    let caret_before = session.document().caret();

    let effects = session.on_key(key(KeyCode::Down));
    assert_eq!(session.document().text(), "Xin chào");
    assert_eq!(session.document().caret(), caret_before);
    assert_eq!(session.state(), SessionState::Ready);
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::ShowCandidates(view) if view.highlight == 1
    )));

    session.on_key(key(KeyCode::Down));
    assert_eq!(session.bar().map(|b| b.highlight), Some(2));
    assert!(session.on_key(key(KeyCode::Down)).is_empty());

    session.on_key(key(KeyCode::Up));
    assert_eq!(session.bar().map(|b| b.highlight), Some(1));

    session.on_key(key(KeyCode::Enter));
    assert_eq!(session.document().text(), "您好");
    assert_eq!(session.state(), SessionState::Idle);
    assert!(session.bar().is_none());
}

#[test]
fn pair_rejects_same_language() {
    let invalid = LanguagePair {
        source: Language::Vi,
        target: Language::Vi,
    };
    assert!(!invalid.is_valid());

    let flipped_vi = LanguagePair::new(Language::Vi, Language::Vi);
    assert!(flipped_vi.is_valid());
    assert_ne!(flipped_vi.source, flipped_vi.target);

    let flipped_zh = LanguagePair::new(Language::Zh, Language::Zh);
    assert!(flipped_zh.is_valid());
    assert_ne!(flipped_zh.source, flipped_zh.target);

    let mut pair = LanguagePair::new(Language::Vi, Language::En);
    assert!(pair.set_target(Language::Vi));
    assert_eq!(pair.source, Language::En);
    assert_eq!(pair.target, Language::Vi);

    let mut session = Session::new(Settings::default());
    let effects = session.set_target_language(Language::Vi);
    assert_eq!(session.settings().pair.source, Language::Zh);
    assert_eq!(session.settings().pair.target, Language::Vi);
    assert!(effects.contains(&Effect::Status(StatusMessage::PairSwapped)));
}

#[test]
fn edit_mid_sentence_tab_commits_sentence_prefix() {
    let mut session = Session::new(Settings::default());
    type_text(&mut session, "Tôi học lập trình");
    for _ in 0..5 {
        session.on_key(key(KeyCode::Left));
    }
    session.on_char('X');

    let caret = session.document().caret();
    assert_eq!(
        session.document().preedit(),
        Some(Range {
            start: 0,
            end: caret,
        })
    );

    let ep = session.epoch();
    let dl_effects = session.on_deadline(ep);
    assert!(dl_effects.iter().any(|e| matches!(
        e,
        Effect::Translate(req) if req.text == "Tôi học lập X"
    )));
    session.on_translation(
        ep,
        Ok(CandidateSet::new(vec![Candidate {
            text: "我学习X".to_string(),
            origin: Origin::Primary,
        }])),
    );

    session.on_key(key(KeyCode::Tab));
    assert_eq!(session.document().text(), "我学习Xtrình");
    assert!(session.document().preedit().is_none());
    assert!(session.bar().is_none());
}

#[test]
fn commit_starts_new_segment() {
    let mut session = Session::new(Settings::default());
    open_bar(&mut session, "Xin chào");
    session.on_key(key(KeyCode::Tab));
    assert_eq!(session.document().text(), "你好");
    assert!(session.document().preedit().is_none());

    type_text(&mut session, " bạn khỏe");
    let pre = session.document().preedit().expect("expected new preedit");
    assert_eq!(pre.start, "你好 ".len());
    assert_eq!(pre.end, "你好 bạn khỏe".len());

    let ep = session.epoch();
    let dl = session.on_deadline(ep);
    assert!(dl.iter().any(|e| matches!(
        e,
        Effect::Translate(req) if req.text == "bạn khỏe"
    )));
    session.on_translation(
        ep,
        Ok(CandidateSet::new(vec![Candidate {
            text: "你好吗".to_string(),
            origin: Origin::Primary,
        }])),
    );
    session.on_key(key(KeyCode::Tab));
    assert_eq!(session.document().text(), "你好 你好吗");
}

#[test]
fn caret_move_hides_bar_then_requests() {
    let mut session = Session::new(Settings::default());
    open_bar(&mut session, "Xin chào bạn");
    assert!(session.bar().is_some());

    let effects = session.on_key(key(KeyCode::Left));
    assert!(effects.contains(&Effect::HideCandidates));
    assert!(effects.iter().any(|e| matches!(e, Effect::Deadline { .. })));
    assert!(session.bar().is_none());
    assert_eq!(session.state(), SessionState::Composing);

    session.on_key(key(KeyCode::Tab));
    assert_eq!(session.document().text(), "Xin chào bạ\tn");

    let pending_ep = session.epoch();
    type_text(&mut session, "x");
    let ep2 = session.epoch();
    session.on_deadline(ep2);
    let move_effects = session.on_caret_move(3);
    assert!(move_effects.contains(&Effect::Cancel(ep2)));
    assert!(move_effects
        .iter()
        .any(|e| matches!(e, Effect::Deadline { epoch, .. } if *epoch != pending_ep)));
}

#[test]
fn tab_after_period_commits_just_ended_sentence() {
    let mut session = Session::new(Settings::default());
    type_text(&mut session, "Xin chào.");
    assert_eq!(session.state(), SessionState::Composing);
    assert_eq!(
        session.document().preedit(),
        Some(Range {
            start: 0,
            end: "Xin chào".len(),
        })
    );

    let ep = session.epoch();
    let dl = session.on_deadline(ep);
    assert!(dl.iter().any(|e| matches!(
        e,
        Effect::Translate(req) if req.text == "Xin chào" && req.epoch == ep
    )));

    session.on_translation(ep, Ok(sample_candidates()));
    assert!(session.bar().is_some());

    session.on_key(key(KeyCode::Tab));
    assert_eq!(session.document().text(), "你好.");
    assert!(session.bar().is_none());
    assert!(session.document().preedit().is_none());
    assert_eq!(session.state(), SessionState::Idle);

    let mut dots = Session::new(Settings::default());
    type_text(&mut dots, "...");
    assert!(dots.document().preedit().is_none());
    assert_eq!(dots.state(), SessionState::Idle);
}

#[test]
fn tab_after_period_keeps_punctuation_and_caret() {
    let mut session = Session::new(Settings::default());
    open_bar(&mut session, "Xin chào.");
    session.on_key(key(KeyCode::Tab));
    assert_eq!(session.document().text(), "你好.");
    assert_eq!(session.document().caret(), "你好.".len());

    session.on_char(' ');
    assert!(session.document().preedit().is_none());

    let mut undo_check = Session::new(Settings::default());
    open_bar(&mut undo_check, "Xin chào.");
    undo_check.on_key(key(KeyCode::Tab));
    undo_check.on_key(ctrl_char('z'));
    assert_eq!(undo_check.document().text(), "Xin chào.");
    assert!(undo_check.bar().is_none());

    let mut multi = Session::new(Settings::default());
    open_bar(&mut multi, "Xin chào?! ");
    multi.on_key(key(KeyCode::Tab));
    assert_eq!(multi.document().text(), "你好?! ");
    assert_eq!(multi.document().caret(), "你好?! ".len());
}
