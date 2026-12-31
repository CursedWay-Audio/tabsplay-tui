//! Terminal setup, teardown, panic recovery, and event polling.
//!
//! Ensures the terminal is safely restored to canonical state on all exit paths,
//! including panics.

use std::io::{self, Stdout, stdout};
use std::panic::{self, PanicHookInfo};
use std::sync::Once;
use std::time::Duration;

use crossterm::cursor::{Hide, Show};
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::action::{Action, InputMode};

static PANIC_HOOK_SET: Once = Once::new();

/// Restores the terminal to canonical state (leaves alternate screen, disables raw mode, shows cursor).
///
/// Safe to call multiple times.
pub fn restore_terminal() {
    let _ = disable_raw_mode();
    let _ = execute!(stdout(), LeaveAlternateScreen, Show);
}

/// Installs a panic hook that restores the terminal before printing the panic backtrace.
pub fn install_panic_hook() {
    PANIC_HOOK_SET.call_once(|| {
        let default_hook = panic::take_hook();
        panic::set_hook(Box::new(move |info: &PanicHookInfo<'_>| {
            restore_terminal();
            default_hook(info);
        }));
    });
}

/// RAII guard that manages raw mode and alternate screen state.
#[derive(Debug)]
pub struct TerminalGuard {
    _private: (),
}

impl TerminalGuard {
    /// Initializes raw mode, alternate screen, and panic recovery hook.
    pub fn init() -> io::Result<Self> {
        install_panic_hook();
        enable_raw_mode()?;
        let mut out = stdout();
        execute!(out, EnterAlternateScreen, Hide)?;
        Ok(Self { _private: () })
    }

    /// Creates a Ratatui terminal using standard output.
    pub fn create_terminal(&self) -> io::Result<Terminal<CrosstermBackend<Stdout>>> {
        Terminal::new(CrosstermBackend::new(stdout()))
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        restore_terminal();
    }
}

/// Polls for the next terminal event or tick within `timeout`, mapping keys
/// with the key map for `mode`.
pub fn poll_action(timeout: Duration, mode: InputMode) -> io::Result<Action> {
    if event::poll(timeout)? {
        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => Ok(Action::from_key(key, mode)),
            Event::Resize(cols, rows) => Ok(Action::Resize(cols, rows)),
            _ => Ok(Action::None),
        }
    } else {
        Ok(Action::Tick)
    }
}

#[cfg(test)]
#[path = "terminal_test.rs"]
mod tests;
