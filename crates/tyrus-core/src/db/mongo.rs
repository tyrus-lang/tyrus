use crate::ast::{DbModelFieldMetadata, DbModelMetadata, Expr, ExprKind};
use serde_json::{Map, Value, json};

#[derive(Clone, Copy)]
pub enum MongoReadKind {
    FindOne,
    FindMany,
    Count,
}

pub struct MongoModelRead {
    pub descriptor: String,
    pub parameters: Vec<Expr>,
}

pub fn mongo_model_read(
    model: &DbModelMetadata,
    filter: &Expr,
    kind: MongoReadKind,
) -> Result<MongoModelRead, String> {
    let mut parameters = Vec::new();
    let filter = encode_filter(model, filter, &mut parameters)?;
    let fields = if matches!(kind, MongoReadKind::Count) {
        Vec::new()
    } else {
        model
            .fields
            .iter()
            .map(|field| {
                json!({
                    "logical": field.field,
                    "document": mongo_field_name(field),
                })
            })
            .collect()
    };
    let kind = match kind {
        MongoReadKind::FindOne => "findOne",
        MongoReadKind::FindMany => "findMany",
        MongoReadKind::Count => "count",
    };
    let descriptor = json!({
        "kind": kind,
        "collection": model.table,
        "filter": filter,
        "fields": fields,
    });
    let descriptor = serde_json::to_string(&descriptor)
        .map_err(|_| "could not encode MongoDB model operation".to_string())?;
    Ok(MongoModelRead {
        descriptor,
        parameters,
    })
}

fn mongo_field_name(field: &DbModelFieldMetadata) -> &str {
    if field.id { "_id" } else { &field.column }
}

fn encode_filter(
    model: &DbModelMetadata,
    expression: &Expr,
    parameters: &mut Vec<Expr>,
) -> Result<Value, String> {
    let ExprKind::ObjectLit(fields) = expression.kind() else {
        return Err("MongoDB filters must be object literals".to_string());
    };
    let mut output = Map::new();
    for (name, value) in fields {
        if name == "or" {
            let ExprKind::ArrayLit(alternatives) = value.kind() else {
                return Err("the `or` filter must be an array of filter objects".to_string());
            };
            if alternatives.is_empty() {
                return Err("the `or` filter must contain at least one alternative".to_string());
            }
            let alternatives = alternatives
                .iter()
                .map(|alternative| encode_filter(model, alternative, parameters))
                .collect::<Result<Vec<_>, _>>()?;
            output.insert("$or".to_string(), Value::Array(alternatives));
            continue;
        }
        let field = model
            .fields
            .iter()
            .find(|field| field.field == *name)
            .ok_or_else(|| format!("unknown model filter field `{name}`"))?;
        let document_name = mongo_field_name(field).to_string();
        let condition = encode_condition(value, parameters, field.id)?;
        if output.insert(document_name, condition).is_some() {
            return Err("multiple model fields map to the same MongoDB field".to_string());
        }
    }
    Ok(Value::Object(output))
}

fn encode_condition(
    value: &Expr,
    parameters: &mut Vec<Expr>,
    object_id: bool,
) -> Result<Value, String> {
    if let ExprKind::ObjectLit(operators) = value.kind() {
        if operators.is_empty() {
            return Err("comparison filters must contain at least one operator".to_string());
        }
        if object_id && operators.iter().any(|(operator, _)| operator == "like") {
            return Err("MongoDB ObjectId filters do not support `like`".to_string());
        }
        let mut output = Map::new();
        for (operator, operand) in operators {
            let mongo_operator = match operator.as_str() {
                "eq" => "$eq",
                "ne" => "$ne",
                "gt" => "$gt",
                "gte" => "$gte",
                "lt" => "$lt",
                "lte" => "$lte",
                "in" => "$in",
                "like" => "$tyrusLike",
                _ => return Err(format!("unsupported filter operator `{operator}`")),
            };
            let encoded = if operator == "in" {
                let ExprKind::ArrayLit(values) = operand.kind() else {
                    return Err("the `in` filter operator requires an array".to_string());
                };
                if values.is_empty() {
                    return Err("the `in` filter operator requires at least one value".to_string());
                }
                Value::Array(
                    values
                        .iter()
                        .map(|value| parameter_ref(value, parameters, object_id))
                        .collect(),
                )
            } else {
                parameter_ref(operand, parameters, object_id)
            };
            output.insert(mongo_operator.to_string(), encoded);
        }
        Ok(Value::Object(output))
    } else {
        Ok(parameter_ref(value, parameters, object_id))
    }
}

fn parameter_ref(value: &Expr, parameters: &mut Vec<Expr>, object_id: bool) -> Value {
    let index = parameters.len();
    parameters.push(value.clone());
    if object_id {
        json!({"$tyrusObjectIdParam": index})
    } else {
        json!({"$tyrusParam": index})
    }
}
