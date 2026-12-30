//! Bounded, crash-contained ingest (security review F3, F12; research R7).
//!
//! Upload routes call [`IngestPool`]: at most `permits` ingests run at once (default 2), each on
//! the blocking pool. A request that finds every permit taken is answered `503 #busy` with
//! `Retry-After` at once rather than queued, so waiting uploads never pile up in memory. A route
//! should take the permit with [`IngestPool::try_acquire`] *before* buffering the body.
//!
//! lopdf and the image decoders may panic on hostile input. The panic is caught on the blocking
//! thread and the upload is refused as `corrupt`; the process keeps serving. This relies on
//! `panic = "unwind"`, which the build asserts below.

use std::panic::AssertUnwindSafe;
use std::sync::Arc;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::ingest::{Ingested, ingest};
use crate::core::error::{ApiError, MediaRefusal};

#[cfg(panic = "abort")]
compile_error!(
    "media ingest relies on panic = \"unwind\" to refuse inputs that crash a decoder (F12)"
);

/// Concurrent ingests. Peak memory is about 0.8 GB per image ingest (R7), sized against the
/// `api` container's `mem_limit` in `infra/compose.yaml`.
pub const DEFAULT_INGEST_PERMITS: usize = 2;
/// `Retry-After` for `503 #busy`: one large image takes a few seconds.
pub const BUSY_RETRY_AFTER_SECS: u64 = 5;

#[derive(Clone)]
pub struct IngestPool {
    permits: Arc<Semaphore>,
}

impl Default for IngestPool {
    fn default() -> Self {
        Self::new(DEFAULT_INGEST_PERMITS)
    }
}

/// The right to run one ingest. Held until the blocking work ends, even when the request that
/// took it has gone away, so abandoned uploads still count against the limit.
#[derive(Debug)]
pub struct IngestPermit {
    _held: OwnedSemaphorePermit,
}

impl IngestPool {
    pub fn new(permits: usize) -> Self {
        Self {
            permits: Arc::new(Semaphore::new(permits)),
        }
    }

    /// A permit, or `503 #busy` when all are taken. Never waits.
    pub fn try_acquire(&self) -> Result<IngestPermit, ApiError> {
        self.permits
            .clone()
            .try_acquire_owned()
            .map(|held| IngestPermit { _held: held })
            .map_err(|_| ApiError::Busy {
                retry_after_secs: BUSY_RETRY_AFTER_SECS,
            })
    }

    /// [`try_acquire`](Self::try_acquire) then [`IngestPermit::ingest`], with a refusal as the
    /// `media-refused` problem.
    pub async fn ingest(&self, bytes: Vec<u8>) -> Result<Ingested, ApiError> {
        let permit = self.try_acquire()?;
        permit
            .ingest(bytes)
            .await
            .map_err(|reason| ApiError::MediaRefused { reason })
    }
}

impl IngestPermit {
    /// Runs [`ingest`] on the blocking pool; a panic or a lost task is `corrupt`.
    pub async fn ingest(self, bytes: Vec<u8>) -> Result<Ingested, MediaRefusal> {
        self.run(move || ingest(&bytes)).await
    }

    async fn run<T: Send + 'static>(
        self,
        work: impl FnOnce() -> Result<T, MediaRefusal> + Send + 'static,
    ) -> Result<T, MediaRefusal> {
        let joined = tokio::task::spawn_blocking(move || {
            let _permit = self;
            std::panic::catch_unwind(AssertUnwindSafe(work))
        })
        .await;
        match joined {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => {
                tracing::warn!(event = "media_ingest_panicked", "ingest panicked; refused");
                Err(MediaRefusal::Corrupt)
            }
            Err(e) => {
                tracing::warn!(event = "media_ingest_lost", error = %e, "ingest task failed; refused");
                Err(MediaRefusal::Corrupt)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn saturated_pool_answers_busy_without_waiting() {
        let pool = IngestPool::new(1);
        let held = pool.try_acquire().unwrap();
        match pool.ingest(b"%PDF-".to_vec()).await {
            Err(ApiError::Busy { retry_after_secs }) => {
                assert_eq!(retry_after_secs, BUSY_RETRY_AFTER_SECS)
            }
            other => panic!("expected busy, got {:?}", other.err()),
        }
        drop(held);
        // Free again: a refusal now comes from ingest itself.
        match pool.ingest(b"not media".to_vec()).await {
            Err(ApiError::MediaRefused { reason }) => assert_eq!(reason, MediaRefusal::Type),
            other => panic!("expected type refusal, got {:?}", other.err()),
        }
    }

    #[tokio::test]
    async fn default_pool_has_two_permits() {
        let pool = IngestPool::default();
        let a = pool.try_acquire().unwrap();
        let b = pool.try_acquire().unwrap();
        assert!(pool.try_acquire().is_err());
        drop((a, b));
        assert!(pool.try_acquire().is_ok());
    }

    #[tokio::test]
    async fn panic_in_ingest_is_corrupt_and_releases_the_permit_f12() {
        let pool = IngestPool::new(1);
        let permit = pool.try_acquire().unwrap();
        let got: Result<(), _> = permit.run(|| panic!("decoder blew up")).await;
        assert_eq!(got, Err(MediaRefusal::Corrupt));
        assert!(pool.try_acquire().is_ok(), "permit released after a panic");
    }

    #[tokio::test]
    async fn permit_runs_the_real_ingest() {
        let pool = IngestPool::new(1);
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/media/accepted/pixel.webp"),
        )
        .unwrap();
        let out = pool.ingest(bytes).await.unwrap();
        assert_eq!(out.content_type, "image/webp");
    }
}
