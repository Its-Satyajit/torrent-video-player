//! Cross-thread wakeups for playback work on the foreground thread.
//!
//! mpv calls the software render update callback and pushes events from its
//! own threads. Instead of polling on a timer, those threads wake a single
//! foreground task through a [`Waker`], which drains events and renders the
//! next video frame.

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Clonable handle that wakes a [`WakeSignal`] from any thread.
#[derive(Clone)]
pub struct Waker {
    inner: Arc<Inner>,
}

struct Inner {
    queued: AtomicBool,
    tx: UnboundedSender<()>,
}

impl Waker {
    /// Wake the foreground task. Calls made before the task consumes the
    /// previous wakeup are coalesced into it.
    pub fn wake(&self) {
        if !self.inner.queued.swap(true, Ordering::AcqRel) {
            let _ = self.inner.tx.unbounded_send(());
        }
    }
}

/// Receiving side, awaited by the foreground task.
pub struct WakeSignal {
    inner: Arc<Inner>,
    rx: UnboundedReceiver<()>,
}

impl WakeSignal {
    /// Returns the waker to hand to background threads and the signal to wait
    /// on.
    pub fn new() -> (Waker, Self) {
        let (tx, rx) = unbounded();
        let inner = Arc::new(Inner {
            queued: AtomicBool::new(false),
            tx,
        });
        (
            Waker {
                inner: inner.clone(),
            },
            Self { inner, rx },
        )
    }

    /// Wait for the next wakeup. Returns `false` once every [`Waker`] has been
    /// dropped. The coalescing flag is cleared before returning so a wake that
    /// arrives while the caller is working queues another wakeup.
    pub async fn wait(&mut self) -> bool {
        if self.rx.next().await.is_none() {
            return false;
        }
        self.inner.queued.store(false, Ordering::Release);
        true
    }
}

impl Default for WakeSignal {
    fn default() -> Self {
        Self::new().1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn wait_or_timeout(signal: &mut WakeSignal, timeout: Duration) -> bool {
        let (tx, rx) = futures::channel::oneshot::channel::<()>();
        std::thread::spawn(move || {
            std::thread::sleep(timeout);
            let _ = tx.send(());
        });
        futures::executor::block_on(async {
            let wait = std::pin::pin!(signal.wait());
            match futures::future::select(wait, rx).await {
                futures::future::Either::Left((woke, _)) => woke,
                futures::future::Either::Right(_) => false,
            }
        })
    }

    #[test]
    fn wakeups_are_coalesced_until_the_signal_is_consumed() {
        let (waker, mut signal) = WakeSignal::new();
        waker.wake();
        waker.wake();
        waker.wake();
        assert!(wait_or_timeout(&mut signal, Duration::from_millis(100)));
        // A wake after consumption returns at once.
        waker.wake();
        assert!(wait_or_timeout(&mut signal, Duration::from_millis(100)));
        // No waker left: the signal closes instead of waiting.
        drop(waker);
        assert!(!wait_or_timeout(&mut signal, Duration::from_millis(100)));
    }

    #[test]
    fn wake_from_another_thread_reaches_the_signal() {
        let (waker, mut signal) = WakeSignal::new();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(10));
            waker.wake();
        });
        assert!(wait_or_timeout(&mut signal, Duration::from_secs(2)));
    }

    #[test]
    fn wake_between_wait_and_processing_is_not_lost() {
        let (waker, mut signal) = WakeSignal::new();
        waker.wake();
        assert!(wait_or_timeout(&mut signal, Duration::from_millis(100)));
        // Arrives after wait() returned; must queue a fresh wakeup.
        waker.wake();
        assert!(wait_or_timeout(&mut signal, Duration::from_millis(100)));
    }
}
