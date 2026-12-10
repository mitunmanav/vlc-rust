use std::time::Duration;
use vlc_rust_player::core::{
    clock::MediaClock,
    state::{Command, Phase, PlayerState},
};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn paused_seek_stays_paused_and_clamps_to_duration() {
    let mut player = PlayerState::default();
    assert!(player.apply(Command::Seek(ms(10))).is_none());
    player
        .apply(Command::Open {
            duration: Some(ms(100)),
        })
        .unwrap();
    player.apply(Command::Play).unwrap();
    player.apply(Command::Pause).unwrap();
    let result = player.apply(Command::Seek(ms(120))).unwrap();
    assert_eq!(result.position, ms(100));
    assert_eq!(result.phase, Phase::Paused);
    assert!(result.flush);
}

#[test]
fn eof_replay_resets_position_and_invalidates_old_frames() {
    let mut player = PlayerState::default();
    let open = player
        .apply(Command::Open {
            duration: Some(ms(100)),
        })
        .unwrap();
    player.apply(Command::Play).unwrap();
    let eof = player.apply(Command::End { epoch: open.epoch }).unwrap();
    assert_eq!((eof.phase, eof.position), (Phase::Ended, ms(100)));
    let replay = player.apply(Command::Play).unwrap();
    assert_eq!((replay.phase, replay.position), (Phase::Playing, ms(0)));
    assert!(replay.flush);
    assert!(!player.accepts(open.epoch));
}

#[test]
fn rapid_seek_reopen_and_close_reject_stale_results() {
    let mut player = PlayerState::default();
    let first = player.apply(Command::Open { duration: None }).unwrap();
    player.apply(Command::Play).unwrap();
    let second = player.apply(Command::Seek(ms(10))).unwrap();
    let third = player.apply(Command::Seek(ms(25))).unwrap();
    assert_eq!(third.phase, Phase::Playing);
    assert!(!player.accepts(first.epoch));
    assert!(!player.accepts(second.epoch));
    assert!(
        player
            .apply(Command::End {
                epoch: second.epoch
            })
            .is_none()
    );
    assert!(player.accepts(third.epoch));
    let fourth = player.apply(Command::Open { duration: None }).unwrap();
    assert!(!player.accepts(third.epoch));
    assert!(player.accepts(fourth.epoch));
    player.apply(Command::Close).unwrap();
    assert!(!player.accepts(fourth.epoch));
}

#[test]
fn audio_is_master_and_missing_audio_uses_monotonic_time() {
    let mut clock = MediaClock::new(ms(500), ms(100));
    assert_eq!(clock.position(ms(130), None), ms(500));
    clock.resume(ms(150));
    assert_eq!(clock.position(ms(200), None), ms(550));
    assert_eq!(clock.position(ms(210), Some(ms(524))), ms(524));
    assert_eq!(clock.position(ms(220), None), ms(534));
    clock.pause(ms(240), Some(ms(550)));
    assert_eq!(clock.position(ms(900), None), ms(550));
    clock.seek(ms(1000), ms(900));
    assert_eq!(clock.position(ms(950), None), ms(1000));
    clock.resume(ms(1000));
    assert_eq!(clock.position(ms(1025), None), ms(1025));
}
