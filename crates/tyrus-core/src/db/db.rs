use crate::ast::{Field, Type, TypeParam};
use crate::collections::HashMap;
use crate::module_loader::ExportInfo;
use crate::span::Span;

#[path = "call.rs"]
mod call;
#[path = "config.rs"]
mod config;
#[path = "exec_sql.rs"]
mod exec_sql;
#[path = "orm.rs"]
mod orm;
#[path = "schema.rs"]
mod schema;
#[path = "sql.rs"]
mod sql;
pub use call::{CapturedSqlCall, SqlCallCaptureError};
pub use config::{DatabaseBackend, DatabaseConfig};
pub use exec_sql::{
    parse_exec_sql, validate_exec_against_snapshot, SqlExec, SqlExecBinding, SqlExecKind,
};
pub use orm::{find_many_query, OrmSelect};
pub use schema::{
    DbColumnSchema, DbForeignKeySchema, DbIndexSchema, DbSchemaCache, DbSchemaSnapshot,
    DbTableSchema, DB_SCHEMA_FORMAT_VERSION,
};
pub use sql::{
    aggregate_projection_type, parse_select_sql, select_table_nullability, tokenize_sql,
    validate_select_against_snapshot, validate_select_against_snapshot_with_mappings, SqlAggregate,
    SqlDecoderField, SqlGroup, SqlJoin, SqlJoinKind, SqlOrder, SqlParseError, SqlPredicate,
    SqlProjection, SqlSelect, SqlToken, SqlTokenKind, ValidatedSqlSelect,
};

pub fn db_error_fields() -> Vec<Field> {
    crate::builtin_interfaces::db_error_fields()
}

pub const QUERY_TARGET: &str = "__tyrus_db_query";
pub const FIND_MANY_TARGET: &str = "__tyrus_db_find_many";

pub fn db_one_type(value_type: Type) -> Type {
    Type::Object(vec![Field {
        name: "value".to_string(),
        ty: Type::Optional(Box::new(value_type)),
        readonly: false,
        optional: false,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }])
}

pub(crate) fn db_builtins() -> HashMap<String, ExportInfo> {
    [
        (
            "db".to_string(),
            ExportInfo {
                target: "__tyrus_db_namespace".to_string(),
                ty: Type::Object(Vec::new()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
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
        ),
        (
            "ExecResult".to_string(),
            ExportInfo {
                target: "ExecResult".to_string(),
                ty: Type::Named("ExecResult".to_string()),
                interface_fields: Some(crate::builtin_interfaces::db_exec_result_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "DbOne".to_string(),
            ExportInfo {
                target: "DbOne".to_string(),
                ty: Type::Named("DbOne".to_string()),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: Some(Type::Named("DbOne".to_string())),
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "query".to_string(),
            ExportInfo {
                target: QUERY_TARGET.to_string(),
                ty: Type::GenericFunction {
                    type_params: vec![TypeParam {
                        name: "T".to_string(),
                        constraint: None,
                    }],
                    params: vec![Type::Str, Type::Array(Box::new(Type::Unknown))],
                    ret: Box::new(Type::Result {
                        success: Box::new(Type::Generic("T".to_string())),
                        error: Box::new(Type::Named("DbError".to_string())),
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "findMany".to_string(),
            ExportInfo {
                target: FIND_MANY_TARGET.to_string(),
                ty: Type::GenericFunction {
                    type_params: vec![TypeParam {
                        name: "T".to_string(),
                        constraint: None,
                    }],
                    params: vec![Type::Unknown],
                    ret: Box::new(Type::Result {
                        success: Box::new(Type::Array(Box::new(Type::Generic("T".to_string())))),
                        error: Box::new(Type::Named("DbError".to_string())),
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
    ]
    .into_iter()
    .collect()
}
