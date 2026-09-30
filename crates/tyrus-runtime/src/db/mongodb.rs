use super::DbValue;
use futures_util::TryStreamExt;
use mongodb::Client;
use mongodb::bson::{Bson, Document, Regex, doc};
use mongodb::options::{ClientOptions, Tls, TlsOptions};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Copy)]
pub(crate) struct MongoPoolOptions {
    max_connections: u32,
    connect_timeout_ms: u64,
    query_timeout_ms: u64,
    idle_timeout_ms: u64,
}

impl Default for MongoPoolOptions {
    fn default() -> Self {
        Self {
            max_connections: 10,
            connect_timeout_ms: 10_000,
            query_timeout_ms: 30_000,
            idle_timeout_ms: 30_000,
        }
    }
}

impl MongoPoolOptions {
    pub(crate) fn from_json(value: &serde_json::Value) -> Option<Self> {
        let object = value.as_object()?;
        if object.keys().any(|key| {
            !matches!(
                key.as_str(),
                "maxConnections"
                    | "connectTimeoutMs"
                    | "queryTimeoutMs"
                    | "idleTimeoutMs"
                    | "maxLifetimeMs"
            )
        }) {
            return None;
        }
        let mut options = Self::default();
        if let Some(value) = json_u64(object.get("maxConnections"))? {
            options.max_connections = u32::try_from(value).ok()?;
        }
        options.connect_timeout_ms =
            json_u64(object.get("connectTimeoutMs"))?.unwrap_or(options.connect_timeout_ms);
        options.query_timeout_ms =
            json_u64(object.get("queryTimeoutMs"))?.unwrap_or(options.query_timeout_ms);
        options.idle_timeout_ms =
            json_u64(object.get("idleTimeoutMs"))?.unwrap_or(options.idle_timeout_ms);
        if object.contains_key("maxLifetimeMs") {
            return None;
        }
        Some(options)
    }

    pub(crate) fn validate(self) -> bool {
        (1..=100).contains(&self.max_connections)
            && (1..=120_000).contains(&self.connect_timeout_ms)
            && (1..=120_000).contains(&self.query_timeout_ms)
            && (1..=86_400_000).contains(&self.idle_timeout_ms)
    }
}

fn json_u64(value: Option<&serde_json::Value>) -> Option<Option<u64>> {
    value.map_or(Some(None), |value| value.as_u64().map(Some))
}

#[derive(Clone)]
pub(crate) struct MongoDatabase {
    client: Client,
    query_timeout_ms: u64,
}

impl MongoDatabase {
    pub(crate) fn unsupported_operation(&self) -> MongoRuntimeError {
        MongoRuntimeError::unsupported_operation()
    }

    pub(crate) async fn open(
        connection_string: &str,
        options: MongoPoolOptions,
        ca_file: Option<&str>,
        cert_file: Option<&str>,
        key_file: Option<&str>,
    ) -> Result<Self, MongoRuntimeError> {
        validate_tls_files(ca_file, cert_file, key_file)?;
        let mut client_options = tokio::time::timeout(
            Duration::from_millis(options.connect_timeout_ms),
            ClientOptions::parse(connection_string),
        )
        .await
        .map_err(|_| MongoRuntimeError::connection_timeout())?
        .map_err(|_| MongoRuntimeError::invalid_connection())?;
        let database_name = client_options
            .default_database
            .clone()
            .filter(|name| !name.is_empty())
            .ok_or_else(MongoRuntimeError::database_name_required)?;
        client_options.max_pool_size = Some(options.max_connections);
        client_options.min_pool_size = Some(0);
        client_options.connect_timeout = Some(Duration::from_millis(options.connect_timeout_ms));
        client_options.server_selection_timeout =
            Some(Duration::from_millis(options.connect_timeout_ms));
        client_options.max_idle_time = Some(Duration::from_millis(options.idle_timeout_ms));
        configure_tls(&mut client_options, ca_file, cert_file, key_file)?;

        let client = Client::with_options(client_options)
            .map_err(|_| MongoRuntimeError::invalid_connection())?;
        let database = client.database(&database_name);
        tokio::time::timeout(
            Duration::from_millis(options.connect_timeout_ms),
            database.run_command(doc! { "ping": 1 }),
        )
        .await
        .map_err(|_| MongoRuntimeError::connection_timeout())?
        .map_err(|_| MongoRuntimeError::connection_failed())?;

        Ok(Self {
            client,
            query_timeout_ms: options.query_timeout_ms,
        })
    }

    pub(crate) async fn read(
        &self,
        operation: MongoReadOperation,
        descriptor: &str,
        parameters: &[DbValue],
    ) -> Result<Value, MongoRuntimeError> {
        tokio::time::timeout(
            Duration::from_millis(self.query_timeout_ms),
            self.read_inner(operation, descriptor, parameters),
        )
        .await
        .map_err(|_| MongoRuntimeError::query_timeout())?
    }

    async fn read_inner(
        &self,
        operation: MongoReadOperation,
        descriptor: &str,
        parameters: &[DbValue],
    ) -> Result<Value, MongoRuntimeError> {
        let descriptor: Value =
            serde_json::from_str(descriptor).map_err(|_| MongoRuntimeError::invalid_operation())?;
        let collection_name = descriptor
            .get("collection")
            .and_then(Value::as_str)
            .filter(|name| valid_collection_name(name))
            .ok_or_else(MongoRuntimeError::invalid_operation)?;
        let kind = descriptor
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(MongoRuntimeError::invalid_operation)?;
        let expected_kind = match operation {
            MongoReadOperation::Count => "count",
            MongoReadOperation::One => "findOne",
            MongoReadOperation::Many => "findMany",
        };
        if kind != expected_kind {
            return Err(MongoRuntimeError::invalid_operation());
        }
        let filter = descriptor
            .get("filter")
            .and_then(Value::as_object)
            .ok_or_else(MongoRuntimeError::invalid_operation)?;
        let filter = resolve_filter(filter, parameters)?;
        let collection = self
            .client
            .default_database()
            .ok_or_else(MongoRuntimeError::database_name_required)?
            .collection::<Document>(collection_name);
        match operation {
            MongoReadOperation::Count => collection
                .count_documents(filter)
                .await
                .map(|count| Value::Number(count.into()))
                .map_err(|_| MongoRuntimeError::query_failed()),
            MongoReadOperation::One | MongoReadOperation::Many => {
                let mappings = parse_field_mappings(descriptor.get("fields"))?;
                let mut projection = Document::new();
                for (_, field) in &mappings {
                    projection.insert(field, 1);
                }
                let mut action = collection.find(filter).projection(projection);
                if matches!(operation, MongoReadOperation::One) {
                    action = action.limit(1);
                }
                let cursor = action
                    .await
                    .map_err(|_| MongoRuntimeError::query_failed())?;
                let documents = cursor
                    .try_collect::<Vec<_>>()
                    .await
                    .map_err(|_| MongoRuntimeError::query_failed())?;
                let values = documents
                    .iter()
                    .map(|document| document_to_json(document, &mappings))
                    .collect::<Result<Vec<_>, _>>()?;
                if matches!(operation, MongoReadOperation::One) {
                    Ok(values.into_iter().next().unwrap_or(Value::Null))
                } else {
                    Ok(Value::Array(values))
                }
            }
        }
    }

    pub(crate) async fn close(self) {
        self.client.shutdown().await;
    }
}

fn validate_tls_files(
    ca_file: Option<&str>,
    cert_file: Option<&str>,
    key_file: Option<&str>,
) -> Result<(), MongoRuntimeError> {
    if cert_file.is_some() != key_file.is_some() {
        return Err(MongoRuntimeError::tls_configuration());
    }
    for path in [ca_file, cert_file, key_file].into_iter().flatten() {
        let metadata =
            std::fs::metadata(path).map_err(|_| MongoRuntimeError::tls_configuration())?;
        if !metadata.is_file() {
            return Err(MongoRuntimeError::tls_configuration());
        }
    }
    Ok(())
}

fn configure_tls(
    options: &mut ClientOptions,
    ca_file: Option<&str>,
    cert_file: Option<&str>,
    key_file: Option<&str>,
) -> Result<(), MongoRuntimeError> {
    let mut tls = match options.tls.take() {
        Some(Tls::Disabled) => return Err(MongoRuntimeError::tls_configuration()),
        Some(Tls::Enabled(tls)) => tls,
        None => TlsOptions::default(),
    };
    if cert_file.is_some()
        || key_file.is_some()
        || tls.cert_key_file_path.is_some()
        || tls.allow_invalid_certificates == Some(true)
    {
        return Err(MongoRuntimeError::tls_configuration());
    }
    if tls.ca_file_path.is_some() {
        return Err(MongoRuntimeError::tls_configuration());
    }
    if let Some(path) = ca_file {
        tls.ca_file_path = Some(PathBuf::from(path));
    }
    options.tls = Some(Tls::Enabled(tls));
    Ok(())
}

#[derive(Clone, Copy)]
pub(crate) struct MongoRuntimeError {
    pub(crate) code: &'static str,
    pub(crate) message: &'static str,
}

impl MongoRuntimeError {
    pub(crate) const fn invalid_connection() -> Self {
        Self {
            code: "ERR_DB_INVALID_CONNECTION",
            message: "connection variable does not contain a valid MongoDB URL",
        }
    }

    pub(crate) const fn connection_timeout() -> Self {
        Self {
            code: "ERR_DB_CONNECTION_TIMEOUT",
            message: "MongoDB connection exceeded the configured timeout",
        }
    }

    pub(crate) const fn connection_failed() -> Self {
        Self {
            code: "ERR_DB_CONNECTION_FAILED",
            message: "MongoDB connection failed",
        }
    }

    pub(crate) const fn database_name_required() -> Self {
        Self {
            code: "ERR_DB_INVALID_CONNECTION",
            message: "MongoDB connection URL must name a database",
        }
    }

    pub(crate) const fn tls_configuration() -> Self {
        Self {
            code: "ERR_DB_TLS_CONFIGURATION",
            message: "MongoDB TLS must verify the server certificate and hostname",
        }
    }

    pub(crate) const fn unsupported_operation() -> Self {
        Self {
            code: "ERR_DB_FEATURE_UNSUPPORTED",
            message: "this MongoDB Model operation is not available yet",
        }
    }

    pub(crate) const fn invalid_operation() -> Self {
        Self {
            code: "ERR_DB_INVALID_OPERATION",
            message: "MongoDB model operation descriptor is invalid",
        }
    }

    pub(crate) const fn query_failed() -> Self {
        Self {
            code: "ERR_DB_QUERY_FAILED",
            message: "MongoDB model read failed",
        }
    }

    pub(crate) const fn query_timeout() -> Self {
        Self {
            code: "ERR_DB_QUERY_TIMEOUT",
            message: "MongoDB model operation exceeded the configured query timeout",
        }
    }

    pub(crate) const fn unsupported_value() -> Self {
        Self {
            code: "ERR_DB_UNSUPPORTED_VALUE",
            message: "MongoDB returned a value that cannot be represented by the declared Model",
        }
    }

    pub(crate) const fn invalid_object_id() -> Self {
        Self {
            code: "ERR_DB_INVALID_OBJECT_ID",
            message: "MongoDB ObjectId must be a 24-character hexadecimal string",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum MongoReadOperation {
    Count,
    One,
    Many,
}

fn valid_collection_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 120
        && !name.starts_with("system.")
        && !name.contains('\0')
        && !name.contains('$')
}

fn valid_field_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('$') && !name.contains('.') && !name.contains('\0')
}

fn parse_field_mappings(value: Option<&Value>) -> Result<Vec<(String, String)>, MongoRuntimeError> {
    let Some(Value::Array(fields)) = value else {
        return Err(MongoRuntimeError::invalid_operation());
    };
    let mut document_names = HashSet::with_capacity(fields.len());
    fields
        .iter()
        .map(|field| {
            let logical = field
                .get("logical")
                .and_then(Value::as_str)
                .ok_or_else(MongoRuntimeError::invalid_operation)?;
            let document = field
                .get("document")
                .and_then(Value::as_str)
                .ok_or_else(MongoRuntimeError::invalid_operation)?;
            if !valid_field_name(document) {
                return Err(MongoRuntimeError::invalid_operation());
            }
            if !document_names.insert(document) {
                return Err(MongoRuntimeError::invalid_operation());
            }
            Ok((logical.to_string(), document.to_string()))
        })
        .collect()
}

fn resolve_filter(
    input: &Map<String, Value>,
    parameters: &[DbValue],
) -> Result<Document, MongoRuntimeError> {
    let mut output = Document::new();
    for (key, value) in input {
        if key != "$or" && !valid_field_name(key) {
            return Err(MongoRuntimeError::invalid_operation());
        }
        let value = if key == "$or" {
            let Value::Array(groups) = value else {
                return Err(MongoRuntimeError::invalid_operation());
            };
            Bson::Array(
                groups
                    .iter()
                    .map(|group| {
                        group
                            .as_object()
                            .map(|group| resolve_filter(group, parameters).map(Bson::Document))
                            .unwrap_or_else(|| Err(MongoRuntimeError::invalid_operation()))
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            )
        } else if let Some(operators) = value.as_object() {
            let mut values = Document::new();
            for (operator, value) in operators {
                if !matches!(
                    operator.as_str(),
                    "$eq" | "$ne" | "$gt" | "$gte" | "$lt" | "$lte" | "$in" | "$tyrusLike"
                ) {
                    return Err(MongoRuntimeError::invalid_operation());
                }
                let value = if operator == "$in" {
                    let Value::Array(values) = value else {
                        return Err(MongoRuntimeError::invalid_operation());
                    };
                    Bson::Array(
                        values
                            .iter()
                            .map(|value| resolve_parameter(value, parameters))
                            .collect::<Result<Vec<_>, _>>()?,
                    )
                } else {
                    resolve_parameter(value, parameters)?
                };
                if operator == "$tyrusLike" {
                    let Bson::String(pattern) = value else {
                        return Err(MongoRuntimeError::unsupported_value());
                    };
                    values.insert(
                        "$regex",
                        Bson::RegularExpression(Regex {
                            pattern: sql_like_pattern(&pattern),
                            options: String::new(),
                        }),
                    );
                } else {
                    values.insert(operator, value);
                }
            }
            Bson::Document(values)
        } else {
            resolve_parameter(value, parameters)?
        };
        output.insert(key, value);
    }
    Ok(output)
}

fn sql_like_pattern(pattern: &str) -> String {
    let mut output = String::with_capacity(pattern.len() + 2);
    output.push('^');
    for character in pattern.chars() {
        match character {
            '%' => output.push_str(".*"),
            '_' => output.push('.'),
            '\\' | '^' | '$' | '.' | '|' | '?' | '*' | '+' | '(' | ')' | '[' | ']' | '{' | '}' => {
                output.push('\\');
                output.push(character);
            }
            character => output.push(character),
        }
    }
    output.push('$');
    output
}

fn resolve_parameter(value: &Value, parameters: &[DbValue]) -> Result<Bson, MongoRuntimeError> {
    let Some(object) = value.as_object().filter(|object| object.len() == 1) else {
        return Err(MongoRuntimeError::invalid_operation());
    };
    if let Some(index) = object
        .get("$tyrusObjectIdParam")
        .and_then(Value::as_u64)
        .and_then(|index| usize::try_from(index).ok())
    {
        let Some(DbValue::Text(value)) = parameters.get(index) else {
            return Err(MongoRuntimeError::invalid_object_id());
        };
        return mongodb::bson::oid::ObjectId::parse_str(value)
            .map(Bson::ObjectId)
            .map_err(|_| MongoRuntimeError::invalid_object_id());
    }
    let Some(index) = object
        .get("$tyrusParam")
        .and_then(Value::as_u64)
        .and_then(|index| usize::try_from(index).ok())
    else {
        return Err(MongoRuntimeError::invalid_operation());
    };
    parameters
        .get(index)
        .map(db_value_to_bson)
        .transpose()?
        .ok_or_else(MongoRuntimeError::invalid_operation)
}

fn db_value_to_bson(value: &DbValue) -> Result<Bson, MongoRuntimeError> {
    match value {
        DbValue::Null => Ok(Bson::Null),
        DbValue::Bool(value) => Ok(Bson::Boolean(*value)),
        DbValue::Signed(value) => Ok(Bson::Int64(*value)),
        DbValue::Unsigned(value) => i64::try_from(*value)
            .map(Bson::Int64)
            .map_err(|_| MongoRuntimeError::unsupported_value()),
        DbValue::Real(value) if value.is_finite() => Ok(Bson::Double(*value)),
        DbValue::Text(value) => Ok(Bson::String(value.clone())),
        DbValue::Blob(value) => Ok(Bson::Binary(mongodb::bson::Binary {
            subtype: mongodb::bson::spec::BinarySubtype::Generic,
            bytes: value.clone(),
        })),
        DbValue::Real(_) => Err(MongoRuntimeError::unsupported_value()),
    }
}

fn document_to_json(
    document: &Document,
    mappings: &[(String, String)],
) -> Result<Value, MongoRuntimeError> {
    let mut object = Map::new();
    for (logical, stored) in mappings {
        if let Some(value) = document.get(stored) {
            object.insert(logical.clone(), bson_to_json(value)?);
        }
    }
    Ok(Value::Object(object))
}

fn bson_to_json(value: &Bson) -> Result<Value, MongoRuntimeError> {
    match value {
        Bson::Double(value) if value.is_finite() => serde_json::Number::from_f64(*value)
            .map(Value::Number)
            .ok_or_else(MongoRuntimeError::unsupported_value),
        Bson::Double(_) => Err(MongoRuntimeError::unsupported_value()),
        Bson::String(value) => Ok(Value::String(value.clone())),
        Bson::Array(values) => values
            .iter()
            .map(bson_to_json)
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        Bson::Document(values) => {
            let mut output = Map::new();
            for (key, value) in values {
                output.insert(key.clone(), bson_to_json(value)?);
            }
            Ok(Value::Object(output))
        }
        Bson::Boolean(value) => Ok(Value::Bool(*value)),
        Bson::Null => Ok(Value::Null),
        Bson::Int32(value) => Ok(Value::Number((*value).into())),
        Bson::Int64(value) => Ok(Value::Number((*value).into())),
        Bson::Binary(value) => Ok(Value::Array(
            value
                .bytes
                .iter()
                .map(|byte| Value::Number(u64::from(*byte).into()))
                .collect(),
        )),
        Bson::ObjectId(value) => Ok(Value::String(value.to_hex())),
        _ => Err(MongoRuntimeError::unsupported_value()),
    }
}
