use super::migrate;
use std::path::Path;
use tyrus_core::ast::{Item, Type};
use tyrus_core::db::{DatabaseBackend, DatabaseConfig, DbSchemaSnapshot, DbTableSchema};

pub(super) fn generate(
    project_root: &Path,
    name: &str,
    config: &DatabaseConfig,
    items: &[Item],
) -> Result<(), String> {
    migrate::validate_name(name)?;
    let snapshot_path = config.resolve_schema_path(project_root)?;
    let expected = DbSchemaSnapshot::load(&snapshot_path).map_err(|_| {
        "database schema snapshot is missing or invalid; run `tyrus db introspect` first"
            .to_string()
    })?;
    let actual = super::inspect_configured(project_root, config)?;
    if expected != actual {
        return Err("database schema drift detected; run `tyrus db diff` and `tyrus db introspect` before generating a model migration".to_string());
    }

    let desired_sql = migrate::generate_server_model_schema(items, &config.backend)?;
    let statements = desired_sql
        .split("\n\n")
        .filter(|statement| !statement.is_empty())
        .collect::<Vec<_>>();
    let mut generated = Vec::new();
    for item in items {
        let Item::InterfaceDecl {
            name: model_name,
            fields,
            db_model: Some(model),
            ..
        } = item
        else {
            continue;
        };
        let quote = migrate::quote_identifier_for_backend(&model.table, &config.backend);
        let prefix = format!("CREATE TABLE {quote} (");
        let statement = statements
            .iter()
            .find(|statement| statement.starts_with(&prefix))
            .copied()
            .ok_or_else(|| format!("could not match generated schema for model `{model_name}`"))?;
        generated.push((model_name.as_str(), fields, model, statement));
    }
    if statements.len() != generated.len() {
        return Err("generated model schema contains unmatched tables".to_string());
    }

    let mut changes = Vec::new();
    for (model_name, fields, model, statement) in generated {
        let existing = actual.tables.iter().find(|table| {
            identifier_eq(
                &table.name,
                &model.table,
                config.backend == DatabaseBackend::Mysql,
            )
        });
        let Some(table) = existing else {
            changes.push(statement.to_string());
            continue;
        };
        let additions = compare_existing_model(
            model_name,
            fields,
            model,
            table,
            &actual,
            statement,
            &config.backend,
        )?;
        changes.extend(additions);
    }
    if changes.is_empty() {
        return Err(
            "Models match the live server schema; no incremental migration is needed".to_string(),
        );
    }
    migrate::create_with_sql(project_root, name, &(changes.join("\n\n") + "\n"))
}

fn compare_existing_model(
    model_name: &str,
    fields: &[tyrus_core::ast::Field],
    model: &tyrus_core::ast::DbModelMetadata,
    table: &DbTableSchema,
    schema: &DbSchemaSnapshot,
    statement: &str,
    backend: &DatabaseBackend,
) -> Result<Vec<String>, String> {
    if model.timestamps {
        return Err(format!(
            "incremental generation for model `{model_name}` with `@timestamps` requires a manually reviewed migration"
        ));
    }
    let mut definitions = Vec::new();
    for line in statement.lines().skip(1) {
        let definition = line.trim().trim_end_matches(',');
        if definition.starts_with("PRIMARY KEY ") || definition.starts_with("FOREIGN KEY ") {
            continue;
        }
        if !definition.is_empty() {
            definitions.push(definition);
        }
    }
    let quote = |identifier: &str| migrate::quote_identifier_for_backend(identifier, backend);
    let mut additions = Vec::new();
    let mut model_columns = Vec::new();
    for definition in definitions {
        let Some((column_name, sql_definition)) = split_column_definition(definition, backend)
        else {
            return Err(format!(
                "could not safely inspect generated columns for model `{model_name}`"
            ));
        };
        model_columns.push(column_name.clone());
        let field = model
            .fields
            .iter()
            .find(|field| {
                identifier_eq(
                    &field.column,
                    &column_name,
                    *backend == DatabaseBackend::Mysql,
                )
            })
            .ok_or_else(|| {
                format!("generated column `{column_name}` is not declared by model `{model_name}`")
            })?;
        if let Some(existing) = table.columns.iter().find(|column| {
            identifier_eq(
                &column.name,
                &column_name,
                *backend == DatabaseBackend::Mysql,
            )
        }) {
            let declaration = model_field_type(model_name, field, fields, backend)?;
            let nullable = sql_definition.to_ascii_uppercase().contains(" NOT NULL") == false;
            let expected_nullable = fields
                .iter()
                .find(|candidate| candidate.name == field.field)
                .is_some_and(|candidate| matches!(candidate.ty, Type::Optional(_)));
            if declaration != existing.logical_type
                || nullable != expected_nullable
                || existing.nullable != expected_nullable
            {
                return Err(format!(
                    "model `{model_name}` changes the type or nullability of existing column `{}`; author and review this server migration manually",
                    existing.name
                ));
            }
            if field.id
                != table
                    .primary_key
                    .iter()
                    .any(|key| identifier_eq(key, &column_name, *backend == DatabaseBackend::Mysql))
            {
                return Err(format!(
                    "model `{model_name}` changes the primary key of table `{}`; author and review this server migration manually",
                    table.name
                ));
            }
            if field.unique
                != table.unique.iter().any(|key| {
                    key.len() == 1
                        && identifier_eq(&key[0], &column_name, *backend == DatabaseBackend::Mysql)
                })
            {
                return Err(format!(
                    "model `{model_name}` changes unique constraints on table `{}`; author and review this server migration manually",
                    table.name
                ));
            }
            if field.default_value.is_some()
                || existing.default.is_some()
                || field.foreign_key.is_some()
            {
                return Err(format!(
                    "model `{model_name}` has defaults or foreign-key metadata on existing table `{}`, which require a manually reviewed server migration",
                    table.name
                ));
            }
        } else {
            if field.id {
                return Err(format!(
                    "adding a primary-key column `{}` to existing table `{}` requires a manually reviewed server migration",
                    field.column, table.name
                ));
            }
            let nullable = fields
                .iter()
                .find(|candidate| candidate.name == field.field)
                .is_some_and(|candidate| matches!(candidate.ty, Type::Optional(_)));
            if !nullable && field.default_value.is_none() {
                return Err(format!(
                    "new required column `{}.{}` needs a literal default before it can be added safely",
                    table.name, field.column
                ));
            }
            if field.unique && (!nullable || field.default_value.is_some()) {
                return Err(format!(
                    "adding unique column `{}.{}` requires an optional field without a default to avoid collisions with existing rows",
                    table.name, field.column
                ));
            }
            if let Some((target_table, target_column)) = &field.foreign_key {
                if *backend != DatabaseBackend::Postgresql
                    || !nullable
                    || field.default_value.is_some()
                {
                    return Err(format!(
                        "adding foreign-key column `{}.{}` is supported incrementally only for nullable PostgreSQL fields without a default; author and review this server migration manually",
                        table.name, field.column
                    ));
                }
                let source_type = model_field_type(model_name, field, fields, backend)?;
                validate_existing_foreign_key(
                    model_name,
                    target_table,
                    target_column,
                    &source_type,
                    schema,
                    backend,
                )?;
            }
            let sql = format!(
                "ALTER TABLE {} ADD COLUMN {};",
                quote(&table.name),
                sql_definition
            );
            additions.push(sql);
            if let Some((target_table, target_column)) = &field.foreign_key {
                additions.push(format!(
                    "ALTER TABLE {} ADD FOREIGN KEY ({}) REFERENCES {} ({});",
                    quote(&table.name),
                    quote(&field.column),
                    quote(target_table),
                    quote(target_column)
                ));
            }
        }
    }
    for existing in &table.columns {
        if !model_columns
            .iter()
            .any(|column| identifier_eq(column, &existing.name, *backend == DatabaseBackend::Mysql))
        {
            return Err(format!(
                "model `{model_name}` removes existing column `{}.{}`; author and review this server migration manually",
                table.name, existing.name
            ));
        }
    }
    let model_primary_key = model
        .fields
        .iter()
        .filter(|field| field.id)
        .map(|field| field.column.as_str())
        .collect::<Vec<_>>();
    let primary_key_matches = model_primary_key.len() == table.primary_key.len()
        && model_primary_key
            .iter()
            .zip(&table.primary_key)
            .all(|(expected, actual)| {
                identifier_eq(expected, actual, *backend == DatabaseBackend::Mysql)
            });
    if !primary_key_matches
        || table.foreign_keys.iter().any(|key| {
            !model.fields.iter().any(|field| {
                field
                    .foreign_key
                    .as_ref()
                    .is_some_and(|(target_table, target_column)| {
                        key.columns.len() == 1
                            && key.referenced_columns.len() == 1
                            && identifier_eq(
                                &key.columns[0],
                                &field.column,
                                *backend == DatabaseBackend::Mysql,
                            )
                            && identifier_eq(
                                &key.referenced_table,
                                target_table,
                                *backend == DatabaseBackend::Mysql,
                            )
                            && identifier_eq(
                                &key.referenced_columns[0],
                                target_column,
                                *backend == DatabaseBackend::Mysql,
                            )
                    })
            })
        })
    {
        return Err(format!(
            "model `{model_name}` changes key relationships on table `{}`; author and review this server migration manually",
            table.name
        ));
    }
    Ok(additions)
}

fn validate_existing_foreign_key(
    model_name: &str,
    target_table_name: &str,
    target_column_name: &str,
    source_type: &str,
    schema: &DbSchemaSnapshot,
    backend: &DatabaseBackend,
) -> Result<(), String> {
    let insensitive = *backend == DatabaseBackend::Mysql;
    let target_table = schema
        .tables
        .iter()
        .find(|table| identifier_eq(&table.name, target_table_name, insensitive))
        .ok_or_else(|| {
            format!(
                "foreign-key target table `{target_table_name}` for model `{model_name}` is not present in the live schema; generate its table first or author SQL manually"
            )
        })?;
    let target_column = target_table
        .columns
        .iter()
        .find(|column| identifier_eq(&column.name, target_column_name, insensitive))
        .ok_or_else(|| {
            format!(
                "foreign-key target column `{}.{target_column_name}` for model `{model_name}` is not present in the live schema",
                target_table.name
            )
        })?;
    let target_is_unique = target_table
        .primary_key
        .iter()
        .any(|column| identifier_eq(column, target_column_name, insensitive))
        || target_table
            .unique
            .iter()
            .any(|key| key.len() == 1 && identifier_eq(&key[0], target_column_name, insensitive));
    if !target_is_unique || target_column.logical_type != source_type {
        return Err(format!(
            "foreign-key target `{}.{target_column_name}` for model `{model_name}` must be unique and have a compatible type",
            target_table.name
        ));
    }
    Ok(())
}

fn split_column_definition(
    definition: &str,
    backend: &DatabaseBackend,
) -> Option<(String, String)> {
    let (open, close) = if *backend == DatabaseBackend::Mysql {
        ('`', '`')
    } else {
        ('"', '"')
    };
    let rest = definition.strip_prefix(open)?;
    let mut end = None;
    let mut index = 0;
    while index < rest.len() {
        let character = rest[index..].chars().next()?;
        if character == close {
            if rest[index + 1..].starts_with(close) {
                index += 2;
                continue;
            }
            end = Some(index);
            break;
        }
        index += character.len_utf8();
    }
    let end = end?;
    let name = rest[..end].replace(&format!("{close}{close}"), &close.to_string());
    let sql = rest[end + 1..].trim();
    Some((name, sql.to_string()))
}

fn model_field_type(
    model_name: &str,
    field: &tyrus_core::ast::DbModelFieldMetadata,
    fields: &[tyrus_core::ast::Field],
    backend: &DatabaseBackend,
) -> Result<String, String> {
    let declaration = fields
        .iter()
        .find(|candidate| candidate.name == field.field)
        .ok_or_else(|| format!("model `{model_name}` field metadata is inconsistent"))?;
    let base_type = match &declaration.ty {
        Type::Optional(inner) => inner.as_ref(),
        ty => ty,
    };
    let sql_type = migrate::server_sql_type(base_type, backend).ok_or_else(|| {
        format!(
            "model `{model_name}` field `{}` has no server type mapping",
            field.field
        )
    })?;
    Ok(match sql_type {
        "SMALLINT" | "INTEGER" | "BIGINT" => "i64",
        "BOOLEAN" => "boolean",
        "REAL" | "DOUBLE PRECISION" | "DOUBLE" => "f64",
        "TEXT" | "LONGTEXT" => "string",
        "BYTEA" | "BLOB" => "bytes",
        _ => {
            return Err(format!(
                "model `{model_name}` field `{}` has an unsupported server type",
                field.field
            ));
        }
    }
    .to_string())
}

fn identifier_eq(left: &str, right: &str, insensitive: bool) -> bool {
    if insensitive {
        left.eq_ignore_ascii_case(right)
    } else {
        left == right
    }
}
