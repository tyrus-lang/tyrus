//! The HTTP client behind `fetch`.
//!
//! A response is a handle rather than a struct, so `text()` and `bytes()` can
//! be two views of one body instead of two copies of it stored side by side.
//! The body is read into memory when the request finishes, bounded before a
//! byte of it is kept; streaming is a separate contract that needs cancellation
//! and backpressure, which this does not have.
//!
//! A status is not a failure. `4xx` and `5xx` arrive as an ordinary response
//! with `ok` false, because the request reached a server and got an answer:
//! collapsing that into the same rejection as a DNS failure would leave a
//! program unable to tell "the server said no" from "there was no server".

use crate::abi::TyrusArray;
use crate::promise::{PromiseReference, TyrusPromise};
use crate::stream::{byte_readable_stream, take_owned_readable_stream, TyrusReadableStream};
use axum::body::Bytes;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::time::Duration;
use tyrus_string::TyrusString;

/// One request header, as generated code lays it out.
#[repr(C)]
pub struct HttpHeader {
    pub name: TyrusString,
    pub value: TyrusString,
}

/// What `fetch` was asked to do, beyond the URL.
///
/// Every field is the language ABI for an omitted option: a nullable pointer
/// for the boxed ones, `-1` for the numbers. The durations and byte sizes
/// arrive already parsed, because their text format is read during compilation
/// and the runtime must not carry a second parser that could disagree.
#[repr(C)]
pub struct FetchOptions {
    pub method: *const TyrusString,
    pub headers: *const TyrusArray,
    pub body: *const TyrusString,
    pub timeout_millis: i64,
    pub max_body_bytes: i64,
    pub redirects: i64,
    pub body_stream: *const TyrusReadableStream,
}

enum RequestBody {
    Text(String),
    Stream(std::sync::Arc<TyrusReadableStream>),
}

/// Owns the readable side while an outbound request pulls it. The application
/// can retain a separate handle, so dropping the transport must explicitly
/// close this reader to wake a producer blocked by backpressure.
struct HttpRequestStreamSource(std::sync::Arc<TyrusReadableStream>);

impl Drop for HttpRequestStreamSource {
    fn drop(&mut self) {
        crate::stream::close_owned_byte_stream(&self.0);
    }
}

/// How much of a response body is kept when the caller does not say.
pub const DEFAULT_MAX_BODY_BYTES: u64 = 8 * 1024 * 1024;

/// How many redirects are followed when the caller does not say.
///
/// Not zero, because following them is what a caller expects, and not unbounded,
/// because a server that redirects to itself would otherwise never end.
pub const DEFAULT_REDIRECTS: i64 = 5;

/// The bounded hand-off between the HTTP transport and a program reading a
/// streamed response. It is large enough for useful network throughput while
/// still making a slow reader stop the socket from filling memory.
const HTTP_STREAM_BUFFER_BYTES: usize = 64 * 1024;

/// A response the program holds: its head, and the body already read.
pub struct HttpClientResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// A response whose body remains in the transport until the program reads its
/// `ReadableStream`. The response owns one stream reference and the request
/// task; a reader receives a second reference, so it can finish safely after
/// the response itself is closed.
pub struct HttpClientStreamResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    stream: *const TyrusReadableStream,
    request: tokio::task::AbortHandle,
}

impl Drop for HttpClientStreamResponse {
    fn drop(&mut self) {
        // `stream()` gives the program another ownership reference. That
        // reader is a complete transfer capability, so releasing the response
        // head must not tear down a download it still owns. If no reader was
        // retained, the response was the last owner and aborting promptly
        // closes the underlying request instead of leaving it in flight.
        if unsafe { !crate::stream::readable_stream_has_other_owner(self.stream) } {
            self.request.abort();
        }
        unsafe { crate::stream::tyrus_readable_stream_free(self.stream) };
    }
}

/// The client for a redirect limit, built once per distinct limit.
///
/// A pool that is rebuilt per request is not a pool. That is exactly what this
/// started as: the redirect policy belongs to a client rather than to a
/// request, so a client was built per call, and ten requests to one host opened
/// ten connections and, over HTTPS, performed ten handshakes.
///
/// Keyed by the limit because that is the only thing that varies, and a program
/// uses one or two distinct values. The clients live for the process, which is
/// what lets their connections outlive the request that opened them.
fn client_for(redirects: i64) -> reqwest::Client {
    static CLIENTS: std::sync::OnceLock<Mutex<HashMap<i64, reqwest::Client>>> =
        std::sync::OnceLock::new();
    let clients = CLIENTS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut clients = match clients.lock() {
        Ok(clients) => clients,
        Err(poisoned) => poisoned.into_inner(),
    };
    clients
        .entry(redirects)
        .or_insert_with(|| {
            // A redirect is a destination the program never wrote, which is
            // what makes it the interesting way to reach an internal address:
            // the caller asks for a public host and the answer points inward.
            // So each hop is checked exactly as the first URL was, and the
            // limit is enforced here rather than by `Policy::limited` because
            // one policy has to do both.
            let policy = if redirects <= 0 {
                // Not following is not the same as refusing: the caller asked
                // to be handed the `302` itself, and there is no second
                // destination to have an opinion about.
                reqwest::redirect::Policy::none()
            } else {
                let limit = redirects as usize;
                reqwest::redirect::Policy::custom(move |attempt| {
                    if !crate::fetch_policy::url_is_permitted(attempt.url()) {
                        return attempt.error(crate::fetch_policy::BlockedDestination);
                    }
                    if attempt.previous().len() > limit {
                        return attempt.error(TooManyRedirects);
                    }
                    attempt.follow()
                })
            };
            reqwest::Client::builder()
                .redirect(policy)
                // Standing in front of the system resolver is what closes DNS
                // rebinding: a name is checked by what it resolves to, at the
                // moment the connection is about to use it.
                .dns_resolver(std::sync::Arc::new(crate::fetch_policy::PolicyResolver))
                .build()
                .unwrap_or_default()
        })
        .clone()
}

/// Why a redirect chain ended, when it ended because it was too long.
///
/// `Policy::limited` would say this on its own, but the policy above has to
/// answer for the destination too, and a custom policy owns both answers.
#[derive(Debug)]
struct TooManyRedirects;

impl std::fmt::Display for TooManyRedirects {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("too many redirects")
    }
}

impl std::error::Error for TooManyRedirects {}

fn reject(promise: *mut TyrusPromise, code: &'static str, message: &'static str) {
    unsafe {
        crate::tyrus_promise_reject_pending_structured(
            promise,
            TyrusString::literal(code),
            TyrusString::literal(message),
        )
    };
}

/// The text of an error and of everything it wraps.
///
/// The transport reports a cause by wrapping it, so what a caller receives is
/// never the value that was raised; reading the chain is how the original one
/// is recognised again.
fn error_chain(error: &reqwest::Error) -> String {
    let mut source: Option<&(dyn std::error::Error + 'static)> = Some(error);
    let mut chain = String::new();
    while let Some(level) = source {
        chain.push_str(&level.to_string());
        chain.push('\n');
        source = level.source();
    }
    chain
}

/// Which refusal a transport failure is.
///
/// Each names something the caller can act on differently, and this used to
/// claim that while answering `ERR_HTTP_FETCH_CONNECT` to all three of them: a
/// name that does not resolve is usually a typo or a stale configuration, a
/// refused connection is often transient and worth retrying, and a handshake
/// that fails is a certificate or a protocol problem that retrying will not
/// change. A code that cannot tell them apart is a code the caller has to parse
/// `message` to use, which is the thing having a code is for.
///
/// The two named cases are read from the error chain, whose wording comes from
/// the transport rather than from here; the tests pin all three so a rename
/// shows up as a failure rather than as a wrong code. The remaining case is
/// decided structurally instead: what is left inside a connect failure to an
/// `https` URL is the handshake, and a plain `http` URL has no handshake to
/// fail, so it stays a connect failure whatever the wording says.
fn transport_failure(error: &reqwest::Error) -> (&'static str, &'static str) {
    let chain = error_chain(error);
    // Asked first, and about every kind of failure rather than only about a
    // connect one, because the refusal reaches here by two different routes: a
    // name whose addresses were all filtered fails as a resolution, and a
    // redirect into a refused destination fails as a redirect. Answering
    // `ERR_HTTP_FETCH_DNS` to the first would tell the caller their host name
    // is wrong when the truth is that their own policy refused it.
    if chain.contains(crate::fetch_policy::BLOCKED_MARKER) {
        return crate::fetch_policy::BLOCKED;
    }
    if error.is_timeout() {
        return ("ERR_HTTP_FETCH_TIMEOUT", "the request took too long");
    }
    if error.is_connect() {
        if chain.contains("dns error") {
            return ("ERR_HTTP_FETCH_DNS", "the host name could not be resolved");
        }
        let is_https = error
            .url()
            .is_some_and(|url| url.scheme().eq_ignore_ascii_case("https"));
        if is_https && !chain.contains("tcp connect error") {
            return (
                "ERR_HTTP_FETCH_TLS",
                "the secure connection could not be established",
            );
        }
        return (
            "ERR_HTTP_FETCH_CONNECT",
            "the connection to the server failed",
        );
    }
    if error.is_redirect() {
        return (
            "ERR_HTTP_FETCH_REDIRECT",
            "the request was redirected more times than allowed",
        );
    }
    if error.is_body() || error.is_decode() {
        return ("ERR_HTTP_FETCH_BODY", "the response body could not be read");
    }
    ("ERR_HTTP_FETCH", "the request failed")
}

/// Reads a boxed optional string and frees the box with it.
unsafe fn take_optional_string(value: *const TyrusString) -> Option<String> {
    let boxed = value.as_ref()?;
    let text = boxed.as_str().to_owned();
    std::mem::replace(&mut *(value as *mut TyrusString), TyrusString::null()).release();
    libc::free(value.cast_mut().cast());
    Some(text)
}

/// Reads the headers and frees the array and the box holding it.
unsafe fn take_headers(headers: *const TyrusArray) -> Vec<(String, String)> {
    let Some(array) = headers.as_ref() else {
        return Vec::new();
    };
    let mut read = Vec::new();
    if !array.data.is_null() && array.length > 0 && array.length <= array.capacity {
        let entries = array.data.cast::<HttpHeader>();
        for index in 0..array.length {
            let entry = &mut *entries.add(index);
            read.push((
                entry.name.as_str().to_owned(),
                entry.value.as_str().to_owned(),
            ));
            std::mem::replace(&mut entry.name, TyrusString::null()).release();
            std::mem::replace(&mut entry.value, TyrusString::null()).release();
        }
        libc::free(array.data.cast());
    }
    libc::free(headers.cast_mut().cast());
    read
}

/// Performs one request and settles the promise with the response.
///
/// Takes the options: every boxed field is an allocation generated code made
/// for this call and nothing else reads, and this is the only place that knows
/// the shape of all of them. Leaving them to the caller leaked one allocation
/// per option per request, which a client called in a loop turns into a program
/// that grows until it is killed; freeing them from generated code instead
/// meant emitting a walk with branches into the middle of an async state
/// machine, which is where the `await` on this very call suspends.
///
/// # Safety
///
/// `url` must be readable, and `options` must be null or address a live
/// [`FetchOptions`] whose boxed fields this call may free.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_fetch(
    url: TyrusString,
    options: *const FetchOptions,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    if url.is_null() {
        crate::tyrus_promise_retain(promise);
        let held = PromiseReference(promise as usize);
        crate::executor::executor().spawn(async move {
            let promise = held.0 as *mut TyrusPromise;
            reject(promise, "ERR_HTTP_FETCH_URL", "the request URL is empty");
        });
        return promise;
    }
    let url = url.as_str().to_owned();
    // Everything the options point at is read here, on the calling thread,
    // because the pointers are borrowed for exactly this call and the request
    // below outlives it.
    let (method, headers, body, timeout, max_body_bytes, redirects) = match options.as_ref() {
        None => (
            None,
            Vec::new(),
            None,
            None,
            DEFAULT_MAX_BODY_BYTES,
            DEFAULT_REDIRECTS,
        ),
        Some(options) => {
            let text = take_optional_string(options.body);
            let stream = (!options.body_stream.is_null())
                .then(|| take_owned_readable_stream(options.body_stream));
            (
                take_optional_string(options.method),
                take_headers(options.headers),
                stream
                    .map(RequestBody::Stream)
                    .or_else(|| text.map(RequestBody::Text)),
                (options.timeout_millis >= 0)
                    .then(|| Duration::from_millis(options.timeout_millis as u64)),
                if options.max_body_bytes >= 0 {
                    options.max_body_bytes as u64
                } else {
                    DEFAULT_MAX_BODY_BYTES
                },
                if options.redirects >= 0 {
                    options.redirects
                } else {
                    DEFAULT_REDIRECTS
                },
            )
        }
    };
    crate::tyrus_promise_retain(promise);
    // Held rather than released at the end of the body, because there may not
    // be an end: cancelling the request aborts this task, which drops the
    // future at whatever `await` it was sitting on, and nothing written after
    // that point runs. A guard is reached by the drop either way.
    let held = PromiseReference(promise as usize);
    let running = crate::executor::executor().spawn(async move {
        // The raw pointer is materialized after the await, not before: a raw
        // pointer held across a suspension makes the whole future non-`Send`,
        // and the executor cannot spawn one. The guard keeps a `usize` for the
        // same reason.
        let outcome = perform(
            url,
            method,
            headers,
            body,
            timeout,
            max_body_bytes,
            redirects,
        )
        .await;
        let promise = held.0 as *mut TyrusPromise;
        match outcome {
            Ok(response) => fulfill(promise, response),
            Err((code, message)) => reject(promise, code, message),
        }
    });
    // What stopping this request means.
    //
    // Without this the request is unstoppable: cancelling the task awaiting it
    // settles the promise and nothing else, so the transfer runs on, holding a
    // connection and filling a buffer that nobody will ever read, until the
    // process ends. Dropping the future is what closes the socket, and the
    // server sees the client go away.
    crate::tyrus_promise_on_cancel_request(
        promise,
        abort_request,
        Box::into_raw(Box::new(running.abort_handle())).cast(),
        Some(drop_abort_handle),
    );
    promise
}

/// Performs one request and resolves when its response head is available.
///
/// Unlike [`tyrus_http_fetch`], this leaves the body in the transport and
/// feeds it through a bounded `ReadableStream`. The promise still represents
/// the request head: transport failures before a response exists reject as
/// `HttpError`; a failure while reading the body fails the stream instead.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_fetch_stream(
    url: TyrusString,
    options: *const FetchOptions,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    if url.is_null() {
        crate::tyrus_promise_retain(promise);
        let held = PromiseReference(promise as usize);
        crate::executor::executor().spawn(async move {
            let promise = held.0 as *mut TyrusPromise;
            reject(promise, "ERR_HTTP_FETCH_URL", "the request URL is empty");
        });
        return promise;
    }
    let url = url.as_str().to_owned();
    let (method, headers, body, timeout, max_body_bytes, redirects) = match options.as_ref() {
        None => (
            None,
            Vec::new(),
            None,
            None,
            DEFAULT_MAX_BODY_BYTES,
            DEFAULT_REDIRECTS,
        ),
        Some(options) => {
            let text = take_optional_string(options.body);
            let stream = (!options.body_stream.is_null())
                .then(|| take_owned_readable_stream(options.body_stream));
            (
                take_optional_string(options.method),
                take_headers(options.headers),
                stream
                    .map(RequestBody::Stream)
                    .or_else(|| text.map(RequestBody::Text)),
                (options.timeout_millis >= 0)
                    .then(|| Duration::from_millis(options.timeout_millis as u64)),
                if options.max_body_bytes >= 0 {
                    options.max_body_bytes as u64
                } else {
                    DEFAULT_MAX_BODY_BYTES
                },
                if options.redirects >= 0 {
                    options.redirects
                } else {
                    DEFAULT_REDIRECTS
                },
            )
        }
    };
    crate::tyrus_promise_retain(promise);
    let held = PromiseReference(promise as usize);
    let running = crate::executor::executor().spawn(async move {
        let outcome = perform_stream(
            url,
            method,
            headers,
            body,
            timeout,
            max_body_bytes,
            redirects,
        )
        .await;
        let promise = held.0 as *mut TyrusPromise;
        match outcome {
            Ok(response) => fulfill_stream(promise, response),
            Err((code, message)) => reject(promise, code, message),
        }
    });
    crate::tyrus_promise_on_cancel_request(
        promise,
        abort_request,
        Box::into_raw(Box::new(running.abort_handle())).cast(),
        Some(drop_abort_handle),
    );
    promise
}

unsafe extern "C" fn abort_request(context: *mut c_void) {
    (*context.cast::<tokio::task::AbortHandle>()).abort();
}

unsafe extern "C" fn drop_abort_handle(context: *mut c_void) {
    drop(Box::from_raw(context.cast::<tokio::task::AbortHandle>()));
}

/// Converts an owned Tyrus request body into the transport body. The stream is
/// pulled only when the transport has room for another chunk, so a slow peer
/// propagates its backpressure through `read()` to the original producer.
fn request_body(body: RequestBody) -> reqwest::Body {
    match body {
        RequestBody::Text(text) => reqwest::Body::from(text),
        RequestBody::Stream(stream) => {
            reqwest::Body::wrap_stream(futures_util::stream::try_unfold(
                HttpRequestStreamSource(stream),
                |source| async move {
                    match crate::stream::read_owned_byte_stream(&source.0).await {
                        Ok(Some(chunk)) => Ok(Some((Bytes::from(chunk), source))),
                        Ok(None) => Ok(None),
                        Err(_) => Err(std::io::Error::new(
                            std::io::ErrorKind::BrokenPipe,
                            "the request body stream failed",
                        )),
                    }
                },
            ))
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn perform(
    url: String,
    method: Option<String>,
    headers: Vec<(String, String)>,
    body: Option<RequestBody>,
    timeout: Option<Duration>,
    max_body_bytes: u64,
    redirects: i64,
) -> Result<HttpClientResponse, (&'static str, &'static str)> {
    // A streamed request body is a one-shot producer. Following a redirect
    // would require replaying bytes that have already been consumed, so expose
    // the redirect response to the program instead of silently issuing a
    // second request with a partial body.
    let redirects = if matches!(body.as_ref(), Some(RequestBody::Stream(_))) {
        0
    } else {
        redirects
    };
    let method = match method.as_deref() {
        None => reqwest::Method::GET,
        Some(name) => reqwest::Method::from_bytes(name.as_bytes())
            .map_err(|_| ("ERR_HTTP_FETCH_METHOD", "the request method is not valid"))?,
    };
    // Two calls in one program can want different redirect answers, and the
    // policy belongs to a client, so there is a client per limit rather than a
    // client per call.
    let client = client_for(redirects);
    let mut request = client.request(method, &url);
    for (name, value) in headers {
        request = request.header(name, value);
    }
    if let Some(body) = body {
        request = request.body(request_body(body));
    }
    if let Some(timeout) = timeout {
        request = request.timeout(timeout);
    }
    let request = request
        .build()
        .map_err(|_| ("ERR_HTTP_FETCH_URL", "the request URL is not valid"))?;
    // A URL that names an address outright never reaches a resolver, so the
    // resolver's filter cannot see it. `http://169.254.169.254/` is exactly
    // that shape, and it is the destination this whole policy exists for.
    if !crate::fetch_policy::url_is_permitted(request.url()) {
        return Err(crate::fetch_policy::BLOCKED);
    }
    let response = client
        .execute(request)
        .await
        .map_err(|error| transport_failure(&error))?;
    let status = response.status().as_u16();
    let head = response
        .headers()
        .iter()
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.as_str().to_owned(), value.to_owned()))
        })
        .collect::<Vec<_>>();
    // The declared length is checked before the body is read, so an oversized
    // response costs nothing beyond its head; the read is bounded again below
    // for a server that did not declare one or lied about it.
    if response
        .content_length()
        .is_some_and(|length| length > max_body_bytes)
    {
        return Err((
            "ERR_HTTP_FETCH_BODY_TOO_LARGE",
            "the response body is larger than the caller allows",
        ));
    }
    let body = read_bounded_body(response, max_body_bytes).await?;
    Ok(HttpClientResponse {
        status,
        headers: head,
        body,
    })
}

/// Starts a streamed response after its status and headers have arrived.
#[allow(clippy::too_many_arguments)]
async fn perform_stream(
    url: String,
    method: Option<String>,
    headers: Vec<(String, String)>,
    body: Option<RequestBody>,
    timeout: Option<Duration>,
    max_body_bytes: u64,
    redirects: i64,
) -> Result<HttpClientStreamResponse, (&'static str, &'static str)> {
    // A streamed request body is not replayable. Preserve the redirect head
    // for the same reason as the buffered-response path above.
    let redirects = if matches!(body.as_ref(), Some(RequestBody::Stream(_))) {
        0
    } else {
        redirects
    };
    let method = match method.as_deref() {
        None => reqwest::Method::GET,
        Some(name) => reqwest::Method::from_bytes(name.as_bytes())
            .map_err(|_| ("ERR_HTTP_FETCH_METHOD", "the request method is not valid"))?,
    };
    let client = client_for(redirects);
    let mut request = client.request(method, &url);
    for (name, value) in headers {
        request = request.header(name, value);
    }
    if let Some(body) = body {
        request = request.body(request_body(body));
    }
    if let Some(timeout) = timeout {
        request = request.timeout(timeout);
    }
    let request = request
        .build()
        .map_err(|_| ("ERR_HTTP_FETCH_URL", "the request URL is not valid"))?;
    if !crate::fetch_policy::url_is_permitted(request.url()) {
        return Err(crate::fetch_policy::BLOCKED);
    }
    let response = client
        .execute(request)
        .await
        .map_err(|error| transport_failure(&error))?;
    if response
        .content_length()
        .is_some_and(|length| length > max_body_bytes)
    {
        return Err((
            "ERR_HTTP_FETCH_BODY_TOO_LARGE",
            "the response body is larger than the caller allows",
        ));
    }
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.as_str().to_owned(), value.to_owned()))
        })
        .collect::<Vec<_>>();
    let (stream, producer) = byte_readable_stream(HTTP_STREAM_BUFFER_BYTES);
    let request = crate::executor::executor().spawn(async move {
        let mut response = response;
        let mut received = 0_u64;
        loop {
            let chunk = match response.chunk().await {
                Ok(Some(chunk)) => chunk,
                Ok(None) => {
                    producer.close();
                    return;
                }
                Err(_) => {
                    producer.fail();
                    return;
                }
            };
            received = received.saturating_add(chunk.len() as u64);
            if received > max_body_bytes {
                producer.fail();
                return;
            }
            // The transport decides how much of the body arrives at once, and
            // it coalesces: a busy machine reads the socket late, so what the
            // body yields in one piece grows with load. The stream's capacity
            // is a backpressure bound, not a limit on what may arrive, and a
            // piece larger than it is refused outright rather than made to
            // wait. Splitting is what keeps a transfer from depending on how
            // the bytes happened to be grouped, which is not something the
            // program can see or control.
            for piece in chunk.chunks(HTTP_STREAM_BUFFER_BYTES) {
                if producer.write(piece.to_vec()).await.is_err() {
                    producer.fail();
                    return;
                }
            }
        }
    });
    Ok(HttpClientStreamResponse {
        status,
        headers,
        stream,
        request: request.abort_handle(),
    })
}

/// Reads the body a chunk at a time, stopping at the limit.
///
/// Not `bytes()`: that reads to the end first and checks afterwards, which is
/// the opposite of a limit. A server that declares no length, or declares a
/// small one and sends more, is stopped here rather than after it has filled
/// memory.
async fn read_bounded_body(
    mut response: reqwest::Response,
    max_body_bytes: u64,
) -> Result<Vec<u8>, (&'static str, &'static str)> {
    let mut body = Vec::new();
    loop {
        let chunk = response
            .chunk()
            .await
            .map_err(|error| transport_failure(&error))?;
        let Some(chunk) = chunk else {
            return Ok(body);
        };
        if body.len() as u64 + chunk.len() as u64 > max_body_bytes {
            return Err((
                "ERR_HTTP_FETCH_BODY_TOO_LARGE",
                "the response body is larger than the caller allows",
            ));
        }
        body.extend_from_slice(&chunk);
    }
}

fn fulfill(promise: *mut TyrusPromise, response: HttpClientResponse) {
    let handle = Box::into_raw(Box::new(response));
    let payload = Box::into_raw(Box::new(handle));
    unsafe {
        crate::tyrus_promise_fulfill_owned(promise, payload.cast(), Some(drop_response_payload))
    };
}

fn fulfill_stream(promise: *mut TyrusPromise, response: HttpClientStreamResponse) {
    let handle = Box::into_raw(Box::new(response));
    let payload = Box::into_raw(Box::new(handle));
    unsafe {
        crate::tyrus_promise_fulfill_owned(
            promise,
            payload.cast(),
            Some(drop_stream_response_payload),
        )
    };
}

unsafe extern "C" fn drop_response_payload(value: *mut c_void) {
    if value.is_null() {
        return;
    }
    let slot = Box::from_raw(value.cast::<*mut HttpClientResponse>());
    if !slot.is_null() {
        drop(Box::from_raw(*slot));
    }
}

unsafe extern "C" fn drop_stream_response_payload(value: *mut c_void) {
    if value.is_null() {
        return;
    }
    let slot = Box::from_raw(value.cast::<*mut HttpClientStreamResponse>());
    if !slot.is_null() {
        drop(Box::from_raw(*slot));
    }
}

/// The status the server answered with.
///
/// # Safety
///
/// `handle` must be a live response handle.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_client_response_status(handle: *mut c_void) -> i32 {
    handle
        .cast::<HttpClientResponse>()
        .as_ref()
        .map_or(0, |response| i32::from(response.status))
}

/// Whether the status is one the server used to say it succeeded.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_client_response_ok(handle: *mut c_void) -> bool {
    handle
        .cast::<HttpClientResponse>()
        .as_ref()
        .is_some_and(|response| (200..300).contains(&response.status))
}

/// One response header by name, as a `string?`.
///
/// The box is built here rather than by generated code, which is the
/// convention every other optional string crossing this ABI already follows: a
/// null pointer is the absent one, and a present one owns its text. Boxing on
/// the other side needed a branch on a null string and a decision about who
/// frees it, and got both wrong before this.
///
/// Matched without regard to case, which is what the protocol says a header
/// name is; a caller that wrote `Content-Type` and a server that sent
/// `content-type` mean the same header.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_client_response_header(
    handle: *mut c_void,
    name: TyrusString,
) -> *const TyrusString {
    let (Some(response), false) = (handle.cast::<HttpClientResponse>().as_ref(), name.is_null())
    else {
        return std::ptr::null();
    };
    let wanted = name.as_str().to_ascii_lowercase();
    let Some((_, value)) = response
        .headers
        .iter()
        .find(|(header, _)| header.eq_ignore_ascii_case(&wanted))
    else {
        return std::ptr::null();
    };
    let boxed = libc::malloc(std::mem::size_of::<TyrusString>()).cast::<TyrusString>();
    if boxed.is_null() {
        return std::ptr::null();
    }
    boxed.write(crate::strings::alloc_string(value));
    boxed
}

/// The body as text.
///
/// A body that is not UTF-8 gets replacement characters rather than being cut
/// short, which is the same answer a request body gets on the server side: this
/// is the text view, and `bytes` is the one that keeps every byte.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_client_response_text(handle: *mut c_void) -> TyrusString {
    handle
        .cast::<HttpClientResponse>()
        .as_ref()
        .map(|response| crate::strings::alloc_string(&String::from_utf8_lossy(&response.body)))
        .unwrap_or_else(TyrusString::null)
}

/// The body as the bytes that arrived, copied into an array the caller owns.
///
/// # Safety
///
/// `output` must address writable `TyrusArray` storage.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_client_response_bytes(
    handle: *mut c_void,
    output: *mut TyrusArray,
) {
    let Some(output) = output.as_mut() else {
        return;
    };
    let empty = TyrusArray {
        data: std::ptr::null_mut(),
        length: 0,
        capacity: 0,
    };
    let Some(response) = handle.cast::<HttpClientResponse>().as_ref() else {
        *output = empty;
        return;
    };
    if response.body.is_empty() {
        *output = empty;
        return;
    }
    let length = response.body.len();
    let data = libc::malloc(length).cast::<u8>();
    if data.is_null() {
        crate::panic::tyrus_panic(c"a response body did not fit in memory".as_ptr());
    }
    std::ptr::copy_nonoverlapping(response.body.as_ptr(), data, length);
    *output = TyrusArray {
        data,
        length,
        capacity: length,
    };
}

/// Releases the response.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_client_response_free(handle: *mut c_void) {
    if handle.is_null() {
        return;
    }
    drop(Box::from_raw(handle.cast::<HttpClientResponse>()));
}

/// The status of a streamed response.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_client_stream_response_status(handle: *mut c_void) -> i32 {
    handle
        .cast::<HttpClientStreamResponse>()
        .as_ref()
        .map_or(0, |response| i32::from(response.status))
}

/// Whether the status of a streamed response is successful.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_client_stream_response_ok(handle: *mut c_void) -> bool {
    handle
        .cast::<HttpClientStreamResponse>()
        .as_ref()
        .is_some_and(|response| (200..300).contains(&response.status))
}

/// Looks up one header on a streamed response.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_client_stream_response_header(
    handle: *mut c_void,
    name: TyrusString,
) -> *const TyrusString {
    let (Some(response), false) = (
        handle.cast::<HttpClientStreamResponse>().as_ref(),
        name.is_null(),
    ) else {
        return std::ptr::null();
    };
    let wanted = name.as_str().to_ascii_lowercase();
    let Some((_, value)) = response
        .headers
        .iter()
        .find(|(header, _)| header.eq_ignore_ascii_case(&wanted))
    else {
        return std::ptr::null();
    };
    let boxed = libc::malloc(std::mem::size_of::<TyrusString>()).cast::<TyrusString>();
    if boxed.is_null() {
        return std::ptr::null();
    }
    boxed.write(crate::strings::alloc_string(value));
    boxed
}

/// Gives the caller a retained reference to the streamed body.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_client_stream_response_stream(
    handle: *mut c_void,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    let Some(response) = handle.cast::<HttpClientStreamResponse>().as_ref() else {
        crate::tyrus_promise_fulfill_owned(promise, std::ptr::null_mut(), None);
        return promise;
    };
    let stream = crate::stream::tyrus_readable_stream_retain(response.stream);
    let payload = Box::into_raw(Box::new(stream));
    crate::tyrus_promise_fulfill_owned(promise, payload.cast(), Some(drop_readable_stream_payload));
    promise
}

unsafe extern "C" fn drop_readable_stream_payload(value: *mut c_void) {
    if value.is_null() {
        return;
    }
    let stream = *Box::from_raw(value.cast::<*const TyrusReadableStream>());
    crate::stream::tyrus_readable_stream_free(stream);
}

/// Releases a streamed response, aborting its transport if a body read remains
/// in flight.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_client_stream_response_free(handle: *mut c_void) {
    if !handle.is_null() {
        drop(Box::from_raw(handle.cast::<HttpClientStreamResponse>()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn closing_a_stream_response_keeps_a_retained_body_reader_alive() {
        let (stream, producer) = crate::stream::byte_readable_stream(64);
        let transport = crate::executor::executor().spawn(async move {
            tokio::time::sleep(Duration::from_millis(20)).await;
            producer.write(vec![7, 0, 9]).await.unwrap();
            producer.close();
        });
        let response = HttpClientStreamResponse {
            status: 200,
            headers: Vec::new(),
            stream,
            request: transport.abort_handle(),
        };
        let reader = unsafe { crate::stream::tyrus_readable_stream_retain(stream) };
        drop(response);

        let bytes = tokio::time::timeout(Duration::from_secs(1), unsafe {
            crate::stream::read_byte_stream(reader)
        })
        .await
        .expect("closing the response must not abort its retained reader")
        .unwrap();
        assert_eq!(bytes, Some(vec![7, 0, 9]));
        unsafe { crate::stream::tyrus_readable_stream_free(reader) };
    }

    #[tokio::test]
    async fn closing_a_stream_response_without_a_reader_aborts_its_transport() {
        let (stream, producer) = crate::stream::byte_readable_stream(64);
        let (started, started_at) = tokio::sync::oneshot::channel();
        let transport = crate::executor::executor().spawn(async move {
            let _ = started.send(());
            tokio::time::sleep(Duration::from_secs(5)).await;
            producer.write(vec![7]).await.unwrap();
            producer.close();
        });
        started_at.await.unwrap();
        let response = HttpClientStreamResponse {
            status: 200,
            headers: Vec::new(),
            stream,
            request: transport.abort_handle(),
        };
        drop(response);
        tokio::time::timeout(Duration::from_secs(1), transport)
            .await
            .expect("closing an unclaimed response must abort its transport")
            .unwrap_err();
    }

    #[tokio::test]
    async fn dropping_an_outbound_request_source_cancels_its_retained_producer() {
        let (stream, producer) = crate::stream::byte_readable_stream(64);
        let source =
            HttpRequestStreamSource(unsafe { crate::stream::take_owned_readable_stream(stream) });
        // Keep the application's handle alive. Cancellation belongs to the
        // transport reader rather than being delayed until every alias drops.
        let retained = unsafe { crate::stream::tyrus_readable_stream_retain(stream) };
        drop(source);
        assert_eq!(
            producer.write(vec![7]).await.unwrap_err().code,
            "ERR_STREAM_CLOSED"
        );
        unsafe { crate::stream::tyrus_readable_stream_free(retained) };
    }
}
