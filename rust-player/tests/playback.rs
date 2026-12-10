use std::time::Duration;
use vlc_rust_player::core::queue::{PlaybackQueue, PushError};

#[test]
fn queue_limits_bytes_count_and_buffer_span() {
    let mut queue = PlaybackQueue::new(2, 10, Duration::from_millis(250));
    assert_eq!(queue.try_push(Duration::ZERO, 6, "one"), Ok(()));
    assert_eq!(
        queue.try_push(Duration::from_millis(50), 5, "bytes"),
        Err(PushError::Full("bytes"))
    );
    assert_eq!(
        queue.try_push(Duration::from_secs(1), 3, "span"),
        Err(PushError::Full("span"))
    );
    assert_eq!(queue.try_push(Duration::from_millis(50), 3, "two"), Ok(()));
    assert_eq!(
        queue.try_push(Duration::from_millis(51), 1, "count"),
        Err(PushError::Full("count"))
    );
    assert_eq!(queue.pop_due(Duration::from_millis(10)), Some("one"));
    assert_eq!(queue.pop_due(Duration::from_millis(10)), None);
    assert_eq!(
        queue.try_push(Duration::from_millis(51), 7, "three"),
        Ok(())
    );
    queue.clear();
    assert_eq!(queue.try_push(Duration::from_secs(2), 10, "new"), Ok(()));
    assert_eq!(queue.pop_due(Duration::from_secs(2)), Some("new"));
}

#[test]
fn rejects_regressing_timestamps_and_impossible_frames() {
    let mut queue = PlaybackQueue::new(3, 10, Duration::from_secs(1));
    assert_eq!(
        queue.try_push(Duration::from_secs(1), 11, 1),
        Err(PushError::TooLarge(1))
    );
    queue.try_push(Duration::from_secs(1), 2, 2).unwrap();
    assert_eq!(
        queue.try_push(Duration::ZERO, 2, 3),
        Err(PushError::OutOfOrder(3))
    );
}
