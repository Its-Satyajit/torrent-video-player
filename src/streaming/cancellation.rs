use tokio_util::sync::CancellationToken;

/// Explicit cancellation handle used to interrupt blocked stream reads.
#[derive(Clone, Debug, Default)]
pub struct Cancellation {
    token: CancellationToken,
}

impl Cancellation {
    pub fn new() -> Self {
        Self {
            token: CancellationToken::new(),
        }
    }

    pub fn cancel(&self) {
        self.token.cancel();
    }

    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    pub fn token(&self) -> CancellationToken {
        self.token.clone()
    }

    pub fn child(&self) -> Self {
        Self {
            token: self.token.child_token(),
        }
    }
}

pub async fn cancelled(cancel: &CancellationToken) {
    cancel.cancelled().await
}
