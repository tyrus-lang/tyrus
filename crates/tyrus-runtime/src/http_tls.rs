//! TLS for the HTTP server: loading a certificate and key, and accepting.
//!
//! Kept apart from `http` because everything here happens before a request
//! exists. The handshake is its own failure surface, with its own error code
//! and its own clock, and mixing it into the request path would hide that.

use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};

/// Why a certificate or key could not be used.
///
/// Every variant carries a static message: this is the path a server takes when
/// it is refusing to start, and a message formatted at that moment is a message
/// that can fail to be produced.
pub(crate) struct TlsSetupError {
    pub(crate) message: &'static str,
}

impl TlsSetupError {
    fn new(message: &'static str) -> Self {
        Self { message }
    }
}

/// Builds the acceptor a server serves HTTPS with.
///
/// Both files are read here, when `listen` is called, rather than when the
/// first client connects: a missing file or a key that does not match its
/// certificate is a mistake in how the server was started, and it should be
/// reported to whoever started it instead of to whoever connects.
pub(crate) fn acceptor(
    cert_path: &str,
    key_path: &str,
) -> Result<Arc<tokio_rustls::TlsAcceptor>, TlsSetupError> {
    let certificates = read_certificates(cert_path)?;
    let key = read_private_key(key_path)?;
    // No client certificates: mutual TLS is a separate contract, and offering
    // it silently would make the server ask every browser for one.
    //
    // The protocol floor is TLS 1.2 by construction rather than by
    // configuration: the versions below it are not implemented at all here, so
    // there is no setting that could turn them back on.
    let mut config = rustls::ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certificates, key)
        .map_err(|_| {
            TlsSetupError::new(
                "the private key does not match the certificate, or the certificate chain is out of order",
            )
        })?;
    // HTTP/2 first, then HTTP/1.1: the client picks from this list in order,
    // and a client that speaks neither falls back to HTTP/1.1 without ALPN.
    // Announcing h2 is what lets the connection be HTTP/2 at all, since over
    // TLS there is no upgrade handshake to discover it later.
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(Arc::new(tokio_rustls::TlsAcceptor::from(Arc::new(config))))
}

fn read_certificates(path: &str) -> Result<Vec<CertificateDer<'static>>, TlsSetupError> {
    if let Err(error) = std::fs::metadata(Path::new(path)) {
        return Err(TlsSetupError::new(file_failure_message(error.kind(), true)));
    }
    let certificates = CertificateDer::pem_file_iter(path)
        .map_err(|_| TlsSetupError::new("the certificate file is not readable PEM"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| TlsSetupError::new("the certificate file is not readable PEM"))?;
    if certificates.is_empty() {
        return Err(TlsSetupError::new(
            "the certificate file holds no certificate",
        ));
    }
    Ok(certificates)
}

fn read_private_key(path: &str) -> Result<PrivateKeyDer<'static>, TlsSetupError> {
    if let Err(error) = std::fs::metadata(Path::new(path)) {
        return Err(TlsSetupError::new(file_failure_message(
            error.kind(),
            false,
        )));
    }
    PrivateKeyDer::from_pem_file(path)
        .map_err(|_| TlsSetupError::new("the key file holds no usable private key"))
}

/// The reason a file could not be opened, said in terms of what the operator
/// can change.
///
/// A missing file and an unreadable one are different mistakes: the first is a
/// path, the second is a permission, and a key file is exactly the file whose
/// permissions are meant to be tight enough to get this wrong.
fn file_failure_message(kind: ErrorKind, certificate: bool) -> &'static str {
    match (kind, certificate) {
        (ErrorKind::NotFound, true) => "the certificate file does not exist",
        (ErrorKind::NotFound, false) => "the key file does not exist",
        (ErrorKind::PermissionDenied, true) => "the certificate file cannot be read",
        (ErrorKind::PermissionDenied, false) => "the key file cannot be read",
        (_, true) => "the certificate file could not be opened",
        (_, false) => "the key file could not be opened",
    }
}
