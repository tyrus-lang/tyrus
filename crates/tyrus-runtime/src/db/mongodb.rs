use mongodb::options::{ClientOptions, Tls, TlsOptions};
use mongodb::{Client, bson::doc};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Copy)]
pub(crate) struct MongoPoolOptions {
    max_connections: u32,
    connect_timeout_ms: u64,
    idle_timeout_ms: u64,
}

impl Default for MongoPoolOptions {
    fn default() -> Self {
        Self {
            max_connections: 10,
            connect_timeout_ms: 10_000,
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
                "maxConnections" | "connectTimeoutMs" | "idleTimeoutMs" | "maxLifetimeMs"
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
            && (1..=86_400_000).contains(&self.idle_timeout_ms)
    }
}

fn json_u64(value: Option<&serde_json::Value>) -> Option<Option<u64>> {
    value.map_or(Some(None), |value| value.as_u64().map(Some))
}

#[derive(Clone)]
pub(crate) struct MongoDatabase {
    client: Client,
}

impl MongoDatabase {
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

        Ok(Self { client })
    }

    pub(crate) fn unsupported_operation(&self) -> MongoRuntimeError {
        MongoRuntimeError::unsupported_operation()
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
            message: "MongoDB Model operations are not available yet",
        }
    }
}
