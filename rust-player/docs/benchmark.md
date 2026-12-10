# VLC comparison protocol

**Status:** no performance results yet. This needs an interactive Windows 11 x64 PC with real display and audio devices.

- Record the exact rust-player build and stable VLC version, Windows build, GPU and driver, display refresh, power profile, audio device, file SHA-256, and playback settings.
- Start with software decoding on both (disable hardware acceleration in VLC). Use unmodified local SDR H.264/AAC files, with one short and one long fixture. Compare release binaries, identical resolution, storage path, and media location. Test the reverse launch/seek order as a guard against warm-cache bias.
- Use an external high-frame-rate recording or equivalent matched instrument. For launch, record from activating Open to the first correct frame on screen. For seek, record from the input to the first correct frame at the new position, using a file with a visible frame/time marker. Collect at least 20 opens and 20 seeks per player per file. Keep separate cold and warm batches and record what “cold” means.
- Record raw timings and median/p95, frame drops, CPU/GPU and memory, and external flash/tone A/V sync. Do not derive a battery claim from CPU percentage; test energy separately under repeatable conditions.
- Repeat on the same PC before making claims. Startup or seek only counts as a win if faster across repeat batches without worse correctness or smoothness. Hardware results are a separate comparison after verifying hardware decode on both.
