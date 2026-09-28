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
