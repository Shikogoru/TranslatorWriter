use tw_core::{KeyCode, KeyEvent, Range, Session, Settings};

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

fn type_text(session: &mut Session, text: &str) {
    for ch in text.chars() {
        session.on_char(ch);
    }
}

#[test]
fn selection_replaced_by_typing() {
    let mut session = Session::new(Settings::default());
    type_text(&mut session, "hello world");
    session.set_selection(Some(Range { start: 6, end: 11 }));

    session.on_char('X');
    assert_eq!(session.document().text(), "hello X");
    assert_eq!(session.document().caret(), 7);
    assert_eq!(session.document().selection(), None);
    assert_eq!(
        session.document().preedit(),
        Some(Range { start: 0, end: 7 })
    );
}

#[test]
fn backspace_deletes_selection() {
    let mut session = Session::new(Settings::default());
    type_text(&mut session, "abcdef");
    session.set_selection(Some(Range { start: 1, end: 4 }));

    session.on_key(key(KeyCode::Backspace));
    assert_eq!(session.document().text(), "aef");
    assert_eq!(session.document().caret(), 1);
    assert_eq!(session.document().selection(), None);

    session.on_key(ctrl_char('z'));
    assert_eq!(session.document().text(), "abcdef");
}

#[test]
fn select_all_then_undo_restores() {
    let mut session = Session::new(Settings::default());
    type_text(&mut session, "Xin chào");

    session.on_key(ctrl_char('a'));
    assert_eq!(
        session.document().selection(),
        Some(Range {
            start: 0,
            end: "Xin chào".len(),
        })
    );

    session.on_key(key(KeyCode::Backspace));
    assert_eq!(session.document().text(), "");
    assert_eq!(session.document().caret(), 0);

    session.on_key(ctrl_char('z'));
    assert_eq!(session.document().text(), "Xin chào");
}

#[test]
fn move_up_down_keeps_column() {
    let mut session = Session::new(Settings::default());
    session.load_text("abcde\nxy\n12345");
    session.on_caret_move(3);

    session.on_key(key(KeyCode::Down));
    assert_eq!(session.document().caret(), "abcde\nxy".len());

    session.on_key(key(KeyCode::Up));
    assert_eq!(session.document().caret(), 2);

    session.on_caret_move(4);
    session.on_key(key(KeyCode::Down));
    assert_eq!(session.document().caret(), "abcde\nxy".len());
    session.on_caret_move("abcde\nxy\n123".len());
    session.on_key(key(KeyCode::Up));
    session.on_key(key(KeyCode::Up));
    assert_eq!(session.document().caret(), 2);
}

#[test]
fn move_up_at_first_line_stays() {
    let mut session = Session::new(Settings::default());
    session.load_text("first\nsecond");
    session.on_caret_move(3);

    let effects = session.on_key(key(KeyCode::Up));
    assert!(effects.is_empty());
    assert_eq!(session.document().caret(), 3);
}

#[test]
fn move_down_at_last_line_stays() {
    let mut session = Session::new(Settings::default());
    session.load_text("first\nsecond");
    let pos = "first\nsec".len();
    session.on_caret_move(pos);

    let effects = session.on_key(key(KeyCode::Down));
    assert!(effects.is_empty());
    assert_eq!(session.document().caret(), pos);
}
