use super::*;

#[test]
fn restore_terminal_is_idempotent() {
    // Calling restore_terminal multiple times must never panic or fail.
    restore_terminal();
    restore_terminal();
}

#[test]
fn install_panic_hook_can_be_called_repeatedly() {
    install_panic_hook();
    install_panic_hook();
}

#[test]
fn poll_action_without_tty_fails_gracefully_or_ticks() {
    // When stdin is not a terminal (e.g. nextest process isolation or headless CI),
    // poll_action returns an io::Error or Tick rather than hanging or panicking.
    let result = poll_action(Duration::from_millis(0), InputMode::Normal);
    match result {
        Ok(action) => {
            assert!(matches!(
                action,
                Action::Tick | Action::None | Action::Resize(..)
            ));
        }
        Err(err) => {
            // Crossterm returns an I/O error when run in a non-TTY runner.
            assert!(!err.to_string().is_empty());
        }
    }
}
