use std::time::Duration;

/// All time inputs must share the same monotonic origin. Audio positions are
/// already converted to media time by the sink and scoped to the current epoch.
#[derive(Debug)]
pub struct MediaClock {
    media_anchor: Duration,
    time_anchor: Duration,
    running: bool,
}

impl MediaClock {
    pub fn new(position: Duration, now: Duration) -> Self {
        Self {
            media_anchor: position,
            time_anchor: now,
            running: false,
        }
    }

    pub fn position(&mut self, now: Duration, played_audio: Option<Duration>) -> Duration {
        if !self.running {
            return self.media_anchor;
        }
        if let Some(audio) = played_audio {
            self.media_anchor = audio;
            self.time_anchor = now;
            return audio;
        }
        self.media_anchor
            .saturating_add(now.saturating_sub(self.time_anchor))
    }

    pub fn pause(&mut self, now: Duration, played_audio: Option<Duration>) {
        let position = self.position(now, played_audio);
        self.seek(position, now);
        self.running = false;
    }

    pub fn resume(&mut self, now: Duration) {
        if !self.running {
            self.time_anchor = now;
            self.running = true;
        }
    }

    pub fn seek(&mut self, position: Duration, now: Duration) {
        self.media_anchor = position;
        self.time_anchor = now;
    }
}
