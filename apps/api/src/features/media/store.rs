//! Media bytes on disk (T019; research R7, R8; FR-022, FR-023).
//!
//! Layout under `MEDIA_ROOT` (the `media` volume, mounted in the `api` container only):
//!
//! ```text
//! tmp/<uuid>.<random>/          files being written; never served
//! objects/<uuid>/original.<ext> the stored master (re-encoded image or rewritten PDF)
//! objects/<uuid>/<width>.webp   image variants
//! ```
//!
//! Paths are built only from the asset id, a variant width and a fixed extension; no client value
//! (upload name, URL segment) ever reaches the file system (security review, requirement 1).
//!
//! Atomicity (FR-023): an upload is [`stage`](MediaStore::stage)d into a fresh `tmp/` directory
//! (files created with `O_EXCL`, synced), the database row is committed, and only then is the
//! directory [`commit`](MediaStore::commit)ted (renamed) into `objects/`. A [`Staged`] that is
//! dropped without a commit — a refusal, a database error, a client that went away — removes its
//! directory. A crash between the two leaves either a `tmp/` entry (removed by the sweep after an
//! hour) or a row whose files are missing (served as 404). An `objects/` directory without a row
//! is removed by the sweep ([`super::sweep`]).
//!
//! All methods block: call them from `spawn_blocking`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use uuid::Uuid;

use super::ingest::{Ingested, Kind};

const TMP: &str = "tmp";
const OBJECTS: &str = "objects";

/// Extension of a stored master, from its sniffed content type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ext {
    Jpg,
    Png,
    Webp,
    Pdf,
}

impl Ext {
    pub fn from_content_type(content_type: &str) -> Option<Self> {
        match content_type {
            "image/jpeg" => Some(Self::Jpg),
            "image/png" => Some(Self::Png),
            "image/webp" => Some(Self::Webp),
            "application/pdf" => Some(Self::Pdf),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Jpg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
            Self::Pdf => "pdf",
        }
    }

    /// The stored master's content type, as a static header value.
    pub fn content_type(self) -> &'static str {
        match self {
            Self::Jpg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
            Self::Pdf => "application/pdf",
        }
    }
}

/// One stored file of an asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoredFile {
    Original(Ext),
    /// A WebP variant of this width.
    Variant(u32),
}

impl StoredFile {
    pub fn file_name(self) -> String {
        match self {
            Self::Original(ext) => format!("original.{}", ext.as_str()),
            Self::Variant(width) => format!("{width}.webp"),
        }
    }
}

/// Files written to `tmp/` and not yet visible. Dropping it without
/// [`commit`](MediaStore::commit) deletes them.
#[derive(Debug)]
pub struct Staged {
    id: Uuid,
    dir: PathBuf,
    committed: bool,
}

impl Staged {
    pub fn id(&self) -> Uuid {
        self.id
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if !self.committed
            && let Err(e) = fs::remove_dir_all(&self.dir)
            && e.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!(error = %e.kind(), "media: staged upload not removed; the sweep will");
        }
    }
}

/// What a tmp sweep removed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TmpSweep {
    pub removed: usize,
}

/// The storage extension point (R8): one disk implementation today.
pub trait MediaStore: Send + Sync + 'static {
    /// Writes the master and every variant of `ingested` for asset `id` into a fresh `tmp/`
    /// directory. Nothing is visible until [`commit`](Self::commit).
    fn stage(&self, id: Uuid, ingested: &Ingested) -> io::Result<Staged>;
    /// Makes staged files the asset's files, replacing any previous ones (replace keeps the id).
    /// Call only after the database row is committed.
    fn commit(&self, staged: Staged) -> io::Result<()>;
    /// The bytes of one file, `None` if it does not exist.
    fn read(&self, id: Uuid, file: StoredFile) -> io::Result<Option<Vec<u8>>>;
    /// Removes every file of the asset. Missing is not an error. For orphans only: a deleted
    /// asset's files go to [`trash`](Self::trash).
    fn delete(&self, id: Uuid) -> io::Result<()>;
    /// Moves the asset's files to `trash/<id>.<unix seconds>/` (deferred deletion, so a backup
    /// taken during a delete never references a missing file). Missing is not an error.
    fn trash(&self, id: Uuid) -> io::Result<()>;
    /// Removes `trash/` entries trashed more than `older_than` ago (age from the name).
    fn sweep_trash(&self, older_than: Duration) -> io::Result<TmpSweep>;
    /// Ids that have an `objects/` directory.
    fn object_ids(&self) -> io::Result<Vec<Uuid>>;
    /// Removes `tmp/` entries last modified more than `older_than` ago.
    fn sweep_tmp(&self, older_than: Duration) -> io::Result<TmpSweep>;
}

/// [`MediaStore`] on a local directory.
#[derive(Debug, Clone)]
pub struct DiskStore {
    root: PathBuf,
}

fn random_suffix() -> io::Result<String> {
    let bytes = crate::core::random::bytes::<8>().map_err(io::Error::other)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn sync_dir(dir: &Path) -> io::Result<()> {
    File::open(dir)?.sync_all()
}

fn write_new(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dir.join(name))?;
    f.write_all(bytes)?;
    f.sync_all()
}

impl DiskStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn tmp(&self) -> PathBuf {
        self.root.join(TMP)
    }

    fn objects(&self) -> PathBuf {
        self.root.join(OBJECTS)
    }

    fn object_dir(&self, id: Uuid) -> PathBuf {
        // `Uuid`'s hyphenated form: hex digits and '-', never a path separator.
        self.objects().join(id.hyphenated().to_string())
    }

    fn ensure_layout(&self) -> io::Result<()> {
        fs::create_dir_all(self.tmp())?;
        fs::create_dir_all(self.objects())
    }
}

impl MediaStore for DiskStore {
    fn stage(&self, id: Uuid, ingested: &Ingested) -> io::Result<Staged> {
        self.ensure_layout()?;
        let dir = self
            .tmp()
            .join(format!("{}.{}", id.hyphenated(), random_suffix()?));
        fs::create_dir(&dir)?; // fails if it exists: never write into someone else's directory
        let staged = Staged {
            id,
            dir,
            committed: false,
        };
        let ext = Ext::from_content_type(ingested.content_type)
            .ok_or_else(|| io::Error::other("unknown content type"))?;
        write_new(
            &staged.dir,
            &StoredFile::Original(ext).file_name(),
            &ingested.master,
        )?;
        if ingested.kind == Kind::Image {
            for v in &ingested.variants {
                write_new(
                    &staged.dir,
                    &StoredFile::Variant(v.width).file_name(),
                    &v.bytes,
                )?;
            }
        }
        sync_dir(&staged.dir)?;
        Ok(staged)
    }

    fn commit(&self, mut staged: Staged) -> io::Result<()> {
        self.ensure_layout()?;
        let target = self.object_dir(staged.id);
        // Replace: move the old files aside first (rename cannot overwrite a non-empty dir).
        let old = self.tmp().join(format!(
            "{}.old-{}",
            staged.id.hyphenated(),
            random_suffix()?
        ));
        let had_old = match fs::rename(&target, &old) {
            Ok(()) => true,
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => return Err(e),
        };
        fs::rename(&staged.dir, &target)?;
        staged.committed = true;
        sync_dir(&self.objects())?;
        if had_old && let Err(e) = fs::remove_dir_all(&old) {
            tracing::warn!(error = %e.kind(), "media: replaced files not removed; the sweep will");
        }
        Ok(())
    }

    fn read(&self, id: Uuid, file: StoredFile) -> io::Result<Option<Vec<u8>>> {
        match fs::read(self.object_dir(id).join(file.file_name())) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn delete(&self, id: Uuid) -> io::Result<()> {
        match fs::remove_dir_all(self.object_dir(id)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    fn trash(&self, id: Uuid) -> io::Result<()> {
        let from = self.object_dir(id);
        if !from.exists() {
            return Ok(());
        }
        let trash = self.root.join("trash");
        fs::create_dir_all(&trash)?;
        let secs = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        // The random part keeps two deletes of one id in one second apart.
        let to = trash.join(format!("{id}.{secs}.{}", random_suffix()?));
        match fs::rename(&from, &to) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            other => other?,
        }
        sync_dir(&trash)?;
        sync_dir(&self.objects())
    }

    fn sweep_trash(&self, older_than: Duration) -> io::Result<TmpSweep> {
        let rd = match fs::read_dir(self.root.join("trash")) {
            Ok(rd) => rd,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(TmpSweep::default()),
            Err(e) => return Err(e),
        };
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mut report = TmpSweep::default();
        for entry in rd {
            let entry = entry?;
            // `<uuid>.<secs>.<random>`: a rename keeps the directory's mtime, so the name
            // carries when it was trashed. Unrecognised names are left for the operator.
            let name = entry.file_name();
            let Some(secs) = name
                .to_str()
                .and_then(|n| n.split('.').nth(1))
                .and_then(|t| t.parse::<u64>().ok())
            else {
                continue;
            };
            if now.saturating_sub(secs) < older_than.as_secs() {
                continue;
            }
            match fs::remove_dir_all(entry.path()) {
                Ok(()) => report.removed += 1,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        Ok(report)
    }

    fn object_ids(&self) -> io::Result<Vec<Uuid>> {
        let rd = match fs::read_dir(self.objects()) {
            Ok(rd) => rd,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut ids = Vec::new();
        for entry in rd {
            let entry = entry?;
            if let Some(id) = entry
                .file_name()
                .to_str()
                .and_then(|n| Uuid::try_parse(n).ok())
                && entry.file_type()?.is_dir()
            {
                ids.push(id);
            }
        }
        ids.sort();
        Ok(ids)
    }

    fn sweep_tmp(&self, older_than: Duration) -> io::Result<TmpSweep> {
        let rd = match fs::read_dir(self.tmp()) {
            Ok(rd) => rd,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(TmpSweep::default()),
            Err(e) => return Err(e),
        };
        let now = SystemTime::now();
        let mut report = TmpSweep::default();
        for entry in rd {
            let entry = entry?;
            let meta = entry.metadata()?;
            let age = meta
                .modified()
                .ok()
                .and_then(|m| now.duration_since(m).ok())
                .unwrap_or(Duration::ZERO);
            if age < older_than {
                continue;
            }
            let path = entry.path();
            let removed = if meta.is_dir() {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            };
            match removed {
                Ok(()) => report.removed += 1,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        Ok(report)
    }
}

/// Deletes `objects/` directories whose id is not in `known` (the sweep queries the rows).
pub fn remove_orphans(
    store: &dyn MediaStore,
    candidates: &[Uuid],
    known: &[Uuid],
) -> io::Result<usize> {
    let mut removed = 0;
    for id in candidates.iter().filter(|id| !known.contains(id)) {
        store.delete(*id)?;
        removed += 1;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::media::ingest::{Variant, ingest};

    fn root() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nnk-media-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn image() -> Ingested {
        let bytes = fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/media/accepted/text-chunk.png"),
        )
        .unwrap();
        ingest(&bytes).unwrap()
    }

    fn entries(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(dir)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }

    #[test]
    fn stage_then_commit_makes_files_readable() {
        let r = root();
        let store = DiskStore::new(&r);
        let id = Uuid::new_v4();
        let ing = image();
        let staged = store.stage(id, &ing).unwrap();
        // Not visible before the commit.
        assert_eq!(
            store.read(id, StoredFile::Original(Ext::Png)).unwrap(),
            None
        );
        store.commit(staged).unwrap();
        assert_eq!(
            store.read(id, StoredFile::Original(Ext::Png)).unwrap(),
            Some(ing.master.clone())
        );
        let w = ing.variants[0].width;
        assert_eq!(
            store.read(id, StoredFile::Variant(w)).unwrap(),
            Some(ing.variants[0].bytes.clone())
        );
        assert_eq!(entries(&r.join(TMP)), Vec::<String>::new(), "tmp is empty");
        assert_eq!(store.object_ids().unwrap(), vec![id]);
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn an_interrupted_upload_leaves_nothing_fr023() {
        let r = root();
        let store = DiskStore::new(&r);
        let id = Uuid::new_v4();
        let staged = store.stage(id, &image()).unwrap();
        assert_eq!(entries(&r.join(TMP)).len(), 1);
        drop(staged); // refusal, database error or a client that went away
        assert_eq!(entries(&r.join(TMP)), Vec::<String>::new());
        assert_eq!(entries(&r.join(OBJECTS)), Vec::<String>::new());
        assert_eq!(
            store.read(id, StoredFile::Original(Ext::Png)).unwrap(),
            None
        );
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn replace_keeps_the_id_and_drops_old_variants() {
        let r = root();
        let store = DiskStore::new(&r);
        let id = Uuid::new_v4();
        let mut first = image();
        first.variants.push(Variant {
            width: 999,
            height: 1,
            bytes: b"old".to_vec(),
        });
        store.commit(store.stage(id, &first).unwrap()).unwrap();
        assert!(store.read(id, StoredFile::Variant(999)).unwrap().is_some());
        let second = image();
        store.commit(store.stage(id, &second).unwrap()).unwrap();
        assert_eq!(store.read(id, StoredFile::Variant(999)).unwrap(), None);
        assert!(
            store
                .read(id, StoredFile::Original(Ext::Png))
                .unwrap()
                .is_some()
        );
        assert_eq!(
            entries(&r.join(TMP)),
            Vec::<String>::new(),
            "old files removed"
        );
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn documents_store_only_the_master() {
        let r = root();
        let store = DiskStore::new(&r);
        let id = Uuid::new_v4();
        let pdf = fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/media/accepted/metadata.pdf"),
        )
        .unwrap();
        store
            .commit(store.stage(id, &ingest(&pdf).unwrap()).unwrap())
            .unwrap();
        assert_eq!(
            entries(&r.join(OBJECTS).join(id.to_string())),
            vec!["original.pdf"]
        );
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn delete_and_orphan_removal() {
        let r = root();
        let store = DiskStore::new(&r);
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        for id in [a, b] {
            store.commit(store.stage(id, &image()).unwrap()).unwrap();
        }
        // A stray non-uuid directory is ignored, never deleted.
        fs::create_dir(r.join(OBJECTS).join("lost+found")).unwrap();
        let candidates = store.object_ids().unwrap();
        assert_eq!(candidates.len(), 2);
        assert_eq!(remove_orphans(&store, &candidates, &[a]).unwrap(), 1);
        assert_eq!(store.object_ids().unwrap(), vec![a]);
        store.delete(a).unwrap();
        store.delete(a).unwrap(); // idempotent
        assert_eq!(entries(&r.join(OBJECTS)), vec!["lost+found"]);
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn sweep_removes_only_old_tmp_entries() {
        let r = root();
        let store = DiskStore::new(&r);
        // A staged upload that a crash left behind (forgotten, never dropped).
        std::mem::forget(store.stage(Uuid::new_v4(), &image()).unwrap());
        fs::write(r.join(TMP).join("stray"), b"x").unwrap();
        assert_eq!(
            store.sweep_tmp(Duration::from_secs(3600)).unwrap(),
            TmpSweep { removed: 0 },
            "young entries stay"
        );
        assert_eq!(
            store.sweep_tmp(Duration::ZERO).unwrap(),
            TmpSweep { removed: 2 }
        );
        assert_eq!(entries(&r.join(TMP)), Vec::<String>::new());
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn file_names_come_only_from_id_width_and_extension() {
        assert_eq!(StoredFile::Original(Ext::Jpg).file_name(), "original.jpg");
        assert_eq!(StoredFile::Variant(320).file_name(), "320.webp");
        assert_eq!(Ext::from_content_type("image/svg+xml"), None);
        let store = DiskStore::new("/m");
        let id = Uuid::nil();
        assert_eq!(
            store.object_dir(id),
            Path::new("/m/objects/00000000-0000-0000-0000-000000000000")
        );
    }
}
