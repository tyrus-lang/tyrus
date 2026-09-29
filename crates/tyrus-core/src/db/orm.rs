use crate::ast::{DbModelMetadata, Expr, ExprKind};

#[derive(Clone, Debug)]
pub struct OrmSelect {
    pub sql: String,
    pub parameters: Vec<Expr>,
}

pub const MAX_BATCH_ROWS: usize = 500;
pub const SQLITE_SAFE_PARAMETER_LIMIT: usize = 999;

pub fn mutation_query(
    operation: &str,
    model: &DbModelMetadata,
    arguments: &[Expr],
) -> Result<OrmSelect, String> {
    match operation {
        "insertOne" => {
            if arguments.len() != 1 {
                return Err("`insertOne` expects one model object".to_string());
            }
            let Some(value) = arguments.first() else {
                return Err("`insertOne` requires one model object".to_string());
            };
            insert_many_query(model, std::slice::from_ref(value))
        }
        "insertMany" => {
            if arguments.len() != 1 {
                return Err("`insertMany` requires an array of model objects".to_string());
            }
            let ExprKind::ArrayLit(rows) = arguments[0].kind() else {
                return Err("`insertMany` requires an array of model objects".to_string());
            };
            insert_many_query(model, rows)
        }
        "updateOne" | "updateMany" => {
            if arguments.len() != 2 {
                return Err(format!(
                    "`{operation}` requires a filter and changes object"
                ));
            }
            if operation == "updateOne" && !filters_unique_model_field(model, &arguments[0]) {
                return Err(
                    "`updateOne` requires an equality filter on an `@id` or `@unique` field"
                        .to_string(),
                );
            }
            update_query(model, &arguments[0], &arguments[1])
        }
        "deleteOne" | "deleteMany" => {
            if arguments.len() != 1 {
                return Err(format!(
                    "`{operation}` requires one non-empty filter object"
                ));
            }
            if operation == "deleteOne" && !filters_unique_model_field(model, &arguments[0]) {
                return Err(
                    "`deleteOne` requires an equality filter on an `@id` or `@unique` field"
                        .to_string(),
                );
            }
            delete_query(model, &arguments[0])
        }
        _ => Err(format!("unsupported model operation `{operation}`")),
    }
}

fn filters_unique_model_field(model: &DbModelMetadata, filter: &Expr) -> bool {
    let ExprKind::ObjectLit(fields) = filter.kind() else {
        return false;
    };
    fields.iter().any(|(name, value)| {
        let Some(field) = model.fields.iter().find(|field| field.field == *name) else {
            return false;
        };
        if !(field.id || field.unique) {
            return false;
        }
        match value.kind() {
            ExprKind::ObjectLit(operators) => operators.len() == 1 && operators[0].0 == "eq",
            _ => true,
        }
    })
}

fn insert_many_query(model: &DbModelMetadata, rows: &[Expr]) -> Result<OrmSelect, String> {
    if rows.is_empty() || rows.len() > MAX_BATCH_ROWS {
        return Err(format!(
            "insert batches must contain between 1 and {MAX_BATCH_ROWS} rows"
        ));
    }
    let mut columns: Option<Vec<&str>> = None;
    let mut parameters = Vec::new();
    let mut value_groups = Vec::new();
    for row in rows {
        let ExprKind::ObjectLit(fields) = row.kind() else {
            return Err("insert values must be object literals".to_string());
        };
        if fields.is_empty() {
            return Err("insert values must contain at least one field".to_string());
        }
        let mut row_columns = Vec::with_capacity(fields.len());
        let mut row_values = Vec::with_capacity(fields.len());
        for (name, value) in fields {
            let field = model
                .fields
                .iter()
                .find(|field| field.field == *name)
                .ok_or_else(|| format!("unknown model insert field `{name}`"))?;
            row_columns.push(field.column.as_str());
            row_values.push("?");
            parameters.push(value.clone());
        }
        if let Some(expected) = &columns {
            if *expected != row_columns {
                return Err(
                    "every insertMany row must provide the same fields in the same order"
                        .to_string(),
                );
            }
        } else {
            columns = Some(row_columns);
        }
        value_groups.push(format!("({})", row_values.join(", ")));
    }
    if parameters.len() > SQLITE_SAFE_PARAMETER_LIMIT {
        return Err(format!(
            "insert batch exceeds SQLite's safe limit of {SQLITE_SAFE_PARAMETER_LIMIT} parameters"
        ));
    }
    let columns = columns.ok_or_else(|| "insert values are required".to_string())?;
    Ok(OrmSelect {
        sql: format!(
            "INSERT INTO {} ({}) VALUES {}",
            quote_identifier(&model.table),
            columns
                .iter()
                .map(|column| quote_identifier(column))
                .collect::<Vec<_>>()
                .join(", "),
            value_groups.join(", ")
        ),
        parameters,
    })
}

fn update_query(
    model: &DbModelMetadata,
    filter: &Expr,
    changes: &Expr,
) -> Result<OrmSelect, String> {
    let ExprKind::ObjectLit(fields) = changes.kind() else {
        return Err("update changes must be an object literal".to_string());
    };
    if fields.is_empty() {
        return Err("update changes must contain at least one field".to_string());
    }
    let mut assignments = Vec::with_capacity(fields.len());
    let mut parameters = Vec::with_capacity(fields.len());
    for (name, value) in fields {
        let field = model
            .fields
            .iter()
            .find(|field| field.field == *name)
            .ok_or_else(|| format!("unknown model update field `{name}`"))?;
        if field.id {
            return Err(format!("model id field `{name}` cannot be updated"));
        }
        assignments.push(format!("{} = ?", quote_identifier(&field.column)));
        parameters.push(value.clone());
    }
    let predicates = append_required_filter(model, filter, &mut parameters)?;
    Ok(OrmSelect {
        sql: format!(
            "UPDATE {} SET {} WHERE {}",
            quote_identifier(&model.table),
            assignments.join(", "),
            predicates.join(" AND ")
        ),
        parameters,
    })
}

fn delete_query(model: &DbModelMetadata, filter: &Expr) -> Result<OrmSelect, String> {
    let mut parameters = Vec::new();
    let predicates = append_required_filter(model, filter, &mut parameters)?;
    Ok(OrmSelect {
        sql: format!(
            "DELETE FROM {} WHERE {}",
            quote_identifier(&model.table),
            predicates.join(" AND ")
        ),
        parameters,
    })
}

fn append_required_filter(
    model: &DbModelMetadata,
    filter: &Expr,
    parameters: &mut Vec<Expr>,
) -> Result<Vec<String>, String> {
    if !matches!(filter.kind(), ExprKind::ObjectLit(fields) if !fields.is_empty()) {
        return Err("mutation filters must be non-empty object literals".to_string());
    }
    let mut predicates = Vec::new();
    append_filter(model, filter, &mut predicates, parameters)?;
    if predicates.is_empty() {
        return Err("mutation filters must match at least one model field".to_string());
    }
    if parameters.len() > SQLITE_SAFE_PARAMETER_LIMIT {
        return Err(format!(
            "mutation exceeds SQLite's safe limit of {SQLITE_SAFE_PARAMETER_LIMIT} parameters"
        ));
    }
    Ok(predicates)
}

pub fn find_many_query(model: &DbModelMetadata, filter: &Expr) -> Result<OrmSelect, String> {
    let mut parameters = Vec::new();
    let mut predicates = Vec::new();
    append_filter(model, filter, &mut predicates, &mut parameters)?;
    let where_clause = if predicates.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", predicates.join(" AND "))
    };
    Ok(OrmSelect {
        sql: format!(
            "SELECT * FROM {}{}",
            quote_identifier(&model.table),
            where_clause
        ),
        parameters,
    })
}

pub fn find_many_page_query(model: &DbModelMetadata, filter: &Expr) -> Result<OrmSelect, String> {
    let primary_key =
        model.fields.iter().find(|field| field.id).ok_or_else(|| {
            "paginated models require an `@id` field for stable ordering".to_string()
        })?;
    let mut query = find_many_query(model, filter)?;
    query.sql.push_str(&format!(
        " ORDER BY {} ASC",
        quote_identifier(&primary_key.column)
    ));
    Ok(query)
}

pub fn find_many_cursor_query(model: &DbModelMetadata, filter: &Expr) -> Result<OrmSelect, String> {
    let primary_key = model.fields.iter().find(|field| field.id).ok_or_else(|| {
        "cursor pagination requires a model `@id` field for stable ordering".to_string()
    })?;
    let mut query = find_many_query(model, filter)?;
    let cursor_predicate = format!("(? = 0 OR {} > ?)", quote_identifier(&primary_key.column));
    if query.sql.contains(" WHERE ") {
        query.sql.push_str(" AND ");
        query.sql.push_str(&cursor_predicate);
    } else {
        query.sql.push_str(" WHERE ");
        query.sql.push_str(&cursor_predicate);
    }
    query.sql.push_str(&format!(
        " ORDER BY {} ASC",
        quote_identifier(&primary_key.column)
    ));
    Ok(query)
}

pub fn find_one_query(model: &DbModelMetadata, filter: &Expr) -> Result<OrmSelect, String> {
    let mut query = find_many_query(model, filter)?;
    query.sql.push_str(" LIMIT 1");
    Ok(query)
}

pub fn count_query(model: &DbModelMetadata, filter: &Expr) -> Result<OrmSelect, String> {
    let mut parameters = Vec::new();
    let mut predicates = Vec::new();
    append_filter(model, filter, &mut predicates, &mut parameters)?;
    if parameters.len() > SQLITE_SAFE_PARAMETER_LIMIT {
        return Err(format!(
            "count filter exceeds SQLite's safe limit of {SQLITE_SAFE_PARAMETER_LIMIT} parameters"
        ));
    }
    let where_clause = if predicates.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", predicates.join(" AND "))
    };
    Ok(OrmSelect {
        sql: format!(
            "SELECT COUNT(*) AS \"count\" FROM {}{}",
            quote_identifier(&model.table),
            where_clause
        ),
        parameters,
    })
}

fn append_filter(
    model: &DbModelMetadata,
    expression: &Expr,
    output: &mut Vec<String>,
    parameters: &mut Vec<Expr>,
) -> Result<(), String> {
    let ExprKind::ObjectLit(fields) = expression.kind() else {
        return Err("database filters must be object literals".to_string());
    };
    for (name, value) in fields {
        if name == "or" {
            let ExprKind::ArrayLit(alternatives) = value.kind() else {
                return Err("the `or` filter must be an array of filter objects".to_string());
            };
            if alternatives.is_empty() {
                return Err("the `or` filter must contain at least one alternative".to_string());
            }
            let mut groups = Vec::with_capacity(alternatives.len());
            for alternative in alternatives {
                let mut predicates = Vec::new();
                append_filter(model, alternative, &mut predicates, parameters)?;
                if predicates.is_empty() {
                    return Err("each `or` alternative must contain a filter".to_string());
                }
                groups.push(format!("({})", predicates.join(" AND ")));
            }
            output.push(format!("({})", groups.join(" OR ")));
            continue;
        }
        let metadata = model
            .fields
            .iter()
            .find(|field| field.field == *name)
            .ok_or_else(|| format!("unknown model filter field `{name}`"))?;
        append_field_filter(&metadata.column, value, output, parameters)?;
    }
    Ok(())
}

fn append_field_filter(
    column: &str,
    value: &Expr,
    output: &mut Vec<String>,
    parameters: &mut Vec<Expr>,
) -> Result<(), String> {
    let quoted = quote_identifier(column);
    if let ExprKind::ObjectLit(operators) = value.kind() {
        if operators.is_empty() {
            return Err("comparison filters must contain at least one operator".to_string());
        }
        for (operator, operand) in operators {
            match operator.as_str() {
                "eq" | "ne" | "gt" | "gte" | "lt" | "lte" => {
                    let sql_operator = match operator.as_str() {
                        "eq" => "=",
                        "ne" => "<>",
                        "gt" => ">",
                        "gte" => ">=",
                        "lt" => "<",
                        "lte" => "<=",
                        _ => unreachable!(),
                    };
                    output.push(format!("{quoted} {sql_operator} ?"));
                    parameters.push(operand.clone());
                }
                "in" => {
                    let ExprKind::ArrayLit(values) = operand.kind() else {
                        return Err("the `in` filter operator requires an array".to_string());
                    };
                    if values.is_empty() {
                        return Err(
                            "the `in` filter operator requires at least one value".to_string()
                        );
                    }
                    let alternatives = values
                        .iter()
                        .map(|value| {
                            parameters.push(value.clone());
                            format!("{quoted} = ?")
                        })
                        .collect::<Vec<_>>();
                    output.push(format!("({})", alternatives.join(" OR ")));
                }
                "like" => {
                    output.push(format!("{quoted} LIKE ?"));
                    parameters.push(operand.clone());
                }
                _ => return Err(format!("unsupported filter operator `{operator}`")),
            }
        }
    } else {
        output.push(format!("{quoted} = ?"));
        parameters.push(value.clone());
    }
    Ok(())
}

fn quote_identifier(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}
