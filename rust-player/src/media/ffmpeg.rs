use ffmpeg_next as ff;
use std::{fmt, path::Path, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaInfo {
    pub dimensions: (u32, u32),
    pub duration: Option<Duration>,
    pub audio_rate: Option<u32>,
}

pub struct VideoFrame {
    pub at: Duration,
    pub dimensions: (u32, u32),
    pub rgb: Vec<u8>,
}

pub struct AudioFrame {
    pub at: Duration,
    pub stereo: Vec<(i16, i16)>,
}

pub enum Decoded {
    Video(VideoFrame),
    Audio(AudioFrame),
}

#[derive(Debug)]
pub enum MediaError {
    Io(std::io::Error),
    Decoder(ff::Error),
    Unsupported(&'static str),
}
impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "{err}"),
            Self::Decoder(err) => write!(f, "FFmpeg: {err}"),
            Self::Unsupported(reason) => f.write_str(reason),
        }
    }
}
impl std::error::Error for MediaError {}
impl From<ff::Error> for MediaError {
    fn from(e: ff::Error) -> Self {
        Self::Decoder(e)
    }
}

struct Video {
    index: usize,
    time_base: ff::Rational,
    decoder: ff::decoder::Video,
    scaler: Option<ff::software::scaling::Context>,
}
struct Audio {
    index: usize,
    time_base: ff::Rational,
    decoder: ff::decoder::Audio,
    resampler: Option<ff::software::resampling::Context>,
}
#[derive(Clone, Copy)]
enum Stream {
    Video,
    Audio,
}

pub struct MediaSource {
    input: ff::format::context::Input,
    info: MediaInfo,
    origin_us: i64,
    minimum: Duration,
    video: Video,
    audio: Option<Audio>,
    active: Option<Stream>,
    eof: bool,
    drain_audio: bool,
}

impl MediaSource {
    pub fn open(path: &Path) -> Result<Self, MediaError> {
        let path = path.canonicalize().map_err(MediaError::Io)?;
        if !path.is_file() {
            return Err(MediaError::Unsupported("Select a local media file."));
        }
        if !path.to_str().is_some_and(|s| !s.contains('\0')) {
            return Err(MediaError::Unsupported("The file path is not valid UTF-8."));
        }
        ff::init()?;
        let mut options = ff::Dictionary::new();
        options.set("protocol_whitelist", "file");
        options.set("format_whitelist", "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm");
        let input = ff::format::input_with_dictionary(&path, options)?;
        let video = input
            .streams()
            .best(ff::media::Type::Video)
            .ok_or(MediaError::Unsupported("A video track is required."))?;
        let video_start = micros(video.start_time(), video.time_base());
        let video = Video {
            index: video.index(),
            time_base: video.time_base(),
            decoder: ff::codec::context::Context::from_parameters(video.parameters())?
                .decoder()
                .video()?,
            scaler: None,
        };
        let mut audio_start = None;
        let audio = if let Some(stream) = input.streams().best(ff::media::Type::Audio) {
            audio_start = micros(stream.start_time(), stream.time_base());
            Some(Audio {
                index: stream.index(),
                time_base: stream.time_base(),
                decoder: ff::codec::context::Context::from_parameters(stream.parameters())?
                    .decoder()
                    .audio()?,
                resampler: None,
            })
        } else {
            None
        };
        let dimensions = (video.decoder.width(), video.decoder.height());
        frame_len(dimensions)?;
        let info = MediaInfo {
            dimensions,
            duration: u64::try_from(input.duration())
                .ok()
                .filter(|v| *v > 0)
                .map(Duration::from_micros),
            audio_rate: audio.as_ref().map(|a| a.decoder.rate()).filter(|r| *r > 0),
        };
        if audio.is_some() && info.audio_rate.is_none() {
            return Err(MediaError::Unsupported(
                "The audio track has no valid sample rate.",
            ));
        }
        let origin_us = video_start
            .into_iter()
            .chain(audio_start)
            .min()
            .unwrap_or(0);
        Ok(Self {
            input,
            info,
            origin_us,
            minimum: Duration::ZERO,
            video,
            audio,
            active: None,
            eof: false,
            drain_audio: false,
        })
    }

    pub fn metadata(&self) -> MediaInfo {
        self.info
    }

    pub fn seek_to(&mut self, at: Duration) -> Result<(), MediaError> {
        let at = self.info.duration.map_or(at, |end| at.min(end));
        let us = i64::try_from(at.as_micros())
            .ok()
            .and_then(|v| v.checked_add(self.origin_us))
            .ok_or(MediaError::Unsupported("Seek position is out of range."))?;
        self.input.seek(us, ..us)?;
        self.video.decoder.flush();
        if let Some(audio) = self.audio.as_mut() {
            audio.decoder.flush();
            audio.resampler = None;
        }
        self.active = None;
        self.eof = false;
        self.drain_audio = false;
        self.minimum = at;
        Ok(())
    }

    pub fn decode_next(&mut self) -> Result<Option<Decoded>, MediaError> {
        loop {
            if let Some(stream) = self.active {
                let result = match stream {
                    Stream::Video => self.receive_video(),
                    Stream::Audio => self.receive_audio(),
                };
                match result {
                    Ok(Some(output)) => return Ok(Some(output)),
                    Ok(None) => continue,
                    Err(MediaError::Decoder(err))
                        if err == ff::Error::Eof
                            || err
                                == (ff::Error::Other {
                                    errno: ff::error::EAGAIN,
                                }) =>
                    {
                        self.active = None;
                    }
                    Err(other) => return Err(other),
                }
            }
            if self.eof {
                if self.drain_audio {
                    self.drain_audio = false;
                    if let Some(audio) = self.audio.as_mut() {
                        audio.decoder.send_eof()?;
                        self.active = Some(Stream::Audio);
                        continue;
                    }
                }
                return Ok(None);
            }
            let mut packet = ff::Packet::empty();
            match packet.read(&mut self.input) {
                Ok(()) => {
                    if packet.stream() == self.video.index {
                        self.video.decoder.send_packet(&packet)?;
                        self.active = Some(Stream::Video);
                    } else if let Some(audio) =
                        self.audio.as_mut().filter(|a| a.index == packet.stream())
                    {
                        audio.decoder.send_packet(&packet)?;
                        self.active = Some(Stream::Audio);
                    }
                }
                Err(ff::Error::Eof) => {
                    self.eof = true;
                    self.drain_audio = self.audio.is_some();
                    self.video.decoder.send_eof()?;
                    self.active = Some(Stream::Video);
                }
                Err(err) => return Err(err.into()),
            }
        }
    }

    fn receive_video(&mut self) -> Result<Option<Decoded>, MediaError> {
        let mut raw = ff::frame::Video::empty();
        self.video.decoder.receive_frame(&mut raw)?;
        let at = position(
            raw.timestamp().or(raw.pts()),
            self.video.time_base,
            self.origin_us,
        )?;
        if at < self.minimum {
            return Ok(None);
        }
        let dimensions = (raw.width(), raw.height());
        let byte_len = frame_len(dimensions)?;
        let row_len = dimensions.0 as usize * 3;
        if self.video.scaler.as_ref().is_none_or(|scale| {
            let input = scale.input();
            (input.width, input.height, input.format) != (raw.width(), raw.height(), raw.format())
        }) {
            self.video.scaler = Some(ff::software::scaling::Context::get(
                raw.format(),
                dimensions.0,
                dimensions.1,
                ff::format::Pixel::RGB24,
                dimensions.0,
                dimensions.1,
                ff::software::scaling::Flags::BILINEAR,
            )?);
        }
        let mut scaled = ff::frame::Video::empty();
        self.video.scaler.as_mut().unwrap().run(&raw, &mut scaled)?;
        let mut rgb = Vec::with_capacity(byte_len);
        let stride = scaled.stride(0);
        if stride < row_len {
            return Err(MediaError::Unsupported("Invalid decoded video stride."));
        }
        for row in scaled
            .data(0)
            .chunks_exact(stride)
            .take(dimensions.1 as usize)
        {
            rgb.extend_from_slice(&row[..row_len]);
        }
        if rgb.len() != byte_len {
            return Err(MediaError::Unsupported("Incomplete decoded video frame."));
        }
        Ok(Some(Decoded::Video(VideoFrame {
            at,
            dimensions,
            rgb,
        })))
    }

    fn receive_audio(&mut self) -> Result<Option<Decoded>, MediaError> {
        let audio = self
            .audio
            .as_mut()
            .ok_or(MediaError::Unsupported("No audio decoder."))?;
        let mut raw = ff::frame::Audio::empty();
        audio.decoder.receive_frame(&mut raw)?;
        let at = position(
            raw.timestamp().or(raw.pts()),
            audio.time_base,
            self.origin_us,
        )?;
        let rate = self.info.audio_rate.unwrap_or(0);
        if raw.rate() != rate || raw.samples() > 16_384 || raw.channels() == 0 {
            return Err(MediaError::Unsupported("Unexpected audio format change."));
        }
        let layout = if raw.channel_layout().is_empty() {
            let layout = ff::ChannelLayout::default(i32::from(raw.channels()));
            raw.set_channel_layout(layout);
            layout
        } else {
            raw.channel_layout()
        };
        if audio.resampler.as_ref().is_none_or(|resample| {
            (resample.input().format, resample.input().channel_layout) != (raw.format(), layout)
        }) {
            audio.resampler = Some(ff::software::resampling::Context::get(
                raw.format(),
                layout,
                rate,
                ff::format::Sample::I16(ff::format::sample::Type::Packed),
                ff::ChannelLayout::STEREO,
                rate,
            )?);
        }
        let mut pcm = ff::frame::Audio::empty();
        audio.resampler.as_mut().unwrap().run(&raw, &mut pcm)?;
        let trim = usize::try_from(
            self.minimum
                .saturating_sub(at)
                .as_nanos()
                .saturating_mul(u128::from(rate))
                .div_ceil(1_000_000_000),
        )
        .unwrap_or(usize::MAX);
        if pcm.samples() <= trim {
            return Ok(None);
        }
        let at = at + Duration::from_nanos((trim as u64) * 1_000_000_000 / u64::from(rate));
        Ok(Some(Decoded::Audio(AudioFrame {
            at,
            stereo: pcm.plane::<(i16, i16)>(0)[trim..].to_vec(),
        })))
    }
}

fn frame_len(dimensions: (u32, u32)) -> Result<usize, MediaError> {
    let (w, h) = dimensions;
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return Err(MediaError::Unsupported(
            "Expected video dimensions between 1 and 4096 pixels.",
        ));
    }
    Ok(w as usize * h as usize * 3)
}

fn micros(pts: i64, base: ff::Rational) -> Option<i64> {
    if pts == i64::MIN || base.numerator() <= 0 || base.denominator() <= 0 {
        return None;
    }
    let micros =
        i128::from(pts) * i128::from(base.numerator()) * 1_000_000 / i128::from(base.denominator());
    i64::try_from(micros).ok()
}

fn position(pts: Option<i64>, base: ff::Rational, origin_us: i64) -> Result<Duration, MediaError> {
    let stamp = pts
        .and_then(|pts| micros(pts, base))
        .ok_or(MediaError::Unsupported(
            "Missing or invalid media timestamp.",
        ))?;
    Ok(Duration::from_micros(
        stamp.saturating_sub(origin_us).max(0) as u64,
    ))
}
