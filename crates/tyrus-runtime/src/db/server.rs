use super::sqlite::{DbExecResult, DbRuntimeError};
use super::{DbRow, DbStatement, DbValue};
use sqlx::any::{AnyPoolOptions, AnyTypeInfoKind};
use sqlx::{Any, AssertSqlSafe, Column, Row, ValueRef};
use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_CONNECTION_LIFETIME: Duration = Duration::from_secs(30 * 60);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ServerBackend {
    Postgresql,
    Mysql,
}

pub(crate) struct ServerDatabase {
    pool: sqlx::Pool<Any>,
    backend: ServerBackend,
}

impl ServerDatabase {
    pub(crate) async fn open(
        backend: ServerBackend,
        connection_string: &str,
    ) -> Result<Self, DbRuntimeError> {
        validate_connection_string(backend, connection_string)?;
        sqlx::any::install_default_drivers();
        let pool = tokio::time::timeout(
            CONNECT_TIMEOUT,
            AnyPoolOptions::new()
                .min_connections(0)
                .max_connections(10)
                .idle_timeout(Some(IDLE_TIMEOUT))
                .max_lifetime(Some(MAX_CONNECTION_LIFETIME))
                .acquire_timeout(ACQUIRE_TIMEOUT)
                .connect(connection_string),
        )
        .await
        .map_err(|_| connection_error())?
        .map_err(|_| connection_error())?;
        Ok(Self { pool, backend })
    }

    pub(crate) async fn execute(
        &self,
        statement: &DbStatement,
    ) -> Result<DbExecResult, DbRuntimeError> {
        let (sql, params) = statement.parts();
        let sql = prepare_sql(sql, self.backend)?;
        let result = bind_params(sqlx::query::<Any>(AssertSqlSafe(sql)), params)?
            .execute(&self.pool)
            .await
            .map_err(|_| execute_error())?;
        Ok(DbExecResult {
            rows_affected: result.rows_affected(),
            last_insert_rowid: result.last_insert_id().unwrap_or(0),
        })
    }

    pub(crate) async fn query_many(
        &self,
        statement: &DbStatement,
    ) -> Result<Vec<DbRow>, DbRuntimeError> {
        let (sql, params) = statement.parts();
        let sql = prepare_sql(sql, self.backend)?;
        let rows = bind_params(sqlx::query::<Any>(AssertSqlSafe(sql)), params)?
            .fetch_all(&self.pool)
            .await
            .map_err(|_| query_error())?;
        rows.iter().map(decode_row).collect()
    }

    pub(crate) async fn query_one(
        &self,
        statement: &DbStatement,
    ) -> Result<Option<DbRow>, DbRuntimeError> {
        let (sql, params) = statement.parts();
        let sql = prepare_sql(sql, self.backend)?;
        let row = bind_params(sqlx::query::<Any>(AssertSqlSafe(sql)), params)?
            .fetch_optional(&self.pool)
            .await
            .map_err(|_| query_error())?;
        row.as_ref().map(decode_row).transpose()
    }

    pub(crate) async fn query_page(
        &self,
        rows_statement: &DbStatement,
        count_statement: &DbStatement,
    ) -> Result<(Vec<DbRow>, u64), DbRuntimeError> {
        let (rows_sql, rows_params) = rows_statement.parts();
        let (count_sql, count_params) = count_statement.parts();
        let rows_sql = prepare_sql(rows_sql, self.backend)?;
        let count_sql = prepare_sql(count_sql, self.backend)?;
        let mut transaction = self.pool.begin().await.map_err(|_| transaction_error())?;
        let result = async {
            if self.backend == ServerBackend::Postgresql {
                sqlx::query::<Any>("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
                    .execute(&mut *transaction)
                    .await
                    .map_err(|_| transaction_error())?;
            }
            let count_row =
                bind_params(sqlx::query::<Any>(AssertSqlSafe(count_sql)), count_params)?
                    .fetch_optional(&mut *transaction)
                    .await
                    .map_err(|_| query_error())?
                    .ok_or_else(DbRuntimeError::decode)?;
            let total = decode_count(&count_row)?;
            let rows = bind_params(sqlx::query::<Any>(AssertSqlSafe(rows_sql)), rows_params)?
                .fetch_all(&mut *transaction)
                .await
                .map_err(|_| query_error())?;
            let rows = rows.iter().map(decode_row).collect::<Result<Vec<_>, _>>()?;
            Ok((rows, total))
        }
        .await;
        match result {
            Ok(value) => {
                transaction
                    .commit()
                    .await
                    .map_err(|_| transaction_error())?;
                Ok(value)
            }
            Err(error) => {
                let _ = transaction.rollback().await;
                Err(error)
            }
        }
    }
}

fn validate_connection_string(
    backend: ServerBackend,
    connection_string: &str,
) -> Result<(), DbRuntimeError> {
    let Ok(options) = connection_string.parse::<sqlx::any::AnyConnectOptions>() else {
        return Err(invalid_connection_error());
    };
    let url = options.database_url;
    let valid_scheme = match backend {
        ServerBackend::Postgresql => matches!(url.scheme(), "postgres" | "postgresql"),
        ServerBackend::Mysql => url.scheme() == "mysql",
    };
    let valid = valid_scheme && url.host_str().is_some_and(|host| !host.is_empty());
    if valid {
        Ok(())
    } else {
        Err(invalid_connection_error())
    }
}

fn invalid_connection_error() -> DbRuntimeError {
    DbRuntimeError {
        code: "ERR_DB_INVALID_CONNECTION",
        message: "connection variable does not contain a valid URL for the configured backend",
    }
}

fn bind_params<'q>(
    mut query: sqlx::query::Query<'q, Any, sqlx::any::AnyArguments>,
    values: &[DbValue],
) -> Result<sqlx::query::Query<'q, Any, sqlx::any::AnyArguments>, DbRuntimeError> {
    for value in values {
        query = match value {
            DbValue::Null => query.bind(Option::<String>::None),
            DbValue::Bool(value) => query.bind(*value),
            DbValue::Signed(value) => query.bind(*value),
            DbValue::Unsigned(value) => {
                query.bind(i64::try_from(*value).map_err(|_| DbRuntimeError {
                    code: "ERR_DB_VALUE_OUT_OF_RANGE",
                    message: "unsigned integer exceeds the server driver integer range",
                })?)
            }
            DbValue::Real(value) => query.bind(*value),
            DbValue::Text(value) => query.bind(value.clone()),
            DbValue::Blob(value) => query.bind(value.clone()),
        };
    }
    Ok(query)
}

fn decode_row(row: &sqlx::any::AnyRow) -> Result<DbRow, DbRuntimeError> {
    let mut columns = Vec::with_capacity(row.len());
    let mut values = Vec::with_capacity(row.len());
    for index in 0..row.len() {
        columns.push(row.column(index).name().to_string());
        let raw = row
            .try_get_raw(index)
            .map_err(|_| DbRuntimeError::decode())?;
        let info = raw.type_info();
        let value = if raw.is_null() {
            DbValue::Null
        } else {
            match info.kind() {
                AnyTypeInfoKind::Bool => DbValue::Bool(
                    row.try_get::<bool, _>(index)
                        .map_err(|_| DbRuntimeError::decode())?,
                ),
                AnyTypeInfoKind::SmallInt => DbValue::Signed(
                    row.try_get::<i16, _>(index)
                        .map_err(|_| DbRuntimeError::decode())? as i64,
                ),
                AnyTypeInfoKind::Integer => DbValue::Signed(
                    row.try_get::<i32, _>(index)
                        .map_err(|_| DbRuntimeError::decode())? as i64,
                ),
                AnyTypeInfoKind::BigInt => DbValue::Signed(
                    row.try_get::<i64, _>(index)
                        .map_err(|_| DbRuntimeError::decode())?,
                ),
                AnyTypeInfoKind::Real => DbValue::Real(
                    row.try_get::<f32, _>(index)
                        .map_err(|_| DbRuntimeError::decode())? as f64,
                ),
                AnyTypeInfoKind::Double => DbValue::Real(
                    row.try_get::<f64, _>(index)
                        .map_err(|_| DbRuntimeError::decode())?,
                ),
                AnyTypeInfoKind::Text => DbValue::Text(
                    row.try_get::<String, _>(index)
                        .map_err(|_| DbRuntimeError::decode())?,
                ),
                AnyTypeInfoKind::Blob => DbValue::Blob(
                    row.try_get::<Vec<u8>, _>(index)
                        .map_err(|_| DbRuntimeError::decode())?,
                ),
                AnyTypeInfoKind::Null => DbValue::Null,
            }
        };
        values.push(value);
    }
    Ok(DbRow::with_columns(columns, values))
}

fn decode_count(row: &sqlx::any::AnyRow) -> Result<u64, DbRuntimeError> {
    let row = decode_row(row)?;
    match row.values().first() {
        Some(DbValue::Signed(value)) => u64::try_from(*value).map_err(|_| DbRuntimeError::decode()),
        Some(DbValue::Unsigned(value)) => Ok(*value),
        _ => Err(DbRuntimeError::decode()),
    }
}

fn prepare_sql(sql: &str, backend: ServerBackend) -> Result<String, DbRuntimeError> {
    reject_sqlite_relation_include(sql)?;
    let bytes = sql.as_bytes();
    let mut output = Vec::with_capacity(sql.len() + 8);
    let (mut index, mut parameter) = (0, 0usize);
    let mut state = SqlLexState::Normal;
    let mut dollar_tag = Vec::new();
    while index < bytes.len() {
        let byte = bytes[index];
        match state {
            SqlLexState::Normal => match byte {
                b'e' | b'E'
                    if backend == ServerBackend::Postgresql
                        && bytes.get(index + 1) == Some(&b'\'') =>
                {
                    output.extend_from_slice(&bytes[index..index + 2]);
                    state = SqlLexState::EscapeSingleQuote;
                    index += 2;
                }
                b'\'' => {
                    output.push(b'\'');
                    state = SqlLexState::SingleQuote;
                    index += 1;
                }
                b'"' => {
                    output.push(if backend == ServerBackend::Mysql {
                        b'`'
                    } else {
                        b'"'
                    });
                    state = SqlLexState::DoubleQuote;
                    index += 1;
                }
                b'`' if backend == ServerBackend::Mysql => {
                    output.push(b'`');
                    state = SqlLexState::BacktickQuote;
                    index += 1;
                }
                b'#' if backend == ServerBackend::Mysql => {
                    output.push(b'#');
                    state = SqlLexState::LineComment;
                    index += 1;
                }
                b'$' => {
                    if backend == ServerBackend::Postgresql {
                        if let Some((tag, length)) = dollar_quote_tag(&bytes[index..]) {
                            output.extend_from_slice(tag);
                            dollar_tag.clear();
                            dollar_tag.extend_from_slice(tag);
                            state = SqlLexState::DollarQuote;
                            index += length;
                        } else {
                            output.push(byte);
                            index += 1;
                        }
                    } else {
                        output.push(byte);
                        index += 1;
                    }
                }
                b'-' if bytes.get(index + 1) == Some(&b'-')
                    && (backend == ServerBackend::Postgresql
                        || bytes.get(index + 2).is_some_and(|byte| {
                            byte.is_ascii_whitespace() || byte.is_ascii_control()
                        })) =>
                {
                    output.extend_from_slice(b"--");
                    state = SqlLexState::LineComment;
                    index += 2;
                }
                b'/' if bytes.get(index + 1) == Some(&b'*') => {
                    output.extend_from_slice(b"/*");
                    state = SqlLexState::BlockComment;
                    index += 2;
                }
                b'?' if backend == ServerBackend::Postgresql => {
                    parameter += 1;
                    output.push(b'$');
                    output.extend_from_slice(parameter.to_string().as_bytes());
                    index += 1;
                }
                _ => {
                    output.push(byte);
                    index += 1;
                }
            },
            SqlLexState::SingleQuote => {
                output.push(byte);
                index += 1;
                if byte == b'\\' && backend == ServerBackend::Mysql {
                    if let Some(escaped) = bytes.get(index) {
                        output.push(*escaped);
                        index += 1;
                    }
                } else if byte == b'\'' {
                    if bytes.get(index) == Some(&b'\'') {
                        output.push(b'\'');
                        index += 1;
                    } else {
                        state = SqlLexState::Normal;
                    }
                }
            }
            SqlLexState::EscapeSingleQuote => {
                output.push(byte);
                index += 1;
                if byte == b'\\' {
                    if let Some(escaped) = bytes.get(index) {
                        output.push(*escaped);
                        index += 1;
                    }
                } else if byte == b'\'' {
                    if bytes.get(index) == Some(&b'\'') {
                        output.push(b'\'');
                        index += 1;
                    } else {
                        state = SqlLexState::Normal;
                    }
                }
            }
            SqlLexState::DoubleQuote => {
                output.push(if backend == ServerBackend::Mysql && byte == b'"' {
                    b'`'
                } else {
                    byte
                });
                index += 1;
                if byte == b'"' {
                    if bytes.get(index) == Some(&b'"') {
                        output.push(if backend == ServerBackend::Mysql {
                            b'`'
                        } else {
                            b'"'
                        });
                        index += 1;
                    } else {
                        state = SqlLexState::Normal;
                    }
                }
            }
            SqlLexState::LineComment => {
                output.push(byte);
                index += 1;
                if byte == b'\n' {
                    state = SqlLexState::Normal;
                }
            }
            SqlLexState::BlockComment => {
                output.push(byte);
                index += 1;
                if byte == b'*' && bytes.get(index) == Some(&b'/') {
                    output.push(b'/');
                    index += 1;
                    state = SqlLexState::Normal;
                }
            }
            SqlLexState::DollarQuote => {
                if bytes[index..].starts_with(&dollar_tag) {
                    output.extend_from_slice(&dollar_tag);
                    index += dollar_tag.len();
                    state = SqlLexState::Normal;
                } else {
                    output.push(byte);
                    index += 1;
                }
            }
            SqlLexState::BacktickQuote => {
                output.push(byte);
                index += 1;
                if byte == b'`' {
                    if bytes.get(index) == Some(&b'`') {
                        output.push(b'`');
                        index += 1;
                    } else {
                        state = SqlLexState::Normal;
                    }
                }
            }
        }
    }
    if matches!(
        state,
        SqlLexState::SingleQuote
            | SqlLexState::EscapeSingleQuote
            | SqlLexState::DoubleQuote
            | SqlLexState::DollarQuote
            | SqlLexState::BacktickQuote
    ) {
        return Err(DbRuntimeError {
            code: "ERR_DB_INVALID_SQL",
            message: "SQL contains an unterminated quoted value",
        });
    }
    String::from_utf8(output).map_err(|_| DbRuntimeError {
        code: "ERR_DB_INVALID_SQL",
        message: "SQL could not be encoded for the configured server backend",
    })
}

fn reject_sqlite_relation_include(sql: &str) -> Result<(), DbRuntimeError> {
    if sql.contains("\"__tyrus_json__") {
        return Err(DbRuntimeError {
            code: "ERR_DB_FEATURE_UNSUPPORTED",
            message: "relation includes are currently supported only by the SQLite backend",
        });
    }
    Ok(())
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum SqlLexState {
    Normal,
    SingleQuote,
    EscapeSingleQuote,
    DoubleQuote,
    LineComment,
    BlockComment,
    DollarQuote,
    BacktickQuote,
}

fn dollar_quote_tag(source: &[u8]) -> Option<(&[u8], usize)> {
    if source.first() != Some(&b'$') {
        return None;
    }
    let closing = source.iter().skip(1).position(|byte| *byte == b'$')? + 1;
    let tag = &source[..=closing];
    if tag[1..closing]
        .iter()
        .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
    {
        Some((tag, tag.len()))
    } else {
        None
    }
}

fn connection_error() -> DbRuntimeError {
    DbRuntimeError {
        code: "ERR_DB_CONNECTION_FAILED",
        message: "server database connection failed",
    }
}

fn execute_error() -> DbRuntimeError {
    DbRuntimeError {
        code: "ERR_DB_EXECUTE_FAILED",
        message: "server database mutation failed",
    }
}

fn query_error() -> DbRuntimeError {
    DbRuntimeError {
        code: "ERR_DB_QUERY_FAILED",
        message: "server database query failed",
    }
}

fn transaction_error() -> DbRuntimeError {
    DbRuntimeError {
        code: "ERR_DB_TRANSACTION_FAILED",
        message: "server database transaction failed",
    }
}
