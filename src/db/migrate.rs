use super::{load_database_config, resolve_config};
use sha2::{Digest, Sha256};
use sqlx::any::{AnyConnectOptions, AnyPoolOptions};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Any, Connection, Pool, Row, SqliteConnection};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const MAX_MIGRATION_BYTES: u64 = 4 * 1024 * 1024;
const HISTORY_TABLE: &str = "_tyrus_migrations";
const SEED_HISTORY_TABLE: &str = "_tyrus_seeds";
static NEXT_ARTIFACT_TEMP: AtomicU64 = AtomicU64::new(0);

struct Migration {
    version: i64,
    name: String,
    sql: String,
    checksum: String,
}

struct Seed {
    name: String,
    sql: String,
    checksum: String,
}

pub(super) fn run(project_root: &Path, args: &[String]) -> Result<(), String> {
    match args {
        [command, name] if command == "create" => create(project_root, name),
        [command, name] if command == "generate" => generate_from_models(project_root, name),
        [command] if command == "status" => run_async(project_root, false),
        [command] if command == "apply" => run_async(project_root, true),
        _ => {
            Err("usage: tyrus db migrate <create <name>|generate <name>|status|apply>".to_string())
        }
    }
}

fn generate_from_models(project_root: &Path, name: &str) -> Result<(), String> {
    let database_config = load_database_config(project_root)?;
    if matches!(
        database_config.backend,
        tyrus_core::db::DatabaseBackend::Postgresql | tyrus_core::db::DatabaseBackend::Mysql
    ) {
        validate_name(name)?;
        let dir = migration_dir(project_root)?;
        let migrations = load_migrations(&dir)?;
        let entry = project_root.join("src/main.tyr");
        let program = tyrus_core::module_loader::load_program_for_db_migrations(&entry)
            .map_err(|error| format!("could not load project models: {error}"))?;
        validate_initial_model_foreign_keys(&program.items, false)?;
        if !migrations.is_empty() {
            return super::server_model_migrations::generate(
                project_root,
                name,
                &database_config,
                &program.items,
            );
        }
        let sql = generate_server_model_schema(&program.items, &database_config.backend)?;
        if sql.is_empty() {
            return Err("no `@model` declarations were found in the project".to_string());
        }
        return create_with_sql(project_root, name, &sql);
    }
    if database_config.backend == tyrus_core::db::DatabaseBackend::Mongodb {
        return Err("model migration generation is not available for MongoDB".to_string());
    }
    let (config, database_path, snapshot_path) = resolve_config(project_root)?;
    validate_name(name).map_err(|_| "migration name must start with a lowercase letter and contain only lowercase letters, digits, or underscores".to_string())?;
    let entry = project_root.join("src/main.tyr");
    let program = tyrus_core::module_loader::load_program_for_db_migrations(&entry)
        .map_err(|error| format!("could not load project models: {error}"))?;
    let sql = if database_path.exists() {
        let snapshot = tyrus_core::db::DbSchemaSnapshot::load(&snapshot_path).map_err(|_| {
            "database schema snapshot is missing or invalid; run `tyrus db introspect` first"
                .to_string()
        })?;
        let actual = super::inspect_sqlite(&database_path, config.path)?;
        if snapshot.schema_version != actual.schema_version || snapshot.tables != actual.tables {
            return Err("database schema drift detected; run `tyrus db diff` and `tyrus db introspect` before generating a model migration".to_string());
        }
        let (schema_sql, view_sql, index_sql_by_table, trigger_sql_by_table) =
            inspect_sqlite_rebuild_metadata(&database_path)?;
        let migration = generate_incremental_schema(
            &program.items,
            &snapshot.tables,
            &view_sql,
            &index_sql_by_table,
            &trigger_sql_by_table,
        )?;
        validate_generated_schema_migration(&schema_sql, &migration)?;
        migration
    } else {
        if snapshot_path.exists() {
            return Err(
                "database schema snapshot exists but the configured database file is missing"
                    .to_string(),
            );
        }
        validate_initial_model_foreign_keys(&program.items, true)?;
        let sql = generate_model_schema(&program.items)?;
        validate_generated_schema_migration(&[], &sql)?;
        sql
    };
    if sql.is_empty() {
        return Err("no `@model` declarations were found in the project".to_string());
    }
    create_with_sql(project_root, name, &sql)
}

pub(super) fn create_with_sql(project_root: &Path, name: &str, sql: &str) -> Result<(), String> {
    let dir = migration_dir(project_root)?;
    fs::create_dir_all(&dir).map_err(|_| "could not create migrations directory".to_string())?;
    let next = load_migrations(&dir)?.last().map_or(Ok(1), |migration| {
        migration
            .version
            .checked_add(1)
            .ok_or_else(|| "migration version is out of range".to_string())
    })?;
    let path = dir.join(format!("{next:04}_{name}.sql"));
    write_new_file_atomically(&path, sql.as_bytes(), "migration")?;
    println!("Created model migration: {}", path.display());
    Ok(())
}

fn generate_model_schema(items: &[tyrus_core::ast::Item]) -> Result<String, String> {
    use tyrus_core::ast::{ExprKind, Item, Type};
    let mut models = Vec::new();
    for item in items {
        let Item::InterfaceDecl {
            name,
            fields,
            db_model: Some(model),
            ..
        } = item
        else {
            continue;
        };
        let has_declared_fields = model.fields.iter().any(|metadata| {
            !model.timestamps || !matches!(metadata.field.as_str(), "createdAt" | "updatedAt")
        });
        if !has_declared_fields {
            return Err(format!("model `{name}` has no fields to generate"));
        }
        validate_model_column_names(name, model)?;
        let mut columns = Vec::new();
        let mut primary_keys = Vec::new();
        let mut foreign_keys = Vec::new();
        for metadata in &model.fields {
            let field = fields
                .iter()
                .find(|field| field.name == metadata.field)
                .ok_or_else(|| format!("model `{name}` field metadata is inconsistent"))?;
            let nullable = matches!(field.ty, Type::Optional(_));
            let base_type = match &field.ty {
                Type::Optional(inner) => inner.as_ref(),
                ty => ty,
            };
            let sql_type = sqlite_type(base_type).ok_or_else(|| {
                format!(
                    "model `{name}` field `{}` uses a type that cannot be represented in SQLite",
                    field.name
                )
            })?;
            let mut column = format!("{} {sql_type}", quote_identifier(&metadata.column));
            if metadata.id {
                primary_keys.push(quote_identifier(&metadata.column));
            }
            if metadata.unique {
                column.push_str(" UNIQUE");
            }
            if let Some(default) = &metadata.default_value {
                let (ExprKind::StrLit(_)
                | ExprKind::IntLit(_)
                | ExprKind::UIntLit(_)
                | ExprKind::FloatLit(_)
                | ExprKind::DecimalLit(_)
                | ExprKind::BoolLit(_)) = default.kind()
                else {
                    return Err(format!(
                        "model `{name}` field `{}` has an unsupported default",
                        field.name
                    ));
                };
                column.push_str(" DEFAULT ");
                column.push_str(&sqlite_default(default.kind()));
            } else if model.timestamps
                && matches!(metadata.field.as_str(), "createdAt" | "updatedAt")
            {
                column.push_str(" DEFAULT CURRENT_TIMESTAMP");
            }
            if !nullable {
                column.push_str(" NOT NULL");
            }
            if let Some((table, target)) = &metadata.foreign_key {
                foreign_keys.push(format!(
                    "FOREIGN KEY ({}) REFERENCES {} ({})",
                    quote_identifier(&metadata.column),
                    quote_identifier(table),
                    quote_identifier(target)
                ));
            }
            columns.push(column);
        }
        let mut definitions = columns;
        if !primary_keys.is_empty() {
            definitions.push(format!("PRIMARY KEY ({})", primary_keys.join(", ")));
        }
        definitions.extend(foreign_keys);
        let mut model_sql = format!(
            "CREATE TABLE {} (\n    {}\n);",
            quote_identifier(&model.table),
            definitions.join(",\n    ")
        );
        if model.timestamps {
            model_sql.push_str("\n\n");
            model_sql.push_str(&sqlite_timestamps_trigger_sql(model)?);
        }
        models.push((model.table.clone(), model_sql));
    }
    models.sort_by(|left, right| left.0.cmp(&right.0));
    let mut seen = Vec::new();
    for (table, _) in &models {
        if seen
            .iter()
            .any(|existing: &&String| sqlite_identifier_eq(existing, table))
        {
            return Err(format!("multiple models map to table `{table}`"));
        }
        seen.push(table);
    }
    Ok(models
        .into_iter()
        .map(|(_, sql)| sql)
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n")
}

pub(super) fn generate_server_model_schema(
    items: &[tyrus_core::ast::Item],
    backend: &tyrus_core::db::DatabaseBackend,
) -> Result<String, String> {
    use tyrus_core::ast::{ExprKind, Item, Type};
    use tyrus_core::db::DatabaseBackend;

    let mut models = Vec::new();
    for item in items {
        let Item::InterfaceDecl {
            name,
            fields,
            db_model: Some(model),
            ..
        } = item
        else {
            continue;
        };
        if model.fields.is_empty() {
            return Err(format!("model `{name}` has no fields to generate"));
        }
        validate_model_column_names(name, model)?;

        let quote = |identifier: &str| quote_identifier_for_backend(identifier, backend);
        let primary_key_count = model.fields.iter().filter(|field| field.id).count();
        let mut columns = Vec::new();
        let mut primary_keys = Vec::new();
        let mut foreign_keys = Vec::new();
        for metadata in &model.fields {
            let field = fields
                .iter()
                .find(|field| field.name == metadata.field)
                .ok_or_else(|| format!("model `{name}` field metadata is inconsistent"))?;
            let nullable = matches!(field.ty, Type::Optional(_));
            let base_type = match &field.ty {
                Type::Optional(inner) => inner.as_ref(),
                ty => ty,
            };
            let sql_type = server_sql_type(base_type, backend).ok_or_else(|| {
                format!(
                    "model `{name}` field `{}` uses a type without a lossless mapping for this server backend",
                    field.name
                )
            })?;
            if *backend == DatabaseBackend::Mysql
                && (metadata.id || metadata.unique)
                && matches!(base_type, Type::Str | Type::Char | Type::Array(_))
            {
                return Err(format!(
                    "model `{name}` field `{}` cannot use a MySQL text or binary column as a key without a declared bounded type",
                    field.name
                ));
            }
            if *backend == DatabaseBackend::Mysql
                && metadata.default_value.is_some()
                && matches!(base_type, Type::Str | Type::Char | Type::Array(_))
            {
                return Err(format!(
                    "model `{name}` field `{}` uses a text or binary default that cannot be generated portably for MySQL",
                    field.name
                ));
            }
            if metadata.id && nullable {
                return Err(format!(
                    "model `{name}` primary-key field `{}` cannot be optional",
                    field.name
                ));
            }
            let identity = metadata.id
                && primary_key_count == 1
                && metadata.default_value.is_none()
                && is_server_integer_type(base_type);
            let mut column = format!("{} {sql_type}", quote(&metadata.column));
            if identity {
                column.push_str(match backend {
                    DatabaseBackend::Postgresql => " GENERATED BY DEFAULT AS IDENTITY",
                    DatabaseBackend::Mysql => " AUTO_INCREMENT",
                    _ => unreachable!("server model generation only accepts server backends"),
                });
            }
            if metadata.id {
                primary_keys.push(quote(&metadata.column));
            }
            if metadata.unique {
                column.push_str(" UNIQUE");
            }
            if let Some(default) = &metadata.default_value {
                let (ExprKind::StrLit(_)
                | ExprKind::IntLit(_)
                | ExprKind::UIntLit(_)
                | ExprKind::FloatLit(_)
                | ExprKind::DecimalLit(_)
                | ExprKind::BoolLit(_)) = default.kind()
                else {
                    return Err(format!(
                        "model `{name}` field `{}` has an unsupported default",
                        field.name
                    ));
                };
                column.push_str(" DEFAULT ");
                column.push_str(&server_default(default.kind(), backend));
            } else if model.timestamps
                && matches!(metadata.field.as_str(), "createdAt" | "updatedAt")
            {
                column.push_str(" DEFAULT CURRENT_TIMESTAMP");
            }
            if !nullable {
                column.push_str(" NOT NULL");
            }
            if let Some((table, target)) = &metadata.foreign_key {
                foreign_keys.push(format!(
                    "FOREIGN KEY ({}) REFERENCES {} ({})",
                    quote(&metadata.column),
                    quote(table),
                    quote(target)
                ));
            }
            columns.push(column);
        }
        if primary_keys.is_empty() {
            return Err(format!(
                "model `{name}` must declare at least one `@id` field"
            ));
        }
        let mut definitions = columns;
        definitions.push(format!("PRIMARY KEY ({})", primary_keys.join(", ")));
        definitions.extend(foreign_keys);
        models.push((
            model.table.clone(),
            format!(
                "CREATE TABLE {} (\n    {}\n){};",
                quote(&model.table),
                definitions.join(",\n    "),
                if *backend == DatabaseBackend::Mysql {
                    " ENGINE=InnoDB"
                } else {
                    ""
                }
            ),
        ));
    }
    models.sort_by(|left, right| left.0.cmp(&right.0));
    for index in 0..models.len() {
        if models[..index]
            .iter()
            .any(|(existing, _)| identifier_matches(existing, &models[index].0, true))
        {
            return Err(format!(
                "multiple models map to table `{}`",
                models[index].0
            ));
        }
    }
    if models.is_empty() {
        return Ok(String::new());
    }
    Ok(models
        .into_iter()
        .map(|(_, sql)| sql)
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n")
}

pub(super) fn server_sql_type(
    ty: &tyrus_core::ast::Type,
    backend: &tyrus_core::db::DatabaseBackend,
) -> Option<&'static str> {
    use tyrus_core::ast::Type;
    use tyrus_core::db::DatabaseBackend;
    Some(match ty {
        Type::I8 | Type::I16 => "SMALLINT",
        Type::I32 => "INTEGER",
        Type::I64 => "BIGINT",
        Type::Named(name) if name == "Instant" => match backend {
            DatabaseBackend::Postgresql => "TIMESTAMPTZ",
            DatabaseBackend::Mysql => "DATETIME(3)",
            _ => return None,
        },
        Type::Bool if *backend == DatabaseBackend::Postgresql => "BOOLEAN",
        Type::F32 => "REAL",
        Type::F64 => match backend {
            DatabaseBackend::Postgresql => "DOUBLE PRECISION",
            DatabaseBackend::Mysql => "DOUBLE",
            _ => return None,
        },
        Type::Str | Type::Char => match backend {
            DatabaseBackend::Postgresql => "TEXT",
            DatabaseBackend::Mysql => "LONGTEXT",
            _ => return None,
        },
        Type::Array(element) if **element == Type::U8 => match backend {
            DatabaseBackend::Postgresql => "BYTEA",
            DatabaseBackend::Mysql => "BLOB",
            _ => return None,
        },
        _ => return None,
    })
}

fn is_server_integer_type(ty: &tyrus_core::ast::Type) -> bool {
    use tyrus_core::ast::Type;
    matches!(ty, Type::I8 | Type::I16 | Type::I32 | Type::I64)
}

pub(super) fn server_default(
    kind: &tyrus_core::ast::ExprKind,
    backend: &tyrus_core::db::DatabaseBackend,
) -> String {
    use tyrus_core::ast::ExprKind;
    match kind {
        ExprKind::StrLit(value) => format!("'{}'", value.replace('\'', "''")),
        ExprKind::IntLit(value) => value.to_string(),
        ExprKind::UIntLit(value) => value.to_string(),
        ExprKind::FloatLit(value) => value.text().to_string(),
        ExprKind::DecimalLit(value) => value.text().to_string(),
        ExprKind::BoolLit(value) => match backend {
            tyrus_core::db::DatabaseBackend::Postgresql => value.to_string().to_uppercase(),
            tyrus_core::db::DatabaseBackend::Mysql => if *value { "1" } else { "0" }.to_string(),
            _ => unreachable!("server model generation only accepts server backends"),
        },
        _ => unreachable!("model defaults are validated as literals"),
    }
}

pub(super) fn quote_identifier_for_backend(
    identifier: &str,
    backend: &tyrus_core::db::DatabaseBackend,
) -> String {
    match backend {
        tyrus_core::db::DatabaseBackend::Mysql => {
            format!("`{}`", identifier.replace('`', "``"))
        }
        _ => quote_identifier(identifier),
    }
}

fn identifier_matches(left: &str, right: &str, case_insensitive: bool) -> bool {
    if case_insensitive {
        left.eq_ignore_ascii_case(right)
    } else {
        left == right
    }
}

pub(super) fn validate_initial_model_foreign_keys(
    items: &[tyrus_core::ast::Item],
    case_insensitive_identifiers: bool,
) -> Result<(), String> {
    use tyrus_core::ast::{Field, Item, Type};

    type Model<'a> = (&'a str, &'a [Field], &'a tyrus_core::ast::DbModelMetadata);
    let mut models = Vec::<Model<'_>>::new();
    for item in items {
        if let Item::InterfaceDecl {
            name,
            fields,
            db_model: Some(model),
            ..
        } = item
        {
            if models.iter().any(|(_, _, existing)| {
                identifier_matches(&existing.table, &model.table, case_insensitive_identifiers)
            }) {
                return Err(format!("multiple models map to table `{}`", model.table));
            }
            models.push((name.as_str(), fields.as_slice(), model));
        }
    }

    for (_, source_fields, source_model) in &models {
        for source_metadata in &source_model.fields {
            let Some((target_table, target_column)) = &source_metadata.foreign_key else {
                continue;
            };
            let source_field = source_fields
                .iter()
                .find(|field| field.name == source_metadata.field)
                .ok_or_else(|| {
                    format!(
                        "model field `{}.{}` has inconsistent foreign-key metadata",
                        source_model.table, source_metadata.field
                    )
                })?;
            let (target_name, target_fields, target_model) = models
                .iter()
                .find(|(_, _, model)| {
                    identifier_matches(
                        &model.table,
                        target_table,
                        case_insensitive_identifiers,
                    )
                })
                .copied()
                .ok_or_else(|| {
                    format!(
                        "model field `{}.{}` references table `{target_table}`, but that table has no project Model for the initial migration",
                        source_model.table, source_metadata.field
                    )
                })?;
            let target_metadata = target_model
                .fields
                .iter()
                .find(|field| {
                    identifier_matches(
                        &field.column,
                        target_column,
                        case_insensitive_identifiers,
                    )
                })
                .ok_or_else(|| {
                    format!(
                        "model field `{}.{}` references missing Model column `{target_table}.{target_column}`",
                        source_model.table, source_metadata.field
                    )
                })?;
            let target_field = target_fields
                .iter()
                .find(|field| field.name == target_metadata.field)
                .ok_or_else(|| {
                    format!(
                        "model `{target_name}` has inconsistent metadata for column `{target_column}`"
                    )
                })?;
            let target_id_count = target_model.fields.iter().filter(|field| field.id).count();
            if !target_metadata.unique && !(target_metadata.id && target_id_count == 1) {
                return Err(format!(
                    "model field `{}.{}` references `{target_table}.{target_column}`, which must be a single-column primary key or unique column",
                    source_model.table, source_metadata.field
                ));
            }
            let source_type = match &source_field.ty {
                Type::Optional(inner) => inner.as_ref(),
                ty => ty,
            };
            let target_type = match &target_field.ty {
                Type::Optional(inner) => inner.as_ref(),
                ty => ty,
            };
            if source_type != target_type {
                return Err(format!(
                    "model field `{}.{}` has type `{source_type}` but referenced Model column `{target_table}.{target_column}` has type `{target_type}`",
                    source_model.table, source_metadata.field
                ));
            }
        }
    }
    Ok(())
}

fn generate_incremental_schema(
    items: &[tyrus_core::ast::Item],
    existing_tables: &[tyrus_core::db::DbTableSchema],
    view_sql: &[(String, String)],
    index_sql_by_table: &BTreeMap<String, Vec<String>>,
    trigger_sql_by_table: &BTreeMap<String, Vec<String>>,
) -> Result<String, String> {
    use tyrus_core::ast::{ExprKind, Item, Type};
    let tables = existing_tables.iter().collect::<Vec<_>>();
    let mut changes = Vec::new();
    let mut views_dropped = false;
    let mut seen = Vec::new();
    for item in items {
        let Item::InterfaceDecl {
            name,
            fields,
            db_model: Some(model),
            ..
        } = item
        else {
            continue;
        };
        validate_model_column_names(name, model)?;
        if seen
            .iter()
            .any(|table: &&str| sqlite_identifier_eq(table, &model.table))
        {
            return Err(format!("multiple models map to table `{}`", model.table));
        }
        seen.push(model.table.as_str());
        let Some(existing) = tables
            .iter()
            .find(|table| sqlite_identifier_eq(&table.name, &model.table))
            .copied()
        else {
            changes.push(generate_model_schema(std::slice::from_ref(item))?);
            continue;
        };
        let timestamp_trigger = sqlite_timestamps_trigger_name(&model.table);
        let existing_triggers = lookup_sqlite_identifier(trigger_sql_by_table, &model.table)
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        let has_timestamp_trigger = existing_triggers.iter().any(|sql| {
            sql.to_ascii_lowercase()
                .contains(&timestamp_trigger.to_ascii_lowercase())
        });
        if !model.timestamps && has_timestamp_trigger {
            changes.push(format!(
                "DROP TRIGGER {};",
                quote_identifier(&timestamp_trigger)
            ));
        }
        let expected_primary = model
            .fields
            .iter()
            .filter(|field| field.id)
            .map(|field| field.column.clone())
            .collect::<Vec<_>>();
        let actual_primary = existing.primary_key.clone();
        let primary_changed = !sqlite_identifier_list_eq(&expected_primary, &actual_primary);
        let expected_unique = model
            .fields
            .iter()
            .filter(|field| field.unique)
            .map(|field| vec![field.column.clone()])
            .collect::<Vec<_>>();
        let actual_unique = existing.unique.clone();
        let unique_changed = !sqlite_unique_keys_eq(&expected_unique, &actual_unique);
        let expected_foreign = model
            .fields
            .iter()
            .filter_map(|field| {
                field
                    .foreign_key
                    .as_ref()
                    .map(|(table, column)| (field.column.clone(), table.clone(), column.clone()))
            })
            .collect::<BTreeSet<_>>();
        let actual_foreign = existing
            .foreign_keys
            .iter()
            .flat_map(|foreign_key| {
                foreign_key
                    .columns
                    .iter()
                    .zip(&foreign_key.referenced_columns)
                    .map(move |(column, target)| {
                        (
                            column.clone(),
                            foreign_key.referenced_table.clone(),
                            target.clone(),
                        )
                    })
            })
            .collect::<BTreeSet<_>>();
        let foreign_changed = expected_foreign.len() != actual_foreign.len()
            || expected_foreign.iter().any(|(column, table, target)| {
                !actual_foreign
                    .iter()
                    .any(|(actual_column, actual_table, actual_target)| {
                        sqlite_identifier_eq(column, actual_column)
                            && sqlite_identifier_eq(table, actual_table)
                            && sqlite_identifier_eq(target, actual_target)
                    })
            });
        let existing_columns = existing
            .columns
            .iter()
            .map(|column| (column.name.as_str(), column))
            .collect::<Vec<_>>();
        let model_columns = model
            .fields
            .iter()
            .map(|field| field.column.as_str())
            .collect::<Vec<_>>();
        let removed_columns = existing
            .columns
            .iter()
            .filter(|column| {
                !model_columns
                    .iter()
                    .any(|name| sqlite_identifier_eq(name, &column.name))
            })
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>();
        let missing_timestamp_columns = model.timestamps
            && model.fields.iter().any(|field| {
                matches!(field.field.as_str(), "createdAt" | "updatedAt")
                    && !existing_columns
                        .iter()
                        .any(|(name, _)| sqlite_identifier_eq(name, &field.column))
            });
        if !removed_columns.is_empty()
            || primary_changed
            || unique_changed
            || foreign_changed
            || missing_timestamp_columns
        {
            if model.fields.iter().any(|field| {
                !existing_columns
                    .iter()
                    .any(|(name, _)| sqlite_identifier_eq(name, &field.column))
                    && !(model.timestamps
                        && matches!(field.field.as_str(), "createdAt" | "updatedAt"))
            }) {
                return Err(format!(
                    "model `{name}` combines a column change with a primary-key or unique-constraint change in table `{}`; split this into separate reviewed migrations",
                    model.table
                ));
            }
            for metadata in &model.fields {
                let field = fields
                    .iter()
                    .find(|field| field.name == metadata.field)
                    .ok_or_else(|| format!("model `{name}` field metadata is inconsistent"))?;
                let nullable = matches!(field.ty, Type::Optional(_));
                let base_type = match &field.ty {
                    Type::Optional(inner) => inner.as_ref(),
                    ty => ty,
                };
                let sql_type = sqlite_type(base_type).ok_or_else(|| {
                    format!(
                        "model `{name}` field `{}` uses a type that cannot be represented in SQLite",
                        field.name
                    )
                })?;
                let expected_type = match sql_type {
                    "INTEGER" => "i64",
                    "REAL" => "f64",
                    "BLOB" => "bytes",
                    "NUMERIC" | "TEXT" => "string",
                    _ => unreachable!("SQLite type has a logical mapping"),
                };
                let expected_default = metadata
                    .default_value
                    .as_ref()
                    .map(|value| sqlite_default(value.kind()));
                let column = existing_columns
                    .iter()
                    .find(|(name, _)| sqlite_identifier_eq(name, &metadata.column))
                    .map(|(_, column)| *column)
                    .ok_or_else(|| {
                        format!(
                            "could not inspect existing column `{}.{}`",
                            model.table, metadata.column
                        )
                    })?;
                if column.logical_type != expected_type
                    || column.nullable != nullable
                    || column.default != expected_default
                {
                    return Err(format!(
                        "model `{name}` also changes existing column `{}.{}`; split destructive changes into separate reviewed migrations",
                        model.table, metadata.column
                    ));
                }
            }
            if lookup_sqlite_identifier(trigger_sql_by_table, &model.table)
                .into_iter()
                .flatten()
                .any(|sql| trigger_references_removed_column(sql, &removed_columns))
            {
                return Err(format!(
                    "model `{name}` removes a column referenced by a trigger on table `{}`; revise the trigger or create a manual migration",
                    model.table
                ));
            }
            if !view_sql.is_empty() && !views_dropped {
                changes.extend(
                    view_sql
                        .iter()
                        .map(|(name, _)| format!("DROP VIEW {};", quote_identifier(name))),
                );
                views_dropped = true;
            }
            if existing_tables.iter().any(|table| {
                !sqlite_identifier_eq(&table.name, &model.table)
                    && table.foreign_keys.iter().any(|foreign_key| {
                        sqlite_identifier_eq(&foreign_key.referenced_table, &model.table)
                    })
            }) {
                return Err(format!(
                    "model `{name}` changes table `{}` while another table references it; create a manual migration",
                    model.table
                ));
            }
            let custom_indexes = existing
                .indexes
                .iter()
                .filter(|index| {
                    !(index.name.starts_with("sqlite_autoindex_")
                        && index.unique
                        && !index.partial
                        && !index.expression)
                })
                .collect::<Vec<_>>();
            if custom_indexes.iter().any(|index| {
                !removed_columns.is_empty()
                    && (index.partial
                        || index.expression
                        || index.columns.iter().any(|column| {
                            removed_columns
                                .iter()
                                .any(|removed| sqlite_identifier_eq(column, removed))
                        }))
            }) {
                return Err(format!(
                    "model `{name}` removes columns referenced by custom indexes on table `{}`; create a manual migration",
                    model.table
                ));
            }
            let index_sql = lookup_sqlite_identifier(index_sql_by_table, &model.table)
                .map(Vec::as_slice)
                .unwrap_or_default();
            if custom_indexes.len() != index_sql.len() {
                return Err(format!(
                    "model `{name}` cannot safely recover all custom index definitions for table `{}`; create a manual migration",
                    model.table
                ));
            }
            let retained = model_columns
                .iter()
                .filter(|column| {
                    existing_columns
                        .iter()
                        .any(|(existing, _)| sqlite_identifier_eq(existing, column))
                })
                .copied()
                .collect::<Vec<_>>();
            if retained.is_empty() {
                return Err(format!(
                    "model `{name}` removes every existing column from table `{}`; row preservation cannot be guaranteed",
                    model.table
                ));
            }
            let generated = generate_model_schema(std::slice::from_ref(item))?;
            let generated_table = if model.timestamps {
                generated
                    .split_once("\n\nCREATE TRIGGER ")
                    .map_or(generated.as_str(), |(table, _)| table)
            } else {
                generated.as_str()
            };
            let old_table = format!("CREATE TABLE {}", quote_identifier(&model.table));
            let temporary_name = format!("__tyrus_migrate_{}", model.table);
            let new_table = format!("CREATE TABLE {}", quote_identifier(&temporary_name));
            let create_table = generated_table
                .strip_prefix(&old_table)
                .ok_or_else(|| format!("could not generate rebuilt table for model `{name}`"))?;
            changes.push(format!("{new_table}{create_table}"));
            let retained_columns = retained
                .iter()
                .map(|column| quote_identifier(column))
                .collect::<Vec<_>>()
                .join(", ");
            changes.push(format!(
                "INSERT INTO {} ({retained_columns}) SELECT {retained_columns} FROM {};",
                quote_identifier(&temporary_name),
                quote_identifier(&model.table)
            ));
            changes.push(format!("DROP TABLE {};", quote_identifier(&model.table)));
            changes.push(format!(
                "ALTER TABLE {} RENAME TO {};",
                quote_identifier(&temporary_name),
                quote_identifier(&model.table)
            ));
            changes.extend(index_sql.iter().map(|sql| {
                let sql = sql.trim_end().trim_end_matches(';').trim_end();
                format!("{sql};")
            }));
            changes.extend(
                lookup_sqlite_identifier(trigger_sql_by_table, &model.table)
                    .into_iter()
                    .flatten()
                    .filter(|sql| {
                        let is_timestamp_trigger = sql
                            .to_ascii_lowercase()
                            .contains(&timestamp_trigger.to_ascii_lowercase());
                        !(is_timestamp_trigger && (!model.timestamps || missing_timestamp_columns))
                    })
                    .map(|sql| {
                        let sql = sql.trim_end().trim_end_matches(';').trim_end();
                        format!("{sql};")
                    }),
            );
            if model.timestamps && (!has_timestamp_trigger || missing_timestamp_columns) {
                changes.push(sqlite_timestamps_trigger_sql(model)?);
            }
            continue;
        }
        for metadata in &model.fields {
            let field = fields
                .iter()
                .find(|field| field.name == metadata.field)
                .ok_or_else(|| format!("model `{name}` field metadata is inconsistent"))?;
            let nullable = matches!(field.ty, Type::Optional(_));
            let base_type = match &field.ty {
                Type::Optional(inner) => inner.as_ref(),
                ty => ty,
            };
            let sql_type = sqlite_type(base_type).ok_or_else(|| {
                format!(
                    "model `{name}` field `{}` uses a type that cannot be represented in SQLite",
                    field.name
                )
            })?;
            if let Some(column) = existing_columns
                .iter()
                .find(|(existing, _)| sqlite_identifier_eq(existing, &metadata.column))
                .map(|(_, column)| *column)
            {
                let expected_type = match sql_type {
                    "INTEGER" => "i64",
                    "REAL" => "f64",
                    "BLOB" => "bytes",
                    "NUMERIC" | "TEXT" => "string",
                    _ => unreachable!("SQLite type has a logical mapping"),
                };
                let expected_default = metadata
                    .default_value
                    .as_ref()
                    .map(|value| {
                        let (ExprKind::StrLit(_)
                        | ExprKind::IntLit(_)
                        | ExprKind::UIntLit(_)
                        | ExprKind::FloatLit(_)
                        | ExprKind::DecimalLit(_)
                        | ExprKind::BoolLit(_)) = value.kind()
                        else {
                            unreachable!("model defaults are validated as literals")
                        };
                        sqlite_default(value.kind())
                    })
                    .or_else(|| {
                        (model.timestamps
                            && matches!(metadata.field.as_str(), "createdAt" | "updatedAt"))
                        .then(|| "CURRENT_TIMESTAMP".to_string())
                    });
                if column.logical_type != expected_type
                    || column.nullable != nullable
                    || column.default.as_deref() != expected_default.as_deref()
                {
                    return Err(format!(
                        "model `{name}` changes existing column `{}.{}`; create a manual migration",
                        model.table, metadata.column
                    ));
                }
                continue;
            }
            if !nullable
                && metadata.default_value.is_none()
                && !(model.timestamps
                    && matches!(metadata.field.as_str(), "createdAt" | "updatedAt"))
            {
                return Err(format!(
                    "model `{name}` adds required column `{}.{}` without a default; existing rows would be invalid",
                    model.table, metadata.column
                ));
            }
            if metadata.id || metadata.unique || metadata.foreign_key.is_some() {
                return Err(format!(
                    "model `{name}` adds constrained column `{}.{}`; create a manual migration",
                    model.table, metadata.column
                ));
            }
            let mut definition = format!("{} {sql_type}", quote_identifier(&metadata.column));
            if let Some(value) = &metadata.default_value {
                definition.push_str(" DEFAULT ");
                definition.push_str(&sqlite_default(value.kind()));
            } else if model.timestamps
                && matches!(metadata.field.as_str(), "createdAt" | "updatedAt")
            {
                definition.push_str(" DEFAULT CURRENT_TIMESTAMP");
            }
            if !nullable {
                definition.push_str(" NOT NULL");
            }
            changes.push(format!(
                "ALTER TABLE {} ADD COLUMN {definition};",
                quote_identifier(&model.table)
            ));
        }
        if model.timestamps && !has_timestamp_trigger {
            changes.push(sqlite_timestamps_trigger_sql(model)?);
        }
    }
    if changes.is_empty() {
        return Err("models match the database schema; no migration is needed".to_string());
    }
    if views_dropped {
        changes.extend(view_sql.iter().map(|(_, sql)| {
            let sql = sql.trim_end().trim_end_matches(';').trim_end();
            format!("{sql};")
        }));
    }
    Ok(changes.join("\n\n") + "\n")
}

fn inspect_sqlite_rebuild_metadata(
    database_path: &Path,
) -> Result<
    (
        Vec<String>,
        Vec<(String, String)>,
        BTreeMap<String, Vec<String>>,
        BTreeMap<String, Vec<String>>,
    ),
    String,
> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "could not inspect SQLite dependencies".to_string())?;
    runtime.block_on(async {
        let options = SqliteConnectOptions::new()
            .filename(database_path)
            .read_only(true);
        let mut connection = SqliteConnection::connect_with(&options)
            .await
            .map_err(|_| "could not inspect SQLite dependencies".to_string())?;
        let schema_rows = sqlx::query(
            "SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL AND name NOT LIKE 'sqlite_%' ORDER BY CASE type WHEN 'table' THEN 0 WHEN 'index' THEN 1 WHEN 'view' THEN 2 WHEN 'trigger' THEN 3 ELSE 4 END, name",
        )
        .fetch_all(&mut connection)
        .await
        .map_err(|_| "could not inspect SQLite schema definitions".to_string())?;
        let mut schema_sql = Vec::with_capacity(schema_rows.len());
        for row in schema_rows {
            schema_sql.push(
                row.try_get("sql")
                    .map_err(|_| "could not read SQLite schema definition".to_string())?,
            );
        }
        let views = sqlx::query(
            "SELECT name, sql FROM sqlite_schema WHERE type = 'view' AND sql IS NOT NULL ORDER BY name",
        )
        .fetch_all(&mut connection)
        .await
        .map_err(|_| "could not inspect SQLite view definitions".to_string())?;
        let mut view_sql = Vec::with_capacity(views.len());
        for view in views {
            let name: String = view
                .try_get("name")
                .map_err(|_| "could not read SQLite view name".to_string())?;
            let sql: String = view
                .try_get("sql")
                .map_err(|_| "could not read SQLite view definition".to_string())?;
            view_sql.push((name, sql));
        }
        let mut index_sql_by_table = BTreeMap::<String, Vec<String>>::new();
        let indexes = sqlx::query(
            "SELECT tbl_name, sql FROM sqlite_schema WHERE type = 'index' AND sql IS NOT NULL ORDER BY tbl_name, name",
        )
        .fetch_all(&mut connection)
        .await
        .map_err(|_| "could not inspect SQLite index definitions".to_string())?;
        for index in indexes {
            let table: String = index
                .try_get("tbl_name")
                .map_err(|_| "could not read SQLite index table".to_string())?;
            let sql: String = index
                .try_get("sql")
                .map_err(|_| "could not read SQLite index definition".to_string())?;
            index_sql_by_table.entry(table).or_default().push(sql);
        }
        let mut trigger_sql_by_table = BTreeMap::<String, Vec<String>>::new();
        let triggers = sqlx::query(
            "SELECT tbl_name, sql FROM sqlite_schema WHERE type = 'trigger' AND sql IS NOT NULL ORDER BY tbl_name, name",
        )
        .fetch_all(&mut connection)
        .await
        .map_err(|_| "could not inspect SQLite trigger definitions".to_string())?;
        for trigger in triggers {
            let table: String = trigger
                .try_get("tbl_name")
                .map_err(|_| "could not read SQLite trigger table".to_string())?;
            let sql: String = trigger
                .try_get("sql")
                .map_err(|_| "could not read SQLite trigger definition".to_string())?;
            trigger_sql_by_table.entry(table).or_default().push(sql);
        }
        connection
            .close()
            .await
            .map_err(|_| "could not close SQLite dependency inspection".to_string())?;
        Ok((
            schema_sql,
            view_sql,
            index_sql_by_table,
            trigger_sql_by_table,
        ))
    })
}

fn validate_generated_schema_migration(
    schema_sql: &[String],
    migration_sql: &str,
) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "could not validate SQLite migration dependencies".to_string())?;
    runtime.block_on(async {
        let options = SqliteConnectOptions::new().in_memory(true).foreign_keys(true);
        let mut connection = SqliteConnection::connect_with(&options)
            .await
            .map_err(|_| "could not initialize SQLite migration validation".to_string())?;
        for statement in schema_sql {
            sqlx::raw_sql(sqlx::AssertSqlSafe(statement.clone()))
                .execute(&mut connection)
                .await
                .map_err(|_| "could not reproduce the current SQLite schema for migration validation".to_string())?;
        }
        sqlx::raw_sql(sqlx::AssertSqlSafe(migration_sql.to_string()))
            .execute(&mut connection)
            .await
            .map_err(|_| "generated migration is incompatible with the existing SQLite schema dependencies; revise affected views or triggers, or create a manual migration".to_string())?;
        validate_sqlite_foreign_keys(&mut connection).await?;

        let views = sqlx::query_scalar::<_, String>(
            "SELECT name FROM sqlite_schema WHERE type = 'view' ORDER BY name",
        )
        .fetch_all(&mut connection)
        .await
        .map_err(|_| "could not inspect validated SQLite views".to_string())?;
        for view in views {
            let sql = format!("EXPLAIN SELECT * FROM {} LIMIT 0", quote_identifier(&view));
            sqlx::query(sqlx::AssertSqlSafe(sql))
                .fetch_all(&mut connection)
                .await
                .map_err(|_| format!("generated migration breaks view `{view}`; revise the view or create a manual migration"))?;
        }

        let trigger_tables = sqlx::query_scalar::<_, String>(
            "SELECT DISTINCT tbl_name FROM sqlite_schema WHERE type = 'trigger' ORDER BY tbl_name",
        )
        .fetch_all(&mut connection)
        .await
        .map_err(|_| "could not inspect validated SQLite triggers".to_string())?;
        for table in trigger_tables {
            let columns = sqlx::query(sqlx::AssertSqlSafe(format!(
                "PRAGMA table_info({})",
                quote_identifier(&table)
            )))
                .fetch_all(&mut connection)
                .await
                .map_err(|_| format!("could not inspect trigger target `{table}`"))?;
            let column = columns
                .first()
                .ok_or_else(|| format!("trigger target `{table}` has no columns"))?
                .try_get::<String, _>("name")
                .map_err(|_| format!("could not inspect trigger target `{table}`"))?;
            let target = quote_identifier(&table);
            let column = quote_identifier(&column);
            for event in [
                format!("INSERT INTO {target} DEFAULT VALUES"),
                format!("UPDATE {target} SET {column} = {column} WHERE 0"),
                format!("DELETE FROM {target} WHERE 0"),
            ] {
                sqlx::query(sqlx::AssertSqlSafe(format!("EXPLAIN {event}")))
                    .fetch_all(&mut connection)
                    .await
                    .map_err(|_| format!("generated migration breaks a trigger on `{table}`; revise the trigger or create a manual migration"))?;
            }
        }
        connection
            .close()
            .await
            .map_err(|_| "could not close SQLite migration validation".to_string())
    })
}

async fn validate_sqlite_foreign_keys(connection: &mut SqliteConnection) -> Result<(), String> {
    let tables = sqlx::query_scalar::<_, String>(
        "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )
    .fetch_all(&mut *connection)
    .await
    .map_err(|_| "could not inspect generated SQLite tables for foreign keys".to_string())?;

    for child_table in &tables {
        let foreign_key_rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "PRAGMA foreign_key_list({})",
            quote_identifier(child_table)
        )))
        .fetch_all(&mut *connection)
        .await
        .map_err(|_| format!("could not inspect foreign keys on table `{child_table}`"))?;
        let mut foreign_keys =
            BTreeMap::<i64, (String, BTreeMap<i64, (String, Option<String>)>)>::new();
        for row in foreign_key_rows {
            let id = row
                .try_get::<i64, _>("id")
                .map_err(|_| format!("could not read foreign keys on table `{child_table}`"))?;
            let sequence = row
                .try_get::<i64, _>("seq")
                .map_err(|_| format!("could not read foreign keys on table `{child_table}`"))?;
            let parent_table = row
                .try_get::<String, _>("table")
                .map_err(|_| format!("could not read foreign keys on table `{child_table}`"))?;
            let source_column = row
                .try_get::<String, _>("from")
                .map_err(|_| format!("could not read foreign keys on table `{child_table}`"))?;
            let target_column = row
                .try_get::<Option<String>, _>("to")
                .map_err(|_| format!("could not read foreign keys on table `{child_table}`"))?;
            let entry = foreign_keys
                .entry(id)
                .or_insert_with(|| (parent_table.clone(), BTreeMap::new()));
            entry.1.insert(sequence, (source_column, target_column));
        }

        for (_, (parent_table, columns)) in foreign_keys {
            let Some(actual_parent) = tables
                .iter()
                .find(|table| table.eq_ignore_ascii_case(&parent_table))
            else {
                return Err(format!(
                    "generated foreign key on `{child_table}` references missing table `{parent_table}`"
                ));
            };
            let parent_columns = sqlx::query(sqlx::AssertSqlSafe(format!(
                "PRAGMA table_info({})",
                quote_identifier(actual_parent)
            )))
            .fetch_all(&mut *connection)
            .await
            .map_err(|_| format!("could not inspect foreign-key target `{parent_table}`"))?;
            let mut primary_key = parent_columns
                .iter()
                .filter_map(|column| {
                    let ordinal = column.try_get::<i64, _>("pk").ok()?;
                    (ordinal > 0).then(|| {
                        column
                            .try_get::<String, _>("name")
                            .ok()
                            .map(|name| (ordinal, name))
                    })?
                })
                .collect::<Vec<_>>();
            primary_key.sort_by_key(|(ordinal, _)| *ordinal);
            let target_columns = if columns.values().all(|(_, target)| target.is_none()) {
                primary_key
                    .iter()
                    .map(|(_, column)| column.clone())
                    .collect::<Vec<_>>()
            } else if columns.values().all(|(_, target)| target.is_some()) {
                columns
                    .values()
                    .map(|(_, target)| target.clone().unwrap())
                    .collect::<Vec<_>>()
            } else {
                return Err(format!(
                    "generated foreign key on `{child_table}` mixes implicit and explicit target columns"
                ));
            };
            if target_columns.len() != columns.len() || target_columns.is_empty() {
                return Err(format!(
                    "generated foreign key on `{child_table}` does not match a key on `{parent_table}`"
                ));
            }
            let child_columns = sqlx::query(sqlx::AssertSqlSafe(format!(
                "PRAGMA table_info({})",
                quote_identifier(child_table)
            )))
            .fetch_all(&mut *connection)
            .await
            .map_err(|_| format!("could not inspect foreign-key source `{child_table}`"))?;
            for ((source_column, _), target_column) in columns.values().zip(&target_columns) {
                let source_declared_type = child_columns
                    .iter()
                    .find(|column| {
                        column
                            .try_get::<String, _>("name")
                            .is_ok_and(|name| name.eq_ignore_ascii_case(source_column))
                    })
                    .ok_or_else(|| {
                        format!(
                            "generated foreign key on `{child_table}` references missing source column `{source_column}`"
                        )
                    })?
                    .try_get::<String, _>("type")
                    .map_err(|_| format!("could not inspect foreign-key source `{child_table}.{source_column}`"))?;
                let target_declared_type = parent_columns
                    .iter()
                    .find(|column| {
                        column
                            .try_get::<String, _>("name")
                            .is_ok_and(|name| name.eq_ignore_ascii_case(target_column))
                    })
                    .ok_or_else(|| {
                        format!(
                            "generated foreign key on `{child_table}` references missing column `{parent_table}.{target_column}`"
                        )
                    })?
                    .try_get::<String, _>("type")
                    .map_err(|_| format!("could not inspect foreign-key target `{parent_table}.{target_column}`"))?;
                if sqlite_affinity(&source_declared_type) != sqlite_affinity(&target_declared_type)
                {
                    return Err(format!(
                        "generated foreign key on `{child_table}.{source_column}` has a different SQLite type affinity than `{parent_table}.{target_column}`"
                    ));
                }
            }
            let target_is_primary_key = primary_key.len() == target_columns.len()
                && primary_key
                    .iter()
                    .zip(&target_columns)
                    .all(|((_, primary), target)| primary.eq_ignore_ascii_case(target));
            let target_is_unique = if target_is_primary_key {
                true
            } else {
                let indexes = sqlx::query(sqlx::AssertSqlSafe(format!(
                    "PRAGMA index_list({})",
                    quote_identifier(actual_parent)
                )))
                .fetch_all(&mut *connection)
                .await
                .map_err(|_| format!("could not inspect unique keys on `{parent_table}`"))?;
                let mut found = false;
                for index in indexes {
                    if index.try_get::<i64, _>("unique").unwrap_or_default() == 0
                        || index.try_get::<i64, _>("partial").unwrap_or_default() != 0
                    {
                        continue;
                    }
                    let index_name = index.try_get::<String, _>("name").map_err(|_| {
                        format!("could not inspect unique keys on `{parent_table}`")
                    })?;
                    let index_columns = sqlx::query(sqlx::AssertSqlSafe(format!(
                        "PRAGMA index_info({})",
                        quote_identifier(&index_name)
                    )))
                    .fetch_all(&mut *connection)
                    .await
                    .map_err(|_| format!("could not inspect unique index `{index_name}`"))?
                    .into_iter()
                    .map(|column| column.try_get::<Option<String>, _>("name").unwrap_or(None))
                    .collect::<Option<Vec<_>>>();
                    if index_columns.is_some_and(|index_columns| {
                        index_columns.len() == target_columns.len()
                            && index_columns.iter().zip(&target_columns).all(
                                |(index_column, target_column)| {
                                    index_column.eq_ignore_ascii_case(target_column)
                                },
                            )
                    }) {
                        found = true;
                        break;
                    }
                }
                found
            };
            if !target_is_unique {
                return Err(format!(
                    "generated foreign key on `{child_table}` references `{parent_table}({})`, which is not a primary key or unique key",
                    target_columns.join(", ")
                ));
            }
        }
    }

    sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&mut *connection)
        .await
        .map_err(|_| {
            "generated SQLite schema contains an invalid foreign-key definition".to_string()
        })?;
    Ok(())
}

fn sqlite_affinity(declared_type: &str) -> &'static str {
    let declared_type = declared_type.to_ascii_uppercase();
    if declared_type.contains("INT") {
        "INTEGER"
    } else if declared_type.contains("CHAR")
        || declared_type.contains("CLOB")
        || declared_type.contains("TEXT")
    {
        "TEXT"
    } else if declared_type.contains("BLOB") || declared_type.is_empty() {
        "BLOB"
    } else if declared_type.contains("REAL")
        || declared_type.contains("FLOA")
        || declared_type.contains("DOUB")
    {
        "REAL"
    } else {
        "NUMERIC"
    }
}

pub(super) fn diff_models(
    project_root: &Path,
    snapshot: &tyrus_core::db::DbSchemaSnapshot,
) -> Result<(), String> {
    let entry = project_root.join("src/main.tyr");
    if !entry.is_file() {
        println!("Model schema comparison skipped: `src/main.tyr` was not found.");
        return Ok(());
    }
    let program = tyrus_core::module_loader::load_program_for_db_migrations(&entry)
        .map_err(|error| format!("could not load project models: {error}"))?;
    let model_sql = match generate_model_schema(&program.items) {
        Ok(sql) if !sql.trim().is_empty() => sql,
        Ok(_) => {
            println!("No `@model` declarations were found in the project.");
            return Ok(());
        }
        Err(error) => return Err(error),
    };
    let model_snapshot = inspect_model_sql(&model_sql)?;
    let mut snapshot_at_model_version = snapshot.clone();
    snapshot_at_model_version.schema_version = model_snapshot.schema_version;
    let changes = super::schema_diff(&snapshot_at_model_version, &model_snapshot);
    if changes.is_empty() {
        println!("Model schema matches the database schema snapshot.");
    } else {
        println!("Differences between Models and the database schema snapshot:");
        for change in changes {
            println!("{change}");
        }
        println!("Review the Model or create a migration for the intended schema change.");
    }
    Ok(())
}

fn inspect_model_sql(sql: &str) -> Result<tyrus_core::db::DbSchemaSnapshot, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "could not initialize model schema comparison".to_string())?;
    runtime.block_on(async {
        let options = SqliteConnectOptions::new()
            .in_memory(true)
            .create_if_missing(true);
        let mut connection = SqliteConnection::connect_with(&options)
            .await
            .map_err(|_| "could not initialize an in-memory SQLite schema".to_string())?;
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_string()))
            .execute(&mut connection)
            .await
            .map_err(|_| "could not build the schema declared by project Models".to_string())?;
        super::inspect_connection(&mut connection, "model-schema.sqlite".to_string()).await
    })
}

fn sqlite_timestamps_trigger_name(table: &str) -> String {
    format!(
        "_tyrus_timestamps_{}_updated_at",
        table.to_ascii_lowercase()
    )
}

fn sqlite_timestamps_trigger_sql(
    model: &tyrus_core::ast::DbModelMetadata,
) -> Result<String, String> {
    let updated_column = model
        .fields
        .iter()
        .find(|field| field.field == "updatedAt")
        .map(|field| field.column.as_str())
        .ok_or_else(|| format!("model `{}` has no `updatedAt` field metadata", model.table))?;
    let trigger_name = sqlite_timestamps_trigger_name(&model.table);
    let primary_key = model
        .fields
        .iter()
        .filter(|field| field.id)
        .map(|field| {
            format!(
                "{} = NEW.{}",
                quote_identifier(&field.column),
                quote_identifier(&field.column)
            )
        })
        .collect::<Vec<_>>();
    if primary_key.is_empty() {
        return Err(format!(
            "model `{}` uses `@timestamps` without an `@id` field",
            model.table
        ));
    }
    Ok(format!(
        "CREATE TRIGGER {} AFTER UPDATE ON {}\nFOR EACH ROW WHEN NEW.{} = OLD.{} AND CURRENT_TIMESTAMP <> OLD.{}\nBEGIN\n    UPDATE {} SET {} = CURRENT_TIMESTAMP WHERE {};\nEND;",
        quote_identifier(&trigger_name),
        quote_identifier(&model.table),
        quote_identifier(updated_column),
        quote_identifier(updated_column),
        quote_identifier(updated_column),
        quote_identifier(&model.table),
        quote_identifier(updated_column),
        primary_key.join(" AND ")
    ))
}

fn sqlite_type(ty: &tyrus_core::ast::Type) -> Option<&'static str> {
    use tyrus_core::ast::Type;
    Some(match ty {
        Type::I8
        | Type::I16
        | Type::I32
        | Type::I64
        | Type::Isize
        | Type::U8
        | Type::U16
        | Type::U32
        | Type::Bool => "INTEGER",
        Type::F32 | Type::F64 | Type::F128 => "REAL",
        Type::Decimal => "NUMERIC",
        Type::Str | Type::Char => "TEXT",
        Type::Named(name) if name == "Instant" => "TEXT",
        Type::Array(element) if **element == Type::U8 => "BLOB",
        _ => return None,
    })
}

fn validate_model_column_names(
    model_name: &str,
    model: &tyrus_core::ast::DbModelMetadata,
) -> Result<(), String> {
    let mut columns = Vec::new();
    for field in &model.fields {
        if columns
            .iter()
            .any(|column: &&str| sqlite_identifier_eq(column, &field.column))
        {
            return Err(format!(
                "model `{model_name}` maps multiple fields to column `{}`",
                field.column
            ));
        }
        columns.push(field.column.as_str());
    }
    Ok(())
}

fn quote_identifier(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

fn sqlite_identifier_eq(left: &str, right: &str) -> bool {
    left.eq_ignore_ascii_case(right)
}

fn sqlite_identifier_list_eq(left: &[String], right: &[String]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(left, right)| sqlite_identifier_eq(left, right))
}

fn sqlite_unique_keys_eq(left: &[Vec<String>], right: &[Vec<String>]) -> bool {
    left.len() == right.len()
        && left.iter().all(|key| {
            right.iter().any(|candidate| {
                key.len() == candidate.len()
                    && key.iter().all(|column| {
                        candidate
                            .iter()
                            .any(|candidate| sqlite_identifier_eq(column, candidate))
                    })
            })
        })
}

fn lookup_sqlite_identifier<'a>(
    entries: &'a BTreeMap<String, Vec<String>>,
    identifier: &str,
) -> Option<&'a Vec<String>> {
    entries
        .iter()
        .find(|(name, _)| sqlite_identifier_eq(name, identifier))
        .map(|(_, value)| value)
}

fn trigger_references_removed_column(trigger_sql: &str, removed_columns: &[&str]) -> bool {
    let single_line = trigger_sql.replace(';', " ");
    let Ok(tokens) = tyrus_core::db::tokenize_sql(&single_line) else {
        return true;
    };
    let matches_removed = |name: &str| {
        removed_columns
            .iter()
            .any(|column| column.eq_ignore_ascii_case(name))
    };
    if tokens.windows(3).any(|window| {
        matches!(window[0].kind, tyrus_core::db::SqlTokenKind::Word)
            && (window[0].text.eq_ignore_ascii_case("OLD")
                || window[0].text.eq_ignore_ascii_case("NEW"))
            && window[1].kind == tyrus_core::db::SqlTokenKind::Dot
            && window[2].kind == tyrus_core::db::SqlTokenKind::Word
            && matches_removed(&window[2].text)
    }) {
        return true;
    }
    for index in 0..tokens.len().saturating_sub(2) {
        if !tokens[index].text.eq_ignore_ascii_case("UPDATE")
            || !tokens[index + 1].text.eq_ignore_ascii_case("OF")
        {
            continue;
        }
        for token in &tokens[index + 2..] {
            if token.text.eq_ignore_ascii_case("ON") {
                break;
            }
            if token.kind == tyrus_core::db::SqlTokenKind::Word && matches_removed(&token.text) {
                return true;
            }
        }
    }
    false
}

fn sqlite_default(kind: &tyrus_core::ast::ExprKind) -> String {
    use tyrus_core::ast::ExprKind;
    match kind {
        ExprKind::StrLit(value) => format!("'{}'", value.replace('\'', "''")),
        ExprKind::IntLit(value) => value.to_string(),
        ExprKind::UIntLit(value) => value.to_string(),
        ExprKind::FloatLit(value) => value.text().to_string(),
        ExprKind::DecimalLit(value) => value.text().to_string(),
        ExprKind::BoolLit(value) => if *value { "1" } else { "0" }.to_string(),
        _ => unreachable!("model defaults are validated as literals"),
    }
}

#[cfg(test)]
mod model_migration_tests {
    use super::{NEXT_ARTIFACT_TEMP, generate_model_schema, write_new_file_atomically};
    use std::sync::atomic::Ordering;

    fn parse_items(source: &str) -> Vec<tyrus_core::ast::Item> {
        tyrus_core::parser::Parser::from_source(source)
            .expect("source should lex")
            .parse_program()
            .expect("source should parse")
            .items
    }

    #[test]
    fn generates_sqlite_tables_from_model_metadata() {
        let items = parse_items(
            r#"@model("users")
export interface User {
    @id
    id: i64;
    @unique
    email: string;
    @default("Anonymous")
    displayName: string;
    @foreignKey("teams", "id")
    teamId: i64?;
}"#,
        );
        let sql = generate_model_schema(&items).expect("model schema should generate");
        assert!(sql.contains("CREATE TABLE \"users\""));
        assert!(sql.contains("\"id\" INTEGER NOT NULL"));
        assert!(sql.contains("PRIMARY KEY (\"id\")"));
        assert!(sql.contains("\"email\" TEXT UNIQUE NOT NULL"));
        assert!(sql.contains("\"displayName\" TEXT DEFAULT 'Anonymous' NOT NULL"));
        assert!(sql.contains("FOREIGN KEY (\"teamId\") REFERENCES \"teams\" (\"id\")"));
    }

    #[test]
    fn generates_blob_columns_for_byte_arrays() {
        let items = parse_items(
            r#"@model("assets")
export interface Asset {
    @id
    id: i64;
    payload: u8[];
}"#,
        );
        let sql = generate_model_schema(&items).expect("model schema should generate");
        assert!(sql.contains("\"payload\" BLOB NOT NULL"));
    }

    #[test]
    fn rejects_empty_and_duplicate_model_tables() {
        let empty = parse_items("@model(\"empty\") export interface Empty {}");
        assert!(
            generate_model_schema(&empty)
                .unwrap_err()
                .contains("no fields")
        );
        let duplicate = parse_items(
            "@model(\"same\") interface First { @id id: i64; } @model(\"same\") interface Second { @id id: i64; }",
        );
        assert!(
            generate_model_schema(&duplicate)
                .unwrap_err()
                .contains("multiple models")
        );
    }

    #[test]
    fn rejects_integer_types_that_exceed_sqlite_integer_range() {
        let items = parse_items("@model(\"counters\") interface Counter { value: u64; }");
        assert!(
            generate_model_schema(&items)
                .unwrap_err()
                .contains("cannot be represented")
        );
    }

    #[test]
    fn generated_files_are_published_atomically_without_overwriting() {
        let root = std::env::temp_dir().join(format!(
            "tyrus-db-atomic-write-{}-{}",
            std::process::id(),
            NEXT_ARTIFACT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&root).expect("temporary test directory should be created");
        let path = root.join("0001_initial.sql");

        write_new_file_atomically(&path, b"CREATE TABLE users (id INTEGER);", "migration")
            .expect("migration file should be published");
        assert_eq!(
            std::fs::read(&path).expect("published file should be readable"),
            b"CREATE TABLE users (id INTEGER);"
        );
        assert!(write_new_file_atomically(&path, b"replacement", "migration").is_err());
        assert_eq!(
            std::fs::read(&path).expect("existing file should remain readable"),
            b"CREATE TABLE users (id INTEGER);"
        );
        assert_eq!(
            std::fs::read_dir(&root)
                .expect("temporary test directory should be readable")
                .count(),
            1,
            "temporary files should be removed after publication"
        );
        std::fs::remove_dir_all(root).expect("temporary test directory should be removed");
    }
}

pub(super) fn run_seed(project_root: &Path, args: &[String]) -> Result<(), String> {
    match args {
        [command, name] if command == "create" => create_seed(project_root, name),
        [command] if command == "status" => run_seed_async(project_root, false, None),
        [command, name] if command == "status" => run_seed_async(project_root, false, Some(name)),
        [command] if command == "apply" => run_seed_async(project_root, true, None),
        [command, name] if command == "apply" => run_seed_async(project_root, true, Some(name)),
        _ => Err("usage: tyrus db seed <create <name>|status [name]|apply [name]>".to_string()),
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

fn seed_dir(project_root: &Path) -> Result<PathBuf, String> {
    let root = project_root
        .canonicalize()
        .map_err(|_| "could not resolve the project root".to_string())?;
    let db_dir = root.join("db");
    let dir = db_dir.join("seeds");
    for path in [&db_dir, &dir] {
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err("could not inspect the seeds directory".to_string()),
        };
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            return Err(
                "seeds directory must be a regular directory inside the project".to_string(),
            );
        }
    }
    Ok(dir)
}

fn create(project_root: &Path, name: &str) -> Result<(), String> {
    let config = load_database_config(project_root)?;
    if config.backend == tyrus_core::db::DatabaseBackend::Mongodb {
        return Err(
            "SQL migration files are available only for SQLite, PostgreSQL, and MySQL".to_string(),
        );
    }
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
    let header = match config.backend {
        tyrus_core::db::DatabaseBackend::Sqlite => "-- Write SQLite schema changes here.\n",
        tyrus_core::db::DatabaseBackend::Postgresql => "-- Write PostgreSQL schema changes here.\n",
        tyrus_core::db::DatabaseBackend::Mysql => "-- Write MySQL schema changes here.\n",
        tyrus_core::db::DatabaseBackend::Mongodb => unreachable!(),
    };
    write_new_file_atomically(&path, header.as_bytes(), "migration")?;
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

fn create_seed(project_root: &Path, name: &str) -> Result<(), String> {
    let config = load_database_config(project_root)?;
    if config.backend == tyrus_core::db::DatabaseBackend::Mongodb {
        return Err("seeds are not available for MongoDB".to_string());
    }
    validate_name(name)?;
    let dir = seed_dir(project_root)?;
    fs::create_dir_all(&dir).map_err(|_| "could not create seeds directory".to_string())?;
    let path = dir.join(format!("{name}.sql"));
    let header = match config.backend {
        tyrus_core::db::DatabaseBackend::Sqlite => {
            "-- Write idempotent SQLite seed statements here.\n"
        }
        tyrus_core::db::DatabaseBackend::Postgresql => {
            "-- Write idempotent PostgreSQL seed statements here.\n"
        }
        tyrus_core::db::DatabaseBackend::Mysql => {
            "-- Write idempotent MySQL seed statements here.\n"
        }
        tyrus_core::db::DatabaseBackend::Mongodb => unreachable!(),
    };
    write_new_file_atomically(&path, header.as_bytes(), "seed")?;
    println!("Created seed: {}", path.display());
    Ok(())
}

fn write_new_file_atomically(path: &Path, contents: &[u8], kind: &str) -> Result<(), String> {
    use std::io::Write;

    let parent = path
        .parent()
        .ok_or_else(|| format!("could not resolve {kind} directory"))?;
    let file_name = path
        .file_name()
        .ok_or_else(|| format!("could not resolve {kind} file name"))?
        .to_string_lossy();
    let mut temp_path = None;
    let mut temp_file = None;
    for _ in 0..16 {
        let sequence = NEXT_ARTIFACT_TEMP.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(
            ".{file_name}.{}.{}.tmp",
            std::process::id(),
            sequence
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                temp_path = Some(candidate);
                temp_file = Some(file);
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(format!("could not create temporary {kind} file")),
        }
    }
    let temp_path = temp_path.ok_or_else(|| format!("could not reserve temporary {kind} file"))?;
    let mut temp_file = temp_file.expect("temporary path and file are set together");
    let write_result = temp_file
        .write_all(contents)
        .and_then(|()| temp_file.sync_all());
    drop(temp_file);
    let result = write_result
        .map_err(|_| format!("could not write {kind} file"))
        .and_then(|()| {
            fs::hard_link(&temp_path, path).map_err(|_| format!("could not create {kind} file"))
        });
    let _ = fs::remove_file(temp_path);
    result
}

pub(super) fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        || !name
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase())
    {
        return Err("name must start with a lowercase letter and contain only lowercase letters, digits, or underscores".to_string());
    }
    Ok(())
}

fn load_seeds(dir: &Path) -> Result<Vec<Seed>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut seeds = BTreeMap::new();
    for entry in fs::read_dir(dir).map_err(|_| "could not read seeds directory".to_string())? {
        let entry = entry.map_err(|_| "could not read seed entry".to_string())?;
        let path = entry.path();
        let file_name = entry.file_name();
        let Some(file_name) = file_name.to_str() else {
            return Err("seed file name must be UTF-8".to_string());
        };
        if !file_name.ends_with(".sql") {
            continue;
        }
        let name = file_name.strip_suffix(".sql").unwrap_or_default();
        validate_name(name).map_err(|_| format!("invalid seed file name `{file_name}`"))?;
        let metadata =
            fs::symlink_metadata(&path).map_err(|_| "could not inspect seed file".to_string())?;
        if !metadata.is_file()
            || metadata.file_type().is_symlink()
            || metadata.len() > MAX_MIGRATION_BYTES
        {
            return Err(format!(
                "seed `{file_name}` must be a regular SQL file no larger than 4 MiB"
            ));
        }
        let sql = fs::read_to_string(path)
            .map_err(|_| format!("could not read seed `{file_name}` as UTF-8"))?;
        let checksum = Sha256::digest(sql.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        seeds.insert(
            name.to_string(),
            Seed {
                name: name.to_string(),
                sql,
                checksum,
            },
        );
    }
    Ok(seeds.into_values().collect())
}

fn run_seed_async(
    project_root: &Path,
    apply: bool,
    selected_seed: Option<&str>,
) -> Result<(), String> {
    if let Some(name) = selected_seed {
        validate_name(name)?;
    }
    let database_config = load_database_config(project_root)?;
    match database_config.backend {
        tyrus_core::db::DatabaseBackend::Postgresql | tyrus_core::db::DatabaseBackend::Mysql => {
            return run_server_seed_async(project_root, database_config, apply, selected_seed);
        }
        tyrus_core::db::DatabaseBackend::Mongodb => {
            return Err("seeds are not available for MongoDB".to_string());
        }
        tyrus_core::db::DatabaseBackend::Sqlite => {}
    }
    let (config, database_path, _) = resolve_config(project_root)?;
    if database_path == Path::new(":memory:") {
        return Err("seeds require a persistent SQLite database".to_string());
    }
    let seeds = load_seeds(&seed_dir(project_root)?)?;
    let migrations = load_migrations(&migration_dir(project_root)?)?;
    validate_selected_seed(&seeds, selected_seed)?;
    if apply && seeds.is_empty() {
        return Err("no seeds found in db/seeds".to_string());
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
        .map_err(|_| "could not initialize SQLite seeds".to_string())?;
    runtime.block_on(async move {
        if apply {
            apply_seeds(&database_path, &seeds, &migrations, selected_seed).await
        } else {
            seed_status(&database_path, &seeds, selected_seed).await
        }
    })
}

fn run_server_seed_async(
    project_root: &Path,
    database_config: tyrus_core::db::DatabaseConfig,
    apply: bool,
    selected_seed: Option<&str>,
) -> Result<(), String> {
    let backend = match database_config.backend {
        tyrus_core::db::DatabaseBackend::Postgresql => ServerMigrationBackend::Postgresql,
        tyrus_core::db::DatabaseBackend::Mysql => ServerMigrationBackend::Mysql,
        _ => unreachable!(),
    };
    let seeds = load_seeds(&seed_dir(project_root)?)?;
    validate_selected_seed(&seeds, selected_seed)?;
    let migrations = load_migrations(&migration_dir(project_root)?)?;
    if apply && seeds.is_empty() {
        return Err("no seeds found in db/seeds".to_string());
    }
    let connection_string =
        zeroize::Zeroizing::new(server_connection_string(project_root, &database_config)?);
    let runtime_target: serde_json::Value =
        serde_json::from_str(&database_config.runtime_target(project_root)?)
            .map_err(|_| "could not resolve server database settings".to_string())?;
    let ca_file = runtime_target
        .get("tls")
        .and_then(|tls| tls.get("caFile"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let cert_file = runtime_target
        .get("tls")
        .and_then(|tls| tls.get("certFile"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let key_file = runtime_target
        .get("tls")
        .and_then(|tls| tls.get("keyFile"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    for (label, path) in [
        ("CA", ca_file.as_deref()),
        ("client certificate", cert_file.as_deref()),
        ("client key", key_file.as_deref()),
    ] {
        if let Some(path) = path {
            if !fs::metadata(path).is_ok_and(|metadata| metadata.is_file()) {
                return Err(format!(
                    "configured database {label} path is not a readable file"
                ));
            }
        }
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "could not initialize server database seeds".to_string())?;
    runtime.block_on(async move {
        let pool = open_server_migration_pool(
            backend,
            &connection_string,
            database_config.pool.as_ref(),
            ca_file.as_deref(),
            cert_file.as_deref(),
            key_file.as_deref(),
        )
        .await?;
        let result = if apply {
            apply_server_seeds(&pool, backend, &seeds, &migrations, selected_seed).await
        } else {
            server_seed_status(&pool, backend, &seeds, selected_seed).await
        };
        pool.close().await;
        result
    })
}

fn validate_selected_seed(seeds: &[Seed], selected_seed: Option<&str>) -> Result<(), String> {
    if let Some(name) = selected_seed {
        if !seeds.iter().any(|seed| seed.name == name) {
            return Err(format!("seed `{name}` was not found in db/seeds"));
        }
    }
    Ok(())
}

async fn seed_history(
    connection: &mut SqliteConnection,
) -> Result<BTreeMap<String, String>, String> {
    let exists: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_schema WHERE type = 'table' AND name = ?")
            .bind(SEED_HISTORY_TABLE)
            .fetch_one(&mut *connection)
            .await
            .map_err(|_| "could not inspect seed history".to_string())?;
    if exists == 0 {
        return Ok(BTreeMap::new());
    }
    let rows = sqlx::query("SELECT name, checksum FROM _tyrus_seeds ORDER BY name")
        .fetch_all(&mut *connection)
        .await
        .map_err(|_| "could not read seed history".to_string())?;
    let mut applied = BTreeMap::new();
    for row in rows {
        let name: String = row
            .try_get("name")
            .map_err(|_| "invalid seed history name".to_string())?;
        let checksum: String = row
            .try_get("checksum")
            .map_err(|_| "invalid seed history checksum".to_string())?;
        applied.insert(name, checksum);
    }
    Ok(applied)
}

fn verify_seed_history(seeds: &[Seed], applied: &BTreeMap<String, String>) -> Result<(), String> {
    let known = seeds
        .iter()
        .map(|seed| seed.name.as_str())
        .collect::<BTreeSet<_>>();
    for name in applied.keys() {
        if !known.contains(name.as_str()) {
            return Err(format!("applied seed `{name}` is missing from db/seeds"));
        }
    }
    for seed in seeds {
        if applied
            .get(&seed.name)
            .is_some_and(|checksum| checksum != &seed.checksum)
        {
            return Err(format!(
                "applied seed `{}` has changed; restore the original file and add a new seed",
                seed.name
            ));
        }
    }
    Ok(())
}

async fn seed_status(
    path: &Path,
    seeds: &[Seed],
    selected_seed: Option<&str>,
) -> Result<(), String> {
    let applied = if path.exists() {
        let mut connection = SqliteConnection::connect_with(&connect_options(path, false))
            .await
            .map_err(|_| "could not open SQLite database in read-only mode".to_string())?;
        seed_history(&mut connection).await?
    } else {
        BTreeMap::new()
    };
    verify_seed_history(seeds, &applied)?;
    let displayed = seeds
        .iter()
        .filter(|seed| selected_seed.is_none_or(|name| seed.name == name))
        .collect::<Vec<_>>();
    for seed in &displayed {
        let state = if applied.contains_key(&seed.name) {
            "applied"
        } else {
            "pending"
        };
        println!("{state}: {}", seed.name);
    }
    let displayed_applied = displayed
        .iter()
        .filter(|seed| applied.contains_key(&seed.name))
        .count();
    println!(
        "{} applied, {} pending",
        displayed_applied,
        displayed.len() - displayed_applied
    );
    Ok(())
}

async fn apply_seeds(
    path: &Path,
    seeds: &[Seed],
    migrations: &[Migration],
    selected_seed: Option<&str>,
) -> Result<(), String> {
    let mut connection = SqliteConnection::connect_with(&connect_options(path, true))
        .await
        .map_err(|_| "could not open SQLite database for seeds".to_string())?;
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut connection)
        .await
        .map_err(|_| "could not acquire SQLite seed lock".to_string())?;
    let result = apply_seeds_locked(&mut connection, seeds, migrations, selected_seed).await;
    match result {
        Ok(applied) => {
            sqlx::query("COMMIT")
                .execute(&mut connection)
                .await
                .map_err(|_| "could not commit SQLite seeds".to_string())?;
            for name in &applied {
                println!("applied: {name}");
            }
            println!("{} seed(s) applied", applied.len());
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

async fn apply_seeds_locked(
    connection: &mut SqliteConnection,
    seeds: &[Seed],
    migrations: &[Migration],
    selected_seed: Option<&str>,
) -> Result<Vec<String>, String> {
    if !migrations.is_empty() {
        let applied_migrations = history(connection).await?;
        verify_history(migrations, &applied_migrations)?;
        if applied_migrations.len() != migrations.len() {
            return Err("apply all pending migrations before applying seeds".to_string());
        }
    }
    sqlx::query("CREATE TABLE IF NOT EXISTS _tyrus_seeds (name TEXT PRIMARY KEY, checksum TEXT NOT NULL, applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP)")
        .execute(&mut *connection).await
        .map_err(|_| "could not create SQLite seed history".to_string())?;
    let applied = seed_history(connection).await?;
    verify_seed_history(seeds, &applied)?;
    let mut completed = Vec::new();
    for seed in seeds
        .iter()
        .filter(|seed| selected_seed.is_none_or(|name| seed.name == name))
    {
        if applied.contains_key(&seed.name) {
            continue;
        }
        let has_statement = validate_migration_sql(&seed.sql, None)
            .map_err(|detail| format!("seed `{}`: {detail}", seed.name))?;
        if !has_statement {
            return Err(format!("seed `{}` contains no SQL statement", seed.name));
        }
        sqlx::raw_sql(sqlx::AssertSqlSafe(seed.sql.clone()))
            .execute(&mut *connection)
            .await
            .map_err(|_| {
                format!(
                    "seed `{}` failed; all pending seeds will be rolled back",
                    seed.name
                )
            })?;
        sqlx::query("INSERT INTO _tyrus_seeds (name, checksum) VALUES (?, ?)")
            .bind(&seed.name)
            .bind(&seed.checksum)
            .execute(&mut *connection)
            .await
            .map_err(|_| "could not record seed history".to_string())?;
        completed.push(seed.name.clone());
    }
    Ok(completed)
}

async fn server_seed_status(
    pool: &Pool<Any>,
    backend: ServerMigrationBackend,
    seeds: &[Seed],
    selected_seed: Option<&str>,
) -> Result<(), String> {
    let exists_sql = match backend {
        ServerMigrationBackend::Postgresql => {
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = current_schema() AND table_name = '_tyrus_seeds'"
        }
        ServerMigrationBackend::Mysql => {
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = database() AND table_name = '_tyrus_seeds'"
        }
    };
    let exists: i64 = sqlx::query_scalar(exists_sql)
        .fetch_one(pool)
        .await
        .map_err(|_| "could not inspect server seed history".to_string())?;
    let applied = if exists == 0 {
        BTreeMap::new()
    } else {
        server_seed_history(pool).await?
    };
    let checksums = applied
        .iter()
        .map(|(name, (checksum, _))| (name.clone(), checksum.clone()))
        .collect::<BTreeMap<_, _>>();
    verify_seed_history(seeds, &checksums)?;
    let displayed = seeds
        .iter()
        .filter(|seed| selected_seed.is_none_or(|name| seed.name == name))
        .collect::<Vec<_>>();
    for seed in &displayed {
        let state = if applied.contains_key(&seed.name) {
            "applied"
        } else {
            "pending"
        };
        println!("{state}: {}", seed.name);
    }
    println!(
        "{} applied, {} pending",
        displayed
            .iter()
            .filter(|seed| applied.contains_key(&seed.name))
            .count(),
        displayed
            .iter()
            .filter(|seed| !applied.contains_key(&seed.name))
            .count()
    );
    Ok(())
}

async fn server_seed_history(
    pool: &Pool<Any>,
) -> Result<BTreeMap<String, (String, String)>, String> {
    let rows = sqlx::query("SELECT name, checksum, state FROM _tyrus_seeds ORDER BY name")
        .fetch_all(pool)
        .await
        .map_err(|_| "could not read server seed history".to_string())?;
    let mut applied = BTreeMap::new();
    for row in rows {
        let name: String = row
            .try_get("name")
            .map_err(|_| "invalid server seed history".to_string())?;
        let checksum: String = row
            .try_get("checksum")
            .map_err(|_| "invalid server seed history".to_string())?;
        let state: String = row
            .try_get("state")
            .map_err(|_| "invalid server seed history".to_string())?;
        if state != "applied" {
            return Err(format!(
                "seed `{name}` is in an incomplete state; inspect the database and seed file before retrying"
            ));
        }
        if applied.insert(name, (checksum, state)).is_some() {
            return Err("server seed history contains duplicate names".to_string());
        }
    }
    Ok(applied)
}

async fn apply_server_seeds(
    pool: &Pool<Any>,
    backend: ServerMigrationBackend,
    seeds: &[Seed],
    migrations: &[Migration],
    selected_seed: Option<&str>,
) -> Result<(), String> {
    match backend {
        ServerMigrationBackend::Postgresql => {
            let mut transaction = pool
                .begin()
                .await
                .map_err(|_| "could not begin PostgreSQL seed transaction".to_string())?;
            sqlx::query("SELECT pg_advisory_xact_lock(6172137290162)")
                .execute(&mut *transaction)
                .await
                .map_err(|_| "could not acquire PostgreSQL seed lock".to_string())?;
            let result = apply_server_seeds_locked(
                &mut *transaction,
                backend,
                seeds,
                migrations,
                selected_seed,
                true,
            )
            .await;
            match result {
                Ok(completed) => {
                    transaction
                        .commit()
                        .await
                        .map_err(|_| "could not commit PostgreSQL seeds".to_string())?;
                    report_seeds_applied(&completed);
                    Ok(())
                }
                Err(error) => {
                    transaction
                        .rollback()
                        .await
                        .map_err(|_| format!("{error}; PostgreSQL seed rollback failed"))?;
                    Err(error)
                }
            }
        }
        ServerMigrationBackend::Mysql => {
            let mut connection = pool
                .acquire()
                .await
                .map_err(|_| "could not acquire MySQL seed connection".to_string())?;
            let lock: Option<i64> = sqlx::query_scalar("SELECT GET_LOCK('_tyrus_seeds', 10)")
                .fetch_one(&mut *connection)
                .await
                .map_err(|_| "could not acquire MySQL seed lock".to_string())?;
            if lock != Some(1) {
                return Err("could not acquire MySQL seed lock".to_string());
            }
            let result = apply_server_seeds_locked(
                &mut connection,
                backend,
                seeds,
                migrations,
                selected_seed,
                false,
            )
            .await;
            let unlock =
                sqlx::query_scalar::<_, Option<i64>>("SELECT RELEASE_LOCK('_tyrus_seeds')")
                    .fetch_one(&mut *connection)
                    .await;
            if !matches!(unlock, Ok(Some(1))) {
                let _ = connection.close().await;
                return Err("could not release MySQL seed lock".to_string());
            }
            let completed = result?;
            report_seeds_applied(&completed);
            Ok(())
        }
    }
}

fn report_seeds_applied(completed: &[String]) {
    for name in completed {
        println!("applied: {name}");
    }
    println!("{} seed(s) applied", completed.len());
}

async fn apply_server_seeds_locked(
    connection: &mut sqlx::AnyConnection,
    backend: ServerMigrationBackend,
    seeds: &[Seed],
    migrations: &[Migration],
    selected_seed: Option<&str>,
    transactional: bool,
) -> Result<Vec<String>, String> {
    verify_server_migrations_applied(connection, backend, migrations).await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS _tyrus_seeds (name VARCHAR(255) PRIMARY KEY, checksum CHAR(64) NOT NULL, state VARCHAR(16) NOT NULL DEFAULT 'applied', applied_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP)")
        .execute(&mut *connection)
        .await
        .map_err(|_| "could not create server seed history".to_string())?;
    let rows = sqlx::query("SELECT name, checksum, state FROM _tyrus_seeds ORDER BY name")
        .fetch_all(&mut *connection)
        .await
        .map_err(|_| "could not read server seed history".to_string())?;
    let mut applied = BTreeMap::new();
    for row in rows {
        let name: String = row
            .try_get("name")
            .map_err(|_| "invalid server seed history".to_string())?;
        let checksum: String = row
            .try_get("checksum")
            .map_err(|_| "invalid server seed history".to_string())?;
        let state: String = row
            .try_get("state")
            .map_err(|_| "invalid server seed history".to_string())?;
        if state != "applied" {
            return Err(format!(
                "seed `{name}` is in an incomplete state; inspect the database and seed file before retrying"
            ));
        }
        if applied.insert(name, checksum).is_some() {
            return Err("server seed history contains duplicate names".to_string());
        }
    }
    verify_seed_history(seeds, &applied)?;
    let mut completed = Vec::new();
    for seed in seeds
        .iter()
        .filter(|seed| selected_seed.is_none_or(|name| seed.name == name))
    {
        if applied.contains_key(&seed.name) {
            continue;
        }
        let has_statement = validate_migration_sql(&seed.sql, Some(backend))
            .map_err(|detail| format!("seed `{}`: {detail}", seed.name))?;
        if !has_statement {
            return Err(format!("seed `{}` contains no SQL statement", seed.name));
        }
        let (insert_sql, update_sql) = match backend {
            ServerMigrationBackend::Postgresql => (
                "INSERT INTO _tyrus_seeds (name, checksum, state) VALUES ($1, $2, 'started')",
                "UPDATE _tyrus_seeds SET state = 'applied', applied_at = CURRENT_TIMESTAMP WHERE name = $1 AND checksum = $2",
            ),
            ServerMigrationBackend::Mysql => (
                "INSERT INTO _tyrus_seeds (name, checksum, state) VALUES (?, ?, 'started')",
                "UPDATE _tyrus_seeds SET state = 'applied', applied_at = CURRENT_TIMESTAMP WHERE name = ? AND checksum = ?",
            ),
        };
        sqlx::query(insert_sql)
            .bind(&seed.name)
            .bind(&seed.checksum)
            .execute(&mut *connection)
            .await
            .map_err(|_| "could not reserve server seed history".to_string())?;
        sqlx::raw_sql(sqlx::AssertSqlSafe(seed.sql.clone()))
            .execute(&mut *connection)
            .await
            .map_err(|_| {
                if transactional {
                    format!("seed `{}` failed; the PostgreSQL batch will be rolled back", seed.name)
                } else {
                    format!("seed `{}` failed and may have partially changed MySQL; inspect it before retrying", seed.name)
                }
            })?;
        sqlx::query(update_sql)
            .bind(&seed.name)
            .bind(&seed.checksum)
            .execute(&mut *connection)
            .await
            .map_err(|_| "could not finalize server seed history".to_string())?;
        completed.push(seed.name.clone());
    }
    Ok(completed)
}

async fn verify_server_migrations_applied(
    connection: &mut sqlx::AnyConnection,
    backend: ServerMigrationBackend,
    migrations: &[Migration],
) -> Result<(), String> {
    if migrations.is_empty() {
        return Ok(());
    }
    let exists_sql = match backend {
        ServerMigrationBackend::Postgresql => {
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = current_schema() AND table_name = '_tyrus_migrations'"
        }
        ServerMigrationBackend::Mysql => {
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = database() AND table_name = '_tyrus_migrations'"
        }
    };
    let exists: i64 = sqlx::query_scalar(exists_sql)
        .fetch_one(&mut *connection)
        .await
        .map_err(|_| "could not inspect server migration history before seeds".to_string())?;
    if exists == 0 {
        return Err("apply all pending migrations before applying seeds".to_string());
    }
    let applied = server_history_for_executor(connection).await?;
    verify_history(migrations, &applied)?;
    if applied.len() != migrations.len() {
        return Err("apply all pending migrations before applying seeds".to_string());
    }
    Ok(())
}

fn validate_migration_sql(
    sql: &str,
    backend: Option<ServerMigrationBackend>,
) -> Result<bool, String> {
    let bytes = sql.as_bytes();
    let mut index = 0;
    let mut has_statement = false;
    let mut statement_start = true;
    let mut create_prefix = 0;
    let mut in_trigger = false;
    while index < bytes.len() {
        match bytes[index] {
            b'$' if backend == Some(ServerMigrationBackend::Postgresql) => {
                if let Some(delimiter_end) = postgres_dollar_delimiter_end(bytes, index) {
                    let delimiter = &bytes[index..delimiter_end];
                    let body_start = delimiter_end;
                    let body_end = bytes[body_start..]
                        .windows(delimiter.len())
                        .position(|window| window == delimiter)
                        .map(|offset| body_start + offset)
                        .ok_or_else(|| {
                            "unterminated PostgreSQL dollar-quoted SQL text".to_string()
                        })?;
                    index = body_end + delimiter.len();
                    has_statement = true;
                    statement_start = false;
                    create_prefix = 0;
                } else {
                    has_statement = true;
                    statement_start = false;
                    create_prefix = 0;
                    index += 1;
                }
            }
            b'\'' | b'"' | b'`' => {
                let quote = bytes[index];
                let escaped_string = backend == Some(ServerMigrationBackend::Postgresql)
                    && quote == b'\''
                    && index > 0
                    && matches!(bytes[index - 1], b'e' | b'E')
                    && (index < 2
                        || !(bytes[index - 2].is_ascii_alphanumeric()
                            || matches!(bytes[index - 2], b'_' | b'$')));
                index += 1;
                let mut closed = false;
                while index < bytes.len() {
                    if escaped_string && bytes[index] == b'\\' {
                        index = (index + 2).min(bytes.len());
                    } else if bytes[index] == quote {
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
            b'#' if backend == Some(ServerMigrationBackend::Mysql) => {
                index += 1;
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            b'/' if bytes.get(index + 1) == Some(&b'*') => {
                index += 2;
                if backend == Some(ServerMigrationBackend::Postgresql) {
                    let mut depth = 1usize;
                    while index + 1 < bytes.len() && depth > 0 {
                        if bytes[index] == b'/' && bytes[index + 1] == b'*' {
                            depth += 1;
                            index += 2;
                        } else if bytes[index] == b'*' && bytes[index + 1] == b'/' {
                            depth -= 1;
                            index += 2;
                        } else {
                            index += 1;
                        }
                    }
                    if depth != 0 {
                        return Err("unterminated SQL comment".to_string());
                    }
                } else {
                    while index + 1 < bytes.len()
                        && !(bytes[index] == b'*' && bytes[index + 1] == b'/')
                    {
                        index += 1;
                    }
                    if index + 1 >= bytes.len() {
                        return Err("unterminated SQL comment".to_string());
                    }
                    index += 2;
                }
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
    Ok(has_statement)
}

fn postgres_dollar_delimiter_end(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes.get(start) != Some(&b'$') {
        return None;
    }
    let mut index = start + 1;
    if bytes.get(index) != Some(&b'$') {
        if !bytes
            .get(index)
            .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
        {
            return None;
        }
        index += 1;
        while bytes
            .get(index)
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        {
            index += 1;
        }
    }
    (bytes.get(index) == Some(&b'$')).then_some(index + 1)
}

fn run_async(project_root: &Path, apply: bool) -> Result<(), String> {
    let database_config = load_database_config(project_root)?;
    match database_config.backend {
        tyrus_core::db::DatabaseBackend::Postgresql | tyrus_core::db::DatabaseBackend::Mysql => {
            let migrations = load_migrations(&migration_dir(project_root)?)?;
            if apply && migrations.is_empty() {
                return Err("no migrations found in db/migrations".to_string());
            }
            let connection_string =
                zeroize::Zeroizing::new(server_connection_string(project_root, &database_config)?);
            let pool_options = database_config.pool.as_ref();
            let runtime_target: serde_json::Value =
                serde_json::from_str(&database_config.runtime_target(project_root)?)
                    .map_err(|_| "could not resolve server database settings".to_string())?;
            let ca_file = runtime_target
                .get("tls")
                .and_then(|tls| tls.get("caFile"))
                .and_then(serde_json::Value::as_str)
                .map(str::to_string);
            let cert_file = runtime_target
                .get("tls")
                .and_then(|tls| tls.get("certFile"))
                .and_then(serde_json::Value::as_str)
                .map(str::to_string);
            let key_file = runtime_target
                .get("tls")
                .and_then(|tls| tls.get("keyFile"))
                .and_then(serde_json::Value::as_str)
                .map(str::to_string);
            for (label, path) in [
                ("CA", ca_file.as_deref()),
                ("client certificate", cert_file.as_deref()),
                ("client key", key_file.as_deref()),
            ] {
                if let Some(path) = path {
                    if !fs::metadata(path).is_ok_and(|metadata| metadata.is_file()) {
                        return Err(format!(
                            "configured database {label} path is not a readable file"
                        ));
                    }
                }
            }
            let backend = match database_config.backend {
                tyrus_core::db::DatabaseBackend::Postgresql => ServerMigrationBackend::Postgresql,
                tyrus_core::db::DatabaseBackend::Mysql => ServerMigrationBackend::Mysql,
                _ => unreachable!(),
            };
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|_| "could not initialize server database migrations".to_string())?;
            return runtime.block_on(async move {
                let opened = open_server_migration_pool(
                    backend,
                    &connection_string,
                    pool_options,
                    ca_file.as_deref(),
                    cert_file.as_deref(),
                    key_file.as_deref(),
                )
                .await;
                let pool = opened?;
                if apply {
                    apply_server_migrations(&pool, backend, &migrations).await
                } else {
                    server_status(&pool, backend, &migrations).await
                }
            });
        }
        tyrus_core::db::DatabaseBackend::Mongodb => {
            return Err("migrations are not available for MongoDB".to_string());
        }
        tyrus_core::db::DatabaseBackend::Sqlite => {}
    }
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

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum ServerMigrationBackend {
    Postgresql,
    Mysql,
}

pub(super) fn server_connection_string(
    project_root: &Path,
    database: &tyrus_core::db::DatabaseConfig,
) -> Result<String, String> {
    let project = tyrus_core::project::load_project(project_root)
        .map_err(|_| "could not load project environment configuration".to_string())?;
    let name = database
        .connection_env
        .as_deref()
        .ok_or_else(|| "server database requires database.connectionEnv".to_string())?;
    if let Ok(value) = std::env::var(name) {
        if !value.is_empty() {
            return Ok(value);
        }
    }
    if project
        .security
        .as_ref()
        .is_some_and(|security| security.env_sealed)
    {
        return Err(
            "database connection variable is missing from the process environment".to_string(),
        );
    }
    let schema = tyrus_core::env::load_env_schema(project_root, &project)
        .map_err(|_| "could not load the configured environment file".to_string())?;
    schema
        .and_then(|(schema, _)| schema.var(name).map(|variable| variable.raw_value.clone()))
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "database connection variable is not set".to_string())
}

pub(super) async fn open_server_migration_pool(
    backend: ServerMigrationBackend,
    connection_string: &str,
    pool_config: Option<&tyrus_core::db::DatabasePoolConfig>,
    ca_file: Option<&str>,
    cert_file: Option<&str>,
    key_file: Option<&str>,
) -> Result<Pool<Any>, String> {
    if cert_file.is_some() != key_file.is_some() {
        return Err(
            "database client TLS certificate and key must be configured together".to_string(),
        );
    }
    for path in [ca_file, cert_file, key_file].into_iter().flatten() {
        if !fs::metadata(path).is_ok_and(|metadata| metadata.is_file()) {
            return Err("configured database TLS path is not a readable file".to_string());
        }
    }
    let mut connect_options = connection_string
        .parse::<AnyConnectOptions>()
        .map_err(|_| "database connection variable is not a valid server URL".to_string())?;
    let url = &mut connect_options.database_url;
    let valid_scheme = match backend {
        ServerMigrationBackend::Postgresql => matches!(url.scheme(), "postgres" | "postgresql"),
        ServerMigrationBackend::Mysql => url.scheme() == "mysql",
    };
    if !valid_scheme || !url.host_str().is_some_and(|host| !host.is_empty()) {
        return Err(
            "database connection variable is not a valid URL for the configured backend"
                .to_string(),
        );
    }
    let (mode_key, required_mode, ca_key) = match backend {
        ServerMigrationBackend::Postgresql => ("sslmode", "verify-full", "sslrootcert"),
        ServerMigrationBackend::Mysql => ("ssl-mode", "VERIFY_IDENTITY", "ssl-ca"),
    };
    let modes = url
        .query_pairs()
        .filter(|(key, _)| key.eq_ignore_ascii_case(mode_key))
        .map(|(_, value)| value.into_owned())
        .collect::<Vec<_>>();
    match modes.as_slice() {
        [] => {
            url.query_pairs_mut().append_pair(mode_key, required_mode);
        }
        [mode] if mode.eq_ignore_ascii_case(required_mode) => {}
        _ => return Err("server database migrations require verified TLS".to_string()),
    }
    if let Some(ca_file) = ca_file {
        if url
            .query_pairs()
            .any(|(key, _)| key.eq_ignore_ascii_case(ca_key))
        {
            return Err(
                "database URL and database.tls.caFile cannot both set the CA file".to_string(),
            );
        }
        url.query_pairs_mut().append_pair(ca_key, ca_file);
    }
    let (cert_key, private_key) = match backend {
        ServerMigrationBackend::Postgresql => ("sslcert", "sslkey"),
        ServerMigrationBackend::Mysql => ("ssl-cert", "ssl-key"),
    };
    if url
        .query_pairs()
        .any(|(key, _)| key.eq_ignore_ascii_case(cert_key) || key.eq_ignore_ascii_case(private_key))
    {
        return Err(
            "database URL and database.tls cannot both set the client certificate".to_string(),
        );
    }
    if let (Some(cert_file), Some(key_file)) = (cert_file, key_file) {
        url.query_pairs_mut()
            .append_pair(cert_key, cert_file)
            .append_pair(private_key, key_file);
    }
    sqlx::any::install_default_drivers();
    let connect_timeout = pool_config
        .and_then(|value| value.connect_timeout_ms)
        .unwrap_or(10_000);
    let max_connections = pool_config
        .and_then(|value| value.max_connections)
        .unwrap_or(10);
    let acquire_timeout = pool_config
        .and_then(|value| value.acquire_timeout_ms)
        .unwrap_or(5_000);
    let idle_timeout = pool_config
        .and_then(|value| value.idle_timeout_ms)
        .unwrap_or(30_000);
    let max_lifetime = pool_config
        .and_then(|value| value.max_lifetime_ms)
        .unwrap_or(1_800_000);
    tokio::time::timeout(
        Duration::from_millis(connect_timeout),
        AnyPoolOptions::new()
            .min_connections(0)
            .max_connections(max_connections)
            .acquire_timeout(Duration::from_millis(acquire_timeout))
            .idle_timeout(Some(Duration::from_millis(idle_timeout)))
            .max_lifetime(Some(Duration::from_millis(max_lifetime)))
            .connect_with(connect_options),
    )
    .await
    .map_err(|_| "database connection timed out".to_string())?
    .map_err(|_| "could not connect to the configured server database".to_string())
}

async fn server_status(
    pool: &Pool<Any>,
    backend: ServerMigrationBackend,
    migrations: &[Migration],
) -> Result<(), String> {
    let exists_sql = match backend {
        ServerMigrationBackend::Postgresql => {
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = current_schema() AND table_name = '_tyrus_migrations'"
        }
        ServerMigrationBackend::Mysql => {
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = database() AND table_name = '_tyrus_migrations'"
        }
    };
    let exists: i64 = sqlx::query_scalar(exists_sql)
        .fetch_one(pool)
        .await
        .map_err(|_| "could not inspect server migration history".to_string())?;
    let applied = if exists == 0 {
        BTreeMap::new()
    } else {
        server_history(pool).await?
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

async fn server_history(pool: &Pool<Any>) -> Result<BTreeMap<i64, (String, String)>, String> {
    let rows = sqlx::query(
        "SELECT version, name, checksum, state FROM _tyrus_migrations ORDER BY version",
    )
    .fetch_all(pool)
    .await
    .map_err(|_| "could not read server migration history".to_string())?;
    let mut applied = BTreeMap::new();
    for row in rows {
        let version: i64 = row
            .try_get("version")
            .map_err(|_| "invalid server migration history".to_string())?;
        let name: String = row
            .try_get("name")
            .map_err(|_| "invalid server migration history".to_string())?;
        let checksum: String = row
            .try_get("checksum")
            .map_err(|_| "invalid server migration history".to_string())?;
        let state: String = row
            .try_get("state")
            .map_err(|_| "invalid server migration history".to_string())?;
        if state != "applied" {
            return Err(format!(
                "migration `{name}` is in an incomplete state; inspect the database and migration file before retrying"
            ));
        }
        if applied.insert(version, (name, checksum)).is_some() {
            return Err("server migration history contains duplicate versions".to_string());
        }
    }
    Ok(applied)
}

async fn apply_server_migrations(
    pool: &Pool<Any>,
    backend: ServerMigrationBackend,
    migrations: &[Migration],
) -> Result<(), String> {
    match backend {
        ServerMigrationBackend::Postgresql => {
            let mut transaction = pool
                .begin()
                .await
                .map_err(|_| "could not begin server migration transaction".to_string())?;
            sqlx::query("SELECT pg_advisory_xact_lock(6172137290161)")
                .execute(&mut *transaction)
                .await
                .map_err(|_| "could not acquire PostgreSQL migration lock".to_string())?;
            let result = apply_server_locked(&mut *transaction, backend, migrations, true).await;
            match result {
                Ok(completed) => {
                    transaction
                        .commit()
                        .await
                        .map_err(|_| "could not commit PostgreSQL migrations".to_string())?;
                    report_applied(&completed);
                    Ok(())
                }
                Err(error) => {
                    transaction
                        .rollback()
                        .await
                        .map_err(|_| format!("{error}; PostgreSQL rollback failed"))?;
                    Err(error)
                }
            }
        }
        ServerMigrationBackend::Mysql => {
            let mut connection = pool
                .acquire()
                .await
                .map_err(|_| "could not acquire MySQL migration connection".to_string())?;
            let lock: Option<i64> = sqlx::query_scalar("SELECT GET_LOCK('_tyrus_migrations', 10)")
                .fetch_one(&mut *connection)
                .await
                .map_err(|_| "could not acquire MySQL migration lock".to_string())?;
            if lock != Some(1) {
                return Err("could not acquire MySQL migration lock".to_string());
            }
            let result = apply_server_locked(&mut *connection, backend, migrations, false).await;
            let unlock =
                sqlx::query_scalar::<_, Option<i64>>("SELECT RELEASE_LOCK('_tyrus_migrations')")
                    .fetch_one(&mut *connection)
                    .await;
            if !matches!(unlock, Ok(Some(1))) {
                let _ = connection.close().await;
                return Err("could not release MySQL migration lock".to_string());
            }
            let completed = result?;
            report_applied(&completed);
            Ok(())
        }
    }
}

fn report_applied(completed: &[String]) {
    for name in completed {
        println!("applied: {name}");
    }
    println!("{} migration(s) applied", completed.len());
}

async fn apply_server_locked(
    connection: &mut sqlx::AnyConnection,
    backend: ServerMigrationBackend,
    migrations: &[Migration],
    transactional: bool,
) -> Result<Vec<String>, String> {
    sqlx::query("CREATE TABLE IF NOT EXISTS _tyrus_migrations (version BIGINT PRIMARY KEY, name VARCHAR(255) NOT NULL, checksum CHAR(64) NOT NULL, state VARCHAR(16) NOT NULL DEFAULT 'applied', applied_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP)")
        .execute(&mut *connection)
        .await
        .map_err(|_| "could not create server migration history".to_string())?;
    let applied = server_history_for_executor(connection).await?;
    verify_history(migrations, &applied)?;
    let mut completed = Vec::new();
    for migration in migrations {
        if applied.contains_key(&migration.version) {
            continue;
        }
        if !validate_migration_sql(&migration.sql, Some(backend))
            .map_err(|detail| format!("migration `{}`: {detail}", migration.name))?
        {
            return Err(format!(
                "migration `{}` contains no SQL statement",
                migration.name
            ));
        }
        let (insert_sql, update_sql) = match backend {
            ServerMigrationBackend::Postgresql => (
                "INSERT INTO _tyrus_migrations (version, name, checksum, state) VALUES ($1, $2, $3, 'started')",
                "UPDATE _tyrus_migrations SET state = 'applied', applied_at = CURRENT_TIMESTAMP WHERE version = $1 AND checksum = $2",
            ),
            ServerMigrationBackend::Mysql => (
                "INSERT INTO _tyrus_migrations (version, name, checksum, state) VALUES (?, ?, ?, 'started')",
                "UPDATE _tyrus_migrations SET state = 'applied', applied_at = CURRENT_TIMESTAMP WHERE version = ? AND checksum = ?",
            ),
        };
        sqlx::query(insert_sql)
            .bind(migration.version)
            .bind(&migration.name)
            .bind(&migration.checksum)
            .execute(&mut *connection)
            .await
            .map_err(|_| "could not reserve server migration history".to_string())?;
        sqlx::raw_sql(sqlx::AssertSqlSafe(migration.sql.clone()))
            .execute(&mut *connection)
            .await
            .map_err(|_| {
                if transactional { format!("migration `{}` failed; the PostgreSQL batch will be rolled back", migration.name) }
                else { format!("migration `{}` failed and may have partially changed MySQL; inspect it before retrying", migration.name) }
            })?;
        sqlx::query(update_sql)
            .bind(migration.version)
            .bind(&migration.checksum)
            .execute(&mut *connection)
            .await
            .map_err(|_| "could not finalize server migration history".to_string())?;
        completed.push(migration.name.clone());
    }
    Ok(completed)
}

async fn server_history_for_executor(
    connection: &mut sqlx::AnyConnection,
) -> Result<BTreeMap<i64, (String, String)>, String> {
    let rows = sqlx::query(
        "SELECT version, name, checksum, state FROM _tyrus_migrations ORDER BY version",
    )
    .fetch_all(&mut *connection)
    .await
    .map_err(|_| "could not read server migration history".to_string())?;
    let mut applied = BTreeMap::new();
    for row in rows {
        let version: i64 = row
            .try_get("version")
            .map_err(|_| "invalid server migration history".to_string())?;
        let name: String = row
            .try_get("name")
            .map_err(|_| "invalid server migration history".to_string())?;
        let checksum: String = row
            .try_get("checksum")
            .map_err(|_| "invalid server migration history".to_string())?;
        let state: String = row
            .try_get("state")
            .map_err(|_| "invalid server migration history".to_string())?;
        if state != "applied" {
            return Err(format!(
                "migration `{name}` is in an incomplete state; inspect the database and migration file before retrying"
            ));
        }
        if applied.insert(version, (name, checksum)).is_some() {
            return Err("server migration history contains duplicate versions".to_string());
        }
    }
    Ok(applied)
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
        let has_statement = validate_migration_sql(&migration.sql, None)
            .map_err(|detail| format!("migration `{}`: {detail}", migration.name))?;
        if !has_statement {
            return Err(format!(
                "migration `{}` contains no SQL statement",
                migration.name
            ));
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
