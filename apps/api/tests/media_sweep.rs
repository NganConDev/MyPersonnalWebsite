//! Feature 005 T019 (FR-023) and security review N5: the hourly media sweep against a real
//! database. Files are placed before their row, so the sweep works by age and by the row's hash.
mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use api::features::media::ingest::{Ingested, ingest};
use api::features::media::store::{DiskStore, Ext, MediaStore, StoredFile, hex};
use api::features::media::sweep::{Ages, LOCK_KEY, Report, Run, TRASH_MAX_AGE, run_once};
use common::*;
use sqlx::PgPool;
use uuid::Uuid;

const HOUR: Duration = Duration::from_secs(3600);

struct Root(PathBuf);

impl Root {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("nnk-sweep-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn store(&self) -> Arc<dyn MediaStore> {
        Arc::new(DiskStore::new(&self.0))
    }

    fn entries(&self, rel: &str) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.0.join(rel))
            .map(|rd| {
                rd.map(|e| e.unwrap().file_name().into_string().unwrap())
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }

    fn hash_dir(&self, id: Uuid, sha: &[u8; 32]) -> PathBuf {
        self.0.join("objects").join(id.to_string()).join(hex(sha))
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture(name: &str) -> Ingested {
    let bytes = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/media/accepted")
            .join(name),
    )
    .unwrap();
    ingest(&bytes).unwrap()
}

fn png() -> Ingested {
    fixture("text-chunk.png")
}

/// Moves a file or directory's modification time `by` into the past.
fn age(path: &Path, by: Duration) {
    std::fs::File::open(path)
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_modified(SystemTime::now() - by))
        .unwrap();
}

fn ages(tmp: Duration, grace: Duration) -> Ages {
    Ages {
        tmp,
        trash: TRASH_MAX_AGE,
        grace,
    }
}

async fn insert_row(admin: &PgPool, id: Uuid, sha: &[u8; 32]) {
    sqlx::query(
        r#"INSERT INTO media_assets (id, kind, content_type, bytes, width, height, sha256,
             original_name, rights)
           VALUES ($1, 'image', 'image/png', 100, 64, 48, $2, 'a.png', 'test fixture')"#,
    )
    .bind(id)
    .bind(&sha[..])
    .execute(admin)
    .await
    .unwrap();
}

#[sqlx::test(migrations = false)]
async fn sweep_removes_orphans_and_stale_tmp_but_keeps_rows_files(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let root = Root::new();
    let store = root.store();
    let ing = png();

    let kept = Uuid::new_v4();
    insert_row(&admin, kept, &ing.sha256).await;
    store.place(store.stage(kept, &ing).unwrap()).unwrap();
    let orphan = Uuid::new_v4(); // files without a row: an upload whose insert failed
    store.place(store.stage(orphan, &ing).unwrap()).unwrap();
    std::mem::forget(store.stage(Uuid::new_v4(), &ing).unwrap()); // crash mid-upload

    let run = run_once(&pool, store.clone(), ages(Duration::ZERO, Duration::ZERO))
        .await
        .unwrap();
    assert_eq!(
        run,
        Run::Done(Report {
            tmp_removed: 1,
            orphans_removed: 1,
            ..Report::default()
        })
    );
    assert_eq!(store.object_ids().unwrap(), vec![kept]);
    let original = StoredFile::Original(Ext::Png);
    assert!(store.read(kept, &ing.sha256, original).unwrap().is_some());
    assert_eq!(root.entries("tmp"), Vec::<String>::new());
    assert_eq!(
        root.entries("trash").len(),
        1,
        "the orphan is trashed, not deleted"
    );

    // A young tmp entry (an upload in progress) survives the production age.
    let staged = store.stage(Uuid::new_v4(), &ing).unwrap();
    let run = run_once(&pool, store.clone(), Ages::PRODUCTION)
        .await
        .unwrap();
    assert_eq!(run, Run::Done(Report::default()));
    drop(staged);
}

// Crash simulation (N5 design §3): a placed directory whose row was never committed.
#[sqlx::test(migrations = false)]
async fn a_placed_directory_without_a_row_is_kept_through_the_grace_period(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let root = Root::new();
    let store = root.store();
    let ing = png();
    let id = Uuid::new_v4();
    store.place(store.stage(id, &ing).unwrap()).unwrap();

    let run = run_once(&pool, store.clone(), ages(HOUR, HOUR))
        .await
        .unwrap();
    assert_eq!(
        run,
        Run::Done(Report::default()),
        "an upload may still insert its row"
    );
    assert_eq!(store.object_ids().unwrap(), vec![id]);

    age(&root.hash_dir(id, &ing.sha256), 2 * HOUR);
    age(&root.0.join("objects").join(id.to_string()), 2 * HOUR);
    let run = run_once(&pool, store.clone(), ages(HOUR, HOUR))
        .await
        .unwrap();
    assert_eq!(
        run,
        Run::Done(Report {
            orphans_removed: 1,
            ..Report::default()
        })
    );
    assert_eq!(store.object_ids().unwrap(), Vec::<Uuid>::new());
}

#[sqlx::test(migrations = false)]
async fn hashes_the_row_does_not_name_are_trashed_after_the_grace_period(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let root = Root::new();
    let store = root.store();
    let (a, b) = (png(), fixture("pixel.webp"));
    let id = Uuid::new_v4();
    store.place(store.stage(id, &a).unwrap()).unwrap();
    store.place(store.stage(id, &b).unwrap()).unwrap();
    insert_row(&admin, id, &b.sha256).await;

    let run = run_once(&pool, store.clone(), ages(HOUR, HOUR))
        .await
        .unwrap();
    assert_eq!(
        run,
        Run::Done(Report::default()),
        "young: requests may still read it"
    );
    let run = run_once(&pool, store.clone(), ages(HOUR, Duration::ZERO))
        .await
        .unwrap();
    assert_eq!(
        run,
        Run::Done(Report {
            stale_removed: 1,
            ..Report::default()
        })
    );
    let original = StoredFile::Original(Ext::Png);
    assert_eq!(store.read(id, &a.sha256, original).unwrap(), None);
    let webp = StoredFile::Original(Ext::Webp);
    assert_eq!(store.read(id, &b.sha256, webp).unwrap(), Some(b.master));
    let trashed = root.entries("trash");
    assert!(trashed[0].ends_with(&hex(&a.sha256)[..8]), "{trashed:?}");
}

// A replace holds the row: the sweep leaves that id alone, without error.
#[sqlx::test(migrations = false)]
async fn a_row_a_replace_holds_is_skipped(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let root = Root::new();
    let store = root.store();
    let (a, b) = (png(), fixture("pixel.webp"));
    let id = Uuid::new_v4();
    store.place(store.stage(id, &a).unwrap()).unwrap();
    store.place(store.stage(id, &b).unwrap()).unwrap();
    insert_row(&admin, id, &b.sha256).await;

    let mut replace = admin.begin().await.unwrap();
    sqlx::query("SELECT version FROM media_assets WHERE id = $1 FOR UPDATE")
        .bind(id)
        .execute(&mut *replace)
        .await
        .unwrap();
    let run = tokio::time::timeout(
        Duration::from_secs(30),
        run_once(&pool, store.clone(), ages(HOUR, Duration::ZERO)),
    )
    .await
    .expect("SKIP LOCKED never waits")
    .unwrap();
    assert_eq!(
        run,
        Run::Done(Report {
            skipped_locked: 1,
            ..Report::default()
        })
    );
    assert_eq!(root.entries("trash"), Vec::<String>::new());
    replace.rollback().await.unwrap();

    let run = run_once(&pool, store.clone(), ages(HOUR, Duration::ZERO))
        .await
        .unwrap();
    assert_eq!(
        run,
        Run::Done(Report {
            stale_removed: 1,
            ..Report::default()
        })
    );
}

// Pre-N5 stacks: flat files are adopted into the row's hash directory once; a mismatch stays.
#[sqlx::test(migrations = false)]
async fn legacy_files_are_adopted_once_and_mismatches_stay(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let root = Root::new();
    let store = root.store();
    let ing = png();
    let (good, bad) = (Uuid::new_v4(), Uuid::new_v4());
    for id in [good, bad] {
        let staged = store.stage(id, &ing).unwrap();
        std::fs::create_dir_all(root.0.join("objects")).unwrap();
        // The old writer renamed the staged directory to objects/<id>/.
        let tmp = root.entries("tmp").pop().unwrap();
        std::fs::rename(
            root.0.join("tmp").join(tmp),
            root.0.join("objects").join(id.to_string()),
        )
        .unwrap();
        std::mem::forget(staged);
    }
    insert_row(&admin, good, &ing.sha256).await;
    insert_row(&admin, bad, &fixture("pixel.webp").sha256).await;
    let flat = root.entries(&format!("objects/{good}"));

    let run = run_once(&pool, store.clone(), Ages::PRODUCTION)
        .await
        .unwrap();
    assert_eq!(
        run,
        Run::Done(Report {
            adopted: 1,
            legacy_left: 1,
            ..Report::default()
        })
    );
    assert_eq!(
        root.entries(&format!("objects/{good}")),
        vec![hex(&ing.sha256)]
    );
    assert_eq!(
        root.entries(&format!("objects/{good}/{}", hex(&ing.sha256))),
        flat
    );
    assert_eq!(root.entries(&format!("objects/{bad}")), flat, "untouched");
    let trashed = root.entries("trash");
    assert_eq!(trashed.len(), 1);
    assert!(trashed[0].ends_with(".legacy"), "{trashed:?}");

    let run = run_once(&pool, store.clone(), Ages::PRODUCTION)
        .await
        .unwrap();
    assert_eq!(
        run,
        Run::Done(Report {
            legacy_left: 1,
            ..Report::default()
        }),
        "a second run changes nothing"
    );
    assert_eq!(root.entries("trash").len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_second_instance_skips_while_the_lock_is_held(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let root = Root::new();
    let store = root.store();
    let mut holder = pool.begin().await.unwrap();
    let got: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1)")
        .bind(LOCK_KEY)
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    assert!(got);
    assert_eq!(
        run_once(&pool, store.clone(), ages(Duration::ZERO, Duration::ZERO))
            .await
            .unwrap(),
        Run::Skipped
    );
    holder.rollback().await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn trash_keeps_deleted_files_for_48_hours(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let root = Root::new();
    let store = root.store();
    let ing = png();
    let gone = Uuid::new_v4();
    store.place(store.stage(gone, &ing).unwrap()).unwrap();

    // A deleted asset's files leave objects/ for trash/<id>.<secs>.<random>/, intact.
    store.trash(gone).unwrap();
    assert!(store.object_ids().unwrap().is_empty());
    let entries: Vec<_> = std::fs::read_dir(root.0.join("trash"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(entries.len(), 1);
    let name = entries[0].file_name().unwrap().to_str().unwrap().to_owned();
    assert!(name.starts_with(&format!("{gone}.")), "{name}");
    assert!(
        entries[0]
            .join(hex(&ing.sha256))
            .join("original.png")
            .is_file()
    );
    store.trash(gone).unwrap(); // already gone: not an error

    // Older than 48 h (by the time in the name) is removed; younger is kept, in both name forms.
    let now = SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let old = root.0.join(format!(
        "trash/{}.{}.aa.0123abcd",
        Uuid::new_v4(),
        now - 49 * 3600
    ));
    let young = root
        .0
        .join(format!("trash/{}.{}.bb", Uuid::new_v4(), now - 47 * 3600));
    for d in [&old, &young] {
        std::fs::create_dir_all(d).unwrap();
        std::fs::write(d.join("original.png"), b"x").unwrap();
    }
    let run = run_once(&pool, store.clone(), Ages::PRODUCTION)
        .await
        .unwrap();
    assert_eq!(
        run,
        Run::Done(Report {
            trash_removed: 1,
            ..Report::default()
        })
    );
    assert!(!old.exists() && young.exists() && entries[0].exists());
}
