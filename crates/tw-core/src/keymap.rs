use crate::command::Command;
use crate::event::{KeyCode, KeyEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    Translate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarOpen {
    No,
    Yes,
}

pub fn keymap(ev: KeyEvent, mode: Mode, bar_open: BarOpen) -> Option<Command> {
    if ev.ctrl {
        if ev.alt {
            return None;
        }
        if ev.ch == Some(' ') {
            return Some(Command::ToggleMode);
        }
        if !ev.shift && matches!(ev.ch, Some('a' | 'A')) {
            return Some(Command::SelectAll);
        }
        if !ev.shift && matches!(ev.ch, Some('z' | 'Z')) {
            return Some(Command::Undo);
        }
        if !ev.shift && matches!(ev.ch, Some('y' | 'Y')) {
            return Some(Command::Redo);
        }
        if ev.shift && matches!(ev.ch, Some('z' | 'Z')) {
            return Some(Command::Redo);
        }
        return None;
    }

    if mode == Mode::Translate && bar_open == BarOpen::Yes {
        if ev.alt {
            return match ev.code {
                KeyCode::Digit(n) if (1..=9).contains(&n) => {
                    Some(Command::Commit(usize::from(n - 1)))
                }
                _ => None,
            };
        }
        match ev.code {
            KeyCode::Tab => return Some(Command::Commit(0)),
            KeyCode::Enter => return Some(Command::CommitHighlight),
            KeyCode::Esc => return Some(Command::Dismiss),
            KeyCode::Up => return Some(Command::PrevCandidate),
            KeyCode::Down => return Some(Command::NextCandidate),
            _ => {}
        }
    }

    if ev.alt {
        return None;
    }

    match ev.code {
        KeyCode::Tab => Some(Command::InsertTab),
        KeyCode::Enter => Some(Command::Newline),
        KeyCode::Backspace => Some(Command::Backspace),
        KeyCode::Delete => Some(Command::Delete),
        KeyCode::Left => Some(Command::MoveLeft),
        KeyCode::Right => Some(Command::MoveRight),
        KeyCode::Up => Some(Command::MoveUp),
        KeyCode::Down => Some(Command::MoveDown),
        KeyCode::Home => Some(Command::MoveHome),
        KeyCode::End => Some(Command::MoveEnd),
        KeyCode::Char => ev.ch.filter(|c| !c.is_control()).map(Command::InsertChar),
        KeyCode::Digit(n) if n <= 9 => {
            let fallback = char::from(b'0' + n);
            Some(Command::InsertChar(ev.ch.unwrap_or(fallback)))
        }
        _ => None,
    }
}
