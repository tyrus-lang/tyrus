use super::server::{ServerBackend, ServerDatabase, ServerPoolOptions};
use super::sqlite::{DbExecResult, DbRuntimeError, SqliteDatabase};
use super::{DbRow, DbStatement, DbValue};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, mpsc};
use std::time::Duration;
use tokio::runtime::Builder;

const DB_REQUEST_QUEUE_CAPACITY: usize = 128;
const DB_CONCURRENT_REQUEST_LIMIT: usize = 32;

enum Operation {
    Exec,
    One,
    Many,
    Page(DbStatement),
}

pub(super) enum DbResponse {
    Exec(DbExecResult),
    One(Option<DbRow>),
    Many(Vec<DbRow>),
    Page { rows: Vec<DbRow>, total: u64 },
}

struct Request {
    target: String,
    statement: DbStatement,
    operation: Operation,
    reply: mpsc::SyncSender<Result<DbResponse, DbRuntimeError>>,
}

struct Service {
    sender: mpsc::SyncSender<Option<Request>>,
    shutdown: Arc<(Mutex<bool>, Condvar)>,
}

static SERVICE: OnceLock<Result<Service, DbRuntimeError>> = OnceLock::new();
static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

pub(super) fn execute(
    path: String,
    sql: String,
    parameters: Vec<DbValue>,
) -> Result<DbExecResult, DbRuntimeError> {
    let DbResponse::Exec(result) = request(path, sql, parameters, Operation::Exec)? else {
        unreachable!("database worker returned the wrong operation")
    };
    Ok(result)
}

pub(super) fn query_one(
    path: String,
    sql: String,
    parameters: Vec<DbValue>,
) -> Result<Option<DbRow>, DbRuntimeError> {
    let DbResponse::One(row) = request(path, sql, parameters, Operation::One)? else {
        unreachable!("database worker returned the wrong operation")
    };
    Ok(row)
}

pub(super) fn query_many(
    path: String,
    sql: String,
    parameters: Vec<DbValue>,
) -> Result<Vec<DbRow>, DbRuntimeError> {
    let DbResponse::Many(rows) = request(path, sql, parameters, Operation::Many)? else {
        unreachable!("database worker returned the wrong operation")
    };
    Ok(rows)
}

pub(super) fn query_page(
    path: String,
    rows_sql: String,
    rows_parameters: Vec<DbValue>,
    count_sql: String,
    count_parameters: Vec<DbValue>,
    page_size: u64,
    page_number: u64,
) -> Result<(Vec<DbRow>, u64), DbRuntimeError> {
    if page_size == 0 || page_number == 0 {
        return Err(invalid_pagination());
    }
    let offset = page_number
        .checked_sub(1)
        .and_then(|page| page.checked_mul(page_size))
        .ok_or_else(invalid_pagination)?;
    let mut rows_parameters = rows_parameters;
    rows_parameters.push(DbValue::Unsigned(page_size));
    rows_parameters.push(DbValue::Unsigned(offset));
    let DbResponse::Page { rows, total } = request(
        path,
        format!("{rows_sql} LIMIT ? OFFSET ?"),
        rows_parameters,
        Operation::Page(DbStatement::new(
            count_sql.into_boxed_str(),
            count_parameters,
        )),
    )?
    else {
        unreachable!("database worker returned the wrong operation")
    };
    Ok((rows, total))
}

pub(super) fn query_cursor_page(
    path: String,
    rows_sql: String,
    mut rows_parameters: Vec<DbValue>,
    count_sql: String,
    count_parameters: Vec<DbValue>,
    page_size: u64,
    cursor: Option<DbValue>,
) -> Result<(Vec<DbRow>, u64), DbRuntimeError> {
    if page_size == 0 {
        return Err(invalid_pagination());
    }
    let fetch_size = page_size.checked_add(1).ok_or_else(invalid_pagination)?;
    rows_parameters.push(DbValue::Bool(cursor.is_some()));
    rows_parameters.push(cursor.unwrap_or(DbValue::Null));
    rows_parameters.push(DbValue::Unsigned(fetch_size));
    let DbResponse::Page { rows, total } = request(
        path,
        format!("{rows_sql} LIMIT ?"),
        rows_parameters,
        Operation::Page(DbStatement::new(
            count_sql.into_boxed_str(),
            count_parameters,
        )),
    )?
    else {
        unreachable!("database worker returned the wrong operation")
    };
    Ok((rows, total))
}

fn invalid_pagination() -> DbRuntimeError {
    DbRuntimeError {
        code: "ERR_DB_INVALID_PAGINATION",
        message: "page and pageSize must be positive and their offset must fit in u64",
    }
}

fn request(
    path: String,
    sql: String,
    parameters: Vec<DbValue>,
    operation: Operation,
) -> Result<DbResponse, DbRuntimeError> {
    if SHUTTING_DOWN.load(Ordering::Acquire) {
        return Err(unavailable());
    }
    let service = SERVICE
        .get_or_init(|| {
            let (sender, receiver) = mpsc::sync_channel(DB_REQUEST_QUEUE_CAPACITY);
            let shutdown = Arc::new((Mutex::new(false), Condvar::new()));
            let worker_shutdown = shutdown.clone();
            std::thread::Builder::new()
                .name("tyrus-db".to_string())
                .spawn(move || worker(receiver, worker_shutdown))
                .map_err(|_| unavailable())?;
            Ok(Service { sender, shutdown })
        })
        .as_ref()
        .map_err(|error| *error)?;
    let (reply, answer) = mpsc::sync_channel(1);
    let request = Request {
        target: path,
        statement: DbStatement::new(sql.into_boxed_str(), parameters),
        operation,
        reply,
    };
    match service.sender.try_send(Some(request)) {
        Ok(()) => {}
        Err(mpsc::TrySendError::Full(_)) => return Err(database_busy()),
        Err(mpsc::TrySendError::Disconnected(_)) => return Err(unavailable()),
    }
    answer.recv().map_err(|_| unavailable())?
}

pub(super) fn shutdown() {
    SHUTTING_DOWN.store(true, Ordering::Release);
    let Some(Ok(service)) = SERVICE.get() else {
        return;
    };
    match service.sender.try_send(None) {
        Ok(()) | Err(mpsc::TrySendError::Full(_)) | Err(mpsc::TrySendError::Disconnected(_)) => {}
    }
    let (stopped, ready) = &*service.shutdown;
    let Ok(stopped) = stopped.lock() else {
        return;
    };
    if !*stopped {
        let _ = ready.wait_timeout(stopped, Duration::from_millis(100));
    }
}

fn database_busy() -> DbRuntimeError {
    DbRuntimeError {
        code: "ERR_DB_BUSY",
        message: "database request queue is full; retry the operation later",
    }
}

fn worker(receiver: mpsc::Receiver<Option<Request>>, shutdown: Arc<(Mutex<bool>, Condvar)>) {
    let runtime = Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build();
    let mut databases = HashMap::<String, SqliteDatabase>::new();
    let mut server_databases = HashMap::<String, ServerDatabase>::new();
    let permits = std::sync::Arc::new(tokio::sync::Semaphore::new(DB_CONCURRENT_REQUEST_LIMIT));
    while let Ok(Some(request)) = receiver.recv() {
        if SHUTTING_DOWN.load(Ordering::Acquire) {
            let _ = request.reply.send(Err(unavailable()));
            break;
        }
        let target = match parse_target(&request.target) {
            Ok(target) => target,
            Err(error) => {
                let _ = request.reply.send(Err(error));
                continue;
            }
        };
        let Ok(runtime) = &runtime else {
            let _ = request.reply.send(Err(unavailable()));
            continue;
        };
        let permit = match runtime.block_on(permits.clone().acquire_owned()) {
            Ok(permit) => permit,
            Err(_) => {
                let _ = request.reply.send(Err(unavailable()));
                continue;
            }
        };
        match target {
            RuntimeTarget::Sqlite(path) => {
                if !databases.contains_key(&request.target) {
                    match runtime.block_on(SqliteDatabase::open(&path)) {
                        Ok(database) => {
                            databases.insert(request.target.clone(), database);
                        }
                        Err(error) => {
                            let _ = request.reply.send(Err(error));
                            drop(permit);
                            continue;
                        }
                    }
                }
                let database = databases
                    .get(&request.target)
                    .expect("database was inserted before use")
                    .clone();
                runtime.spawn(async move {
                    let result = run_sqlite_request(&database, &request).await;
                    let _ = request.reply.send(result);
                    drop(permit);
                });
            }
            RuntimeTarget::Server(backend, env_name, pool, ca_file, cert_file, key_file) => {
                if !server_databases.contains_key(&request.target) {
                    let Some(mut connection_string) = crate::env::lookup(&env_name) else {
                        let _ = request.reply.send(Err(missing_connection_variable()));
                        drop(permit);
                        continue;
                    };
                    let opened = runtime.block_on(ServerDatabase::open(
                        backend,
                        &connection_string,
                        pool,
                        ca_file.as_deref(),
                        cert_file.as_deref(),
                        key_file.as_deref(),
                    ));
                    use zeroize::Zeroize;
                    connection_string.zeroize();
                    match opened {
                        Ok(database) => {
                            server_databases.insert(request.target.clone(), database);
                        }
                        Err(error) => {
                            let _ = request.reply.send(Err(error));
                            drop(permit);
                            continue;
                        }
                    }
                }
                let database = server_databases
                    .get(&request.target)
                    .expect("server database was inserted before use")
                    .clone();
                runtime.spawn(async move {
                    let result = run_server_request(&database, &request).await;
                    let _ = request.reply.send(result);
                    drop(permit);
                });
            }
            RuntimeTarget::Mongodb(connection_env) => {
                let result: Result<DbResponse, DbRuntimeError> =
                    match crate::env::lookup(&connection_env) {
                        Some(mut connection) => {
                            let validation = validate_mongodb_connection(&connection);
                            use zeroize::Zeroize;
                            connection.zeroize();
                            match validation {
                                Ok(()) => Err(backend_unavailable()),
                                Err(error) => Err(error),
                            }
                        }
                        None => Err(missing_connection_variable()),
                    };
                let _ = request.reply.send(result);
                drop(permit);
            }
        }
    }
    if let Ok(runtime) = runtime {
        let close = async {
            for database in databases.into_values() {
                database.close().await;
            }
            for database in server_databases.into_values() {
                database.close().await;
            }
        };
        let _ = runtime.block_on(tokio::time::timeout(Duration::from_millis(100), close));
        runtime.shutdown_timeout(Duration::from_millis(100));
    }
    let (stopped, ready) = &*shutdown;
    if let Ok(mut stopped) = stopped.lock() {
        *stopped = true;
        ready.notify_all();
    }
}

async fn run_sqlite_request(
    database: &SqliteDatabase,
    request: &Request,
) -> Result<DbResponse, DbRuntimeError> {
    match &request.operation {
        Operation::Exec => database
            .execute(&request.statement)
            .await
            .map(DbResponse::Exec),
        Operation::One => database
            .query_one(&request.statement)
            .await
            .map(DbResponse::One),
        Operation::Many => database
            .query_many(&request.statement)
            .await
            .map(DbResponse::Many),
        Operation::Page(count_statement) => {
            let mut transaction = database.begin().await?;
            let result = async {
                let count_row = database
                    .query_one_in(&mut transaction, count_statement)
                    .await?
                    .ok_or_else(DbRuntimeError::decode)?;
                let total = match count_row.values().first() {
                    Some(DbValue::Signed(value)) => {
                        u64::try_from(*value).map_err(|_| DbRuntimeError::decode())?
                    }
                    Some(DbValue::Unsigned(value)) => *value,
                    _ => return Err(DbRuntimeError::decode()),
                };
                let rows = database
                    .query_many_in(&mut transaction, &request.statement)
                    .await?;
                SqliteDatabase::commit(transaction).await?;
                Ok(DbResponse::Page { rows, total })
            }
            .await;
            result
        }
    }
}

async fn run_server_request(
    database: &ServerDatabase,
    request: &Request,
) -> Result<DbResponse, DbRuntimeError> {
    match &request.operation {
        Operation::Exec => database
            .execute(&request.statement)
            .await
            .map(DbResponse::Exec),
        Operation::One => database
            .query_one(&request.statement)
            .await
            .map(DbResponse::One),
        Operation::Many => database
            .query_many(&request.statement)
            .await
            .map(DbResponse::Many),
        Operation::Page(count_statement) => database
            .query_page(&request.statement, count_statement)
            .await
            .map(|(rows, total)| DbResponse::Page { rows, total }),
    }
}

enum RuntimeTarget {
    Sqlite(String),
    Server(
        ServerBackend,
        String,
        ServerPoolOptions,
        Option<String>,
        Option<String>,
        Option<String>,
    ),
    Mongodb(String),
}

fn parse_target(target: &str) -> Result<RuntimeTarget, DbRuntimeError> {
    if !target.starts_with('{') {
        return Ok(RuntimeTarget::Sqlite(target.to_string()));
    }
    let value: serde_json::Value = serde_json::from_str(target).map_err(|_| invalid_target())?;
    let backend = value
        .get("backend")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(invalid_target)?;
    match backend {
        "sqlite" => value
            .get("path")
            .and_then(serde_json::Value::as_str)
            .map(|path| RuntimeTarget::Sqlite(path.to_string()))
            .ok_or_else(invalid_target),
        "postgresql" | "mysql" => {
            let connection_env = value
                .get("connectionEnv")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(invalid_target)?
                .to_string();
            let backend = if backend == "postgresql" {
                ServerBackend::Postgresql
            } else {
                ServerBackend::Mysql
            };
            let pool = match value.get("pool") {
                Some(pool) => ServerPoolOptions::from_json(pool).ok_or_else(invalid_target)?,
                None => ServerPoolOptions::default(),
            };
            if !pool.validate() {
                return Err(invalid_target());
            }
            let (ca_file, cert_file, key_file) = match value.get("tls") {
                None => (None, None, None),
                Some(tls) => {
                    let tls = tls.as_object().ok_or_else(invalid_target)?;
                    if tls
                        .keys()
                        .any(|key| !matches!(key.as_str(), "caFile" | "certFile" | "keyFile"))
                    {
                        return Err(invalid_target());
                    }
                    let path = |key: &str| -> Result<Option<String>, DbRuntimeError> {
                        match tls.get(key) {
                            None | Some(serde_json::Value::Null) => Ok(None),
                            Some(value) => value
                                .as_str()
                                .map(|value| Some(value.to_string()))
                                .ok_or_else(invalid_target),
                        }
                    };
                    let ca_file = path("caFile")?;
                    let cert_file = path("certFile")?;
                    let key_file = path("keyFile")?;
                    if cert_file.is_some() != key_file.is_some() {
                        return Err(invalid_target());
                    }
                    (ca_file, cert_file, key_file)
                }
            };
            Ok(RuntimeTarget::Server(
                backend,
                connection_env,
                pool,
                ca_file,
                cert_file,
                key_file,
            ))
        }
        "mongodb" => value
            .get("connectionEnv")
            .and_then(serde_json::Value::as_str)
            .map(|name| RuntimeTarget::Mongodb(name.to_string()))
            .ok_or_else(invalid_target),
        _ => Err(invalid_target()),
    }
}

fn validate_mongodb_connection(connection: &str) -> Result<(), DbRuntimeError> {
    let (remainder, srv) = if let Some(rest) = connection.strip_prefix("mongodb://") {
        (rest, false)
    } else if let Some(rest) = connection.strip_prefix("mongodb+srv://") {
        (rest, true)
    } else {
        return Err(invalid_connection());
    };
    let authority = remainder
        .split(['/', '?', '#'])
        .next()
        .filter(|authority| !authority.is_empty())
        .ok_or_else(invalid_connection)?;
    if authority
        .chars()
        .any(|character| character.is_whitespace() || character.is_control())
    {
        return Err(invalid_connection());
    }
    let hosts = authority
        .rsplit_once('@')
        .map_or(authority, |(_, hosts)| hosts);
    if srv && hosts.contains(',') {
        return Err(invalid_connection());
    }
    let hosts = hosts.split(',').collect::<Vec<_>>();
    if hosts.is_empty() || hosts.iter().any(|host| !valid_mongodb_host(host, srv)) {
        return Err(invalid_connection());
    }
    Ok(())
}

fn valid_mongodb_host(host: &str, srv: bool) -> bool {
    if host.is_empty() {
        return false;
    }
    if let Some(address) = host.strip_prefix('[') {
        if srv {
            return false;
        }
        let Some((address, suffix)) = address.split_once(']') else {
            return false;
        };
        return address.parse::<std::net::Ipv6Addr>().is_ok() && valid_mongodb_port_suffix(suffix);
    }
    let mut parts = host.split(':');
    let name = parts.next().unwrap_or_default();
    let port = parts.next();
    if parts.next().is_some() || !valid_mongodb_hostname(name) {
        return false;
    }
    if srv && port.is_some() {
        return false;
    }
    port.is_none_or(valid_mongodb_port)
}

fn valid_mongodb_port_suffix(suffix: &str) -> bool {
    suffix
        .strip_prefix(':')
        .map_or(suffix.is_empty(), valid_mongodb_port)
}

fn valid_mongodb_port(port: &str) -> bool {
    port.parse::<u16>().is_ok_and(|port| port > 0)
}

fn valid_mongodb_hostname(name: &str) -> bool {
    let name = name.strip_suffix('.').unwrap_or(name);
    !name.is_empty()
        && name.len() <= 253
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                && label
                    .bytes()
                    .next()
                    .is_some_and(|byte| byte.is_ascii_alphanumeric())
                && label
                    .bytes()
                    .last()
                    .is_some_and(|byte| byte.is_ascii_alphanumeric())
        })
}

fn invalid_connection() -> DbRuntimeError {
    DbRuntimeError {
        code: "ERR_DB_INVALID_CONNECTION",
        message: "connection variable does not contain a valid URL for the configured backend",
    }
}

fn missing_connection_variable() -> DbRuntimeError {
    DbRuntimeError {
        code: "ERR_DB_CONNECTION_CONFIGURATION",
        message: "the configured database connection environment variable is missing",
    }
}

fn invalid_target() -> DbRuntimeError {
    DbRuntimeError {
        code: "ERR_DB_INVALID_CONFIGURATION",
        message: "database runtime target is invalid",
    }
}

fn backend_unavailable() -> DbRuntimeError {
    DbRuntimeError {
        code: "ERR_DB_BACKEND_UNAVAILABLE",
        message: "the configured database backend is not available in this Tyrus build",
    }
}

fn unavailable() -> DbRuntimeError {
    DbRuntimeError {
        code: "ERR_DB_RUNTIME_UNAVAILABLE",
        message: "database runtime is unavailable",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_many_and_exec_share_the_same_memory_database() {
        let path = ":memory:".to_string();
        execute(
            path.clone(),
            "CREATE TABLE service_items (id INTEGER PRIMARY KEY, name TEXT NOT NULL)".to_string(),
            Vec::new(),
        )
        .unwrap();
        let inserted = execute(
            path.clone(),
            "INSERT INTO service_items (name) VALUES (?)".to_string(),
            vec![DbValue::Text("alpha".to_string())],
        )
        .unwrap();
        assert_eq!(inserted.rows_affected, 1);
        let found = query_one(
            path.clone(),
            "SELECT name FROM service_items WHERE id = ?".to_string(),
            vec![DbValue::Signed(inserted.last_insert_rowid)],
        )
        .unwrap()
        .unwrap();
        assert_eq!(found.values(), &[DbValue::Text("alpha".to_string())]);
        let rows = query_many(
            path,
            "SELECT name FROM service_items ORDER BY id".to_string(),
            Vec::new(),
        )
        .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].values(), found.values());
    }
}
