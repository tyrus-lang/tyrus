//! Stable C-compatible layouts shared by runtime subsystems.

use super::*;
use crate::abi::TyrusArray;
use crate::temporal::Instant;
use std::ffi::c_void;
use tyrus_string::TyrusString;

#[repr(C)]
pub struct HttpRequest {
    pub id: TyrusString,
    pub method: TyrusString,
    pub path: TyrusString,
    pub body: TyrusString,
    pub params: TyrusString,
    pub query: TyrusString,
    pub headers: TyrusString,
    pub cookies: TyrusString,
    /// The body exactly as it arrived, alongside the `body` field rather than
    /// instead of it.
    ///
    /// `body` is a `string`, so a request that is not UTF-8 reaches it with
    /// replacement characters: fine for JSON, which is text by definition, and
    /// destructive for an image. These two describe the same bytes without
    /// deciding anything about them, and a route that declares `BytesBody`
    /// reads them instead. They borrow the buffer the request was read into and
    /// are valid for the handler call, like every other field here.
    pub raw_body: *const u8,
    pub raw_body_length: usize,
    /// The parsed parts of a `multipart/form-data` body, for a route that
    /// declared one. Empty for every other route: the parse costs a pass over
    /// the body and a copy of every part, and a route that does not read parts
    /// should not pay for them.
    pub parts: *const MultipartPart,
    pub parts_length: usize,
    /// A bounded stream for a route declaring `StreamBody`. The request task
    /// owns this reference until the generated handler has retained its own.
    /// It is null for every buffered route.
    pub body_stream: *const crate::stream::TyrusReadableStream,
}

/// One part of a `multipart/form-data` body, as generated code reads it.
///
/// The optional fields are nullable pointers because that is what a `string?`
/// is in the language ABI, and absence here is a real state rather than an
/// empty string: a text field genuinely has no file name, and a sender is
/// allowed not to say what a part contains.
#[repr(C)]
pub struct MultipartPart {
    pub name: TyrusString,
    pub file_name: *const TyrusString,
    pub content_type: *const TyrusString,
    pub bytes: TyrusArray,
}

// The parts are built by the task serving the request and read only by the
// handler that task calls. They are never shared: what crosses a thread is the
// request future carrying them, which is a move and not an alias, and that is
// exactly what `Send` asserts. Without this the raw pointers inside make the
// whole future non-`Send`, which the server cannot spawn.
unsafe impl Send for MultipartPart {}

#[repr(C)]
pub struct HttpBody {
    pub tag: u8,
    pub padding: [u8; 7],
    pub payload: [u64; 3],
}

impl HttpBody {
    pub const fn empty_text() -> Self {
        Self {
            tag: 0,
            padding: [0; 7],
            payload: [0; 3],
        }
    }

    pub fn from_text(text: TyrusString) -> Self {
        let mut body = Self::empty_text();
        unsafe {
            body.payload.as_mut_ptr().cast::<TyrusString>().write(text);
        }
        body
    }

    pub unsafe fn text(&self) -> Option<&TyrusString> {
        (self.tag == 0).then(|| &*self.payload.as_ptr().cast::<TyrusString>())
    }

    /// A binary body the response owns.
    ///
    /// The caller hands over a buffer allocated the way [`release`] frees one.
    /// A `u8[]` carries no ownership bit the way a `string` does, so nothing in
    /// a borrowed buffer would tell this apart from one it may reclaim: the
    /// value stored here is always the response's own.
    ///
    /// [`release`]: HttpBody::release
    pub fn from_owned_bytes(data: *mut u8, length: usize) -> Self {
        let mut body = Self::empty_text();
        body.tag = 1;
        body.payload = [data as u64, length as u64, length as u64];
        body
    }

    pub unsafe fn bytes(&self) -> Option<(*mut u8, usize)> {
        if self.tag != 1 {
            return None;
        }
        let data = self.payload[0] as *mut u8;
        let length = self.payload[1] as usize;
        Some((data, length))
    }

    /// A retained readable stream the response owns until it reaches the
    /// socket. Unlike bytes, this is never copied into a response buffer.
    pub fn from_stream(stream: *const crate::stream::TyrusReadableStream) -> Self {
        let mut body = Self::empty_text();
        body.tag = 2;
        body.payload[0] = stream as u64;
        body
    }

    /// Transfers the stream handle out of the response without releasing it.
    /// The HTTP body adapter becomes responsible for releasing that handle
    /// once Axum has finished polling it.
    pub unsafe fn take_stream(&mut self) -> Option<*const crate::stream::TyrusReadableStream> {
        if self.tag != 2 {
            return None;
        }
        let stream = self.payload[0] as *const crate::stream::TyrusReadableStream;
        *self = Self::empty_text();
        Some(stream)
    }

    /// A writable response owns the consumer paired with the handle given to
    /// the handler. The HTTP adapter takes this consumer once it can start
    /// polling the socket, and completing or dropping it settles `close()` on
    /// the writer.
    pub(crate) fn from_writable_stream(consumer: crate::stream::ByteStreamConsumer) -> Self {
        let mut body = Self::empty_text();
        body.tag = 3;
        body.payload[0] = Box::into_raw(Box::new(consumer)) as u64;
        body
    }

    pub(crate) unsafe fn take_writable_stream(
        &mut self,
    ) -> Option<Box<crate::stream::ByteStreamConsumer>> {
        if self.tag != 3 {
            return None;
        }
        let consumer = self.payload[0] as *mut crate::stream::ByteStreamConsumer;
        *self = Self::empty_text();
        (!consumer.is_null()).then(|| Box::from_raw(consumer))
    }

    pub unsafe fn release(&mut self) {
        match self.tag {
            0 => {
                let text = &mut *self.payload.as_mut_ptr().cast::<TyrusString>();
                std::mem::replace(text, TyrusString::null()).release();
            }
            1 => {
                let data = self.payload[0] as *mut c_void;
                if !data.is_null() {
                    libc::free(data);
                }
            }
            2 => crate::stream::tyrus_readable_stream_free(
                self.payload[0] as *const crate::stream::TyrusReadableStream,
            ),
            3 => {
                let consumer = self.payload[0] as *mut crate::stream::ByteStreamConsumer;
                if !consumer.is_null() {
                    drop(Box::from_raw(consumer));
                }
            }
            _ => {}
        }
        *self = Self::empty_text();
    }
}

#[repr(C)]
pub struct HttpResponse {
    pub status: i32,
    pub body: HttpBody,
    pub content_type: *const TyrusString,
    pub cookies: TyrusString,
}

impl HttpResponse {
    /// The state a route starts from. The status is the one a handler that
    /// never chose is answered with, which is why the checker requires
    /// `status(...)` before `send(...)`.
    pub const fn empty() -> Self {
        Self {
            status: 500,
            body: HttpBody::empty_text(),
            content_type: std::ptr::null(),
            cookies: TyrusString::null(),
        }
    }

    /// Releases everything this response owns, leaving it empty.
    ///
    /// # Safety
    ///
    /// No other writer may hold a pointer into this response.
    pub unsafe fn release(&mut self) {
        self.body.release();
        if !self.content_type.is_null() {
            let content_type = &mut *(self.content_type as *mut TyrusString);
            std::mem::replace(content_type, TyrusString::null()).release();
            // Allocated by `malloc`, matching the optional box generated code
            // builds for the same field.
            libc::free(self.content_type.cast_mut().cast());
            self.content_type = std::ptr::null();
        }
        std::mem::replace(&mut self.cookies, TyrusString::null()).release();
    }
}

// The HTTP runtime transfers this response slot across an await boundary only
// while the generated handler owns exclusive write access. Promise settlement
// synchronizes the worker writes before Axum reads the final fields.
unsafe impl Send for HttpResponse {}

#[repr(C)]
pub struct CorsOptions {
    pub origin: TyrusStringArray,
    pub methods: TyrusStringArray,
    pub allowed_headers: TyrusStringArray,
    pub exposed_headers: TyrusStringArray,
    pub credentials: bool,
    pub max_age: i32,
}

/// Names the two request channels used by an HTTP double-submit CSRF check.
#[repr(C)]
pub struct CsrfOptions {
    pub cookie: TyrusString,
    pub header: TyrusString,
}

/// Optional cookie attributes. Each nullable pointer is the language ABI for
/// an omitted option field, and points to a live value for the duration of the
/// native reply call.
#[repr(C)]
pub struct CookieOptions {
    pub domain: *const TyrusString,
    pub path: *const TyrusString,
    pub max_age: *const i64,
    pub secure: *const bool,
    pub http_only: *const bool,
    pub same_site: *const TyrusString,
}

/// One element of `reply.setCookies([...])`, as generated code lays it out:
/// the fields in declared order, and the omitted `options` as a null pointer.
#[repr(C)]
pub struct HttpCookie {
    pub name: TyrusString,
    pub value: TyrusString,
    pub options: *const CookieOptions,
}

/// Cache metadata supplied with `reply.send(body, { cache })`.
#[repr(C)]
pub struct HttpCacheOptions {
    pub etag: TyrusString,
    pub weak: *const bool,
    pub last_modified: *const Instant,
    pub control: *const TyrusString,
}

/// Optional response metadata supplied with `reply.send`.
#[repr(C)]
pub struct HttpReplyOptions {
    pub cache: *const HttpCacheOptions,
}

/// A generated route wrapper. Synchronous handlers return null; asynchronous
/// handlers return their owned `Promise<void>` handle for the HTTP runtime to await.
pub type HttpHandler =
    unsafe extern "C" fn(*const HttpRequest, *mut HttpResponse) -> *mut TyrusPromise;

/// A route `preHandler`. It receives the request and a response slot to fill and
/// returns `1` when it produced a response (short-circuiting the chain) or `0` to
/// let the next `preHandler` (or the handler) run.
pub type HttpPreHandler = unsafe extern "C" fn(*const HttpRequest, *mut HttpResponse) -> i32;

/// A server-wide callback invoked after an HTTP response body is finished or
/// discarded. The event is borrowed for the duration of the callback only.
pub type HttpResponseHook = unsafe extern "C" fn(*const HttpAccessLog);

/// Immutable metadata about one completed HTTP response.
#[repr(C)]
pub struct HttpAccessLog {
    pub request_id: TyrusString,
    pub method: TyrusString,
    pub path: TyrusString,
    pub status: i32,
    pub duration: crate::temporal::Duration,
}

pub struct HttpRouter {
    pub(super) router: Router,
    pub(super) cors: Option<CorsLayer>,
    /// Callbacks registered with `app.onResponse(...)`.
    pub(super) response_hooks: std::sync::Arc<std::sync::Mutex<Vec<HttpResponseHook>>>,
    /// Server-wide settings the routes read per request.
    ///
    /// Shared rather than copied into each route because a route is registered
    /// before the server is fully configured: `app.trustedProxies(...)` may
    /// follow `app.get(...)` in the source, and a route that captured a copy
    /// would keep the empty one.
    pub(super) config: std::sync::Arc<std::sync::RwLock<HttpServerConfig>>,
    /// The OpenAPI description of each registered route, kept for `app.docs()`.
    pub(super) openapi_fragments: crate::http_docs::RouteFragments,
}

/// Server settings supplied to `listen`, already resolved.
///
/// The duration is milliseconds rather than the `"30s"` the source writes:
/// the format is parsed and validated during compilation, next to `bodyLimit`,
/// so the runtime never carries a second parser that could disagree with the
/// checker. `-1` is an omitted field.
///
/// The server-wide rate limit is not here. It is a policy of the server, set on
/// the router by `app.rateLimit(...)` beside `cors` and `trustedProxies`, so
/// that everything the server enforces is readable from one place.
#[repr(C)]
pub struct HttpServerOptions {
    pub host: TyrusString,
    pub request_timeout_millis: i64,
    pub max_concurrent_requests: i64,
    pub shutdown_timeout_millis: i64,
    pub header_timeout_millis: i64,
    pub max_header_bytes: i64,
    pub max_connections: i64,
    /// `1` to reuse connections, `0` to close each one after its response, `-1`
    /// for a program that did not say. A tri-state rather than a `bool` because
    /// "not written" has to stay distinct from "written as `false`".
    pub keep_alive: i64,
    /// `1` enables structured access logging, `0` disables it, and `-1` uses
    /// the default of disabled.
    pub logger: i64,
    /// Paths to the certificate chain and private key, both empty when the
    /// program asked for no TLS.
    pub tls_cert: TyrusString,
    pub tls_key: TyrusString,
}

/// Settings that belong to the server rather than to one route.
pub struct HttpServerConfig {
    /// The peers whose forwarding headers are believed.
    ///
    /// A request's client address decides its rate limit bucket, and
    /// `X-Forwarded-For` is a header any client can write. Believing it
    /// unconditionally would let one caller present a new address per request
    /// and never reach a limit; ignoring it always would put every client
    /// behind a proxy into a single bucket. So it is believed exactly when the
    /// machine that opened the connection is one the operator listed here.
    pub(super) trusted_proxies: Vec<TrustedProxy>,
    /// Optional forwarding header selected by the operator.
    ///
    /// This is only read after [`Self::trusted_proxies`] establishes that the
    /// connection came from a trusted peer. It remains an address header, not
    /// an arbitrary client-controlled rate-limit key.
    pub(super) trusted_proxy_identity_header: Option<String>,
    /// Optional double-submit CSRF policy. The router checks unsafe requests
    /// before reading their body or dispatching any application callback.
    pub(super) csrf: Option<CsrfConfig>,
    /// How long one request may take, end to end.
    ///
    /// The clock covers reading the body and running the handler, which is
    /// where a request stops being bounded by anything the server controls: a
    /// client that sends a body one byte at a time, or a handler that waits on
    /// something that never answers, otherwise holds its slot forever.
    pub(super) request_timeout: Option<Duration>,
    /// How many requests may be in flight at once.
    ///
    /// A permit is held for the whole request, so this bounds the work the
    /// server has accepted rather than the connections it has open. Waiting for
    /// a permit is backpressure; the request timeout is what stops that wait
    /// from being unbounded.
    pub(super) concurrency: Option<std::sync::Arc<tokio::sync::Semaphore>>,
    /// How many requests are running right now.
    ///
    /// A graceful shutdown has to outlive the requests it interrupted, and the
    /// accept loop stopping says nothing about them: the connections already
    /// taken run in tasks of their own. This counter is the only thing that
    /// knows when the server is really idle.
    pub(super) in_flight: std::sync::Arc<InFlight>,
    /// Tells every open WebSocket that the server is shutting down.
    ///
    /// An upgraded socket has left the HTTP layer, so the graceful shutdown
    /// that drains connections never reaches it. `server.close()` sets this,
    /// and each socket closes with `1001` while its handler is still counted
    /// in `in_flight`.
    pub(super) websocket_going_away: std::sync::Arc<tokio::sync::watch::Sender<bool>>,
    /// The limit every route counts against unless it declares its own.
    ///
    /// Written in `listen` options rather than per route because a limit that
    /// has to be repeated on every route is a limit some route will be missing.
    /// A route that declares `config.rateLimit` counts against that one instead
    /// of this one, so the server-wide value is a default and not a ceiling.
    pub(super) rate_limit: Option<std::sync::Arc<crate::http::RateLimiter>>,
    /// How long a connection may take to send its request headers.
    ///
    /// A connection setting, not a request one: it has to be enforced before a
    /// request exists, which is exactly the window slowloris lives in.
    pub(super) header_read_timeout: Duration,
    /// How large the request line and header block may be, together.
    pub(super) max_header_bytes: usize,
    /// How many connections may be open at once.
    ///
    /// Distinct from `concurrency`, which counts requests: a connection costs a
    /// file descriptor, a read buffer and a task from the moment it is
    /// accepted, before it has sent anything a request limit could count. A
    /// client that opens ten thousand sockets and sends nothing is stopped by
    /// this and by nothing else.
    ///
    /// Reaching the limit makes the accept loop wait rather than accept and
    /// close: the pending connections stay in the kernel backlog, which is
    /// where a queue of them costs the server least.
    pub(super) max_connections: Option<std::sync::Arc<tokio::sync::Semaphore>>,
    /// Whether a connection may carry more than one request.
    ///
    /// On by default, because closing after every response makes every request
    /// pay for a new TCP handshake. Turning it off is for a server behind a
    /// proxy that pools its own connections, where reuse on this side buys
    /// nothing and costs a held socket.
    pub(super) keep_alive: bool,
    /// Whether completed responses are written as structured access events.
    pub(super) logger: bool,
    /// The certificate and key to serve HTTPS with, already loaded and checked.
    ///
    /// Resolved when the options are applied rather than when the first
    /// connection arrives, so an unreadable file or a key that does not match
    /// its certificate is reported by `listen` instead of by every client.
    pub(super) tls: Option<std::sync::Arc<tokio_rustls::TlsAcceptor>>,
}

/// Written by hand rather than derived, because two of these fields must not
/// default to zero. A derived `Duration::ZERO` header clock would cut off every
/// connection before it could send anything, and a zero-sized header buffer
/// would refuse every request. Both are defences whose "off" value is a denial
/// of service, so their default is the working value, not the empty one.
impl Default for HttpServerConfig {
    fn default() -> Self {
        Self {
            trusted_proxies: Vec::new(),
            trusted_proxy_identity_header: None,
            csrf: None,
            request_timeout: None,
            concurrency: None,
            in_flight: std::sync::Arc::new(InFlight::default()),
            websocket_going_away: std::sync::Arc::new(tokio::sync::watch::channel(false).0),
            rate_limit: None,
            header_read_timeout: crate::http::DEFAULT_HEADER_READ_TIMEOUT,
            max_header_bytes: crate::http::DEFAULT_MAX_HEADER_BYTES,
            max_connections: None,
            keep_alive: true,
            logger: false,
            tls: None,
        }
    }
}

#[derive(Clone)]
pub struct CsrfConfig {
    pub(super) cookie: String,
    pub(super) header: axum::http::HeaderName,
}

/// Requests currently being served.
///
/// `Notify` rather than a channel because the waiters are transient: a
/// `close` subscribes once, waits for zero, and goes away.
#[derive(Default)]
pub struct InFlight {
    count: std::sync::atomic::AtomicUsize,
    idle: tokio::sync::Notify,
}

/// Counts one request for as long as it is being served.
///
/// A guard rather than a pair of calls so that every way out of a request
/// (an early rejection, a panic, a timeout that drops the future) still
/// decrements. A leaked count would make `close` wait forever.
pub struct InFlightGuard(std::sync::Arc<InFlight>);

impl InFlight {
    pub(super) fn enter(self: &std::sync::Arc<Self>) -> InFlightGuard {
        self.count.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        InFlightGuard(std::sync::Arc::clone(self))
    }

    /// Resolves once no request is running.
    pub(super) async fn wait_idle(&self) {
        loop {
            // Registered before the check: a request that finishes in between
            // would otherwise notify nobody and leave this waiting for a
            // decrement that already happened.
            let idle = self.idle.notified();
            if self.count.load(std::sync::atomic::Ordering::Acquire) == 0 {
                return;
            }
            idle.await;
        }
    }
}

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        if self
            .0
            .count
            .fetch_sub(1, std::sync::atomic::Ordering::AcqRel)
            == 1
        {
            self.0.idle.notify_waiters();
        }
    }
}

/// A trusted peer: a single address, or a network in CIDR form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrustedProxy {
    network: std::net::IpAddr,
    prefix: u8,
}

impl TrustedProxy {
    /// Parses `10.0.0.1` or `10.0.0.0/8`. A bare address is the network that
    /// contains only itself.
    pub fn parse(value: &str) -> Option<Self> {
        let (address, prefix) = match value.split_once('/') {
            Some((address, prefix)) => (address, Some(prefix)),
            None => (value, None),
        };
        let network: std::net::IpAddr = address.trim().parse().ok()?;
        let full = if network.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            None => full,
            Some(prefix) => {
                let prefix: u8 = prefix.trim().parse().ok()?;
                if prefix > full {
                    return None;
                }
                prefix
            }
        };
        Some(Self { network, prefix })
    }

    pub fn contains(&self, address: std::net::IpAddr) -> bool {
        match (self.network, address) {
            (std::net::IpAddr::V4(network), std::net::IpAddr::V4(address)) => {
                Self::same_prefix(&network.octets(), &address.octets(), self.prefix)
            }
            (std::net::IpAddr::V6(network), std::net::IpAddr::V6(address)) => {
                Self::same_prefix(&network.octets(), &address.octets(), self.prefix)
            }
            // A v4 address is not in a v6 network and the reverse, so a mapped
            // address never matches by accident.
            _ => false,
        }
    }

    fn same_prefix(network: &[u8], address: &[u8], prefix: u8) -> bool {
        let whole = usize::from(prefix / 8);
        if network[..whole] != address[..whole] {
            return false;
        }
        let bits = prefix % 8;
        if bits == 0 {
            return true;
        }
        let mask = 0xffu8 << (8 - bits);
        network[whole] & mask == address[whole] & mask
    }
}

pub(super) fn text(value: &TyrusString) -> Result<String, ()> {
    if value.is_null() {
        return Err(());
    }
    Ok(unsafe { value.as_str() }.to_owned())
}
