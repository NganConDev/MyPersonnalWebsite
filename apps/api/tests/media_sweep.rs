//! Feature 005 T019 (FR-023): the hourly media sweep against a real database.
mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use api::features::media::ingest::ingest;
use api::features::media::store::{DiskStore, Ext, MediaStore, StoredFile};
use api::features::media::sweep::{LOCK_KEY, Run, TRASH_MAX_AGE, run_once};
use common::*;
use sqlx::PgPool;
use uuid::Uuid;

fn temp_root() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nnk-sweep-test-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn png() -> api::features::media::ingest::Ingested {
    let bytes = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/media/accepted/text-chunk.png"),
    )
    .unwrap();
    ingest(&bytes).unwrap()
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
    let root = temp_root();
    let store: Arc<dyn MediaStore> = Arc::new(DiskStore::new(&root));
    let ing = png();

    let kept = Uuid::new_v4();
    insert_row(&admin, kept, &ing.sha256).await;
    store.commit(store.stage(kept, &ing).unwrap()).unwrap();
    let orphan = Uuid::new_v4(); // files without a row: a delete that crashed half-way
    store.commit(store.stage(orphan, &ing).unwrap()).unwrap();
    std::mem::forget(store.stage(Uuid::new_v4(), &ing).unwrap()); // crash mid-upload

    let run = run_once(&pool, store.clone(), Duration::ZERO, TRASH_MAX_AGE)
        .await
        .unwrap();
    assert_eq!(
        run,
        Run::Done {
            tmp_removed: 1,
            orphans_removed: 1,
            trash_removed: 0
        }
    );
    assert_eq!(store.object_ids().unwrap(), vec![kept]);
    assert!(
        store
            .read(kept, StoredFile::Original(Ext::Png))
            .unwrap()
            .is_some()
    );
    assert_eq!(std::fs::read_dir(root.join("tmp")).unwrap().count(), 0);

    // A young tmp entry (an upload in progress) survives the production age.
    let staged = store.stage(Uuid::new_v4(), &ing).unwrap();
    let run = run_once(
        &pool,
        store.clone(),
        Duration::from_secs(3600),
        TRASH_MAX_AGE,
    )
    .await
    .unwrap();
    assert_eq!(
        run,
        Run::Done {
            tmp_removed: 0,
            orphans_removed: 0,
            trash_removed: 0
        }
    );
    drop(staged);
    std::fs::remove_dir_all(&root).unwrap();
}

#[sqlx::test(migrations = false)]
async fn a_second_instance_skips_while_the_lock_is_held(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let root = temp_root();
    let store: Arc<dyn MediaStore> = Arc::new(DiskStore::new(&root));
    let mut holder = pool.begin().await.unwrap();
    let got: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1)")
        .bind(LOCK_KEY)
        .fetch_one(&mut *holder)
        .await
        .unwrap();
    assert!(got);
    assert_eq!(
        run_once(&pool, store.clone(), Duration::ZERO, TRASH_MAX_AGE)
            .await
            .unwrap(),
        Run::Skipped
    );
    holder.rollback().await.unwrap();
    std::fs::remove_dir_all(&root).unwrap();
}

#[sqlx::test(migrations = false)]
async fn trash_keeps_deleted_files_for_48_hours(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let root = temp_root();
    let store: Arc<dyn MediaStore> = Arc::new(DiskStore::new(&root));
    let ing = png();
    let gone = Uuid::new_v4();
    store.commit(store.stage(gone, &ing).unwrap()).unwrap();

    // A deleted asset's files leave objects/ for trash/<id>.<secs>.<random>/, intact.
    store.trash(gone).unwrap();
    assert!(store.object_ids().unwrap().is_empty());
    let entries: Vec<_> = std::fs::read_dir(root.join("trash"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(entries.len(), 1);
    let name = entries[0].file_name().unwrap().to_str().unwrap().to_owned();
    assert!(name.starts_with(&format!("{gone}.")), "{name}");
    assert!(entries[0].join("original.png").is_file());
    store.trash(gone).unwrap(); // already gone: not an error

    // Older than 48 h (by the time in the name) is removed; younger is kept.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let old = root.join(format!("trash/{}.{}.aa", Uuid::new_v4(), now - 49 * 3600));
    let young = root.join(format!("trash/{}.{}.bb", Uuid::new_v4(), now - 47 * 3600));
    for d in [&old, &young] {
        std::fs::create_dir_all(d).unwrap();
        std::fs::write(d.join("original.png"), b"x").unwrap();
    }
    let run = run_once(
        &pool,
        store.clone(),
        Duration::from_secs(3600),
        TRASH_MAX_AGE,
    )
    .await
    .unwrap();
    assert_eq!(
        run,
        Run::Done {
            tmp_removed: 0,
            orphans_removed: 0,
            trash_removed: 1
        }
    );
    assert!(!old.exists() && young.exists() && entries[0].exists());
    std::fs::remove_dir_all(&root).unwrap();
}
