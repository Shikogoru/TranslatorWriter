use tw_core::{
    Candidate, CandidateSet, Command, Effect, KeyCode, KeyEvent, Origin, Session, Settings,
};

fn key(code: KeyCode, ch: Option<char>) -> KeyEvent {
    KeyEvent {
        ch,
        code,
        ctrl: false,
        alt: false,
        shift: false,
    }
}

fn open_bar_with_items(session: &mut Session) {
    for ch in ['h', 'a', 'y'] {
        session.on_char(ch);
    }
    let effects = session.on_deadline(session.epoch());
    let req = effects
        .into_iter()
        .find_map(|e| match e {
            Effect::Translate(r) => Some(r),
            _ => None,
        })
        .expect("expected translate request after deadline");
    let cs = CandidateSet::new(vec![
        Candidate {
            text: "好".to_string(),
            origin: Origin::Primary,
        },
        Candidate {
            text: "有趣".to_string(),
            origin: Origin::Alternative,
        },
    ]);
    session.on_translation(req.epoch, Ok(cs));
}

#[test]
fn apply_commit_matches_key_commit() {
    let mut s_key = Session::new(Settings::default());
    let mut s_cmd = Session::new(Settings::default());
    open_bar_with_items(&mut s_key);
    open_bar_with_items(&mut s_cmd);

    let key_effects = s_key.on_key(KeyEvent {
        alt: true,
        ..key(KeyCode::Digit(2), Some('2'))
    });
    let cmd_effects = s_cmd.apply_command(Command::Commit(1));

    assert_eq!(s_key.document().text(), "有趣");
    assert_eq!(s_cmd.document().text(), s_key.document().text());
    assert_eq!(s_cmd.state(), s_key.state());
    assert!(s_cmd.bar().is_none());
    assert_eq!(cmd_effects, key_effects);
}

#[test]
fn apply_dismiss_hides_bar() {
    let mut session = Session::new(Settings::default());
    open_bar_with_items(&mut session);
    assert!(session.bar().is_some());

    let effects = session.apply_command(Command::Dismiss);

    assert!(session.bar().is_none());
    assert_eq!(session.document().text(), "hay");
    assert!(effects.contains(&Effect::HideCandidates));
}
