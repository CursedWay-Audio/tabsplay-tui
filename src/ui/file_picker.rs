//! Startup discovery and fuzzy selection of Guitar Pro files.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::Frame;
use ratatui::Terminal;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph, Widget};

use super::theme;

/// Recursively discovers `.gp` files below `root` in stable path order.
pub fn discover_gp_files(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut pending = vec![root.to_path_buf()];
    let mut files = Vec::new();
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(directory)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("gp"))
            {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

/// Returns candidates whose path contains `query` as a case-insensitive subsequence.
#[must_use]
pub fn fuzzy_filter(files: &[PathBuf], query: &str) -> Vec<PathBuf> {
    let query = query.to_ascii_lowercase();
    let mut matches = files
        .iter()
        .filter_map(|path| {
            let text = path.to_string_lossy().to_ascii_lowercase();
            subsequence_score(&text, &query).map(|score| (score, path.clone()))
        })
        .collect::<Vec<_>>();
    matches.sort();
    matches.into_iter().map(|(_, path)| path).collect()
}

/// Runs the file picker inside an already-initialized terminal.
pub fn pick_in_terminal<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    root: &Path,
) -> io::Result<Option<PathBuf>> {
    let files = discover_gp_files(root)?;
    if files.is_empty() {
        return Ok(None);
    }
    let mut query = String::new();
    let mut selected = 0;

    loop {
        let matches = fuzzy_filter(&files, &query);
        if matches.is_empty() {
            selected = 0;
        } else {
            selected = selected.min(matches.len().saturating_sub(1));
        }
        terminal.draw(|frame| draw_picker(frame, &query, &matches, selected))?;

        if event::poll(Duration::from_millis(33))? {
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') => return Ok(None),
                KeyCode::Enter => return Ok(matches.get(selected).cloned()),
                KeyCode::Up | KeyCode::Char('k') => {
                    selected = selected.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if !matches.is_empty() {
                        selected = (selected + 1).min(matches.len().saturating_sub(1));
                    }
                }
                KeyCode::Backspace => {
                    query.pop();
                    selected = 0;
                }
                KeyCode::Char(character) if !character.is_control() => {
                    query.push(character);
                    selected = 0;
                }
                _ => {}
            }
        }
    }
}

fn draw_picker(frame: &mut Frame<'_>, query: &str, matches: &[PathBuf], selected: usize) {
    let area = frame.area();
    let [header, list, footer] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(area);
    frame.render_widget(
        PickerHeader {
            query,
            count: matches.len(),
        },
        header,
    );
    frame.render_widget(PickerList { matches, selected }, list);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw(" "),
            Span::styled("Up/Down", theme::bold(theme::WARN)),
            Span::styled(" select   ", theme::fg(theme::DIM)),
            Span::styled("Enter", theme::bold(theme::WARN)),
            Span::styled(" open   ", theme::fg(theme::DIM)),
            Span::styled("Esc", theme::bold(theme::WARN)),
            Span::styled(" cancel", theme::fg(theme::DIM)),
        ])),
        footer,
    );
}

struct PickerHeader<'a> {
    query: &'a str,
    count: usize,
}

impl Widget for PickerHeader<'_> {
    fn render(self, area: Rect, buffer: &mut ratatui::buffer::Buffer) {
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(theme::fg(theme::ACCENT))
            .title(Span::styled(
                " Open Guitar Pro file ",
                theme::bold(theme::TITLE),
            ));
        let inner = block.inner(area);
        block.render(area, buffer);
        let count = format!("  {} matches", self.count);
        Paragraph::new(Line::from(vec![
            Span::styled(" / ", theme::bold(theme::ACCENT)),
            Span::styled(self.query.to_string(), theme::bold(theme::TITLE)),
            Span::styled("_", Style::default().fg(theme::ACCENT)),
            Span::styled(count, theme::fg(theme::DIM)),
        ]))
        .render(inner, buffer);
    }
}

struct PickerList<'a> {
    matches: &'a [PathBuf],
    selected: usize,
}

impl Widget for PickerList<'_> {
    fn render(self, area: Rect, buffer: &mut ratatui::buffer::Buffer) {
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(theme::fg(theme::DIM));
        let inner = block.inner(area);
        block.render(area, buffer);
        let rows = usize::from(inner.height);
        if rows == 0 {
            return;
        }
        let first = if self.selected >= rows {
            self.selected.saturating_add(1).saturating_sub(rows)
        } else {
            0
        };
        let lines = (first..self.matches.len().min(first.saturating_add(rows)))
            .map(|index| {
                let path = self
                    .matches
                    .get(index)
                    .map_or_else(String::new, |path| path.to_string_lossy().into_owned());
                let marker = if index == self.selected { ">" } else { " " };
                let style = if index == self.selected {
                    theme::bold(theme::TITLE).bg(theme::SECTION_ACTIVE_BG)
                } else {
                    theme::fg(theme::TEXT)
                };
                Line::from(Span::styled(format!(" {marker} {path}"), style))
            })
            .collect::<Vec<_>>();
        Paragraph::new(lines).render(inner, buffer);
    }
}

fn subsequence_score(text: &str, query: &str) -> Option<usize> {
    if query.is_empty() {
        return Some(text.len());
    }
    let mut query_chars = query.chars();
    let mut target = query_chars.next()?;
    let mut gaps = 0;
    for character in text.chars() {
        if character == target {
            target = match query_chars.next() {
                Some(next) => next,
                None => return Some(gaps),
            };
        } else {
            gaps = gaps.saturating_add(1);
        }
    }
    None
}

#[cfg(test)]
#[path = "file_picker_test.rs"]
mod tests;
