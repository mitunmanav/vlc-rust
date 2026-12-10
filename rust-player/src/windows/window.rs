use super::{
    audio::Audio,
    video,
    worker::{Event, Worker},
};
use sdl2::{
    event::Event as SdlEvent,
    keyboard::{Keycode, Mod},
    video::FullscreenType,
};
use std::{
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use vlc_rust_player::{
    core::{
        clock::MediaClock,
        queue::{PlaybackQueue, PushError},
        state::{Command, Phase, PlayerState},
    },
    media::{Decoded, MediaInfo, VideoFrame},
    subtitles::{Cue, active_at, parse_srt},
};

const ZERO: Duration = Duration::ZERO;
const SEEK_STEP: Duration = Duration::from_secs(5);
const AUDIO_BUFFER: Duration = Duration::from_millis(200);

#[derive(Default)]
struct Session {
    state: PlayerState,
    worker: Option<Worker>,
    info: Option<MediaInfo>,
    audio: Option<Audio>,
    pending: Option<Decoded>,
    ended: bool,
    cues: Vec<Cue>,
}

fn load_srt(path: &Path) -> Result<Vec<Cue>, String> {
    let mut text = String::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(1_048_577)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() > 1_048_576 {
        return Err("Subtitle file is larger than 1 MiB.".into());
    }
    parse_srt(&text).map_err(|e| e.to_string())
}

pub fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    let smoke = first.as_deref() == Some(std::ffi::OsStr::new("--smoke"));
    let mut open = if smoke {
        args.next().map(PathBuf::from)
    } else {
        first.map(PathBuf::from)
    };
    if (smoke && open.is_none()) || args.next().is_some() {
        return Err("Usage: vlc-rust-player [--smoke] [media path]".into());
    }

    if cfg!(windows) && !smoke {
        sdl2::hint::set("SDL_RENDER_DRIVER", "direct3d11");
        sdl2::hint::set("SDL_AUDIODRIVER", "wasapi");
    }
    let sdl = sdl2::init()?;
    let video_system = sdl.video()?;
    let audio_system = sdl.audio()?;
    let window = video_system
        .window("VLC Rust | Drop a local MP4 or MKV", 960, 540)
        .position_centered()
        .resizable()
        .allow_highdpi()
        .build()
        .map_err(|e| e.to_string())?;
    let mut canvas = if smoke {
        window.into_canvas().software().build()
    } else {
        window.into_canvas().present_vsync().build()
    }
    .map_err(|e| e.to_string())?;
    if cfg!(windows)
        && !smoke
        && (canvas.info().name != "direct3d11" || audio_system.current_audio_driver() != "wasapi")
    {
        return Err("Could not start the requested Direct3D 11 and WASAPI backends.".into());
    }
    let creator = canvas.texture_creator();
    let mut input = sdl.event_pump()?;
    let event_system = sdl.event()?;
    let start = Instant::now();
    let mut session = Session::default();
    let mut clock = MediaClock::new(ZERO, ZERO);
    let mut frames =
        PlaybackQueue::<VideoFrame>::new(4, 64 * 1024 * 1024, Duration::from_millis(250));
    let mut frame_tex = None;
    let mut caption_tex = None;
    let font = video::font();
    let mut caption_text = String::new();
    let mut phase = Phase::Empty;
    let mut volume = 100_u8;
    let mut message = String::new();
    let mut last_title = String::new();
    let mut paused_preview = false;
    let mut fullscreen = false;
    let mut frames_presented = 0;
    let mut audio_frames = 0;
    let mut saw_caption = false;
    let mut smoke_step = 0;
    let mut smoke_seek_frame = 0;
    let push_key = |key| {
        event_system.push_event(SdlEvent::KeyDown {
            timestamp: 0,
            window_id: 0,
            keycode: Some(key),
            scancode: None,
            keymod: Mod::NOMOD,
            repeat: false,
        })
    };
    'app: loop {
        let now = start.elapsed();
        if smoke && now > Duration::from_secs(15) {
            return Err("Smoke test timed out.".into());
        }
        if smoke {
            match smoke_step {
                0 if phase == Phase::Playing && frames_presented >= 8 => {
                    smoke_seek_frame = frames_presented;
                    push_key(Keycode::Space)?;
                    push_key(Keycode::Home)?;
                    smoke_step = 1;
                }
                1 if phase == Phase::Paused && frames_presented > smoke_seek_frame => {
                    if clock.position(now, None) != ZERO {
                        return Err("Paused seek advanced the media clock.".into());
                    }
                    push_key(Keycode::Space)?;
                    smoke_step = 2;
                }
                _ => {}
            }
        }
        let mut seek = None;
        for e in input.poll_iter() {
            match e {
                SdlEvent::Quit { .. }
                | SdlEvent::KeyDown {
                    keycode: Some(Keycode::Q),
                    ..
                } => break 'app,
                SdlEvent::DropFile { filename, .. } => {
                    let path = PathBuf::from(filename);
                    if path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("srt"))
                    {
                        match load_srt(&path) {
                            Ok(cues) => {
                                session.cues = cues;
                                message.clear();
                            }
                            Err(err) => message = err,
                        }
                    } else {
                        open = Some(path);
                    }
                }
                SdlEvent::AudioDeviceRemoved {
                    iscapture: false, ..
                } if session.audio.is_some() => {
                    if let Some(audio) = session.audio.as_ref() {
                        clock.pause(now, audio.position());
                        audio.playing(false);
                    }
                    session.state.apply(Command::Pause);
                    phase = Phase::Paused;
                    message = "Audio output disconnected. Reopen the file to reconnect.".into();
                }
                SdlEvent::KeyDown {
                    keycode: Some(key),
                    repeat: false,
                    ..
                } => match key {
                    Keycode::F1 => {
                        if let Err(error) = sdl2::messagebox::show_simple_message_box(
                            sdl2::messagebox::MessageBoxFlag::INFORMATION,
                            "About VLC Rust",
                            "This software uses libraries from the FFmpeg project under LGPL version 2.1 or later. See licenses and sources in the portable ZIP.",
                            canvas.window(),
                        ) {
                            message = error.to_string();
                        }
                    }
                    Keycode::F | Keycode::F11 => {
                        let target = if fullscreen {
                            FullscreenType::Off
                        } else {
                            FullscreenType::Desktop
                        };
                        canvas.window_mut().set_fullscreen(target)?;
                        fullscreen = !fullscreen;
                    }
                    Keycode::Escape if fullscreen => {
                        canvas.window_mut().set_fullscreen(FullscreenType::Off)?;
                        fullscreen = false;
                    }
                    Keycode::Up => volume = volume.saturating_add(5).min(100),
                    Keycode::Down => volume = volume.saturating_sub(5),
                    Keycode::M => volume = if volume == 0 { 100 } else { 0 },
                    Keycode::Space if session.info.is_some() => {
                        let cmd = if phase == Phase::Playing {
                            Command::Pause
                        } else {
                            Command::Play
                        };
                        if let Some(out) = session.state.apply(cmd) {
                            phase = out.phase;
                            if out.flush {
                                frames.clear();
                                session.pending = None;
                                session.ended = false;
                                if let Some(audio) = session.audio.as_mut() {
                                    audio.clear();
                                }
                                if let Some(worker) = session.worker.as_ref() {
                                    worker.seek(out.epoch, out.position);
                                }
                                clock.seek(out.position, now);
                            }
                            if phase == Phase::Playing {
                                clock.resume(now);
                            } else {
                                clock.pause(now, session.audio.as_ref().and_then(Audio::position));
                            }
                            if let Some(audio) = session.audio.as_ref() {
                                audio.playing(phase == Phase::Playing);
                            }
                        }
                    }
                    Keycode::Left | Keycode::Right | Keycode::Home if session.info.is_some() => {
                        let pos = seek.unwrap_or_else(|| {
                            clock.position(now, session.audio.as_ref().and_then(Audio::position))
                        });
                        seek = Some(match key {
                            Keycode::Left => pos.saturating_sub(SEEK_STEP),
                            Keycode::Right => pos.saturating_add(SEEK_STEP),
                            _ => ZERO,
                        });
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        if let Some(path) = open.take() {
            let mut state = std::mem::take(&mut session.state);
            let out = state
                .apply(Command::Open { duration: None })
                .ok_or("Too many playback sessions.")?;
            let auto_sub = path.with_extension("srt");
            let cues = if auto_sub.is_file() {
                match load_srt(&auto_sub) {
                    Ok(cues) => cues,
                    Err(err) => {
                        message = err;
                        Vec::new()
                    }
                }
            } else {
                message.clear();
                Vec::new()
            };
            session = Session {
                state,
                worker: Some(Worker::start(path, out.epoch).map_err(|e| e.to_string())?),
                cues,
                ..Default::default()
            };
            frames.clear();
            frame_tex = None;
            paused_preview = false;
            phase = Phase::Paused;
            clock = MediaClock::new(ZERO, now);
            seek = None;
        }
        if let Some(requested) = seek {
            let at = session
                .info
                .and_then(|i| i.duration)
                .map_or(requested, |end| {
                    requested.min(end.saturating_sub(Duration::from_millis(40)))
                });
            if let Some(out) = session.state.apply(Command::Seek(at)) {
                frames.clear();
                session.pending = None;
                session.ended = false;
                paused_preview = true;
                phase = out.phase;
                clock.seek(out.position, now);
                if let Some(audio) = session.audio.as_mut() {
                    audio.clear();
                }
                if let Some(worker) = session.worker.as_ref() {
                    worker.seek(out.epoch, at);
                }
            }
        }
        for _ in 0..12 {
            let received = session.pending.take().map(Event::Data).or_else(|| {
                session
                    .worker
                    .as_ref()
                    .and_then(|w| w.events.try_recv().ok())
                    .and_then(|(epoch, event)| session.state.accepts(epoch).then_some(event))
            });
            let Some(event) = received else {
                break;
            };
            match event {
                Event::Info(info) => {
                    session.info = Some(info);
                    session.audio = info
                        .audio_rate
                        .map(|rate| Audio::new(&audio_system, rate))
                        .transpose()?;
                    if let Some(out) = session.state.apply(Command::Play) {
                        phase = out.phase;
                    }
                    clock.resume(now);
                    if let Some(audio) = session.audio.as_ref() {
                        audio.playing(true);
                    }
                }
                Event::Data(Decoded::Video(frame)) => {
                    match frames.try_push(frame.at, frame.rgb.len(), frame) {
                        Ok(()) => {}
                        Err(PushError::Full(frame)) => {
                            session.pending = Some(Decoded::Video(frame));
                            break;
                        }
                        Err(PushError::OutOfOrder(_)) => {
                            message = "Skipped an out-of-order frame.".into();
                        }
                        Err(PushError::TooLarge(_)) => {
                            return Err("Video frame exceeds the playback buffer.".into());
                        }
                    }
                }
                Event::Data(Decoded::Audio(frame)) => {
                    if let Some(audio) = session.audio.as_mut() {
                        if audio.buffered() >= AUDIO_BUFFER {
                            session.pending = Some(Decoded::Audio(frame));
                            break;
                        }
                        audio.push(frame, volume)?;
                        audio_frames += 1;
                    }
                }
                Event::End => {
                    session.ended = true;
                }
                Event::Error(err) => {
                    if smoke {
                        return Err(err);
                    }
                    message = err;
                    session.worker = None;
                    session.audio = None;
                    session.info = None;
                    frames.clear();
                    session.state.apply(Command::Close);
                    phase = Phase::Empty;
                    clock.pause(now, None);
                }
            }
        }
        let at = clock.position(now, session.audio.as_ref().and_then(Audio::position));
        let next = if paused_preview && phase == Phase::Paused {
            frames.pop_due(Duration::MAX)
        } else {
            let mut latest = None;
            while let Some(frame) = frames.pop_due(at + Duration::from_millis(10)) {
                latest = Some(frame);
            }
            latest
        };
        if let Some(frame) = next {
            frame_tex = Some(video::upload(&creator, &frame)?);
            paused_preview = false;
            frames_presented += 1;
        }

        let cc = active_at(&session.cues, at).collect::<Vec<_>>().join("\n");
        if cc != caption_text {
            caption_text = cc;
            caption_tex = font
                .as_ref()
                .map(|f| video::caption(&creator, f, &caption_text))
                .transpose()?
                .flatten();
            saw_caption |= caption_tex.is_some();
        }

        video::present(&mut canvas, frame_tex.as_ref(), caption_tex.as_ref())?;
        if session.ended
            && phase == Phase::Playing
            && frames.is_empty()
            && session.pending.is_none()
            && session
                .audio
                .as_ref()
                .is_none_or(|a| a.buffered().is_zero())
        {
            if smoke {
                if smoke_step != 2
                    || frames_presented < 10
                    || (session.audio.is_some() && audio_frames == 0)
                    || (!session.cues.is_empty() && !saw_caption)
                {
                    return Err("Smoke test did not present video, queue audio, or draw the expected captions.".into());
                }
                println!(
                    "smoke: presented {frames_presented} frames, queued {audio_frames} audio blocks, captions={saw_caption}, paused seek and resume passed"
                );
                return Ok(());
            }
            clock.pause(now, None);
            // A new seek or replay will create a fresh generation.
            if let Some(epoch) = session.state.active_epoch() {
                session.state.apply(Command::End { epoch });
            }
            phase = Phase::Ended;
        }
        let title = if !message.is_empty() {
            format!("VLC Rust | {message}")
        } else if session.info.is_none() {
            "VLC Rust | Drop a local MP4 or MKV (Q quits)".into()
        } else {
            format!(
                "VLC Rust | {phase:?} {:02}:{:02} | Volume {volume}% | Space / arrows / F",
                at.as_secs() / 60,
                at.as_secs() % 60
            )
        };
        if title != last_title {
            canvas
                .window_mut()
                .set_title(&title.replace('\0', ""))
                .map_err(|e| e.to_string())?;
            last_title = title;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    if smoke {
        Err("Playback quit before EOF.".into())
    } else {
        Ok(())
    }
}
