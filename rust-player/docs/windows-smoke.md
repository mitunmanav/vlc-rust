# Windows smoke and build

The Windows CI workflow builds the Git branch's executable from pinned FFmpeg 7.1.6 source and SDL2 2.32.10 release files. Both archive hashes are checked before extraction. The FFmpeg build enables no GPL or nonfree components, and emits a DLL checksum inventory in CI. Do not distribute binaries until license notices, corresponding sources and delivery are reviewed. No asset is published by CI.

On Windows 11 x64, use MSYS2 UCRT64 and the dependency script, then use the environment and Cargo commands in the Windows workflow. To run the release executable locally, make its verified FFmpeg and SDL DLL directories available for that process from the chosen dependency build. Do not download unrelated DLLs to satisfy missing-library errors. Use trusted fixtures only.

Physical Windows test checklist (not replaced by the dummy-device smoke):

1. From a clean Windows 11 profile run the release executable. Drop sample.mp4 and then sample.mkv; the picture should start, the tone should sound, and the temporary subtitle should be legible. Repeat with the video-only fixture and a Unicode filename.
2. Press Space, Home, then Space. While paused the new frame should appear without audio; resuming should play from the beginning. On a longer trustworthy fixture verify repeated left/right seeks, including a seek near EOF, then replay after EOF.
3. Toggle fullscreen, leave it with Escape, change volume and mute, then remove the active audio output. Confirm useful status and reopen the file after reconnect.
4. Drop the truncated fixture. Verify a readable failure and recover by opening a valid fixture. Try a dropped external SRT and confirm it appears only over its declared interval.
5. Use a fixture with an aligned flash and tone and independently verify sync. Capacities and clock unit tests alone do not prove physical output timing.

Do not claim real Windows playback, sound, A/V sync or Direct3D performance until the physical checks are recorded with commit SHA, OS, driver and audio device.
