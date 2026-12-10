use std::{fmt, time::Duration};

#[derive(Debug, PartialEq, Eq)]
pub struct Cue {
    pub start: Duration,
    pub end: Duration,
    pub text: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CueError {
    pub line: usize,
}
impl fmt::Display for CueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Invalid SRT cue near line {}", self.line)
    }
}
impl std::error::Error for CueError {}

pub fn parse_srt(input: &str) -> Result<Vec<Cue>, CueError> {
    let mut lines = input
        .trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
        .peekable();
    let mut cues = Vec::new();
    while let Some((i, first)) = lines.next() {
        if first.trim().is_empty() {
            continue;
        }
        let (line, timing) = if first.trim().bytes().all(|b| b.is_ascii_digit()) {
            lines.next().ok_or(CueError { line: i + 1 })?
        } else {
            (i, first)
        };
        let error = || CueError { line: line + 1 };
        let (start, end) = timing.split_once("-->").ok_or_else(error)?;
        let start = timestamp(start.trim()).ok_or_else(error)?;
        let end = timestamp(end.trim()).ok_or_else(error)?;
        if end <= start {
            return Err(error());
        }
        let mut text = String::new();
        while let Some(&(_, part)) = lines.peek() {
            if part.trim().is_empty() {
                break;
            }
            lines.next();
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(part);
        }
        if text.is_empty() {
            return Err(error());
        }
        cues.push(Cue { start, end, text });
    }
    cues.sort_by_key(|cue| cue.start);
    Ok(cues)
}

pub fn active_at(cues: &[Cue], at: Duration) -> impl Iterator<Item = &str> {
    cues.iter()
        .take_while(move |cue| cue.start <= at)
        .filter(move |cue| at < cue.end)
        .map(|cue| cue.text.as_str())
}

fn timestamp(s: &str) -> Option<Duration> {
    fn digits(s: &str, n: usize) -> Option<u64> {
        if s.len() < n || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse().ok()
    }
    let (h, rest) = s.split_once(':')?;
    let (m, rest) = rest.split_once(':')?;
    let (s, ms) = rest.split_once(',')?;
    if m.len() != 2 || s.len() != 2 || ms.len() != 3 {
        return None;
    }
    let h = digits(h, 2)?;
    let m = digits(m, 2)?;
    let s = digits(s, 2)?;
    let ms = digits(ms, 3)?;
    if m >= 60 || s >= 60 {
        return None;
    }
    let whole = h.checked_mul(3_600)?.checked_add(m * 60 + s)?;
    Some(Duration::new(whole, (ms as u32) * 1_000_000))
}
