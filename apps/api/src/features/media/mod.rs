//! Media (uploaded images and documents): sniffing, safe ingest, storage and serving (005 R7).

pub mod filename;
pub mod ingest;
pub mod pool;
pub mod routes;
pub mod serve;
pub mod sniff;
pub mod store;
pub mod sweep;

use std::path::PathBuf;
use std::sync::Arc;

use pool::IngestPool;
use store::{DiskStore, MediaStore};

/// What the media routes share: the byte store and the ingest limiter.
#[derive(Clone)]
pub struct Media {
    pub store: Arc<dyn MediaStore>,
    pub ingest: IngestPool,
}

impl Media {
    pub fn new(store: Arc<dyn MediaStore>, ingest: IngestPool) -> Self {
        Self { store, ingest }
    }

    /// A disk store at `root` with the default ingest limit.
    pub fn on_disk(root: impl Into<PathBuf>) -> Self {
        Self::new(Arc::new(DiskStore::new(root)), IngestPool::default())
    }

    pub fn from_config(config: &crate::config::Config) -> Self {
        Self::new(
            Arc::new(DiskStore::new(config.media_root.clone())),
            IngestPool::new(config.media_ingest_permits),
        )
    }
}
