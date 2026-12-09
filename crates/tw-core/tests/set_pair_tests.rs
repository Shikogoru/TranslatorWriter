use tw_core::{
    Candidate, CandidateSet, Effect, KeyCode, KeyEvent, Language, LanguagePair, Origin, Session,
    SessionState, Settings,
};

fn sample_set() -> CandidateSet {
    CandidateSet::new(vec![Candidate {
        text: "你好".to_string(),
        origin: Origin::Primary,
    }])
}

fn type_str(session: &mut Session, s: &str) {
    for ch in s.chars() {
        session.on_char(ch);
    }
}

#[test]
fn set_pair_resets_preedit_and_bar() {
    let mut session = Session::new(Settings::default());
    type_str(&mut session, "Xin chào");
    let ep_ready = session.epoch();
    session.on_deadline(ep_ready);
    session.on_translation(ep_ready, Ok(sample_set()));
    assert_eq!(session.state(), SessionState::Ready);
    assert!(session.bar().is_some());
    assert!(session.document().preedit().is_some());

    let effects = session.set_pair(LanguagePair::new(Language::Vi, Language::Ja));
    assert_eq!(
        session.pair(),
        LanguagePair {
            source: Language::Vi,
            target: Language::Ja,
        }
    );
    assert_eq!(session.state(), SessionState::Idle);
    assert!(session.bar().is_none());
    assert!(session.document().preedit().is_none());
    assert_ne!(session.epoch(), ep_ready);
    assert!(effects.contains(&Effect::HideCandidates));

    type_str(&mut session, "bạn");
    let ep_pending = session.epoch();
    session.on_deadline(ep_pending);
    assert_eq!(session.state(), SessionState::Pending);

    let pending_effects = session.set_pair(LanguagePair {
        source: Language::En,
        target: Language::En,
    });
    assert!(session.pair().is_valid());
    assert_eq!(session.state(), SessionState::Idle);
    assert!(session.document().preedit().is_none());
    assert_ne!(session.epoch(), ep_pending);
    assert!(pending_effects.contains(&Effect::Cancel(ep_pending)));
}

#[test]
fn set_pair_keeps_text() {
    let mut session = Session::new(Settings::default());
    type_str(&mut session, "Xin chào");
    let ep = session.epoch();
    session.on_deadline(ep);
    session.on_translation(ep, Ok(sample_set()));
    session.on_key(KeyEvent {
        ch: None,
        code: KeyCode::Tab,
        ctrl: false,
        alt: false,
        shift: false,
    });
    assert_eq!(session.document().text(), "你好");

    type_str(&mut session, " bạn");
    let expected_text = session.document().text().to_string();
    let expected_caret = session.document().caret();
    let ep2 = session.epoch();
    session.on_deadline(ep2);
    session.on_translation(ep2, Ok(sample_set()));

    session.set_pair(LanguagePair::new(Language::En, Language::Ko));
    assert_eq!(session.document().text(), expected_text);
    assert_eq!(session.document().caret(), expected_caret);
    assert!(session.document().preedit().is_none());
    assert!(session.bar().is_none());
}
