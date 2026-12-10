use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SessionId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Generation(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Epoch {
    pub session: SessionId,
    pub generation: Generation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Empty,
    Paused,
    Playing,
    Ended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Open { duration: Option<Duration> },
    Play,
    Pause,
    Seek(Duration),
    End { epoch: Epoch },
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub epoch: Epoch,
    pub phase: Phase,
    pub position: Duration,
    pub flush: bool,
}

#[derive(Debug, Default)]
pub struct PlayerState {
    epoch: Epoch,
    phase: Phase,
    position: Duration,
    duration: Option<Duration>,
}

impl PlayerState {
    pub fn active_epoch(&self) -> Option<Epoch> {
        (self.phase != Phase::Empty).then_some(self.epoch)
    }

    pub fn accepts(&self, epoch: Epoch) -> bool {
        self.phase != Phase::Empty && self.epoch == epoch
    }

    pub fn apply(&mut self, command: Command) -> Option<Outcome> {
        let flush = match command {
            Command::Open { duration } => {
                self.epoch.session.0 = self.epoch.session.0.checked_add(1)?;
                self.epoch.generation = Generation::default();
                self.phase = Phase::Paused;
                self.position = Duration::ZERO;
                self.duration = duration;
                true
            }
            Command::Close => {
                self.phase = Phase::Empty;
                self.position = Duration::ZERO;
                self.duration = None;
                true
            }
            _ if self.phase == Phase::Empty => return None,
            Command::Play => {
                let replay = self.phase == Phase::Ended;
                if replay {
                    self.advance()?;
                    self.position = Duration::ZERO;
                }
                self.phase = Phase::Playing;
                replay
            }
            Command::Pause if self.phase == Phase::Playing => {
                self.phase = Phase::Paused;
                false
            }
            Command::Pause => false,
            Command::Seek(requested) => {
                self.advance()?;
                self.position = self.duration.map_or(requested, |end| end.min(requested));
                if self.phase == Phase::Ended {
                    self.phase = Phase::Paused;
                }
                true
            }
            Command::End { epoch } => {
                if self.phase != Phase::Playing || !self.accepts(epoch) {
                    return None;
                }
                self.phase = Phase::Ended;
                if let Some(end) = self.duration {
                    self.position = end;
                }
                false
            }
        };
        Some(Outcome {
            epoch: self.epoch,
            phase: self.phase,
            position: self.position,
            flush,
        })
    }

    fn advance(&mut self) -> Option<()> {
        self.epoch.generation.0 = self.epoch.generation.0.checked_add(1)?;
        Some(())
    }
}
