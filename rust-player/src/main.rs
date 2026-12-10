#![forbid(unsafe_code)]

mod windows;

fn main() {
    if let Err(err) = windows::run() {
        eprintln!("vlc-rust-player: {err}");
        std::process::exit(1);
    }
}
