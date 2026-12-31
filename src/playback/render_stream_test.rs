use super::*;

#[test]
fn explicit_missing_soundfont_is_reported() {
    let path = Path::new("/definitely/missing/test.sf2");

    assert!(matches!(
        resolve_soundfont(Some(path)),
        Err(RenderError::InvalidSoundfont(missing)) if missing == path
    ));
}

#[test]
fn gpcli_soundfont_path_matches_alpha_tab_default() {
    let candidates = gpcli_soundfont_candidates(Path::new("/workspace/tabsplay-tui"));

    assert!(candidates.contains(&PathBuf::from(
        "/workspace/tabsplay-tui/node_modules/@coderline/alphatab/dist/soundfont/sonivox.sf2"
    )));
    assert!(candidates.contains(&PathBuf::from(
        "/workspace/gpcli/node_modules/@coderline/alphatab/dist/soundfont/sonivox.sf2"
    )));
}

#[test]
fn a_run_that_cannot_load_its_soundfont_reports_instead_of_stalling() {
    let stream = RenderStream::spawn(Document::default(), PathBuf::from("/missing/test.sf2"), 0);

    let update = loop {
        if let Some(update) = stream.try_recv() {
            break update;
        }
    };
    assert!(
        matches!(update, RenderUpdate::Failed(RenderError::Synthesis(_))),
        "expected a synthesis failure, got {update:?}"
    );
}
