# Windows playback and VLC baseline Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans for native execution. Follow the checkboxes and test-first gates below.

**Goal:** Build and measure an installable Windows prototype that opens, plays, pauses, seeks, and displays subtitles on local test files. This is not a VLC replacement yet.

**Architecture:** Leave upstream VLC untouched. A standalone Rust application in `rust-player/` owns the UI, state, queues, synchronization, and Windows output. Link pinned FFmpeg DLLs for demux and decode behind a narrow Rust adapter, never libVLC or ffplay. The initial software decode path establishes correctness. Hardware-matched performance is a separate gate.

**Tech stack:** Cargo, Rust, Win32 window and D3D11 video output, WASAPI shared-mode audio, pinned FFmpeg libraries, Windows CI.

**Spec:** This document also records the first-milestone design. The owner chose a Rust application with proven codecs. Compare with stable VLC before committing to broad parity.

## Global constraints

- Windows 11 x64 is the first verification target; no Windows 10, ARM64 or other platform claims without separate verification.
- No libVLC or ffplay wrapper, copied upstream code, rewrite of upstream files, or changes to the default branch.
- Local files only for this milestone. No URL/protocol input, discs, capture, transcoding or casting.
- Playback scope: SDR MP4/H.264/AAC and MKV/H.264/AAC; external UTF-8 SRT; open, play/pause, seek, volume, fullscreen, EOF, and clean reopen.
- Pin and record FFmpeg source version, build configuration and DLL checksums. No nonfree build, ambient DLL search, or undocumented codec downloads. Review licensing, required notices, and source delivery before distributing a binary.
- Do not claim the unsafe native decoder runs in a sandbox until a restricted worker exists and its boundaries have been tested. In-process prototype is for trusted fixtures only. Before broad rollout, design and verify a restricted media worker.
- Separate manual Windows desktop/GPU verification from hosted CI. Do not mark rendering, sound, or measured wins as verified on CI compilation alone.

## Review focus

- Rapid, repeated seeks or a new file while old frames are queued: invalidate generations and never display stale results (Task 1 and 3).
- Invalid/truncated local file: visible error, reusable app, bounded queues; no hang on close (Task 2 and 3).
- Paused seek or EOF: correct frame, no stray audio, replay works (Tasks 1 and 3).
- UTF-8 paths and subtitles with overlap and CRLF: open correctly; subtitle timing follows the media clock (Tasks 2 and 3).
- No audio stream or lost output device: use fallback monotonic clock when there is no audio; on device loss pause or recover visibly, never fake progress (Tasks 1 and 3).

## Task 1: State, clock and cancellation

**Files:** `rust-player/Cargo.toml`, `rust-player/src/core/{mod,state,clock}.rs`, `rust-player/tests/state_clock.rs`.
**Interfaces:** `PlayerState::apply(Command) -> Outcome`, `SessionId`, `Generation`, `MediaClock::position()`, and injected time/audio-clock readings. Actor increments generation on open/seek. Queue entries carry session, generation and media timestamp.

- [ ] Add failing tests for play/pause/seek, pause-seek remaining paused, EOF/replay, rapid seek stale-generation rejection, and fallback clock; use fake time and no sleeps.
- [ ] Run `cargo test --manifest-path rust-player/Cargo.toml --test state_clock` and record the expected red failure.
- [ ] Implement state/clock with no Win32 or FFmpeg dependency in the core.
- [ ] Re-run the same tests to green. Verify that no wall-clock sleeps are required, then commit to the working branch.

## Task 2: Decode file fixtures through the real backend

**Files:** `rust-player/src/media/{mod,ffmpeg}.rs`, `rust-player/src/subtitles.rs`, `rust-player/tests/media_fixtures.rs`, `rust-player/tests/fixtures/README.md`.
**Interfaces:** `MediaSource::open(&Path) -> Result<MediaSource, MediaError>`, `decode_next()`, `seek_to(MediaTime)`, `parse_srt(&str) -> Result<Vec<Cue>, CueError>`. Transport bounded by bytes and duration; decode/seek cancellation must promptly unblock queues.

- [ ] Generate short redistributable MP4 and MKV fixtures with identifiable frame colors and audio tones. Record generation commands and expected metadata. Add truncated, video-only, Unicode-path and SRT cases.
- [ ] Write and run failing tests for open/metadata, ordered timestamps, first frame and audio sample after seek, stale-generation rejection, malformed file recovery, overlapping SRT and CRLF.
- [ ] Implement demux/decode with exact time-base conversion. Seeking flushes the decoder and discards preroll until the requested position. Release every native resource on success, error or cancellation.
- [ ] Run the real decoder fixture tests on Windows with checked DLLs. Run Rust formatting, Clippy and tests; commit with exact verification evidence.

## Task 3: Play through the real Windows app

**Files:** `rust-player/src/main.rs`, `rust-player/src/windows/{mod,window,video,audio}.rs`, `rust-player/tests/playback.rs`, `rust-player/docs/windows-smoke.md`.
**Interfaces:** Window issues Task 1 commands. Video receives timestamped frames and cues; audio tracks continuously played samples and updates the master clock. Use fake sinks for orchestration tests; native Windows sinks are verified separately.

- [ ] Write and run failing integration tests for queue bounds, pause-seek, close during decode, end-of-file replay, subtitle timing, fresh-file reopen, and audio-device loss.
- [ ] Wire the controls and native outputs. Keep media work off the UI thread. Cleanly cancel and close old sessions. Software decode can upload frames to D3D11; label it software decode.
- [ ] Build a release on Windows, record whether it launches on a clean Windows machine, and manually smoke-test visible picture, audible output, seeking, SRT, volume, fullscreen, and device-loss behavior. A fixture with aligned flash and tone is the A/V sync check.
- [ ] Upload no public binary before license/package review. Commit with exact CI and separate Windows smoke evidence.

## Task 4: Fair comparison against VLC

**Files:** `rust-player/docs/benchmark.md`, `rust-player/docs/benchmarks/first-windows-run.md`.

- [ ] Pin the exact stable VLC version, app SHA, Windows/GPU/driver, power mode, fixture hash and VLC settings. Compare both in software mode first. Later run a separate matched hardware-decoding comparison if both paths are verified active.
- [ ] Alternate players on the same Windows PC. Record at least 20 cold opens and 20 scripted or externally timed seeks per player per fixture. Measure action-to-correct-visible-frame from the same external capture or equivalent method for both. Separate cold and warm results and retain raw samples.
- [ ] Record median and p95 open and seek, dropped frames, A/V sync, CPU/GPU and memory. Measure battery/energy only on a suitable unplugged device with a repeatable method. Do not compare software decode to hardware decode or release to debug.
- [ ] Call a win only if open or seek is consistently faster across repeat batches and playback correctness/smoothness does not regress. Otherwise write down what lost, what remains unknown, and the next narrow experiment.

## After the gate

Add hardware decode and test GPU/driver fallback before making efficiency claims. Then add more containers and tracks, HDR and accessibility, streaming and caching, and only then wider VLC parity such as discs, conversion, casting, and capture. Prioritize by measured user benefit, not feature count.
