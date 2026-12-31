//! tabsplay-tui entry point: argument parsing and the terminal event loop.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use clap::Parser;

mod action;
mod app;
mod navigation;
pub mod playback;
mod terminal;
mod ui;

use app::{AppState, sync};
use playback::player::PlayerRuntime;
use terminal::{TerminalGuard, poll_action};
use ui::file_picker::pick_in_terminal;
use ui::screen::{draw, layout};

/// Command-line arguments.
#[derive(Debug, Parser)]
#[command(version, about = "Fast terminal viewer and player for .gp files")]
struct Cli {
    /// Tab to open; without one a picker lists the .gp files below the cwd.
    file: Option<PathBuf>,
    /// SoundFont used for playback.
    #[arg(long)]
    soundfont: Option<PathBuf>,
}

fn run_event_loop(
    terminal: &mut ratatui::Terminal<ratatui::backend::CrosstermBackend<std::io::Stdout>>,
    mut state: AppState,
    fallback_title: &str,
    mut player: PlayerRuntime,
) -> std::io::Result<()> {
    let tick_rate = Duration::from_millis(33);

    loop {
        sync::tick(&mut state, &mut player);
        let phase = player.phase();
        terminal.draw(|frame| {
            let areas = layout(frame.area(), state.show_tracks, state.total_tracks());
            state.update_viewport_area(
                areas.tab.width.saturating_sub(2),
                areas.tab.height.saturating_sub(2),
            );
            draw(frame, &areas, state.screen(&phase, fallback_title));
        })?;

        let action = poll_action(tick_rate, state.input_mode())?;
        sync::dispatch(&mut state, &mut player, action);
        if state.should_quit {
            break;
        }
    }

    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let guard = match TerminalGuard::init() {
        Ok(guard) => guard,
        Err(err) => {
            eprintln!("failed to initialize terminal: {err}");
            return ExitCode::FAILURE;
        }
    };
    let mut terminal = match guard.create_terminal() {
        Ok(term) => term,
        Err(err) => {
            eprintln!("failed to create terminal backend: {err}");
            return ExitCode::FAILURE;
        }
    };
    let path = match cli.file {
        Some(path) => path,
        None => {
            let root = match std::env::current_dir() {
                Ok(root) => root,
                Err(err) => {
                    eprintln!("cannot find current directory: {err}");
                    return ExitCode::FAILURE;
                }
            };
            match pick_in_terminal(&mut terminal, &root) {
                Ok(Some(path)) => path,
                Ok(None) => return ExitCode::from(2),
                Err(err) => {
                    eprintln!("file picker error: {err}");
                    return ExitCode::FAILURE;
                }
            }
        }
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("cannot read {}: {err}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let doc = match tabslib::load(&bytes) {
        Ok(doc) => doc,
        Err(err) => {
            eprintln!("cannot load {}: {err}", path.display());
            return ExitCode::FAILURE;
        }
    };

    let fallback_title = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Untitled");

    let state = AppState::new(doc);
    let player = PlayerRuntime::new(cli.soundfont);
    if let Err(err) = run_event_loop(&mut terminal, state, fallback_title, player) {
        eprintln!("event loop error: {err}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}
