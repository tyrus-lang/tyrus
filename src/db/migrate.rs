use super::resolve_config;
use sha2::{Digest, Sha256};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, Row, SqliteConnection};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAX_MIGRATION_BYTES: u64 = 4 * 1024 * 1024;
const HISTORY_TABLE: &str = "_tyrus_migrations";

struct Migration {
    version: i64,
    name: String,
    sql: String,
    checksum: String,
}

pub(super) fn run(project_root: &Path, args: &[String]) -> Result<(), String> {
    match args {
        [command, name] if command == "create" => create(project_root, name),
        [command] if command == "status" => run_async(project_root, false),
        [command] if command == "apply" => run_async(project_root, true),
        _ => Err("usage: tyrus db migrate <create <name>|status|apply>".to_string()),
    }
}

fn migration_dir(project_root: &Path) -> Result<PathBuf, String> {
    let root = project_root
        .canonicalize()
        .map_err(|_| "could not resolve the project root".to_string())?;
    let db_dir = root.join("db");
    let dir = db_dir.join("migrations");
    for path in [&db_dir, &dir] {
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err("could not inspect the migrations directory".to_string()),
        };
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(
                "migrations directory must be a regular directory inside the project".to_string(),
            );
        }
    }
    Ok(dir)
}

fn create(project_root: &Path, name: &str) -> Result<(), String> {
    let (_, _, _) = resolve_config(project_root)?;
    if name.is_empty()
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        || !name
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase())
    {
        return Err("migration name must start with a lowercase letter and contain only lowercase letters, digits, or underscores".to_string());
    }
    let dir = migration_dir(project_root)?;
    fs::create_dir_all(&dir).map_err(|_| "could not create migrations directory".to_string())?;
    let next = load_migrations(&dir)?.last().map_or(Ok(1), |migration| {
        migration
            .version
            .checked_add(1)
            .ok_or_else(|| "migration version is out of range".to_string())
    })?;
    let path = dir.join(format!("{next:04}_{name}.sql"));
    use std::io::Write;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|_| "could not create migration file".to_string())?;
    file.write_all(b"-- Write SQLite schema changes here.\n")
        .map_err(|_| "could not write migration file".to_string())?;
    println!("Created migration: {}", path.display());
    Ok(())
}

fn load_migrations(dir: &Path) -> Result<Vec<Migration>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut migrations = BTreeMap::new();
    for entry in fs::read_dir(dir).map_err(|_| "could not read migrations directory".to_string())? {
        let entry = entry.map_err(|_| "could not read migration entry".to_string())?;
        let path = entry.path();
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            return Err("migration file name must be UTF-8".to_string());
        };
        if !name.ends_with(".sql") {
            continue;
        }
        let metadata = fs::symlink_metadata(&path)
            .map_err(|_| "could not inspect migration file".to_string())?;
        if !metadata.is_file()
            || metadata.file_type().is_symlink()
            || metadata.len() > MAX_MIGRATION_BYTES
        {
            return Err(format!(
                "migration `{name}` must be a regular SQL file no larger than 4 MiB"
            ));
        }
        let (version, label) = name
            .strip_suffix(".sql")
            .and_then(|stem| stem.split_once('_'))
            .ok_or_else(|| format!("invalid migration file name `{name}`"))?;
        if version.len() < 4
            || !version.bytes().all(|byte| byte.is_ascii_digit())
            || label.is_empty()
            || !label
                .bytes()
                .next()
                .is_some_and(|byte| byte.is_ascii_lowercase())
            || !label
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        {
            return Err(format!("invalid migration file name `{name}`"));
        }
        let version = version
            .parse::<i64>()
            .map_err(|_| format!("migration version is out of range in `{name}`"))?;
        if version == 0 {
            return Err(format!("migration version must be positive in `{name}`"));
        }
        let sql = fs::read_to_string(path)
            .map_err(|_| format!("could not read migration `{name}` as UTF-8"))?;
        validate_migration_sql(&sql).map_err(|detail| format!("migration `{name}`: {detail}"))?;
        let checksum = Sha256::digest(sql.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if migrations
            .insert(
                version,
                Migration {
                    version,
                    name: name.to_string(),
                    sql,
                    checksum,
                },
            )
            .is_some()
        {
            return Err(format!("duplicate migration version {version}"));
        }
    }
    Ok(migrations.into_values().collect())
}

fn validate_migration_sql(sql: &str) -> Result<(), String> {
    let bytes = sql.as_bytes();
    let mut index = 0;
    let mut has_statement = false;
    let mut statement_start = true;
    let mut create_prefix = 0;
    let mut in_trigger = false;
    while index < bytes.len() {
        match bytes[index] {
            b'\'' | b'"' | b'`' => {
                let quote = bytes[index];
                index += 1;
                let mut closed = false;
                while index < bytes.len() {
                    if bytes[index] == quote {
                        index += 1;
                        if bytes.get(index) == Some(&quote) {
                            index += 1;
                        } else {
                            closed = true;
                            break;
                        }
                    } else {
                        index += 1;
                    }
                }
                if !closed {
                    return Err("unterminated quoted SQL text".to_string());
                }
                has_statement = true;
                statement_start = false;
                create_prefix = 0;
            }
            b'[' => {
                index += 1;
                while index < bytes.len() && bytes[index] != b']' {
                    index += 1;
                }
                if index == bytes.len() {
                    return Err("unterminated quoted SQL identifier".to_string());
                }
                index += 1;
                has_statement = true;
                statement_start = false;
                create_prefix = 0;
            }
            b'-' if bytes.get(index + 1) == Some(&b'-') => {
                index += 2;
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            b'/' if bytes.get(index + 1) == Some(&b'*') => {
                index += 2;
                while index + 1 < bytes.len() && !(bytes[index] == b'*' && bytes[index + 1] == b'/')
                {
                    index += 1;
                }
                if index + 1 >= bytes.len() {
                    return Err("unterminated SQL comment".to_string());
                }
                index += 2;
            }
            byte if byte.is_ascii_alphabetic() || byte == b'_' => {
                let start = index;
                index += 1;
                while bytes
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                let word = &sql[start..index];
                if statement_start {
                    if in_trigger && word.eq_ignore_ascii_case("END") {
                        in_trigger = false;
                    } else if [
                        "BEGIN",
                        "COMMIT",
                        "END",
                        "ROLLBACK",
                        "SAVEPOINT",
                        "RELEASE",
                        "ATTACH",
                        "DETACH",
                        "VACUUM",
                        "PRAGMA",
                    ]
                    .iter()
                    .any(|forbidden| word.eq_ignore_ascii_case(forbidden))
                    {
                        return Err(format!("`{word}` is not allowed in a managed migration"));
                    }
                    create_prefix = if word.eq_ignore_ascii_case("CREATE") {
                        1
                    } else {
                        0
                    };
                } else if create_prefix == 1
                    && ["TEMP", "TEMPORARY"]
                        .iter()
                        .any(|candidate| word.eq_ignore_ascii_case(candidate))
                {
                    create_prefix = 2;
                } else if create_prefix != 0 {
                    in_trigger = word.eq_ignore_ascii_case("TRIGGER");
                    create_prefix = 0;
                }
                has_statement = true;
                statement_start = false;
            }
            b';' => {
                statement_start = true;
                create_prefix = 0;
                index += 1;
            }
            byte => {
                if !byte.is_ascii_whitespace() {
                    has_statement = true;
                    statement_start = false;
                    create_prefix = 0;
                }
                index += 1;
            }
        }
    }
    if !has_statement {
        return Err("migration contains no SQL statement".to_string());
    }
    Ok(())
}

fn run_async(project_root: &Path, apply: bool) -> Result<(), String> {
    let (config, database_path, _) = resolve_config(project_root)?;
    if database_path == Path::new(":memory:") {
        return Err("migrations require a persistent SQLite database".to_string());
    }
    let migrations = load_migrations(&migration_dir(project_root)?)?;
    if apply && migrations.is_empty() {
        return Err("no migrations found in db/migrations".to_string());
    }
    if apply {
        let parent = database_path
            .parent()
            .ok_or_else(|| "database path has no parent directory".to_string())?;
        fs::create_dir_all(parent)
            .map_err(|_| "could not create SQLite database directory".to_string())?;
        if config.resolve_database_path(project_root)? != database_path {
            return Err("database path changed while creating its directory".to_string());
        }
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "could not initialize SQLite migrations".to_string())?;
    runtime.block_on(async move {
        if apply {
            apply_migrations(&database_path, &migrations).await
        } else {
            status(&database_path, &migrations).await
        }
    })
}

fn connect_options(path: &Path, create: bool) -> SqliteConnectOptions {
    SqliteConnectOptions::new()
        .filename(path)
        .read_only(!create)
        .create_if_missing(create)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5))
}

async fn history(
    connection: &mut SqliteConnection,
) -> Result<BTreeMap<i64, (String, String)>, String> {
    let exists: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_schema WHERE type = 'table' AND name = ?")
            .bind(HISTORY_TABLE)
            .fetch_one(&mut *connection)
            .await
            .map_err(|_| "could not inspect migration history".to_string())?;
    if exists == 0 {
        return Ok(BTreeMap::new());
    }
    let rows =
        sqlx::query("SELECT version, name, checksum FROM _tyrus_migrations ORDER BY version")
            .fetch_all(&mut *connection)
            .await
            .map_err(|_| "could not read migration history".to_string())?;
    let mut applied = BTreeMap::new();
    for row in rows {
        let version: i64 = row
            .try_get("version")
            .map_err(|_| "invalid migration history version".to_string())?;
        let name: String = row
            .try_get("name")
            .map_err(|_| "invalid migration history name".to_string())?;
        let checksum: String = row
            .try_get("checksum")
            .map_err(|_| "invalid migration history checksum".to_string())?;
        applied.insert(version, (name, checksum));
    }
    Ok(applied)
}

fn verify_history(
    migrations: &[Migration],
    applied: &BTreeMap<i64, (String, String)>,
) -> Result<(), String> {
    let known = migrations
        .iter()
        .map(|migration| migration.version)
        .collect::<BTreeSet<_>>();
    for version in applied.keys() {
        if !known.contains(version) {
            return Err(format!(
                "applied migration {version} is missing from db/migrations"
            ));
        }
    }
    for migration in migrations {
        if let Some((name, checksum)) = applied.get(&migration.version) {
            if name != &migration.name || checksum != &migration.checksum {
                return Err(format!(
                    "applied migration `{}` has changed; restore the original file",
                    migration.name
                ));
            }
        }
    }
    if let Some(last) = applied.keys().next_back() {
        if migrations
            .iter()
            .any(|migration| migration.version < *last && !applied.contains_key(&migration.version))
        {
            return Err("a pending migration precedes an applied migration".to_string());
        }
    }
    Ok(())
}

async fn status(path: &Path, migrations: &[Migration]) -> Result<(), String> {
    let applied = if path.exists() {
        let mut connection = SqliteConnection::connect_with(&connect_options(path, false))
            .await
            .map_err(|_| "could not open SQLite database in read-only mode".to_string())?;
        history(&mut connection).await?
    } else {
        BTreeMap::new()
    };
    verify_history(migrations, &applied)?;
    for migration in migrations {
        let state = if applied.contains_key(&migration.version) {
            "applied"
        } else {
            "pending"
        };
        println!("{state}: {}", migration.name);
    }
    println!(
        "{} applied, {} pending",
        applied.len(),
        migrations.len() - applied.len()
    );
    Ok(())
}

async fn apply_migrations(path: &Path, migrations: &[Migration]) -> Result<(), String> {
    let mut connection = SqliteConnection::connect_with(&connect_options(path, true))
        .await
        .map_err(|_| "could not open SQLite database for migrations".to_string())?;
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut connection)
        .await
        .map_err(|_| "could not acquire SQLite migration lock".to_string())?;
    let result = apply_locked(&mut connection, migrations).await;
    match result {
        Ok(applied) => {
            sqlx::query("COMMIT")
                .execute(&mut connection)
                .await
                .map_err(|_| "could not commit SQLite migrations".to_string())?;
            for name in &applied {
                println!("applied: {name}");
            }
            println!("{} migration(s) applied", applied.len());
            Ok(())
        }
        Err(error) => {
            sqlx::query("ROLLBACK")
                .execute(&mut connection)
                .await
                .map_err(|_| format!("{error}; SQLite rollback also failed"))?;
            Err(error)
        }
    }
}

async fn apply_locked(
    connection: &mut SqliteConnection,
    migrations: &[Migration],
) -> Result<Vec<String>, String> {
    sqlx::query("CREATE TABLE IF NOT EXISTS _tyrus_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL, checksum TEXT NOT NULL, applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP)")
        .execute(&mut *connection).await
        .map_err(|_| "could not create SQLite migration history".to_string())?;
    let applied = history(connection).await?;
    verify_history(migrations, &applied)?;
    let mut completed = Vec::new();
    for migration in migrations {
        if applied.contains_key(&migration.version) {
            continue;
        }
        sqlx::raw_sql(sqlx::AssertSqlSafe(migration.sql.clone()))
            .execute(&mut *connection)
            .await
            .map_err(|_| {
                format!(
                    "migration `{}` failed; all changes will be rolled back",
                    migration.name
                )
            })?;
        sqlx::query("INSERT INTO _tyrus_migrations (version, name, checksum) VALUES (?, ?, ?)")
            .bind(migration.version)
            .bind(&migration.name)
            .bind(&migration.checksum)
            .execute(&mut *connection)
            .await
            .map_err(|_| "could not record migration history".to_string())?;
        completed.push(migration.name.clone());
    }
    Ok(completed)
}
