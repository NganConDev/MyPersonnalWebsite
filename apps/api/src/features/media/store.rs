//! Media bytes on disk (T019; research R7, R8; FR-022, FR-023; security review N5).
//!
//! Layout under `MEDIA_ROOT` (the `media` volume, mounted in the `api` container only):
//!
//! ```text
//! tmp/<uuid>.<random>/                    files being written; never served
//! objects/<uuid>/<sha256-hex>/original.<ext>  the stored master (re-encoded image or rewritten PDF)
//! objects/<uuid>/<sha256-hex>/<width>.webp    image variants
//! trash/<uuid>.<secs>.<random>[.<sha8>|.legacy]  deferred deletions (48 h)
//! ```
//!
//! Content-addressed (N5): the directory is named by the full SHA-256 of the master, and every
//! reader names the hash its database row holds, so the bytes served are always the bytes of that
//! hash. Paths are built only from the asset id, that hash, a variant width and a fixed
//! extension; no client value (upload name, URL segment) ever reaches the file system.
//!
//! Atomicity (FR-023): an upload is [`stage`](MediaStore::stage)d into a fresh `tmp/` directory
//! (files created with `O_EXCL`, synced) and [`place`](MediaStore::place)d — one directory
//! rename, parents synced — *before* its row is written. The row therefore never names a hash
//! whose directory is incomplete. A [`Staged`] dropped without a placement removes its
//! directory. A crash leaves a `tmp/` entry, or a placed directory no row names; the sweep
//! ([`super::sweep`]) removes both after a grace period.
//!
//! Stacks from before N5 hold flat files, `objects/<uuid>/original.<ext>`. They are read only
//! when the original's hash equals the row's (a matching original vouches for its siblings: the
//! old writer committed them in one rename), and the sweep adopts them into a hash directory.
//!
//! All methods block: call them from `spawn_blocking`.

use std::fs::{self, File, FileTimes, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use uuid::Uuid;

use super::ingest::{Ingested, Kind, digest};

const TMP: &str = "tmp";
const OBJECTS: &str = "objects";
const TRASH: &str = "trash";
const ADOPT_PREFIX: &str = ".adopt-";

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

/// Lower-case hex of a hash: the name of its directory.
pub fn hex(sha: &[u8]) -> String {
    sha.iter().map(|b| format!("{b:02x}")).collect()
}

fn is_hash_name(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Files written to `tmp/` and not yet visible. Dropping it without
/// [`place`](MediaStore::place) deletes them.
#[derive(Debug)]
pub struct Staged {
    id: Uuid,
    sha256: [u8; 32],
    dir: PathBuf,
    placed: bool,
}

impl Staged {
    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn sha256(&self) -> [u8; 32] {
        self.sha256
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if !self.placed
            && let Err(e) = fs::remove_dir_all(&self.dir)
            && e.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!(error = %e.kind(), "media: staged upload not removed; the sweep will");
        }
    }
}

/// What a tmp or trash sweep removed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TmpSweep {
    pub removed: usize,
}

/// What the sweep did to the files of one asset that has a row.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AssetSweep {
    /// Hash directories other than the row's, past the grace period, moved to trash.
    pub stale_trashed: usize,
    /// Flat (pre-N5) files linked into the row's hash directory.
    pub adopted: bool,
    /// Flat files moved to trash: adopted, or stale because the row moved to another hash.
    pub legacy_trashed: bool,
    /// Flat files left in place: their original does not match the row and no directory of the
    /// row's hash exists. Reads of them answer 404.
    pub legacy_left: bool,
}

/// The storage extension point (R8): one disk implementation today.
pub trait MediaStore: Send + Sync + 'static {
    /// Writes the master and every variant of `ingested` for asset `id` into a fresh `tmp/`
    /// directory. Nothing is visible until [`place`](Self::place).
    fn stage(&self, id: Uuid, ingested: &Ingested) -> io::Result<Staged>;
    /// Makes staged files the files of `(id, sha256)` with one rename, syncing the parents. If
    /// that hash directory exists already (the same bytes again), it is kept, its modification
    /// time moved to now, and the staged copy dropped. Call *before* the row names the hash.
    fn place(&self, staged: Staged) -> io::Result<()>;
    /// The bytes of one file of the hash `sha256`, `None` if it does not exist.
    fn read(&self, id: Uuid, sha256: &[u8], file: StoredFile) -> io::Result<Option<Vec<u8>>>;
    /// Moves every file of the asset (all hashes) to `trash/<id>.<secs>.<random>` (deferred
    /// deletion, so a backup taken during a delete never references a missing file). Missing is
    /// not an error.
    fn trash(&self, id: Uuid) -> io::Result<()>;
    /// Removes `trash/` entries trashed more than `older_than` ago (age from the name).
    fn sweep_trash(&self, older_than: Duration) -> io::Result<TmpSweep>;
    /// Ids that have an `objects/` directory.
    fn object_ids(&self) -> io::Result<Vec<Uuid>>;
    /// Removes `tmp/` entries last modified more than `older_than` ago.
    fn sweep_tmp(&self, older_than: Duration) -> io::Result<TmpSweep>;
    /// For an id with no row: moves its directory to trash once it and every entry in it are
    /// older than `grace`. Returns whether it did.
    fn sweep_orphan(&self, id: Uuid, grace: Duration) -> io::Result<bool>;
    /// For an id whose row names `sha256`, with the row locked by the caller: trashes other hash
    /// directories older than `grace`, and adopts or trashes flat (pre-N5) files.
    fn sweep_asset(&self, id: Uuid, sha256: &[u8], grace: Duration) -> io::Result<AssetSweep>;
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

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Whether `path` was modified less than `grace` ago (a missing path is not young).
fn young(path: &Path, grace: Duration) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(meta
            .modified()
            .ok()
            .and_then(|m| SystemTime::now().duration_since(m).ok())
            .is_none_or(|age| age < grace)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

fn not_found_is_none<T>(r: io::Result<T>) -> io::Result<Option<T>> {
    match r {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// The flat files of a pre-N5 asset directory: `original.<ext>` and `<width>.webp`.
fn flat_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let Some(rd) = not_found_is_none(fs::read_dir(dir))? else {
        return Ok(Vec::new());
    };
    let mut files = Vec::new();
    for entry in rd {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with("original.") || name.ends_with(".webp") {
            files.push(entry.path());
        }
    }
    files.sort();
    Ok(files)
}

fn is_original(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("original."))
}

/// Whether the flat original in `files` hashes to `sha256`.
fn flat_original_matches(files: &[PathBuf], sha256: &[u8; 32]) -> io::Result<bool> {
    let Some(original) = files.iter().find(|p| is_original(p)) else {
        return Ok(false);
    };
    Ok(not_found_is_none(fs::read(original))?.is_some_and(|bytes| digest(&bytes) == *sha256))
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

    fn hash_dir(&self, id: Uuid, sha256: &[u8; 32]) -> PathBuf {
        self.object_dir(id).join(hex(sha256))
    }

    fn ensure_layout(&self) -> io::Result<()> {
        fs::create_dir_all(self.tmp())?;
        fs::create_dir_all(self.objects())
    }

    /// A fresh trash path `trash/<id>.<secs>.<random>[.<tag>]`: `<secs>` stays the second
    /// dot-separated field, which [`MediaStore::sweep_trash`] reads.
    fn trash_path(&self, id: Uuid, tag: Option<&str>) -> io::Result<PathBuf> {
        let trash = self.root.join(TRASH);
        fs::create_dir_all(&trash)?;
        let mut name = format!("{id}.{}.{}", unix_secs(), random_suffix()?);
        if let Some(tag) = tag {
            name.push('.');
            name.push_str(tag);
        }
        Ok(trash.join(name))
    }

    /// Pre-N5 read: the flat file, only if the flat original's hash is the row's.
    fn read_legacy(
        &self,
        id: Uuid,
        sha256: &[u8; 32],
        file: StoredFile,
    ) -> io::Result<Option<Vec<u8>>> {
        let dir = self.object_dir(id);
        let files = flat_files(&dir)?;
        if files.is_empty() {
            return Ok(None);
        }
        if !flat_original_matches(&files, sha256)? {
            tracing::warn!(media_id = %id, "legacy media hash mismatch");
            return Ok(None);
        }
        not_found_is_none(fs::read(dir.join(file.file_name())))
    }

    /// Moves flat files into one trash directory (`.legacy`), never deleting them outright.
    fn trash_flat(&self, id: Uuid, files: &[PathBuf]) -> io::Result<()> {
        let to = self.trash_path(id, Some("legacy"))?;
        fs::create_dir(&to)?;
        for f in files {
            if let Some(name) = f.file_name() {
                match fs::rename(f, to.join(name)) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                    _ => {}
                }
            }
        }
        sync_dir(&to)?;
        sync_dir(&self.object_dir(id))
    }

    /// Links the flat files into `objects/<id>/<sha>/` through a temporary directory and one
    /// rename, so both paths stay readable throughout.
    fn adopt(&self, id: Uuid, sha256: &[u8; 32], files: &[PathBuf]) -> io::Result<bool> {
        let dir = self.object_dir(id);
        let target = self.hash_dir(id, sha256);
        let tmp = dir.join(format!("{ADOPT_PREFIX}{}", random_suffix()?));
        fs::create_dir(&tmp)?;
        let linked = (|| {
            for f in files {
                if let Some(name) = f.file_name() {
                    fs::hard_link(f, tmp.join(name))?;
                }
            }
            sync_dir(&tmp)?;
            fs::rename(&tmp, &target)
        })();
        match linked {
            Ok(()) => {
                sync_dir(&dir)?;
                Ok(true)
            }
            Err(e) => {
                let _ = fs::remove_dir_all(&tmp);
                if target.is_dir() { Ok(false) } else { Err(e) }
            }
        }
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
            sha256: ingested.sha256,
            dir,
            placed: false,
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

    fn place(&self, mut staged: Staged) -> io::Result<()> {
        self.ensure_layout()?;
        let dir = self.object_dir(staged.id);
        match fs::create_dir(&dir) {
            Ok(()) => sync_dir(&self.objects())?,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        let target = self.hash_dir(staged.id, &staged.sha256);
        let renamed = if target.is_dir() {
            Err(io::Error::from(io::ErrorKind::AlreadyExists))
        } else {
            fs::rename(&staged.dir, &target)
        };
        match renamed {
            Ok(()) => {
                staged.placed = true;
                sync_dir(&dir)?;
                sync_dir(&self.objects())
            }
            // The same bytes are there already (re-upload, or A → B → A): keep that directory
            // and make it young again, so the sweep's grace period covers it (N5 design §2).
            Err(_) if target.is_dir() => {
                File::open(&target)?.set_times(FileTimes::new().set_modified(SystemTime::now()))
            }
            Err(e) => Err(e),
        }
    }

    fn read(&self, id: Uuid, sha256: &[u8], file: StoredFile) -> io::Result<Option<Vec<u8>>> {
        let Ok(sha256) = <[u8; 32]>::try_from(sha256) else {
            return Ok(None);
        };
        let dir = self.hash_dir(id, &sha256);
        match not_found_is_none(fs::read(dir.join(file.file_name())))? {
            Some(bytes) => Ok(Some(bytes)),
            None if dir.is_dir() => Ok(None),
            None => self.read_legacy(id, &sha256, file),
        }
    }

    fn trash(&self, id: Uuid) -> io::Result<()> {
        let from = self.object_dir(id);
        if !from.exists() {
            return Ok(());
        }
        // The random part keeps two deletes of one id in one second apart.
        let to = self.trash_path(id, None)?;
        match fs::rename(&from, &to) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            other => other?,
        }
        sync_dir(&self.root.join(TRASH))?;
        sync_dir(&self.objects())
    }

    fn sweep_trash(&self, older_than: Duration) -> io::Result<TmpSweep> {
        let Some(rd) = not_found_is_none(fs::read_dir(self.root.join(TRASH)))? else {
            return Ok(TmpSweep::default());
        };
        let now = unix_secs();
        let mut report = TmpSweep::default();
        for entry in rd {
            let entry = entry?;
            // `<uuid>.<secs>.<random>[.<tag>]`: a rename keeps the directory's mtime, so the name
            // carries when it was trashed. Unrecognised names are left for the operator.
            let name = entry.file_name();
            let Some(secs) = trashed_at(&name.to_string_lossy()) else {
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
        let Some(rd) = not_found_is_none(fs::read_dir(self.objects()))? else {
            return Ok(Vec::new());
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
        let Some(rd) = not_found_is_none(fs::read_dir(self.tmp()))? else {
            return Ok(TmpSweep::default());
        };
        let mut report = TmpSweep::default();
        for entry in rd {
            let entry = entry?;
            let path = entry.path();
            if young(&path, older_than)? {
                continue;
            }
            let removed = if entry.file_type()?.is_dir() {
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

    fn sweep_orphan(&self, id: Uuid, grace: Duration) -> io::Result<bool> {
        let dir = self.object_dir(id);
        let Some(rd) = not_found_is_none(fs::read_dir(&dir))? else {
            return Ok(false);
        };
        for entry in rd {
            if young(&entry?.path(), grace)? {
                return Ok(false);
            }
        }
        // Re-read just before acting: a placement may have landed meanwhile.
        if young(&dir, grace)? {
            return Ok(false);
        }
        self.trash(id)?;
        Ok(true)
    }

    fn sweep_asset(&self, id: Uuid, sha256: &[u8], grace: Duration) -> io::Result<AssetSweep> {
        let mut report = AssetSweep::default();
        let Ok(sha256) = <[u8; 32]>::try_from(sha256) else {
            return Ok(report);
        };
        let dir = self.object_dir(id);
        let want = hex(&sha256);
        let Some(rd) = not_found_is_none(fs::read_dir(&dir))? else {
            return Ok(report);
        };
        let mut stale = Vec::new();
        let mut adoptions = Vec::new();
        for entry in rd {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_hash_name(&name) && name != want {
                stale.push((entry.path(), name));
            } else if name.starts_with(ADOPT_PREFIX) {
                adoptions.push(entry.path());
            }
        }
        for (path, name) in stale {
            if young(&path, grace)? {
                continue;
            }
            let to = self.trash_path(id, Some(&name[..8]))?;
            match fs::rename(&path, &to) {
                Ok(()) => report.stale_trashed += 1,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        // An adoption a crash interrupted: hard links only, the flat files are untouched.
        for path in adoptions {
            if !young(&path, grace)? {
                let _ = fs::remove_dir_all(&path);
            }
        }

        let flat = flat_files(&dir)?;
        if !flat.is_empty() {
            let target = self.hash_dir(id, &sha256);
            if !target.is_dir() && flat_original_matches(&flat, &sha256)? {
                report.adopted = self.adopt(id, &sha256, &flat)?;
            }
            if target.is_dir() {
                // Adopted now or earlier, or stale because the row moved to another hash: the
                // row's bytes are in their own directory, so the flat copy is no longer read.
                self.trash_flat(id, &flat)?;
                report.legacy_trashed = true;
            } else {
                tracing::warn!(media_id = %id, "legacy media hash mismatch; files left in place");
                report.legacy_left = true;
            }
        }
        if report.stale_trashed > 0 {
            sync_dir(&dir)?;
        }
        Ok(report)
    }
}

/// The trash time of `<uuid>.<secs>.<random>[.<tag>]`.
fn trashed_at(name: &str) -> Option<u64> {
    name.split('.').nth(1).and_then(|t| t.parse::<u64>().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::media::ingest::ingest;

    struct Root(PathBuf);

    impl Root {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("nnk-media-test-{}", Uuid::new_v4()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fixture(rel: &str) -> Ingested {
        let bytes = fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/media/accepted")
                .join(rel),
        )
        .unwrap();
        ingest(&bytes).unwrap()
    }

    fn image() -> Ingested {
        fixture("text-chunk.png")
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

    fn age(path: &Path, by: Duration) {
        let past = SystemTime::now() - by;
        File::open(path)
            .unwrap()
            .set_times(FileTimes::new().set_modified(past))
            .unwrap();
    }

    fn mtime_age(path: &Path) -> Duration {
        SystemTime::now()
            .duration_since(fs::metadata(path).unwrap().modified().unwrap())
            .unwrap_or_default()
    }

    const HOUR: Duration = Duration::from_secs(3600);

    /// A pre-N5 asset: its files flat in `objects/<id>/`, as the old writer left them.
    fn legacy(store: &DiskStore, id: Uuid, ing: &Ingested) {
        let staged = store.stage(id, ing).unwrap();
        fs::create_dir_all(store.objects()).unwrap();
        fs::rename(&staged.dir, store.object_dir(id)).unwrap();
        std::mem::forget(staged);
    }

    #[test]
    fn stage_then_place_makes_the_hash_directory() {
        let r = Root::new();
        let store = DiskStore::new(&r.0);
        let id = Uuid::new_v4();
        let ing = image();
        let staged = store.stage(id, &ing).unwrap();
        let original = StoredFile::Original(Ext::Png);
        assert_eq!(
            store.read(id, &ing.sha256, original).unwrap(),
            None,
            "not before"
        );
        store.place(staged).unwrap();
        let dir =
            r.0.join(OBJECTS)
                .join(id.to_string())
                .join(hex(&ing.sha256));
        let mut want: Vec<String> = ing
            .variants
            .iter()
            .map(|v| format!("{}.webp", v.width))
            .collect();
        want.push("original.png".into());
        want.sort();
        assert_eq!(entries(&dir), want);
        assert_eq!(
            store.read(id, &ing.sha256, original).unwrap(),
            Some(ing.master.clone())
        );
        let w = ing.variants[0].width;
        assert_eq!(
            store.read(id, &ing.sha256, StoredFile::Variant(w)).unwrap(),
            Some(ing.variants[0].bytes.clone())
        );
        assert_eq!(
            entries(&r.0.join(TMP)),
            Vec::<String>::new(),
            "tmp is empty"
        );
        assert_eq!(store.object_ids().unwrap(), vec![id]);
    }

    #[test]
    fn a_read_names_the_hash_and_never_falls_back_to_another() {
        let r = Root::new();
        let store = DiskStore::new(&r.0);
        let id = Uuid::new_v4();
        let (a, b) = (image(), fixture("pixel.webp"));
        store.place(store.stage(id, &a).unwrap()).unwrap();
        let original = StoredFile::Original(Ext::Png);
        // Another hash, a short hash, or a file this hash does not have: nothing.
        assert_eq!(store.read(id, &b.sha256, original).unwrap(), None);
        assert_eq!(store.read(id, &a.sha256[..8], original).unwrap(), None);
        assert_eq!(
            store
                .read(id, &a.sha256, StoredFile::Variant(9999))
                .unwrap(),
            None
        );
        // Both hashes side by side: each read gets its own bytes.
        store.place(store.stage(id, &b).unwrap()).unwrap();
        assert_eq!(
            store
                .read(id, &b.sha256, StoredFile::Original(Ext::Webp))
                .unwrap(),
            Some(b.master.clone())
        );
        assert_eq!(store.read(id, &a.sha256, original).unwrap(), Some(a.master));
    }

    #[test]
    fn placing_existing_bytes_reuses_the_directory_and_makes_it_young() {
        let r = Root::new();
        let store = DiskStore::new(&r.0);
        let id = Uuid::new_v4();
        let ing = image();
        store.place(store.stage(id, &ing).unwrap()).unwrap();
        let dir = store.hash_dir(id, &ing.sha256);
        age(&dir, 2 * HOUR);
        assert!(mtime_age(&dir) > HOUR);
        store.place(store.stage(id, &ing).unwrap()).unwrap();
        assert!(
            mtime_age(&dir) < Duration::from_secs(60),
            "{:?}",
            mtime_age(&dir)
        );
        assert_eq!(
            entries(&r.0.join(TMP)),
            Vec::<String>::new(),
            "staged copy dropped"
        );
        assert_eq!(entries(&store.object_dir(id)), vec![hex(&ing.sha256)]);
    }

    #[test]
    fn an_interrupted_upload_leaves_nothing_fr023() {
        let r = Root::new();
        let store = DiskStore::new(&r.0);
        let id = Uuid::new_v4();
        let ing = image();
        let staged = store.stage(id, &ing).unwrap();
        assert_eq!(entries(&r.0.join(TMP)).len(), 1);
        drop(staged); // refusal, database error or a client that went away
        assert_eq!(entries(&r.0.join(TMP)), Vec::<String>::new());
        assert_eq!(entries(&r.0.join(OBJECTS)), Vec::<String>::new());
        let original = StoredFile::Original(Ext::Png);
        assert_eq!(store.read(id, &ing.sha256, original).unwrap(), None);
    }

    #[test]
    fn documents_store_only_the_master() {
        let r = Root::new();
        let store = DiskStore::new(&r.0);
        let id = Uuid::new_v4();
        let pdf = fixture("metadata.pdf");
        store.place(store.stage(id, &pdf).unwrap()).unwrap();
        assert_eq!(
            entries(&store.hash_dir(id, &pdf.sha256)),
            vec!["original.pdf"]
        );
    }

    #[test]
    fn trash_names_keep_the_time_second_and_age_out_after_48_hours() {
        let r = Root::new();
        let store = DiskStore::new(&r.0);
        let id = Uuid::new_v4();
        let whole = store.trash_path(id, None).unwrap();
        let one = store.trash_path(id, Some("0123abcd")).unwrap();
        let flat = store.trash_path(id, Some("legacy")).unwrap();
        for p in [&whole, &one, &flat] {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let secs = trashed_at(&name).unwrap();
            assert!(unix_secs().abs_diff(secs) < 60, "{name}");
            fs::create_dir(p).unwrap();
        }
        assert!(one.to_string_lossy().ends_with(".0123abcd"));
        assert_eq!(trashed_at("lost+found"), None);
        let old =
            r.0.join(TRASH)
                .join(format!("{id}.{}.ff.0123abcd", unix_secs() - 49 * 3600));
        fs::create_dir(&old).unwrap();
        fs::create_dir(r.0.join(TRASH).join("operator-notes")).unwrap();
        let retention = Duration::from_secs(48 * 3600);
        assert_eq!(
            store.sweep_trash(retention).unwrap(),
            TmpSweep { removed: 1 }
        );
        assert_eq!(
            entries(&r.0.join(TRASH)).len(),
            4,
            "young and unknown names stay"
        );
        assert_eq!(
            store.sweep_trash(Duration::ZERO).unwrap(),
            TmpSweep { removed: 3 }
        );
        assert_eq!(entries(&r.0.join(TRASH)), vec!["operator-notes"]);
    }

    #[test]
    fn delete_moves_every_hash_to_trash() {
        let r = Root::new();
        let store = DiskStore::new(&r.0);
        let id = Uuid::new_v4();
        store.place(store.stage(id, &image()).unwrap()).unwrap();
        store
            .place(store.stage(id, &fixture("pixel.webp")).unwrap())
            .unwrap();
        store.trash(id).unwrap();
        store.trash(id).unwrap(); // idempotent
        assert_eq!(store.object_ids().unwrap(), Vec::<Uuid>::new());
        let trashed = entries(&r.0.join(TRASH));
        assert_eq!(trashed.len(), 1);
        assert_eq!(
            entries(&r.0.join(TRASH).join(&trashed[0])).len(),
            2,
            "both hashes"
        );
    }

    #[test]
    fn sweep_removes_only_old_tmp_entries() {
        let r = Root::new();
        let store = DiskStore::new(&r.0);
        // A staged upload that a crash left behind (forgotten, never dropped).
        std::mem::forget(store.stage(Uuid::new_v4(), &image()).unwrap());
        fs::write(r.0.join(TMP).join("stray"), b"x").unwrap();
        assert_eq!(
            store.sweep_tmp(HOUR).unwrap(),
            TmpSweep { removed: 0 },
            "young entries stay"
        );
        assert_eq!(
            store.sweep_tmp(Duration::ZERO).unwrap(),
            TmpSweep { removed: 2 }
        );
        assert_eq!(entries(&r.0.join(TMP)), Vec::<String>::new());
    }

    #[test]
    fn an_orphan_is_trashed_only_after_the_grace_period() {
        let r = Root::new();
        let store = DiskStore::new(&r.0);
        let id = Uuid::new_v4();
        let ing = image();
        store.place(store.stage(id, &ing).unwrap()).unwrap();
        // Placed, its row not yet committed: young, kept.
        assert!(!store.sweep_orphan(id, HOUR).unwrap());
        age(&store.hash_dir(id, &ing.sha256), 2 * HOUR);
        assert!(
            !store.sweep_orphan(id, HOUR).unwrap(),
            "the id directory is still young"
        );
        age(&store.object_dir(id), 2 * HOUR);
        assert!(store.sweep_orphan(id, HOUR).unwrap());
        assert_eq!(store.object_ids().unwrap(), Vec::<Uuid>::new());
        assert_eq!(entries(&r.0.join(TRASH)).len(), 1, "trashed, not deleted");
        assert!(
            !store.sweep_orphan(id, HOUR).unwrap(),
            "gone is not an error"
        );
    }

    #[test]
    fn only_old_hashes_other_than_the_rows_are_trashed() {
        let r = Root::new();
        let store = DiskStore::new(&r.0);
        let id = Uuid::new_v4();
        let (a, b) = (image(), fixture("pixel.webp"));
        store.place(store.stage(id, &a).unwrap()).unwrap();
        store.place(store.stage(id, &b).unwrap()).unwrap();
        // The row is on b; a is young: kept for requests that already read it.
        let kept = store.sweep_asset(id, &b.sha256, HOUR).unwrap();
        assert_eq!(kept, AssetSweep::default());
        age(&store.hash_dir(id, &a.sha256), 2 * HOUR);
        age(&store.hash_dir(id, &b.sha256), 2 * HOUR);
        let swept = store.sweep_asset(id, &b.sha256, HOUR).unwrap();
        assert_eq!(swept.stale_trashed, 1);
        assert_eq!(
            entries(&store.object_dir(id)),
            vec![hex(&b.sha256)],
            "the row's stays"
        );
        let trashed = entries(&r.0.join(TRASH));
        assert!(trashed[0].ends_with(&hex(&a.sha256)[..8]), "{trashed:?}");
        // A stray directory that is not a hash is left alone.
        fs::create_dir(store.object_dir(id).join("notes")).unwrap();
        assert_eq!(
            store
                .sweep_asset(id, &b.sha256, Duration::ZERO)
                .unwrap()
                .stale_trashed,
            0
        );
    }

    #[test]
    fn a_legacy_asset_is_read_only_when_its_original_matches_the_row() {
        let r = Root::new();
        let store = DiskStore::new(&r.0);
        let id = Uuid::new_v4();
        let ing = image();
        legacy(&store, id, &ing);
        let original = StoredFile::Original(Ext::Png);
        let w = ing.variants[0].width;
        assert_eq!(
            store.read(id, &ing.sha256, original).unwrap(),
            Some(ing.master.clone())
        );
        assert_eq!(
            store.read(id, &ing.sha256, StoredFile::Variant(w)).unwrap(),
            Some(ing.variants[0].bytes.clone())
        );
        // Another hash (the row moved on, or the file was altered): fail closed.
        let other = fixture("pixel.webp");
        assert_eq!(store.read(id, &other.sha256, original).unwrap(), None);
        assert_eq!(
            store
                .read(id, &other.sha256, StoredFile::Variant(w))
                .unwrap(),
            None
        );
    }

    #[test]
    fn adoption_links_legacy_files_into_the_hash_directory_once() {
        let r = Root::new();
        let store = DiskStore::new(&r.0);
        let id = Uuid::new_v4();
        let ing = image();
        legacy(&store, id, &ing);
        let flat = entries(&store.object_dir(id));
        let swept = store.sweep_asset(id, &ing.sha256, HOUR).unwrap();
        assert_eq!(
            swept,
            AssetSweep {
                adopted: true,
                legacy_trashed: true,
                ..AssetSweep::default()
            }
        );
        assert_eq!(entries(&store.object_dir(id)), vec![hex(&ing.sha256)]);
        assert_eq!(entries(&store.hash_dir(id, &ing.sha256)), flat);
        let trashed = entries(&r.0.join(TRASH));
        assert_eq!(trashed.len(), 1);
        assert!(trashed[0].ends_with(".legacy"), "{trashed:?}");
        assert_eq!(
            entries(&r.0.join(TRASH).join(&trashed[0])),
            flat,
            "kept 48 h, not deleted"
        );
        let original = StoredFile::Original(Ext::Png);
        assert_eq!(
            store.read(id, &ing.sha256, original).unwrap(),
            Some(ing.master.clone())
        );
        // A second run changes nothing.
        assert_eq!(
            store.sweep_asset(id, &ing.sha256, HOUR).unwrap(),
            AssetSweep::default()
        );
        assert_eq!(entries(&r.0.join(TRASH)).len(), 1);
    }

    #[test]
    fn legacy_files_that_do_not_match_are_left_untouched() {
        let r = Root::new();
        let store = DiskStore::new(&r.0);
        let id = Uuid::new_v4();
        let ing = image();
        legacy(&store, id, &ing);
        let before = entries(&store.object_dir(id));
        let other = fixture("pixel.webp");
        let swept = store
            .sweep_asset(id, &other.sha256, Duration::ZERO)
            .unwrap();
        assert_eq!(
            swept,
            AssetSweep {
                legacy_left: true,
                ..AssetSweep::default()
            }
        );
        assert_eq!(entries(&store.object_dir(id)), before);
        assert_eq!(entries(&r.0.join(TRASH)), Vec::<String>::new());
    }

    #[test]
    fn replacing_a_legacy_asset_makes_its_flat_files_stale() {
        let r = Root::new();
        let store = DiskStore::new(&r.0);
        let id = Uuid::new_v4();
        let (a, b) = (image(), fixture("pixel.webp"));
        legacy(&store, id, &a);
        store.place(store.stage(id, &b).unwrap()).unwrap(); // the replace; the row is now on b
        let webp = StoredFile::Original(Ext::Webp);
        assert_eq!(
            store.read(id, &b.sha256, webp).unwrap(),
            Some(b.master.clone())
        );
        let swept = store.sweep_asset(id, &b.sha256, HOUR).unwrap();
        assert_eq!(
            swept,
            AssetSweep {
                legacy_trashed: true,
                ..AssetSweep::default()
            }
        );
        assert_eq!(entries(&store.object_dir(id)), vec![hex(&b.sha256)]);
        assert_eq!(store.read(id, &b.sha256, webp).unwrap(), Some(b.master));
    }

    #[test]
    fn paths_come_only_from_id_hash_width_and_extension() {
        assert_eq!(StoredFile::Original(Ext::Jpg).file_name(), "original.jpg");
        assert_eq!(StoredFile::Variant(320).file_name(), "320.webp");
        assert_eq!(Ext::from_content_type("image/svg+xml"), None);
        let store = DiskStore::new("/m");
        let id = Uuid::nil();
        assert_eq!(
            store.hash_dir(id, &[0xab; 32]),
            Path::new("/m/objects/00000000-0000-0000-0000-000000000000").join("ab".repeat(32))
        );
        assert!(is_hash_name(&"ab".repeat(32)));
        assert!(!is_hash_name(&"AB".repeat(32)));
        assert!(!is_hash_name("../etc"));
    }
}
