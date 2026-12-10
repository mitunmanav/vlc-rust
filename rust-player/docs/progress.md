# Milestone 1 execution status

- Playback state and clock: wrote tests before implementation and observed the expected missing-interface failures. Verified state transitions, cancellation generations, audio clock, and silent fallback.
- FFmpeg adapter and SRT: wrote and ran decoder/seek and subtitle tests before adding those interfaces. Verified real synthetic MP4/MKV audio and video decoding, seeking, Unicode filename, no-audio playback, truncated rejection, subtitle ordering and overlap on Linux.
- Desktop prototype: SDL2 owns the native window and device calls rather than maintaining bespoke Win32 wrappers. It requests D3D11 and WASAPI on Windows; the same app can be tested with dummy devices on CI. This adds an SDL2 dependency but never embeds VLC or an existing player. Rust still owns the playback loop, input, scheduling, queueing, and clock. Windows physical display/audio QA remains pending.
- Prototype limits: system-font SRT without complex shaping, drag-and-drop or a command-line path, local trusted inputs, no installer, no hardware decode, no released binaries.
- Benchmark protocol checked in; no numbers collected, and no improvement over VLC claimed.
