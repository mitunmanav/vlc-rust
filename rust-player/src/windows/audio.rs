use sdl2::{
    AudioSubsystem,
    audio::{AudioQueue, AudioSpecDesired},
};
use std::time::Duration;
use vlc_rust_player::media::AudioFrame;

pub struct Audio {
    queue: AudioQueue<i16>,
    end: Option<Duration>,
    rate: u32,
}
impl Audio {
    pub fn new(subsystem: &AudioSubsystem, rate: u32) -> Result<Self, String> {
        let spec = AudioSpecDesired {
            freq: Some(i32::try_from(rate).map_err(|_| "Invalid sample rate")?),
            channels: Some(2),
            samples: Some(512),
        };
        let queue = subsystem.open_queue::<i16, _>(None, &spec)?;
        if queue.spec().freq != rate as i32 || queue.spec().channels != 2 {
            return Err("Audio output did not provide the expected format.".into());
        }
        Ok(Self {
            queue,
            end: None,
            rate,
        })
    }
    pub fn buffered(&self) -> Duration {
        self.samples_time(u64::from(self.queue.size() / 4))
    }
    pub fn position(&self) -> Option<Duration> {
        self.end
            .filter(|_| !self.buffered().is_zero())
            .map(|end| end.saturating_sub(self.buffered()))
    }
    pub fn push(&mut self, frame: AudioFrame, volume: u8) -> Result<(), String> {
        let gap = self
            .end
            .map(|end| frame.at.saturating_sub(end))
            .unwrap_or_default();
        if gap > Duration::from_millis(500) {
            return Err("A discontinuous audio track is not supported yet.".into());
        }
        // Ignore sub-millisecond container timestamp quantization.
        let silence = if gap > Duration::from_millis(2) {
            (gap.as_nanos() * u128::from(self.rate) / 1_000_000_000) as usize
        } else {
            0
        };
        let overlap = self
            .end
            .map(|end| end.saturating_sub(frame.at))
            .unwrap_or_default();
        let trim = if overlap > Duration::from_millis(2) {
            ((overlap.as_nanos() * u128::from(self.rate) / 1_000_000_000) as usize)
                .min(frame.stereo.len())
        } else {
            0
        };
        let count = frame.stereo.len() - trim;
        let mut pcm = vec![0; silence * 2];
        pcm.extend(
            frame.stereo[trim..]
                .iter()
                .flat_map(|&(l, r)| [l, r])
                .map(|s| (i32::from(s) * i32::from(volume) / 100) as i16),
        );
        self.queue.queue_audio(&pcm)?;
        self.end = Some(
            self.end
                .unwrap_or(frame.at)
                .saturating_add(self.samples_time((silence + count) as u64)),
        );
        Ok(())
    }
    fn samples_time(&self, samples: u64) -> Duration {
        Duration::from_nanos(samples.saturating_mul(1_000_000_000) / u64::from(self.rate))
    }
    pub fn playing(&self, value: bool) {
        if value {
            self.queue.resume();
        } else {
            self.queue.pause();
        }
    }
    pub fn clear(&mut self) {
        self.queue.clear();
        self.end = None;
    }
}
