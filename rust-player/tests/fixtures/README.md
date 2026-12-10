# Synthetic media fixtures

These small clips contain only FFmpeg-generated color patterns and sine tones. There is no third-party footage, music, personal information, or downloaded sample media. Regenerate from a shell with `sh tests/fixtures/generate.sh`, using a fixture-generation FFmpeg with the libx264 encoder. The player itself uses a separate decode-only FFmpeg build.

The audio clips are two seconds, 160 × 96, 25 frames per second, H.264 video and 48 kHz AAC audio. MKV remuxes the same streams. The truncated input is the first 100 bytes of the MP4. The video-only fixture removes the audio stream. The Unicode fixture is a filename check, not a different encode. The SRT caption should appear between 0.2 and 1.6 seconds.
