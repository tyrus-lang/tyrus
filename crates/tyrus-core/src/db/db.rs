use crate::ast::{Field, Type};
use crate::collections::HashMap;
use crate::module_loader::ExportInfo;

#[path = "call.rs"]
mod call;
#[path = "config.rs"]
mod config;
#[path = "exec_sql.rs"]
mod exec_sql;
#[path = "schema.rs"]
mod schema;
#[path = "sql.rs"]
mod sql;
pub use call::{CapturedSqlCall, SqlCallCaptureError};
pub use config::{DatabaseBackend, DatabaseConfig};
pub use exec_sql::{
    parse_exec_sql, validate_exec_against_snapshot, SqlExec, SqlExecBinding, SqlExecKind,
};
pub use schema::{
    DbColumnSchema, DbForeignKeySchema, DbIndexSchema, DbSchemaCache, DbSchemaSnapshot,
    DbTableSchema, DB_SCHEMA_FORMAT_VERSION,
};
pub use sql::{
    parse_select_sql, tokenize_sql, validate_select_against_snapshot, SqlDecoderField, SqlOrder,
    SqlParseError, SqlPredicate, SqlProjection, SqlSelect, SqlToken, SqlTokenKind,
    ValidatedSqlSelect,
};

pub fn db_error_fields() -> Vec<Field> {
    crate::builtin_interfaces::db_error_fields()
}

pub(crate) fn db_builtins() -> HashMap<String, ExportInfo> {
    [(
        "DbError".to_string(),
        ExportInfo {
            target: "DbError".to_string(),
            ty: Type::Named("DbError".to_string()),
            interface_fields: Some(db_error_fields()),
            behavior_info: None,
            type_alias_ty: None,
            enum_info: None,
            throws: Vec::new(),
        },
    )]
    .into_iter()
    .collect()
}
