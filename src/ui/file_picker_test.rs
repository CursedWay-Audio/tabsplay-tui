use super::*;

#[test]
fn fuzzy_filter_matches_case_insensitive_subsequences() {
    let files = vec![
        PathBuf::from("songs/Blues-Riff.gp"),
        PathBuf::from("songs/ballad.gp"),
        PathBuf::from("other/scale.gp"),
    ];

    let matches = fuzzy_filter(&files, "BRF");

    assert_eq!(matches, vec![PathBuf::from("songs/Blues-Riff.gp")]);
}

#[test]
fn fuzzy_filter_prefers_fewer_unmatched_characters() {
    let files = vec![
        PathBuf::from("long/song-version.gp"),
        PathBuf::from("song.gp"),
    ];

    let matches = fuzzy_filter(&files, "song");

    assert_eq!(matches.first(), Some(&PathBuf::from("song.gp")));
}
