# VLC Rust: Windows playback prototype

Standalone Rust player. This prototype uses FFmpeg libraries to open and decode local video and SDL2 to provide a window, Direct3D 11 presentation and WASAPI audio on Windows. It does not load libVLC. Decode is software-only. Upstream VLC remains untouched on the fork's default branch.

## Play a trusted sample

Build with Cargo's `desktop` feature after setting the pinned dependencies described in [Windows smoke and build](docs/windows-smoke.md). Start the executable with a local MP4/MKV path, or drag a file into the window. The Windows CI test artifact, when available, is a portable ZIP with the executable, DLLs, sample, notices, and corresponding source. This software uses FFmpeg libraries under LGPL 2.1 or later; the exact library source is included inside the ZIP. An adjacent `video.srt` is loaded automatically; you can also drop an SRT file into the open player.

- Space: play/pause. Left/right: seek by five seconds. Home: seek to the start.
- Up/down: volume. M: mute/unmute. F or F11: toggle fullscreen. F1: about and FFmpeg notice. Escape: leave fullscreen. Q: quit.

First target: Windows 11 x64, SDR H.264 video with AAC or no audio, external UTF-8 SRT. Basic subtitles use the system font and do not yet do complex-script shaping. Volume targets newly queued audio. On audio-device loss, reopen the file. No installer, network playback, hardware decoding, or VLC speed claim at this stage. The native decoder runs in-process: use trusted fixtures only until process isolation is implemented and verified.
