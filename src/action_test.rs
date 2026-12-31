use super::*;

use crossterm::event::{KeyEventKind, KeyEventState};

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent {
        code,
        modifiers: KeyModifiers::NONE,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }
}

fn ctrl(code: KeyCode) -> KeyEvent {
    KeyEvent {
        code,
        modifiers: KeyModifiers::CONTROL,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }
}

#[test]
fn quit_keys_map_correctly() {
    assert_eq!(normal(key(KeyCode::Char('q'))), Action::Quit);
    assert_eq!(normal(key(KeyCode::Esc)), Action::Quit);
    assert_eq!(normal(ctrl(KeyCode::Char('c'))), Action::Quit);
}

#[test]
fn navigation_keys_map_correctly() {
    assert_eq!(normal(key(KeyCode::Left)), Action::MoveBar(-1));
    assert_eq!(normal(key(KeyCode::Char('h'))), Action::MoveBar(-1));
    assert_eq!(normal(key(KeyCode::Right)), Action::MoveBar(1));
    assert_eq!(normal(key(KeyCode::Char('l'))), Action::MoveBar(1));
    assert_eq!(normal(key(KeyCode::Up)), Action::MoveTrack(-1));
    assert_eq!(normal(key(KeyCode::Char('k'))), Action::MoveTrack(-1));
    assert_eq!(normal(key(KeyCode::Down)), Action::MoveTrack(1));
    assert_eq!(normal(key(KeyCode::Char('j'))), Action::MoveTrack(1));
    assert_eq!(normal(key(KeyCode::Char('['))), Action::PrevSection);
    assert_eq!(normal(key(KeyCode::Char(']'))), Action::NextSection);
}

#[test]
fn transport_and_toggle_keys_map_correctly() {
    assert_eq!(normal(key(KeyCode::Char(' '))), Action::TogglePlayback);
    assert_eq!(normal(key(KeyCode::Char('L'))), Action::ToggleLoop);
    assert_eq!(normal(key(KeyCode::Char('m'))), Action::ToggleMute);
    assert_eq!(normal(key(KeyCode::Char('s'))), Action::ToggleSolo);
    assert_eq!(normal(key(KeyCode::Char('f'))), Action::ToggleFollow);
    assert_eq!(normal(key(KeyCode::Char('?'))), Action::ToggleHelp);
}

#[test]
fn unmapped_keys_return_none() {
    assert_eq!(normal(key(KeyCode::F(1))), Action::None);
    assert_eq!(normal(key(KeyCode::Tab)), Action::None);
}

fn normal(event: KeyEvent) -> Action {
    Action::from_key(event, InputMode::Normal)
}

#[test]
fn gpcli_parity_keys_map_correctly() {
    assert_eq!(normal(key(KeyCode::Char('r'))), Action::Restart);
    assert_eq!(normal(key(KeyCode::Char('t'))), Action::ToggleTracks);
    assert_eq!(normal(key(KeyCode::Char('g'))), Action::OpenGoto);
    assert_eq!(normal(key(KeyCode::Char('7'))), Action::PromptDigit(7));
    assert_eq!(normal(key(KeyCode::Char('0'))), Action::None);
    assert_eq!(normal(key(KeyCode::PageUp)), Action::PageBar(-1));
    assert_eq!(normal(key(KeyCode::PageDown)), Action::PageBar(1));
    assert_eq!(normal(key(KeyCode::Home)), Action::JumpToBar(1));
    assert_eq!(normal(key(KeyCode::End)), Action::JumpToBar(usize::MAX));
}

#[test]
fn help_mode_only_closes_the_overlay() {
    let help = |code| Action::from_key(key(code), InputMode::Help);

    assert_eq!(help(KeyCode::Char('?')), Action::ToggleHelp);
    assert_eq!(help(KeyCode::Esc), Action::ToggleHelp);
    assert_eq!(help(KeyCode::Char('q')), Action::ToggleHelp);
    assert_eq!(
        help(KeyCode::Right),
        Action::None,
        "no navigation under help"
    );
    assert_eq!(help(KeyCode::Char(' ')), Action::None);
    assert_eq!(
        Action::from_key(ctrl(KeyCode::Char('c')), InputMode::Help),
        Action::Quit
    );
}

#[test]
fn goto_mode_collects_digits() {
    let goto = |code| Action::from_key(key(code), InputMode::Goto);

    assert_eq!(goto(KeyCode::Char('0')), Action::PromptDigit(0));
    assert_eq!(goto(KeyCode::Char('9')), Action::PromptDigit(9));
    assert_eq!(goto(KeyCode::Backspace), Action::PromptBackspace);
    assert_eq!(goto(KeyCode::Enter), Action::PromptSubmit);
    assert_eq!(goto(KeyCode::Esc), Action::PromptCancel);
    assert_eq!(
        goto(KeyCode::Char('l')),
        Action::None,
        "letters do not navigate"
    );
}
