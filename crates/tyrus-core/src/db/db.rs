use crate::ast::{Field, Type};
use crate::collections::HashMap;
use crate::module_loader::ExportInfo;

#[path = "config.rs"]
mod config;
#[path = "schema.rs"]
mod schema;
pub use config::{DatabaseBackend, DatabaseConfig};
pub use schema::{
    DbColumnSchema, DbForeignKeySchema, DbIndexSchema, DbSchemaCache, DbSchemaSnapshot,
    DbTableSchema, DB_SCHEMA_FORMAT_VERSION,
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
