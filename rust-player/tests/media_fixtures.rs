#![cfg(feature = "ffmpeg")]

use std::{path::PathBuf, time::Duration};
use vlc_rust_player::media::{Decoded, MediaSource};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[test]
fn decodes_mp4_mkv_and_unicode_paths() {
    for name in ["sample.mp4", "sample.mkv", "日本語.mkv"] {
        let mut source = MediaSource::open(&fixture(name)).unwrap();
        assert_eq!(source.metadata().dimensions, (160, 96));
        assert_eq!(source.metadata().audio_rate, Some(48000));
        let mut video = Vec::new();
        let mut audio = Vec::new();
        while let Some(output) = source.decode_next().unwrap() {
            match output {
                Decoded::Video(frame) => {
                    assert_eq!(frame.rgb.len(), 160 * 96 * 3);
                    video.push(frame.at);
                }
                Decoded::Audio(frame) => {
                    assert!(frame.stereo.iter().any(|s| s.0 != 0 || s.1 != 0));
                    audio.push(frame.at);
                }
            }
        }
        assert_eq!(video.len(), 50);
        assert!(video.windows(2).all(|w| w[0] <= w[1]));
        assert!(!audio.is_empty());
        assert!(audio.windows(2).all(|w| w[0] <= w[1]));
        assert!(source.decode_next().unwrap().is_none());
    }
}

#[test]
fn seek_flushes_old_frames_and_drops_audio_preroll() {
    let mut source = MediaSource::open(&fixture("sample.mp4")).unwrap();
    source.decode_next().unwrap().unwrap();
    let position = Duration::from_millis(1151);
    source.seek_to(position).unwrap();
    let (mut video, mut audio) = (false, false);
    while let Some(output) = source.decode_next().unwrap() {
        let stamp = match output {
            Decoded::Video(f) => {
                video = true;
                f.at
            }
            Decoded::Audio(f) => {
                audio = true;
                f.at
            }
        };
        assert!(stamp >= position);
        if audio && video {
            break;
        }
    }
    assert!(audio && video);
}

#[test]
fn bad_input_does_not_poison_future_opens_and_silent_video_works() {
    assert!(MediaSource::open(&fixture("truncated.mp4")).is_err());
    let mut source = MediaSource::open(&fixture("silent.mp4")).unwrap();
    assert_eq!(source.metadata().audio_rate, None);
    assert!(matches!(
        source.decode_next().unwrap(),
        Some(Decoded::Video(_))
    ));
}
