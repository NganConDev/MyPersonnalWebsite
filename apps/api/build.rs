// Rebuild when only a migration file changes: sqlx::migrate!() embeds the directory, and Cargo
// does not track it otherwise (audit M04).
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
