use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread::JoinHandle;
use std::time::Duration;

// İş parçacığı `done` kanalını bırakınca birleştirir; süre aşılırsa bekleme bırakılır (false)
// Joins once the thread drops its `done` sender; gives up after `timeout` (false) so exit can't hang
pub fn join_with_timeout(handle: JoinHandle<()>, done: &Receiver<()>, timeout: Duration) -> bool {
    match done.recv_timeout(timeout) {
        Err(RecvTimeoutError::Timeout) => false,
        Ok(()) | Err(RecvTimeoutError::Disconnected) => {
            let _ = handle.join();
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Instant;

    fn spawn_with_done(run_for: Duration) -> (JoinHandle<()>, Receiver<()>) {
        let (tx, rx) = mpsc::channel::<()>();
        let handle = thread::spawn(move || {
            let _done = tx;
            thread::sleep(run_for);
        });
        (handle, rx)
    }

    #[test]
    fn finished_thread_is_joined() {
        let (handle, rx) = spawn_with_done(Duration::from_millis(10));
        assert!(join_with_timeout(handle, &rx, Duration::from_secs(2)));
    }

    #[test]
    fn stuck_thread_times_out_instead_of_hanging() {
        let (handle, rx) = spawn_with_done(Duration::from_millis(600));
        let start = Instant::now();
        assert!(!join_with_timeout(handle, &rx, Duration::from_millis(50)));
        assert!(start.elapsed() < Duration::from_millis(400));
    }
}
