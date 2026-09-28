use crate::ast::{DbModelMetadata, Expr, ExprKind};

#[derive(Clone, Debug)]
pub struct OrmSelect {
    pub sql: String,
    pub parameters: Vec<Expr>,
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
