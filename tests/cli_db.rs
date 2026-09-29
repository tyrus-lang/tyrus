use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use sqlx::Connection;

static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);

struct TestProject(PathBuf);

impl TestProject {
    fn new() -> Self {
        let id = NEXT_ROOT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("tyrus-db-cli-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("tyrus.json"),
            r#"{"project":{"name":"db-test","version":"0.1.0"},"database":{"backend":"sqlite","path":"data.sqlite"}}"#,
        )
        .unwrap();
        Self(root)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn database(&self) -> PathBuf {
        self.0.join("data.sqlite")
    }

    fn command(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_tyrus"))
            .args(args)
            .current_dir(self.path())
            .env(
                "TYRUS_RUNTIME_LIB",
                std::env::current_exe()
                    .unwrap()
                    .parent()
                    .and_then(Path::parent)
                    .unwrap()
                    .join("libtyrus_runtime.a"),
            )
            .output()
            .unwrap()
    }
}

impl Drop for TestProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

async fn create_database(path: &Path, schema: &str) {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true);
    let mut connection = SqliteConnection::connect_with(&options).await.unwrap();
    sqlx::query(sqlx::AssertSqlSafe(schema.to_owned()))
        .execute(&mut connection)
        .await
        .unwrap();
    connection.close().await.unwrap();
}

#[test]
fn introspect_writes_snapshot_and_check_confirms_it_without_mutating_database() {
    let project = TestProject::new();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(create_database(
        &project.database(),
        "CREATE TABLE users (id INTEGER PRIMARY KEY, email TEXT NOT NULL UNIQUE); CREATE INDEX users_email_idx ON users(email); CREATE TABLE posts (id INTEGER PRIMARY KEY, user_id INTEGER REFERENCES users);",
    ));

    let introspect = project.command(&["db", "introspect"]);
    assert!(
        introspect.status.success(),
        "{}",
        String::from_utf8_lossy(&introspect.stderr)
    );
    let snapshot = fs::read(project.path().join("tyrus-db-schema.json")).unwrap();
    let before = fs::read(project.database()).unwrap();

    let check = project.command(&["db", "check"]);
    assert!(
        check.status.success(),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    assert_eq!(fs::read(project.database()).unwrap(), before);
    let snapshot_text = String::from_utf8_lossy(&snapshot);
    assert!(snapshot_text.contains("\"schemaHash\""));
    let snapshot_json: serde_json::Value = serde_json::from_str(&snapshot_text).unwrap();
    let referenced = &snapshot_json["tables"][0]["foreignKeys"][0]["referencedColumns"][0];
    assert_eq!(referenced, "id");
}

#[test]
fn check_reports_drift_and_does_not_modify_the_database() {
    let project = TestProject::new();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(create_database(
        &project.database(),
        "CREATE TABLE users (id INTEGER PRIMARY KEY);",
    ));
    assert!(project.command(&["db", "introspect"]).status.success());
    runtime.block_on(create_database(
        &project.database(),
        "ALTER TABLE users ADD COLUMN display_name TEXT;",
    ));
    let before = fs::read(project.database()).unwrap();

    let check = project.command(&["db", "check"]);
    assert!(!check.status.success());
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert!(stderr.contains("schema drift detected"), "{stderr}");
    assert_eq!(fs::read(project.database()).unwrap(), before);
}

#[test]
fn check_requires_a_snapshot_without_leaking_configuration_values() {
    let project = TestProject::new();
    fs::write(
        project.path().join("tyrus.json"),
        r#"{"project":{"name":"db-test","version":"0.1.0"},"database":{"backend":"sqlite","path":"private-secret.db","password":"dont-print-this"}}"#,
    )
    .unwrap();
    let output = project.command(&["db", "check"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("private-secret"));
    assert!(!stderr.contains("dont-print-this"));
}

#[test]
fn migrate_generate_writes_reviewable_sql_from_models_without_applying_it() {
    let project = TestProject::new();
    fs::create_dir_all(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("src/main.tyr"),
        r#"@model("users")
export interface User {
    @id
    id: i64;
    @unique
    email: string;
    @default("Anonymous")
    displayName: string;
}

const main = (): void => {};
"#,
    )
    .unwrap();

    let generated = project.command(&["db", "migrate", "generate", "initial_schema"]);
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let migration =
        fs::read_to_string(project.path().join("db/migrations/0001_initial_schema.sql")).unwrap();
    assert!(migration.contains("CREATE TABLE \"users\""));
    assert!(migration.contains("PRIMARY KEY (\"id\")"));
    assert!(migration.contains("DEFAULT 'Anonymous'"));
    assert!(!project.database().exists());
}

#[test]
fn query_executes_typed_crud_join_and_count() {
    let project = TestProject::new();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(create_database(
        &project.database(),
        "CREATE TABLE roles (id INTEGER PRIMARY KEY, title TEXT NOT NULL); INSERT INTO roles (id, title) VALUES (1, 'Writer'); CREATE TABLE users (id INTEGER PRIMARY KEY, label TEXT NOT NULL, role_id INTEGER NOT NULL DEFAULT 1 REFERENCES roles(id)); INSERT INTO users (id, label) VALUES (1, 'Ada');",
    ));
    let introspect = project.command(&["db", "introspect"]);
    assert!(
        introspect.status.success(),
        "{}",
        String::from_utf8_lossy(&introspect.stderr)
    );
    fs::create_dir_all(project.path().join("src")).unwrap();
    fs::write(
        project.path().join("src/main.tyr"),
        r#"import { db } from "tyrus:db";

interface UserRow {
    id: i64;
    label: string;
}

interface JoinedRow {
    label: string;
    title: string;
}

interface CountRow {
    total: i64;
}

interface AggregateRow {
    total: i64;
    sum: i64?;
    average: f64?;
    minimum: i64?;
    maximum: i64?;
}

const main = (): void => {
    const inserted = db.query("INSERT INTO users (label) VALUES (?)", ["Grace"]);
    match (inserted) {
        Ok(result) => { print(result.rowsAffected); print(result.lastInsertRowId); }
        Err(error) => { printError(error.code); }
    }
    const selectedId: i64 = 2;
    const selected = db.query<UserRow>("SELECT id, label FROM users WHERE id = ?", [selectedId]);
    match (selected) {
        Ok(rows) => { print(rows[0].label); }
        Err(error) => { printError(error.code); }
    }
    match (db.query<UserRow>("SELECT id, label FROM users WHERE id = ?", [selectedId])) {
        Ok(rows) => { print(rows.length); }
        Err(error) => { printError(error.code); }
    }
    match (db.query<JoinedRow>("SELECT * FROM users JOIN roles ON users.role_id = roles.id WHERE users.id = ?", [selectedId])) {
        Ok(rows) => { print(rows[0].label); print(rows[0].title); }
        Err(error) => { printError(error.code); }
    }
    match (db.query<JoinedRow>("SELECT r.title AS title, u.label AS label FROM users AS u INNER JOIN roles AS r ON u.role_id = r.id WHERE u.id = ?", [selectedId])) {
        Ok(rows) => { print(rows[0].label); print(rows[0].title); }
        Err(error) => { printError(error.code); }
    }
    const payload = "Grace'); DELETE FROM users; --";
    const updated = db.query("UPDATE users SET label = ? WHERE id = ?", [payload, selectedId]);
    match (updated) {
        Ok(result) => { print(result.rowsAffected); }
        Err(error) => { printError(error.code); }
    }
    match (db.query<UserRow>("SELECT id, label FROM users WHERE id = ?", [selectedId])) {
        Ok(rows) => { print(rows[0].label); }
        Err(error) => { printError(error.code); }
    }
    const firstId: i64 = 1;
    match (db.query<CountRow>("SELECT COUNT(*) AS total FROM users WHERE id >= ?", [firstId])) {
        Ok(rows) => { print(rows[0].total); }
        Err(error) => { printError(error.code); }
    }
    match (db.query<CountRow>("SELECT COUNT(id) AS total FROM users", [])) {
        Ok(rows) => { print(rows[0].total); }
        Err(error) => { printError(error.code); }
    }
    match (db.query<AggregateRow>("SELECT COUNT(*) AS total, SUM(id) AS sum, AVG(id) AS average, MIN(id) AS minimum, MAX(id) AS maximum FROM users", [])) {
        Ok(rows) => { print(rows[0].total); print(rows[0].sum ?? 0); print(rows[0].average ?? 0.0); print(rows[0].minimum ?? 0); print(rows[0].maximum ?? 0); }
        Err(error) => { printError(error.code); }
    }
    match (db.query<UserRow>("SELECT id, label FROM users WHERE id = ?", [firstId])) {
        Ok(rows) => { print(rows.length); }
        Err(error) => { printError(error.code); }
    }
    match (db.query("DELETE FROM users WHERE id = ?", [selectedId])) {
        Ok(result) => { print(result.rowsAffected); }
        Err(error) => { printError(error.code); }
    }
    match (db.query<AggregateRow>("SELECT COUNT(*) AS total, SUM(id) AS sum, AVG(id) AS average, MIN(id) AS minimum, MAX(id) AS maximum FROM users WHERE id = ?", [selectedId])) {
        Ok(rows) => { print(rows[0].total); print(rows[0].sum ?? 0); }
        Err(error) => { printError(error.code); }
    }
};
"#,
    )
    .unwrap();

    let output = project.command(&["run", "src/main.tyr"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .ends_with("1\n2\nGrace\n1\nGrace\nWriter\nGrace\nWriter\n1\nGrace'); DELETE FROM users; --\n2\n2\n2\n3\n1.5\n1\n2\n1\n1\n0\n0\n"),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    fs::write(
        project.path().join("src/main.tyr"),
        r#"import { db } from "tyrus:db";

interface AmbiguousRow {
    id: i64;
}

const main = (): void => {
    const rows = db.query<AmbiguousRow>("SELECT * FROM users JOIN roles ON users.role_id = roles.id", []);
};
"#,
    )
    .unwrap();
    let ambiguous = project.command(&["build", "src/main.tyr"]);
    assert!(!ambiguous.status.success());
    assert!(
        String::from_utf8_lossy(&ambiguous.stderr).contains("column `id` is ambiguous"),
        "{}",
        String::from_utf8_lossy(&ambiguous.stderr)
    );
}
