use super::sqlite::{SqliteDatabase, SqliteDbError, SqliteExecResult};
use super::{DbRow, DbStatement, DbValue};
use std::collections::HashMap;
use std::sync::{mpsc, OnceLock};
use tokio::runtime::Builder;

enum Operation {
    Exec,
    One,
    Many,
}

pub(super) enum DbResponse {
    Exec(SqliteExecResult),
    One(Option<DbRow>),
    Many(Vec<DbRow>),
}

struct Request {
    path: String,
    statement: DbStatement,
    operation: Operation,
    reply: mpsc::SyncSender<Result<DbResponse, SqliteDbError>>,
}

struct Service {
    sender: mpsc::Sender<Request>,
}

static SERVICE: OnceLock<Result<Service, SqliteDbError>> = OnceLock::new();

pub(super) fn execute(
    path: String,
    sql: String,
    parameters: Vec<DbValue>,
) -> Result<SqliteExecResult, SqliteDbError> {
    let DbResponse::Exec(result) = request(path, sql, parameters, Operation::Exec)? else {
        unreachable!("database worker returned the wrong operation")
    };
    Ok(result)
}

pub(super) fn query_one(
    path: String,
    sql: String,
    parameters: Vec<DbValue>,
) -> Result<Option<DbRow>, SqliteDbError> {
    let DbResponse::One(row) = request(path, sql, parameters, Operation::One)? else {
        unreachable!("database worker returned the wrong operation")
    };
    Ok(row)
}

pub(super) fn query_many(
    path: String,
    sql: String,
    parameters: Vec<DbValue>,
) -> Result<Vec<DbRow>, SqliteDbError> {
    let DbResponse::Many(rows) = request(path, sql, parameters, Operation::Many)? else {
        unreachable!("database worker returned the wrong operation")
    };
    Ok(rows)
}

fn request(
    path: String,
    sql: String,
    parameters: Vec<DbValue>,
    operation: Operation,
) -> Result<DbResponse, SqliteDbError> {
    let service = SERVICE
        .get_or_init(|| {
            let (sender, receiver) = mpsc::channel();
            std::thread::Builder::new()
                .name("tyrus-db".to_string())
                .spawn(move || worker(receiver))
                .map_err(|_| unavailable())?;
            Ok(Service { sender })
        })
        .as_ref()
        .map_err(|error| *error)?;
    let (reply, answer) = mpsc::sync_channel(1);
    service
        .sender
        .send(Request {
            path,
            statement: DbStatement::new(sql.into_boxed_str(), parameters),
            operation,
            reply,
        })
        .map_err(|_| unavailable())?;
    answer.recv().map_err(|_| unavailable())?
}

fn worker(receiver: mpsc::Receiver<Request>) {
    let runtime = Builder::new_current_thread().enable_all().build();
    let mut databases = HashMap::<String, SqliteDatabase>::new();
    for request in receiver {
        let result = match &runtime {
            Ok(runtime) => runtime.block_on(async {
                if !databases.contains_key(&request.path) {
                    let database = SqliteDatabase::open(&request.path).await?;
                    databases.insert(request.path.clone(), database);
                }
                let database = databases
                    .get(&request.path)
                    .expect("database was inserted before use");
                match request.operation {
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
                }
            }),
            Err(_) => Err(unavailable()),
        };
        let _ = request.reply.send(result);
    }
}

fn unavailable() -> SqliteDbError {
    SqliteDbError {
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
