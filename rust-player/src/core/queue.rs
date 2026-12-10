use std::{collections::VecDeque, time::Duration};

#[derive(Debug, PartialEq, Eq)]
pub enum PushError<T> {
    Full(T),
    TooLarge(T),
    OutOfOrder(T),
}

pub struct PlaybackQueue<T> {
    entries: VecDeque<(Duration, usize, T)>,
    bytes: usize,
    capacity: usize,
    max_bytes: usize,
    max_span: Duration,
}

impl<T> PlaybackQueue<T> {
    pub fn new(capacity: usize, max_bytes: usize, max_span: Duration) -> Self {
        Self {
            entries: VecDeque::new(),
            bytes: 0,
            capacity,
            max_bytes,
            max_span,
        }
    }

    pub fn try_push(&mut self, at: Duration, bytes: usize, data: T) -> Result<(), PushError<T>> {
        if bytes > self.max_bytes {
            return Err(PushError::TooLarge(data));
        }
        if self.entries.back().is_some_and(|last| last.0 > at) {
            return Err(PushError::OutOfOrder(data));
        }
        if self.entries.len() >= self.capacity
            || bytes > self.max_bytes - self.bytes
            || self
                .entries
                .front()
                .is_some_and(|first| at.saturating_sub(first.0) > self.max_span)
        {
            return Err(PushError::Full(data));
        }
        self.entries.push_back((at, bytes, data));
        self.bytes += bytes;
        Ok(())
    }

    pub fn pop_due(&mut self, at: Duration) -> Option<T> {
        if self.entries.front().is_some_and(|e| e.0 <= at) {
            let (_, bytes, data) = self.entries.pop_front()?;
            self.bytes -= bytes;
            return Some(data);
        }
        None
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }
}
