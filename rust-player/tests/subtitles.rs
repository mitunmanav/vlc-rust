use std::time::Duration;
use vlc_rust_player::subtitles::{active_at, parse_srt};

#[test]
fn handles_bom_crlf_unicode_and_overlapping_cues() {
    let cues = parse_srt("\u{feff}1\r\n00:00:00,010 --> 00:00:01,500\r\nவணக்கம்\r\nLine two\r\n\r\n2\r\n00:00:01,000 --> 00:00:02,000\r\nSecond\r\n").unwrap();
    assert_eq!(
        active_at(&cues, Duration::from_millis(1000)).collect::<Vec<_>>(),
        ["வணக்கம்\nLine two", "Second"]
    );
    assert_eq!(
        active_at(&cues, Duration::from_millis(1500)).collect::<Vec<_>>(),
        ["Second"]
    );
    assert_eq!(active_at(&cues, Duration::from_millis(2000)).count(), 0);
}

#[test]
fn rejects_invalid_or_reversed_timestamps() {
    for line in [
        "00:62:00,001 --> 00:63:00,000",
        "00:00:05,000 --> 00:00:04,000",
        "00:00:00,1 --> 00:00:01,000",
    ] {
        assert!(parse_srt(&format!("1\n{line}\nHi\n")).is_err());
    }
}

#[test]
fn chronologically_sorts_cues() {
    let cues = parse_srt(
        "2\n00:00:01,000 --> 00:00:02,000\nThen\n\n1\n00:00:00,010 --> 00:00:00,500\nFirst\n",
    )
    .unwrap();
    assert_eq!(cues[0].text, "First");
}
