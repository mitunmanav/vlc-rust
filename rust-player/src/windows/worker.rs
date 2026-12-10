use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
    thread,
    time::Duration,
};
use vlc_rust_player::{
    core::state::Epoch,
    media::{Decoded, MediaInfo, MediaSource},
};

pub enum Event {
    Info(MediaInfo),
    Data(Decoded),
    End,
    Error(String),
}

struct Control {
    stop: AtomicBool,
    seek: Mutex<Option<(Epoch, Duration)>>,
}
pub struct Worker {
    control: Arc<Control>,
    pub events: Receiver<(Epoch, Event)>,
}
impl Worker {
    pub fn start(path: PathBuf, epoch: Epoch) -> Result<Self, std::io::Error> {
        let (tx, events) = mpsc::sync_channel(2);
        let control = Arc::new(Control {
            stop: AtomicBool::new(false),
            seek: Mutex::new(None),
        });
        let inner = control.clone();
        thread::Builder::new()
            .name("vlc-rust-decode".into())
            .spawn(move || decode(path, epoch, &inner, &tx))?;
        Ok(Self { control, events })
    }
    pub fn seek(&self, epoch: Epoch, at: Duration) {
        *self.control.seek.lock().unwrap() = Some((epoch, at));
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.control.stop.store(true, Ordering::Release);
    }
}
fn send(
    ctrl: &Control,
    tx: &SyncSender<(Epoch, Event)>,
    epoch: Epoch,
    event: Event,
    can_interrupt: bool,
) {
    let mut value = (epoch, event);
    loop {
        if ctrl.stop.load(Ordering::Acquire)
            || (can_interrupt && ctrl.seek.lock().unwrap().is_some())
        {
            return;
        }
        match tx.try_send(value) {
            Ok(()) | Err(TrySendError::Disconnected(_)) => return,
            Err(TrySendError::Full(v)) => value = v,
        }
        thread::sleep(Duration::from_millis(2));
    }
}
fn decode(path: PathBuf, mut epoch: Epoch, ctrl: &Control, tx: &SyncSender<(Epoch, Event)>) {
    let mut source = match MediaSource::open(&path) {
        Ok(s) => s,
        Err(e) => {
            send(ctrl, tx, epoch, Event::Error(e.to_string()), false);
            return;
        }
    };
    send(ctrl, tx, epoch, Event::Info(source.metadata()), false);
    let mut ended = false;
    while !ctrl.stop.load(Ordering::Acquire) {
        let seek = ctrl.seek.lock().unwrap().take();
        if let Some((next, at)) = seek {
            epoch = next;
            if let Err(e) = source.seek_to(at) {
                send(ctrl, tx, epoch, Event::Error(e.to_string()), true);
                ended = true;
            } else {
                ended = false;
            }
        }
        if ended {
            thread::sleep(Duration::from_millis(4));
            continue;
        }
        match source.decode_next() {
            Ok(Some(data)) => send(ctrl, tx, epoch, Event::Data(data), true),
            Ok(None) => {
                send(ctrl, tx, epoch, Event::End, true);
                ended = true;
            }
            Err(e) => {
                send(ctrl, tx, epoch, Event::Error(e.to_string()), true);
                ended = true;
            }
        }
    }
}
