use super::*;

fn buffer(base: u64, total: u64, pcm: &[i16]) -> Arc<Mutex<PcmBuffer>> {
    let mut buffer = PcmBuffer::new(base, total, 2);
    buffer.append(pcm);
    Arc::new(Mutex::new(buffer))
}

fn source(shared: &Arc<Mutex<PcmBuffer>>, frame: u64) -> (StreamingPcm, Arc<AtomicU64>) {
    let progress = Arc::new(AtomicU64::new(frame));
    let source = StreamingPcm::new(
        Arc::clone(shared),
        Arc::clone(&progress),
        frame,
        None,
        44_100,
        2,
    );
    (source, progress)
}

#[test]
fn a_buffer_copies_only_the_frames_the_run_has_produced() {
    let shared = buffer(100, 1_000, &[1, 2, 3, 4]);
    let buffer = shared.lock().expect("buffer");
    let mut window = Vec::new();

    assert_eq!(buffer.copy_into(100, 8, &mut window), 2, "two frames held");
    assert_eq!(window, [1, 2, 3, 4]);
    assert_eq!(buffer.copy_into(101, 8, &mut window), 1);
    assert_eq!(window, [3, 4]);
    assert_eq!(
        buffer.copy_into(102, 8, &mut window),
        0,
        "the run has not reached frame 102"
    );
    assert_eq!(
        buffer.copy_into(99, 8, &mut window),
        0,
        "the run started after frame 99"
    );
}

#[test]
fn playback_waits_in_silence_for_audio_instead_of_skipping_it() {
    // This is what lets playback start before synthesis finishes: reaching
    // an unrendered frame must hold the position, not consume the song.
    let shared = buffer(0, 1_000, &[]);
    let (mut source, progress) = source(&shared, 0);

    assert_eq!(source.next(), Some(0.0));
    assert_eq!(source.next(), Some(0.0));
    assert_eq!(progress.load(Ordering::Acquire), 0, "no frame was consumed");

    shared
        .lock()
        .expect("buffer")
        .append(&[i16::MAX, i16::MAX, 0, 0]);
    assert_eq!(source.next(), Some(1.0), "the audio that arrived is played");
    assert_eq!(source.next(), Some(1.0));
    assert_eq!(progress.load(Ordering::Acquire), 1);
}

#[test]
fn playback_reports_the_absolute_frame_of_a_run_that_started_mid_song() {
    let shared = buffer(4_410, 1_000_000, &[0, 0, 0, 0]);
    let (mut source, progress) = source(&shared, 4_410);

    let _ = source.next();
    let _ = source.next();

    assert_eq!(
        progress.load(Ordering::Acquire),
        4_411,
        "the engine counter is a song frame, not an offset into the buffer"
    );
}

#[test]
fn playback_ends_when_a_finished_run_is_exhausted() {
    let shared = buffer(0, 2, &[1, 1, 2, 2]);
    shared.lock().expect("buffer").complete = true;
    let (source, _) = source(&shared, 0);

    assert_eq!(source.count(), 4, "two stereo frames and then the end");
}

#[test]
fn a_loop_range_repeats_without_running_off_the_end() {
    let shared = buffer(0, 4, &[1, 1, 2, 2, 3, 3, 4, 4]);
    shared.lock().expect("buffer").complete = true;
    let progress = Arc::new(AtomicU64::new(0));
    let source = StreamingPcm::new(
        Arc::clone(&shared),
        Arc::clone(&progress),
        0,
        Some((1, 3)),
        44_100,
        2,
    );

    let played: Vec<i16> = source
        .take(8)
        .map(|sample| (sample * f32::from(i16::MAX)).round() as i16)
        .collect();

    assert_eq!(
        played,
        [1, 1, 2, 2, 3, 3, 2, 2],
        "playback enters the loop and repeats bars 2 and 3"
    );
}

#[test]
fn the_end_of_the_song_is_reported_as_the_timeline_end() {
    // Synthesis and the timeline round the last frame independently. If the
    // engine stopped counting at the last rendered frame, a song one frame
    // short of the timeline would never register as finished and the
    // transport would sit at PLAYING forever.
    let shared = buffer(0, 3, &[1, 1, 2, 2]);
    shared.lock().expect("buffer").complete = true;
    let (source, progress) = source(&shared, 0);

    assert_eq!(source.count(), 4);
    assert_eq!(progress.load(Ordering::Acquire), 3);
}
