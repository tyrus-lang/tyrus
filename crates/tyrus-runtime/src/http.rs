//! Native HTTP routing, handler dispatch, and server lifecycle.

use super::*;
use crate::abi::TyrusArray;
use crate::temporal::{Duration as TemporalDuration, Instant};
use axum::body::HttpBody as AxumHttpBody;
use futures_util::StreamExt;
use http_body::{Frame, SizeHint};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::task::{Context, Poll};
use std::time::{Instant as StdInstant, UNIX_EPOCH};
use tyrus_string::TyrusString;

const MAX_RATE_LIMIT_BUCKETS: usize = 10_000;

/// How much of a full bucket table one eviction pass clears, as a divisor of
/// its capacity. Clearing a slice rather than a single entry is what keeps the
/// scan off every request of an address flood; see `evict_oldest_batch`.
const RATE_LIMIT_EVICTION_DIVISOR: usize = 16;
const MIN_COMPRESSIBLE_RESPONSE_BYTES: usize = 1024;
const HTTP_STREAM_BUFFER_BYTES: usize = 64 * 1024;

static NEXT_REQUEST_ID: AtomicU64 = AtomicU64::new(1);
#[derive(Clone)]
pub(crate) struct RequestId(pub(crate) String);

pub(crate) fn next_request_id() -> RequestId {
    const BASE64_URL: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    request_id_from_counter(NEXT_REQUEST_ID.fetch_add(1, Ordering::Relaxed), BASE64_URL)
}

pub(crate) fn request_id_from_counter(value: u64, alphabet: &[u8; 64]) -> RequestId {
    let bytes = value.to_be_bytes();
    let first = bytes.iter().position(|byte| *byte != 0).unwrap_or(7);
    let bytes = &bytes[first..];
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0];
        let second = *chunk.get(1).unwrap_or(&0);
        let third = *chunk.get(2).unwrap_or(&0);
        encoded.push(alphabet[usize::from(first >> 2)] as char);
        encoded.push(alphabet[usize::from((first & 0b0000_0011) << 4 | second >> 4)] as char);
        if chunk.len() > 1 {
            encoded.push(alphabet[usize::from((second & 0b0000_1111) << 2 | third >> 6)] as char);
        }
        if chunk.len() > 2 {
            encoded.push(alphabet[usize::from(third & 0b0011_1111)] as char);
        }
    }
    RequestId(format!("req-{encoded}"))
}

pub(crate) fn should_observe_response(logger: bool, hooks: &[HttpResponseHook]) -> bool {
    logger || !hooks.is_empty()
}

fn temporal_duration(elapsed: Duration) -> TemporalDuration {
    let seconds = i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX);
    let nanoseconds = elapsed.subsec_nanos();
    TemporalDuration {
        years: 0,
        months: 0,
        weeks: 0,
        days: 0,
        hours: 0,
        minutes: 0,
        seconds,
        milliseconds: i64::from(nanoseconds / 1_000_000),
        microseconds: i64::from((nanoseconds / 1_000) % 1_000),
        nanoseconds: i64::from(nanoseconds % 1_000),
    }
}

struct ResponseObservation {
    request_id: RequestId,
    method: Method,
    path: String,
    status: StatusCode,
    started: StdInstant,
    logger: bool,
    hooks: Arc<[HttpResponseHook]>,
}

impl ResponseObservation {
    fn complete(self) {
        let elapsed = self.started.elapsed();
        let duration_millis = elapsed.as_millis();
        let status = self.status.as_u16();
        if self.logger {
            eprintln!(
                "{}",
                serde_json::json!({
                    "event": "http.access",
                    "requestId": self.request_id.0,
                    "method": self.method.as_str(),
                    "path": self.path,
                    "status": status,
                    "durationMs": duration_millis,
                })
            );
        }
        if self.hooks.is_empty() {
            return;
        }
        let duration = temporal_duration(elapsed);
        let lend =
            |text: &str| unsafe { TyrusString::lend(text) }.unwrap_or_else(TyrusString::null);
        let access = HttpAccessLog {
            request_id: lend(&self.request_id.0),
            method: lend(self.method.as_str()),
            path: lend(&self.path),
            status: i32::from(status),
            duration,
        };
        for hook in self.hooks.iter().copied() {
            unsafe { hook(&access) };
        }
    }
}

struct ObservedBody {
    body: Body,
    observation: Option<ResponseObservation>,
}

impl ObservedBody {
    fn complete(&mut self) {
        if let Some(observation) = self.observation.take() {
            observation.complete();
        }
    }
}

impl Drop for ObservedBody {
    fn drop(&mut self) {
        self.complete();
    }
}

impl AxumHttpBody for ObservedBody {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        let this = self.get_mut();
        let frame = Pin::new(&mut this.body).poll_frame(cx);
        if matches!(frame, Poll::Ready(None) | Poll::Ready(Some(Err(_)))) {
            this.complete();
        }
        frame
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

pub(crate) fn observe_response(
    mut response: Response<Body>,
    request_id: &RequestId,
    method: &Method,
    path: &str,
    started: StdInstant,
    logger: bool,
    hooks: Arc<[HttpResponseHook]>,
) -> Response<Body> {
    if let Ok(value) = HeaderValue::from_str(&request_id.0) {
        response.headers_mut().insert("x-request-id", value);
    }
    let status = response.status();
    let (parts, body) = response.into_parts();
    Response::from_parts(
        parts,
        Body::new(ObservedBody {
            body,
            observation: Some(ResponseObservation {
                request_id: request_id.clone(),
                method: method.clone(),
                path: path.to_string(),
                status,
                started,
                logger,
                hooks,
            }),
        }),
    )
}

fn attach_request_id(mut response: Response<Body>, request_id: &RequestId) -> Response<Body> {
    if let Ok(value) = HeaderValue::from_str(&request_id.0) {
        response.headers_mut().insert("x-request-id", value);
    }
    response
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResponseEncoding {
    Brotli,
    Gzip,
}

impl ResponseEncoding {
    fn header_value(self) -> &'static str {
        match self {
            Self::Brotli => "br",
            Self::Gzip => "gzip",
        }
    }
}

fn query_method() -> Method {
    Method::from_bytes(b"QUERY").expect("QUERY is a valid HTTP method token")
}

fn is_query_method(method: &Method) -> bool {
    *method == query_method()
}

/// The response a route hands to generated code, with a lifetime independent of
/// the request future.
///
/// An async handler writes into this slot after `invoke` has already returned
/// its Promise, and `invoke`'s future can be dropped before that write lands: a
/// client that disconnects mid-request cancels it. A slot owned by that future
/// would be freed while the handler still held the pointer, so hanging up was
/// enough to make the server write into memory it had returned. Sharing the
/// slot with the task that waits for settlement is what keeps it alive for as
/// long as any writer can reach it.
struct ResponseSlot {
    response: std::cell::UnsafeCell<HttpResponse>,
    /// Whether the names of the request's cookies were filed under this slot,
    /// so a request that sent none never takes the lock to remove them.
    cookie_names: AtomicBool,
}

// SAFETY: the slot has one writer at a time. Generated code writes it until the
// handler's Promise settles, and the response is read only after settlement,
// which synchronizes those writes.
unsafe impl Send for ResponseSlot {}
unsafe impl Sync for ResponseSlot {}

impl ResponseSlot {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            response: std::cell::UnsafeCell::new(HttpResponse::empty()),
            cookie_names: AtomicBool::new(false),
        })
    }

    /// Files the names of the request's cookies under this slot, for
    /// `reply.clearCookies()`. The slot removes them when it is dropped.
    fn register_cookie_names(&self, names: Option<&Arc<[String]>>) {
        if let Some(names) = names {
            request_cookie_names_lock()
                .insert(reply_header_key(self.response.get()), Arc::clone(names));
            self.cookie_names.store(true, Ordering::Relaxed);
        }
    }

    fn as_ptr(&self) -> *mut HttpResponse {
        self.response.get()
    }

    /// Removes the response, leaving an empty one behind. What the caller gets
    /// it owns, and what stays has nothing left to release.
    ///
    /// # Safety
    ///
    /// Every writer must have finished.
    unsafe fn take(&self) -> HttpResponse {
        std::ptr::replace(self.response.get(), HttpResponse::empty())
    }
}

impl Drop for ResponseSlot {
    fn drop(&mut self) {
        // A cancelled request never reaches `finalize_response`, so this is the
        // only place its response and its reply metadata are released. The
        // metadata matters twice over: a leftover entry grows the map without
        // bound, and a later slot the allocator places at this address would
        // inherit the headers of a request that was abandoned.
        unregister_reply_writable(self.response.get());
        clear_reply_headers(self.response.get());
        if self.cookie_names.load(Ordering::Relaxed) {
            let _ = request_cookie_names_lock().remove(&reply_header_key(self.response.get()));
        }
        // SAFETY: the slot is being destroyed, so no writer remains.
        unsafe { (*self.response.get()).release() };
    }
}

/// Response headers are metadata owned by the native reply API, rather than a
/// field in the public `HttpResponse` ABI. Keeping them out of the ABI avoids
/// exposing a newline-delimited wire representation to generated programs.
type ReplyHeaders = HashMap<usize, Vec<(HeaderName, HeaderValue)>>;

static REPLY_HEADERS: LazyLock<Mutex<ReplyHeaders>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// The names of the cookies a request carried, filed under each response a
/// handler or preHandler writes, so `reply.clearCookies()` can expire them. A
/// reply only knows the request through this map: the `HttpResponse` ABI has no
/// room for it, and a function that takes only the reply has no request.
/// Requests without a `Cookie` header file nothing.
static REQUEST_COOKIE_NAMES: LazyLock<Mutex<HashMap<usize, Arc<[String]>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn request_cookie_names_lock() -> std::sync::MutexGuard<'static, HashMap<usize, Arc<[String]>>> {
    match REQUEST_COOKIE_NAMES.lock() {
        Ok(names) => names,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// The distinct, well-formed cookie names of every `Cookie` header, in the
/// order they were sent. A name that could not be written back into a
/// `Set-Cookie` header is left out, since it could not be expired either.
fn request_cookie_names(headers: &axum::http::HeaderMap) -> Option<Arc<[String]>> {
    let mut seen = std::collections::HashSet::new();
    let mut names = Vec::new();
    for header in headers.get_all(axum::http::header::COOKIE) {
        let Ok(header) = header.to_str() else {
            continue;
        };
        for pair in header.split(';') {
            let name = pair.trim().split('=').next().unwrap_or_default();
            if valid_cookie_name(name) && seen.insert(name) {
                names.push(name.to_string());
            }
        }
    }
    (!names.is_empty()).then(|| names.into())
}

/// Files the request's cookie names under a preHandler's response for as long
/// as the preHandler runs, and removes them however the call ends.
struct PreHandlerCookieNames(Option<usize>);

impl PreHandlerCookieNames {
    fn register(response: *const HttpResponse, names: Option<&Arc<[String]>>) -> Self {
        let Some(names) = names else {
            return Self(None);
        };
        let key = reply_header_key(response);
        request_cookie_names_lock().insert(key, Arc::clone(names));
        Self(Some(key))
    }
}

impl Drop for PreHandlerCookieNames {
    fn drop(&mut self) {
        if let Some(key) = self.0 {
            let _ = request_cookie_names_lock().remove(&key);
        }
    }
}

/// How many responses currently hold a request cookie named `name`. Tests ask
/// by a name only they send, so requests running concurrently in other tests
/// cannot change the answer.
#[cfg(test)]
pub(crate) fn request_cookie_names_holding(name: &str) -> usize {
    request_cookie_names_lock()
        .values()
        .filter(|names| names.iter().any(|held| held == name))
        .count()
}

/// A handler opens a writable reply before its Promise settles. This signal
/// lets the request future hand the response head and bounded body adapter to
/// Hyper immediately, so an `await writer.write(...)` can be relieved by the
/// socket rather than waiting for the handler to return first.
static REPLY_WRITABLE_OPEN: LazyLock<Mutex<HashMap<usize, ReplyWritableSignal>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Clone)]
struct ReplyWritableSignal {
    ready: Arc<tokio::sync::Notify>,
    opened: Arc<AtomicBool>,
}

fn register_reply_writable(response: *const HttpResponse) -> ReplyWritableSignal {
    let ready = Arc::new(tokio::sync::Notify::new());
    let opened = Arc::new(AtomicBool::new(false));
    let signal = ReplyWritableSignal {
        ready: Arc::clone(&ready),
        opened: Arc::clone(&opened),
    };
    let mut entries = REPLY_WRITABLE_OPEN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    entries.insert(reply_header_key(response), signal.clone());
    signal
}

fn unregister_reply_writable(response: *const HttpResponse) {
    let mut entries = REPLY_WRITABLE_OPEN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    entries.remove(&reply_header_key(response));
}

fn notify_reply_writable(response: *const HttpResponse) {
    let entries = REPLY_WRITABLE_OPEN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(signal) = entries.get(&reply_header_key(response)) {
        signal.opened.store(true, Ordering::Release);
        signal.ready.notify_one();
    }
}

#[derive(Clone, Copy)]
struct RateLimitBucket {
    updated_at: StdInstant,
    /// Token credit in nanosecond-token units. One request costs one full
    /// window, while credit refills continuously at `max / window` tokens.
    credit: u128,
    /// Consecutive requests that exceeded this identity's own bucket.
    /// Aggregate exhaustion is deliberately not counted here: a busy server
    /// must not ban an otherwise well-behaved client.
    exceedances: u64,
    banned_until: Option<StdInstant>,
}

impl RateLimitBucket {
    /// Whether this identity is serving a ban that has not run out yet.
    fn is_banned_at(&self, now: StdInstant) -> bool {
        self.banned_until.is_some_and(|until| now < until)
    }
}

struct RateLimiterState {
    buckets: HashMap<IpAddr, RateLimitBucket>,
    global: Option<RateLimitBucket>,
}

/// Bounded per-client token buckets with an optional aggregate bucket.
///
/// One of these is built per route that declares `config.rateLimit`, and one
/// more for the router policy that covers every route without its own. They
/// count separately on purpose: a route's own limit replaces the server-wide
/// default for that route rather than applying on top of it, so a route can be
/// looser as easily as it can be stricter.
pub(crate) struct RateLimiter {
    max: u64,
    global_max: Option<u64>,
    window: Duration,
    capacity: u128,
    global_capacity: Option<u128>,
    window_nanos: u128,
    ban: Option<u64>,
    ban_window: Duration,
    state: Mutex<RateLimiterState>,
}

impl RateLimiter {
    #[cfg(test)]
    pub(crate) fn new_with_global(max: i64, window_millis: i64, global_max: i64) -> Arc<Self> {
        Self::new_with_ban(max, window_millis, global_max, -1, -1)
    }

    pub(crate) fn new_with_ban(
        max: i64,
        window_millis: i64,
        global_max: i64,
        ban: i64,
        ban_window_millis: i64,
    ) -> Arc<Self> {
        // Invalid dynamic values fail closed. Literal values are rejected by the
        // type checker, but a runtime value must never silently disable a
        // declared rate limiter.
        let max = u64::try_from(max).unwrap_or(0);
        let window_millis = u64::try_from(window_millis).unwrap_or(0).max(1);
        let window = Duration::from_millis(window_millis);
        let window_nanos = window.as_nanos().max(1);
        let capacity = u128::from(max).saturating_mul(window_nanos);
        let global_max = (global_max >= 0).then(|| u64::try_from(global_max).unwrap_or(0));
        let global_capacity = global_max.map(|max| u128::from(max).saturating_mul(window_nanos));
        let ban = (ban >= 0).then(|| u64::try_from(ban).unwrap_or(0));
        let ban_window = Duration::from_millis(
            u64::try_from(ban_window_millis)
                .ok()
                .filter(|_| ban.is_some())
                .unwrap_or(window_millis),
        );
        Arc::new(Self {
            max,
            global_max,
            window,
            capacity,
            global_capacity,
            window_nanos,
            ban,
            ban_window,
            state: Mutex::new(RateLimiterState {
                buckets: HashMap::new(),
                global: None,
            }),
        })
    }

    pub(crate) fn allow(&self, peer: IpAddr) -> Result<(), RateLimitRejection> {
        self.allow_at(peer, StdInstant::now())
    }

    fn allow_at(&self, peer: IpAddr, now: StdInstant) -> Result<(), RateLimitRejection> {
        let mut state = match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => poisoned.into_inner(),
        };
        let RateLimiterState { buckets, global } = &mut *state;
        if !buckets.contains_key(&peer) && buckets.len() >= MAX_RATE_LIMIT_BUCKETS {
            // A bucket serving a live ban is kept whatever its age. It is the
            // one record whose whole purpose is to outlive the window, and it
            // is also the stalest thing in the table, because a banned request
            // is refused before the refill that would move `updated_at`. Both
            // sweeps below used to pick it first, so a ban ended the moment the
            // table filled up, which an attacker provokes by arriving from
            // enough addresses: the defence undid itself exactly when it was
            // needed.
            buckets.retain(|_, bucket| {
                bucket.is_banned_at(now) || now.duration_since(bucket.updated_at) < self.window
            });
            // Every bucket is still active, so nothing expired. The oldest ones
            // give way. Refusing the new client instead would turn
            // the limiter into the attack: filling the table from many
            // addresses would answer 429 to every address the server had not
            // seen yet, which is a denial of service delivered by the defence.
            // Losing the oldest window costs that one client its history.
            //
            // They go in one batch rather than one at a time. Removing a single
            // bucket per arrival means re-scanning the whole table on the next
            // arrival too, and the table is at its cap precisely while a flood
            // of new addresses is arriving, so that scan lands on every request
            // of the flood while the limiter's lock is held. One pass that
            // clears a slice of the table amortises to a constant per arrival.
            if buckets.len() >= MAX_RATE_LIMIT_BUCKETS {
                Self::evict_oldest_batch(buckets, now);
            }
        }
        let bucket = buckets.entry(peer).or_insert(RateLimitBucket {
            updated_at: now,
            credit: self.capacity,
            exceedances: 0,
            banned_until: None,
        });
        if let Some(until) = bucket.banned_until {
            if now < until {
                // Keeping the record current is what stops the sweep above from
                // treating a ban in progress as an abandoned bucket.
                bucket.updated_at = now;
                return Err(RateLimitRejection::Banned(until.duration_since(now)));
            }
            bucket.banned_until = None;
            bucket.exceedances = 0;
        }
        Self::refill(bucket, now, self.max, self.capacity);
        if let (Some(global_max), Some(global_capacity)) = (self.global_max, self.global_capacity) {
            let global = global.get_or_insert(RateLimitBucket {
                updated_at: now,
                credit: global_capacity,
                exceedances: 0,
                banned_until: None,
            });
            Self::refill(global, now, global_max, global_capacity);
            let identity_retry = Self::retry_after(bucket, self.window_nanos, self.max);
            let global_retry = Self::retry_after(global, self.window_nanos, global_max);
            if identity_retry.is_some() || global_retry.is_some() {
                if let Some(retry) = global_retry {
                    return Err(RateLimitRejection::Limited(retry));
                }
                return Err(self.reject_identity(
                    bucket,
                    identity_retry.expect("identity limit is rejected"),
                    now,
                ));
            }
            bucket.credit -= self.window_nanos;
            global.credit -= self.window_nanos;
            bucket.exceedances = 0;
            return Ok(());
        }
        if let Some(retry) = Self::retry_after(bucket, self.window_nanos, self.max) {
            return Err(self.reject_identity(bucket, retry, now));
        }
        bucket.credit -= self.window_nanos;
        bucket.exceedances = 0;
        Ok(())
    }

    fn reject_identity(
        &self,
        bucket: &mut RateLimitBucket,
        retry_after: Duration,
        now: StdInstant,
    ) -> RateLimitRejection {
        let Some(ban) = self.ban else {
            return RateLimitRejection::Limited(retry_after);
        };
        bucket.exceedances = bucket.exceedances.saturating_add(1);
        if bucket.exceedances > ban {
            bucket.banned_until = Some(now + self.ban_window);
            return RateLimitRejection::Banned(self.ban_window);
        }
        RateLimitRejection::Limited(retry_after)
    }

    /// Clears a slice of the least recently used buckets in a single pass.
    ///
    /// Buckets serving a live ban are passed over while any other candidate
    /// exists, for the reason given at the call site. When every bucket is
    /// banned there is nothing else to take, and bounded memory wins: the
    /// table cannot be allowed to grow without limit just because its entries
    /// are all under sanction.
    fn evict_oldest_batch(buckets: &mut HashMap<IpAddr, RateLimitBucket>, now: StdInstant) {
        let target = (MAX_RATE_LIMIT_BUCKETS / RATE_LIMIT_EVICTION_DIVISOR).max(1);
        let mut candidates = buckets
            .iter()
            .filter(|(_, bucket)| !bucket.is_banned_at(now))
            .map(|(peer, bucket)| (bucket.updated_at, *peer))
            .collect::<Vec<_>>();
        if candidates.is_empty() {
            candidates = buckets
                .iter()
                .map(|(peer, bucket)| (bucket.updated_at, *peer))
                .collect();
        }
        let target = target.min(candidates.len());
        if target == 0 {
            return;
        }
        // Only the oldest `target` have to be identified, not the whole order,
        // so the table is partitioned rather than sorted.
        candidates.select_nth_unstable(target - 1);
        let doomed = candidates[..target]
            .iter()
            .map(|(_, peer)| *peer)
            .collect::<Vec<_>>();
        for peer in doomed {
            buckets.remove(&peer);
        }
    }

    fn refill(bucket: &mut RateLimitBucket, now: StdInstant, max: u64, capacity: u128) {
        let elapsed = now.saturating_duration_since(bucket.updated_at).as_nanos();
        bucket.credit = refill_credit(bucket.credit, elapsed, max, capacity);
        bucket.updated_at = now;
    }

    fn retry_after(bucket: &RateLimitBucket, cost: u128, max: u64) -> Option<Duration> {
        retry_after_nanos(bucket.credit, cost, max).map(Duration::from_nanos)
    }
}

/// Refills a token bucket without exposing the clock or its lock to formal
/// verification. Credit is measured in nanosecond-token units and is always
/// capped at the bucket capacity.
fn refill_credit(credit: u128, elapsed_nanos: u128, max: u64, capacity: u128) -> u128 {
    credit
        .saturating_add(elapsed_nanos.saturating_mul(u128::from(max)))
        .min(capacity)
}

fn retry_after_nanos(credit: u128, cost: u128, max: u64) -> Option<u64> {
    (credit < cost).then(|| {
        let missing = cost - credit;
        let divisor = u128::from(max).max(1);
        let nanos = missing.saturating_add(divisor - 1) / divisor;
        u64::try_from(nanos).unwrap_or(u64::MAX)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RateLimitRejection {
    Limited(Duration),
    Banned(Duration),
}

fn empty_json_object() -> String {
    "{}".to_string()
}

/// Path params, query, headers and cookies carry text, so that is what reaches
/// the schema. Deciding the JSON type from the characters is what used to make
/// `?name=123` fail against `name: string`: the route's schema, not the request,
/// is what says how those bytes should be read, and the reader applies it.
fn http_text_value(value: &str) -> serde_json::Value {
    serde_json::Value::String(value.to_string())
}

fn object_json(object: serde_json::Map<String, serde_json::Value>) -> String {
    serde_json::Value::Object(object).to_string()
}

/// The parameters a route declares, resolved once when the route is registered.
///
/// A route's shape never changes, so scanning its path for `:name` segments
/// belongs at registration and not in the request path. Holding the segment
/// index alongside the name is what lets a request pick the value straight out
/// of its own path instead of walking both paths in step and testing every
/// segment for a prefix.
///
/// The empty case is the one worth naming: a static route like `/health` has no
/// parameters at all, and every request to it used to split the route, split the
/// path, zip them, test each segment, and then build an empty JSON object. Now
/// it answers with a constant.
#[derive(Debug, Default, Clone)]
pub(crate) struct RouteParams {
    /// `(segment index, parameter name)`, in the order they appear.
    names: Vec<(usize, String)>,
}

impl RouteParams {
    pub(crate) fn parse(route_path: &str) -> Self {
        let names = route_path
            .split('/')
            .enumerate()
            .filter_map(|(index, segment)| {
                segment
                    .strip_prefix(':')
                    .filter(|name| !name.is_empty())
                    .map(|name| (index, name.to_string()))
            })
            .collect();
        Self { names }
    }

    fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

pub(crate) fn path_params_json(params: &RouteParams, request_path: &str) -> String {
    if params.is_empty() {
        return empty_json_object();
    }
    let segments: Vec<&str> = request_path.split('/').collect();
    let mut object = serde_json::Map::new();
    for (index, name) in &params.names {
        let value = segments.get(*index).copied().unwrap_or_default();
        object.insert(name.clone(), http_text_value(&decode_url_component(value)));
    }
    object_json(object)
}

/// Decodes an URL form component without making malformed percent-encoding
/// change the incoming value. Query `+` represents a space, while `%2B`
/// remains a literal plus after percent decoding.
fn decode_url_component(value: &str) -> String {
    let value = value.replace('+', " ");
    super::strings_core::url_decode(&value)
}

pub(crate) fn query_json(query: &str) -> String {
    let mut object = serde_json::Map::new();
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let mut parts = pair.splitn(2, '=');
        let Some(key) = parts.next().filter(|key| !key.is_empty()) else {
            continue;
        };
        let key = decode_url_component(key);
        let value = http_text_value(&decode_url_component(parts.next().unwrap_or_default()));
        match object.entry(key) {
            serde_json::map::Entry::Vacant(entry) => {
                entry.insert(value);
            }
            serde_json::map::Entry::Occupied(mut entry) => match entry.get_mut() {
                serde_json::Value::Array(values) => values.push(value),
                previous => {
                    let previous = std::mem::replace(previous, serde_json::Value::Null);
                    *entry.get_mut() = serde_json::Value::Array(vec![previous, value]);
                }
            },
        }
    }
    object_json(object)
}

pub(crate) fn headers_json(headers: &axum::http::HeaderMap) -> String {
    let mut object = serde_json::Map::new();
    for (name, value) in headers {
        if let Ok(value) = value.to_str() {
            object.insert(
                name.as_str().to_ascii_lowercase(),
                serde_json::Value::String(value.to_string()),
            );
        }
    }
    object_json(object)
}

pub(crate) fn cookies_json(headers: &axum::http::HeaderMap) -> String {
    let mut object = serde_json::Map::new();
    let Some(cookie) = headers.get("cookie").and_then(|value| value.to_str().ok()) else {
        return object_json(object);
    };
    for cookie in cookie.split(';') {
        let mut parts = cookie.trim().splitn(2, '=');
        let Some(name) = parts.next().filter(|name| !name.is_empty()) else {
            continue;
        };
        object.insert(
            name.to_string(),
            serde_json::Value::String(parts.next().unwrap_or_default().to_string()),
        );
    }
    object_json(object)
}

fn cookie_value<'a>(headers: &'a axum::http::HeaderMap, expected: &str) -> Option<&'a str> {
    let cookie = headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
    cookie.split(';').find_map(|part| {
        let mut pair = part.trim().splitn(2, '=');
        let name = pair.next()?.trim();
        (name == expected).then(|| pair.next().unwrap_or_default())
    })
}

/// Compares untrusted token bytes without leaking the first unequal position.
/// Length is deliberately included: a different length is not a valid token,
/// while the loop still performs work for the longest supplied value.
fn csrf_tokens_match(cookie: &str, header: &str) -> bool {
    let mut different = cookie.len() ^ header.len();
    let longest = cookie.len().max(header.len());
    for index in 0..longest {
        let left = cookie.as_bytes().get(index).copied().unwrap_or(0);
        let right = header.as_bytes().get(index).copied().unwrap_or(0);
        different |= usize::from(left ^ right);
    }
    different == 0
}

fn csrf_protected_method(method: &Method) -> bool {
    !matches!(
        *method,
        Method::GET | Method::HEAD | Method::OPTIONS | Method::TRACE
    )
}

fn csrf_request_is_valid(headers: &axum::http::HeaderMap, csrf: &CsrfConfig) -> bool {
    let Some(cookie) = cookie_value(headers, &csrf.cookie) else {
        return false;
    };
    let Some(header) = headers
        .get(&csrf.header)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    csrf_tokens_match(cookie, header)
}

pub(crate) fn axum_route_path(path: &str) -> String {
    path.split('/')
        .map(|segment| {
            segment
                .strip_prefix(':')
                .map(|name| format!("{{{name}}}"))
                .unwrap_or_else(|| segment.to_string())
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn http_error_json(status: i32, code: &str, message: &str) -> String {
    serde_json::json!({
        "statusCode": status,
        "code": code,
        "message": message,
    })
    .to_string()
}

fn internal_server_error_response(reason: &str) -> Response<Body> {
    eprintln!("error: internal HTTP handler error: {reason}");
    let body = http_error_json(500, "internal_server_error", "Internal server error");
    Response::builder()
        .status(StatusCode::INTERNAL_SERVER_ERROR)
        .header("content-type", "application/json; charset=utf-8")
        .header("content-length", body.len())
        .body(Body::from(body))
        .unwrap()
}

pub(crate) fn rate_limited_response(retry_after: Duration) -> Response<Body> {
    let retry_after_seconds = retry_after
        .as_secs()
        .saturating_add(u64::from(retry_after.subsec_nanos() != 0))
        .max(1);
    let body = http_error_json(429, "rate_limit_exceeded", "Too many requests");
    Response::builder()
        .status(StatusCode::TOO_MANY_REQUESTS)
        .header("content-type", "application/json; charset=utf-8")
        .header("retry-after", retry_after_seconds.to_string())
        .header("content-length", body.len())
        .body(Body::from(body))
        .unwrap()
}

pub(crate) fn rate_limit_banned_response(retry_after: Duration) -> Response<Body> {
    let retry_after_seconds = retry_after
        .as_secs()
        .saturating_add(u64::from(retry_after.subsec_nanos() != 0))
        .max(1);
    let body = http_error_json(
        403,
        "rate_limit_banned",
        "Client identity is temporarily banned",
    );
    Response::builder()
        .status(StatusCode::FORBIDDEN)
        .header("content-type", "application/json; charset=utf-8")
        .header("retry-after", retry_after_seconds.to_string())
        .header("content-length", body.len())
        .body(Body::from(body))
        .unwrap()
}

pub(crate) fn rate_limit_response(rejection: RateLimitRejection) -> Response<Body> {
    match rejection {
        RateLimitRejection::Limited(retry_after) => rate_limited_response(retry_after),
        RateLimitRejection::Banned(retry_after) => rate_limit_banned_response(retry_after),
    }
}

fn csrf_forbidden_response() -> Response<Body> {
    let body = http_error_json(403, "csrf_invalid", "CSRF token is missing or invalid");
    Response::builder()
        .status(StatusCode::FORBIDDEN)
        .header("content-type", "application/json; charset=utf-8")
        .header("content-length", body.len())
        .body(Body::from(body))
        .unwrap()
}

thread_local! {
    static LAST_HTTP_ERROR: std::cell::Cell<Option<(&'static str, &'static str)>> =
        const { std::cell::Cell::new(None) };
}

/// Records a recoverable `tyrus:http` failure for the generated caller to
/// raise as an `HttpError`. Both halves are static text: a `code` that changed
/// between runs would stop being comparable, and the error path is exactly
/// where the process may already be out of memory, so it must not allocate.
fn set_http_error(code: &'static str, message: &'static str) {
    LAST_HTTP_ERROR.with(|slot| slot.set(Some((code, message))));
}

#[no_mangle]
pub extern "C" fn tyrus_http_clear_error() {
    LAST_HTTP_ERROR.with(|slot| slot.set(None));
}

/// Consumes this thread's pending `tyrus:http` error, if any, filling `out`.
///
/// Leaves `out` untouched when nothing is pending, so the caller decides
/// success by reading `out->code` from its own pre-zeroed slot rather than by
/// a `bool` return whose ABI width is not worth depending on. The strings
/// point into process-lifetime storage: the caller may retain them and must
/// not free them. Mirrors `tyrus_os_take_error`.
///
/// # Safety
///
/// `out` must point at a writable, zeroed `HttpErrorTaken`, or be null (a null
/// `out` still consumes the pending error, discarding it).
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_take_error(out: *mut crate::abi::HttpErrorTaken) {
    LAST_HTTP_ERROR.with(|slot| {
        if let Some((code, message)) = slot.take() {
            if !out.is_null() {
                unsafe {
                    (*out).code = TyrusString::literal(code);
                    (*out).message = TyrusString::literal(message);
                }
            }
        }
    })
}

/// The address the server binds to.
///
/// The default is every interface, which is what a container or a process
/// behind a proxy needs. `host` is how a program that should only answer
/// locally says so.
unsafe fn server_host(options: *const HttpServerOptions) -> Result<IpAddr, String> {
    let Some(options) = options.as_ref() else {
        return Ok(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    };
    let Ok(host) = text(&options.host) else {
        return Ok(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    };
    // An options literal that does not write `host` still carries the field, as
    // an empty string: the struct has a fixed shape and codegen has to put
    // something there. Empty therefore means "not written", and not written
    // means every interface, exactly as it does when there are no options at
    // all. Parsing it instead made `listen(3000, { requestTimeout: "30s" })`
    // fail to start with a complaint about an address the program never wrote.
    if host.trim().is_empty() {
        return Ok(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    }
    host.trim().parse().map_err(|_| host)
}

/// Static text for a bind failure. The message never carries the address or
/// the raw OS error: `code`/`message` are literals by contract, and the
/// address is already known to the program that passed it.
fn bind_failure_message(kind: std::io::ErrorKind) -> &'static str {
    match kind {
        std::io::ErrorKind::AddrInUse => "the address is already in use",
        std::io::ErrorKind::AddrNotAvailable => "the address is not available on this host",
        std::io::ErrorKind::PermissionDenied => {
            "permission denied for this address; ports below 1024 usually require elevated privileges"
        }
        _ => "could not bind the server address",
    }
}

/// Loads the certificate and key the options named, if they named any.
///
/// An empty path is how "no TLS" arrives: the options struct always carries
/// both fields, and codegen writes empty strings for a program that did not
/// ask. Writing one of the two and not the other is a compile error, so a
/// single path here means the value reached the runtime some other way, and it
/// fails rather than serving plaintext on a port the program meant to protect.
///
/// # Safety
///
/// `options` must be a valid `HttpServerOptions`.
unsafe fn server_tls(
    options: &HttpServerOptions,
) -> Result<Option<std::sync::Arc<tokio_rustls::TlsAcceptor>>, &'static str> {
    let cert = text(&options.tls_cert).unwrap_or_default();
    let key = text(&options.tls_key).unwrap_or_default();
    match (cert.trim().is_empty(), key.trim().is_empty()) {
        (true, true) => Ok(None),
        (false, false) => crate::http_tls::acceptor(cert.trim(), key.trim())
            .map(Some)
            .map_err(|error| error.message),
        (true, false) => Err("`tls.cert` is missing; a key without a certificate names nobody"),
        (false, true) => Err("`tls.key` is missing; a certificate without its key proves nothing"),
    }
}

/// Moves the request clock, the limits and the TLS material into the shared
/// server config, where the accept loop and the routes read them.
///
/// Every failure here happens before the socket is bound, so a server that
/// cannot honour the configuration it was given never claims the port.
pub(crate) unsafe fn apply_server_options(
    router: &HttpRouter,
    options: *const HttpServerOptions,
) -> i32 {
    let Some(options) = options.as_ref() else {
        // A server started without options still serves development HTTPS
        // when the project enables it: `app.listen(3000)` is the common form.
        return match crate::http_dev_tls::development_acceptor() {
            Ok(Some(tls)) => {
                let mut config = match router.config.write() {
                    Ok(config) => config,
                    Err(poisoned) => poisoned.into_inner(),
                };
                config.tls = Some(tls);
                0
            }
            Ok(None) => 0,
            Err(message) => {
                set_http_error("ERR_HTTP_TLS", message);
                -1
            }
        };
    };
    // A dynamic value that is out of range fails closed rather than silently
    // disabling a limit the program asked for. Literals are rejected by the
    // type checker before reaching here.
    let request_timeout = match options.request_timeout_millis {
        millis if millis > 0 => Some(Duration::from_millis(millis as u64)),
        0 => {
            set_http_error(
                "ERR_HTTP_LISTEN",
                "`requestTimeout` must be greater than zero",
            );
            return -1;
        }
        _ => None,
    };
    let concurrency = match options.max_concurrent_requests {
        limit if limit > 0 => {
            let limit = usize::try_from(limit).unwrap_or(usize::MAX);
            Some(std::sync::Arc::new(tokio::sync::Semaphore::new(limit)))
        }
        0 => {
            set_http_error(
                "ERR_HTTP_LISTEN",
                "`maxConcurrentRequests` must be greater than zero",
            );
            return -1;
        }
        _ => None,
    };
    let max_connections = match options.max_connections {
        limit if limit > 0 => {
            let limit = usize::try_from(limit).unwrap_or(usize::MAX);
            Some(std::sync::Arc::new(tokio::sync::Semaphore::new(limit)))
        }
        0 => {
            set_http_error(
                "ERR_HTTP_LISTEN",
                "`maxConnections` must be greater than zero",
            );
            return -1;
        }
        _ => None,
    };
    // Read before the certificate so a server that fails to start fails before
    // it has read a private key off disk.
    let keep_alive = options.keep_alive != 0;
    let tls = match unsafe { server_tls(options) } {
        // Material the program named always wins; the development certificate
        // only fills in for a server that named none.
        Ok(Some(tls)) => Some(tls),
        Ok(None) => match crate::http_dev_tls::development_acceptor() {
            Ok(tls) => tls,
            Err(message) => {
                set_http_error("ERR_HTTP_TLS", message);
                return -1;
            }
        },
        Err(message) => {
            set_http_error("ERR_HTTP_TLS", message);
            return -1;
        }
    };
    let mut config = match router.config.write() {
        Ok(config) => config,
        Err(poisoned) => poisoned.into_inner(),
    };
    config.request_timeout = request_timeout;
    config.concurrency = concurrency;
    config.max_connections = max_connections;
    config.keep_alive = keep_alive;
    config.logger = options.logger == 1;
    config.tls = tls;
    // A value out of range leaves the default in place rather than disabling
    // the defence. These two are the only settings whose absent state is an
    // open door, so "unset" and "invalid" both mean "keep the default".
    if let Ok(millis) = u64::try_from(options.header_timeout_millis) {
        if millis > 0 {
            config.header_read_timeout = Duration::from_millis(millis);
        }
    }
    if let Ok(bytes) = usize::try_from(options.max_header_bytes) {
        if bytes > 0 {
            config.max_header_bytes = bytes.max(MIN_MAX_HEADER_BYTES);
        }
    }
    0
}

/// Waits for a concurrency permit, giving up when the request clock runs out.
async fn acquire_permit(
    semaphore: &Arc<tokio::sync::Semaphore>,
    request_timeout: Option<Duration>,
) -> Option<tokio::sync::OwnedSemaphorePermit> {
    let waiting = Arc::clone(semaphore).acquire_owned();
    match request_timeout {
        None => waiting.await.ok(),
        Some(limit) => tokio::time::timeout(limit, waiting).await.ok()?.ok(),
    }
}

/// The media type a request says its content is in, when it says anything.
///
/// A request with no content declares nothing, and a route reads an empty body
/// as an empty document rather than as the wrong format.
fn declared_request_content_type(request: &Request) -> Option<String> {
    request
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// Whether a media type carries JSON. The `+json` suffix is what makes a
/// vendor-specific type such as `application/vnd.api+json` readable too.
fn is_json_content_type(content_type: &str) -> bool {
    let media_type = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    media_type == "application/json" || media_type.ends_with("+json")
}

fn unsupported_media_type_response() -> Response<Body> {
    let body = http_error_json(
        415,
        "unsupported_media_type",
        "Request body must be application/json",
    );
    Response::builder()
        .status(StatusCode::UNSUPPORTED_MEDIA_TYPE)
        .header("content-type", "application/json; charset=utf-8")
        .header("accept", "application/json")
        .header("content-length", body.len())
        .body(Body::from(body))
        .unwrap()
}

fn overloaded_response() -> Response<Body> {
    let body = http_error_json(503, "server_overloaded", "Server is at capacity");
    Response::builder()
        .status(StatusCode::SERVICE_UNAVAILABLE)
        .header("content-type", "application/json; charset=utf-8")
        .header("content-length", body.len())
        .body(Body::from(body))
        .unwrap()
}

/// Whether a body read failed because it passed the configured limit.
///
/// The limit is enforced by the layer beneath, which reports it as a
/// `LengthLimitError` somewhere in the error's source chain. Matching the type
/// rather than the message keeps this from breaking when the wording changes.
fn exceeded_body_limit(error: &axum::Error) -> bool {
    let mut source: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(current) = source {
        if current
            .downcast_ref::<http_body_util::LengthLimitError>()
            .is_some()
        {
            return true;
        }
        source = current.source();
    }
    false
}

fn payload_too_large_response() -> Response<Body> {
    let body = http_error_json(413, "payload_too_large", "Request body is too large");
    Response::builder()
        .status(StatusCode::PAYLOAD_TOO_LARGE)
        .header("content-type", "application/json; charset=utf-8")
        .header("content-length", body.len())
        .body(Body::from(body))
        .unwrap()
}

/// The answer to a multipart body the route cannot accept.
///
/// Three different refusals, because they ask the sender for three different
/// things: send this route the format it declared, send a body that parses, or
/// send less of it.
fn multipart_refusal_response(refusal: crate::http_multipart::MultipartRefusal) -> Response<Body> {
    use crate::http_multipart::MultipartRefusal;
    let (code, message) = match refusal {
        MultipartRefusal::NotMultipart => (
            "unsupported_media_type",
            "Request body must be multipart/form-data",
        ),
        MultipartRefusal::Malformed => (
            "malformed_body",
            "Request body could not be read as multipart/form-data",
        ),
        MultipartRefusal::TooLarge => ("payload_too_large", "Request body is too large"),
    };
    let status = refusal.status();
    let body = http_error_json(i32::from(status), code, message);
    Response::builder()
        .status(status)
        .header("content-type", "application/json; charset=utf-8")
        .header("content-length", body.len())
        .body(Body::from(body))
        .unwrap()
}

fn malformed_body_response() -> Response<Body> {
    let body = http_error_json(400, "malformed_body", "Request body could not be read");
    Response::builder()
        .status(StatusCode::BAD_REQUEST)
        .header("content-type", "application/json; charset=utf-8")
        .header("content-length", body.len())
        .body(Body::from(body))
        .unwrap()
}

/// A request whose body has two possible ends is refused rather than guessed at.
fn ambiguous_framing_response() -> Response<Body> {
    let body = http_error_json(
        400,
        "ambiguous_framing",
        "Request carries both content-length and transfer-encoding",
    );
    Response::builder()
        .status(StatusCode::BAD_REQUEST)
        .header("content-type", "application/json; charset=utf-8")
        .header("content-length", body.len())
        .header("connection", "close")
        .body(Body::from(body))
        .unwrap()
}

fn timed_out_response() -> Response<Body> {
    let body = http_error_json(503, "request_timeout", "Request took too long");
    Response::builder()
        .status(StatusCode::SERVICE_UNAVAILABLE)
        .header("content-type", "application/json; charset=utf-8")
        .header("content-length", body.len())
        .body(Body::from(body))
        .unwrap()
}

/// The address a request is attributed to, which is what its rate limit bucket
/// is keyed by.
///
/// The connection's peer is the only address the server observes directly, so
/// it is the default and the answer whenever the peer is not a proxy the
/// operator listed. Behind a listed proxy every request arrives from one
/// address, which would put every client in a single bucket, so the forwarding
/// header is read instead. It is walked from the right, skipping hops that are
/// themselves trusted: the first address that is not is the closest one the
/// trusted chain vouched for. Anything further left was written by a caller and
/// is not evidence of anything.
pub(crate) fn client_address(
    peer: IpAddr,
    headers: &axum::http::HeaderMap,
    config: &std::sync::RwLock<HttpServerConfig>,
) -> IpAddr {
    let (trusted, identity_header) = match config.read() {
        Ok(config) => (
            config.trusted_proxies.clone(),
            config.trusted_proxy_identity_header.clone(),
        ),
        Err(poisoned) => {
            let config = poisoned.into_inner();
            (
                config.trusted_proxies.clone(),
                config.trusted_proxy_identity_header.clone(),
            )
        }
    };
    if trusted.is_empty() || !trusted.iter().any(|proxy| proxy.contains(peer)) {
        return peer;
    }
    let chains = match identity_header.as_deref() {
        // The operator named the header, so it is the only one read and there
        // is nothing to disagree with.
        Some(header) => vec![forwarded_addresses_from_header(headers, header)],
        None => forwarded_chains(headers),
    };
    let mut agreed: Option<IpAddr> = None;
    for chain in chains {
        let Some(candidate) = chain
            .iter()
            .rev()
            .find(|address| !trusted.iter().any(|proxy| proxy.contains(**address)))
            .copied()
        else {
            continue;
        };
        match agreed {
            // Two headers naming different clients means at least one of them
            // was written by the caller, and there is no way to tell which. The
            // peer is the only address this server observed for itself, so the
            // request counts against the proxy rather than against a client the
            // caller chose.
            Some(previous) if previous != candidate => return peer,
            _ => agreed = Some(candidate),
        }
    }
    agreed.unwrap_or(peer)
}

/// The forwarding chains a request carries, one per header family present,
/// each left to right.
///
/// Both spellings are returned rather than one winning, because letting either
/// win is a way to choose your own identity. A proxy typically writes one of
/// them: `X-Forwarded-For` is what deployments actually emit, `Forwarded` is
/// the standard. Whichever it writes, it does not necessarily strip the other,
/// so a client can send the one the proxy leaves alone. If that header decided
/// the answer, the caller would name its own address, defeating the limit, the
/// ban and the global cap at once, and letting it poison another client's
/// bucket. [`client_address`] therefore requires every chain present to point
/// at the same client.
fn forwarded_chains(headers: &axum::http::HeaderMap) -> Vec<Vec<IpAddr>> {
    let standard = headers
        .get_all(axum::http::header::FORWARDED)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .filter_map(forwarded_element_address)
        .collect::<Vec<_>>();
    let legacy = headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .filter_map(|value| parse_forwarded_address(value.trim()))
        .collect::<Vec<_>>();
    [standard, legacy]
        .into_iter()
        .filter(|chain| !chain.is_empty())
        .collect()
}

/// Reads an operator-selected identity header from a trusted proxy.
///
/// The format intentionally matches `X-Forwarded-For`: a proxy may append a
/// comma-separated chain, and invalid entries are ignored rather than made
/// into identities. This function is called only after `client_address` has
/// verified the connection peer.
fn forwarded_addresses_from_header(headers: &axum::http::HeaderMap, header: &str) -> Vec<IpAddr> {
    headers
        .get_all(header)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .filter_map(|value| parse_forwarded_address(value.trim()))
        .collect()
}

fn forwarded_element_address(element: &str) -> Option<IpAddr> {
    element.split(';').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        name.trim().eq_ignore_ascii_case("for").then_some(())?;
        parse_forwarded_address(value.trim().trim_matches('"'))
    })
}

/// Reads one forwarded address, tolerating the shapes these headers carry: a
/// bare address, a bracketed IPv6 literal, and either with a port.
fn parse_forwarded_address(value: &str) -> Option<IpAddr> {
    let value = value.trim();
    if let Some(rest) = value.strip_prefix('[') {
        let (address, _) = rest.split_once(']')?;
        return address.parse().ok();
    }
    if let Ok(address) = value.parse::<IpAddr>() {
        return Some(address);
    }
    // A v4 address with a port; a bare v6 address has colons of its own and
    // parsed above.
    value.rsplit_once(':')?.0.parse().ok()
}

/// Resolves the per-route body limit encoding coming from codegen into the byte
/// count passed to `to_bytes`. `-1` (or any negative value) means "use the server
/// default"; `0` means the limit is disabled (`bodyLimit: "off"`); a positive
/// value is the explicit byte limit.
fn effective_body_limit(body_limit: i64) -> usize {
    match body_limit {
        0 => usize::MAX,
        n if n > 0 => usize::try_from(n).unwrap_or(usize::MAX),
        _ => MAX_REQUEST_BODY,
    }
}

/// Pumps an incoming HTTP body into the bounded byte stream a `StreamBody`
/// handler reads. A full queue pauses this task at `write`, which stops polling
/// the socket body until the handler consumes a chunk.
pub(crate) fn stream_request_body(
    body: Body,
    body_limit: usize,
) -> *const crate::stream::TyrusReadableStream {
    let capacity = body_limit.clamp(1, HTTP_STREAM_BUFFER_BYTES);
    let (readable, producer) = crate::stream::byte_readable_stream(capacity);
    executor().spawn(async move {
        let mut received = 0usize;
        let mut source = body.into_data_stream();
        loop {
            let chunk = tokio::select! {
                chunk = source.next() => chunk,
                () = producer.writable_reader_gone() => return,
            };
            let Some(chunk) = chunk else {
                producer.close();
                return;
            };
            let Ok(chunk) = chunk else {
                producer.fail();
                return;
            };
            let next = match received.checked_add(chunk.len()) {
                Some(next) if next <= body_limit => next,
                _ => {
                    producer.fail();
                    return;
                }
            };
            received = next;
            // Split for the reason given in the client's response pump: the
            // transport groups the body as it pleases, and a piece larger than
            // the stream's capacity would be refused rather than awaited,
            // making the transfer depend on timing the program cannot see.
            for piece in chunk.chunks(capacity) {
                if producer.write(piece.to_vec()).await.is_err() {
                    return;
                }
            }
        }
    });
    readable
}

/// Runs a request under the server's request clock.
///
/// Abandoning the request when the clock runs out is the same shape as a client
/// disconnecting, which the response slot already outlives, so a handler still
/// writing when the deadline passes writes somewhere valid and is simply not
/// waited for.
#[allow(clippy::too_many_arguments)]
async fn invoke_with_timeout(
    handler: HttpHandler,
    route_params: std::sync::Arc<RouteParams>,
    body_limit: i64,
    route_flags: i64,
    rate_limiter: Option<Arc<RateLimiter>>,
    pre_handlers: Vec<HttpPreHandler>,
    config: Arc<std::sync::RwLock<HttpServerConfig>>,
    request: Request,
) -> Response<Body> {
    let is_head = request.method() == Method::HEAD;
    let (limit, in_flight) = match config.read() {
        Ok(config) => (config.request_timeout, Arc::clone(&config.in_flight)),
        Err(poisoned) => {
            let config = poisoned.into_inner();
            (config.request_timeout, Arc::clone(&config.in_flight))
        }
    };
    // Held for the whole request, the timeout arm included, so a shutdown
    // knows this one is still running.
    let _counted = in_flight.enter();
    let running = invoke(
        handler,
        route_params,
        body_limit,
        route_flags,
        rate_limiter,
        pre_handlers,
        config,
        request,
    );
    match limit {
        None => running.await,
        Some(limit) => match tokio::time::timeout(limit, running).await {
            Ok(response) => response,
            Err(_) => omit_body_for_head(timed_out_response(), is_head),
        },
    }
}

#[allow(clippy::too_many_arguments)]
async fn invoke(
    handler: HttpHandler,
    route_params: std::sync::Arc<RouteParams>,
    body_limit: i64,
    route_flags: i64,
    rate_limiter: Option<Arc<RateLimiter>>,
    pre_handlers: Vec<HttpPreHandler>,
    config: Arc<std::sync::RwLock<HttpServerConfig>>,
    request: Request,
) -> Response<Body> {
    let request_id = request
        .extensions()
        .get::<RequestId>()
        .map(|id| id.0.clone())
        .unwrap_or_else(|| "req-unknown".to_string());
    let is_head = request.method() == Method::HEAD;
    let conditional_get = request.method() == Method::GET || request.method() == Method::HEAD;
    let if_none_match = request
        .headers()
        .get(axum::http::header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let if_modified_since = request
        .headers()
        .get(axum::http::header::IF_MODIFIED_SINCE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let accept_encoding = request
        .headers()
        .get(axum::http::header::ACCEPT_ENCODING)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let peer = request
        .extensions()
        .get::<axum::extract::ConnectInfo<SocketAddr>>()
        .map(|peer| peer.0.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    let client = client_address(peer, request.headers(), &config);
    let (request_timeout, concurrency, server_rate_limit) = match config.read() {
        Ok(config) => (
            config.request_timeout,
            config.concurrency.clone(),
            config.rate_limit.clone(),
        ),
        Err(poisoned) => {
            let config = poisoned.into_inner();
            (
                config.request_timeout,
                config.concurrency.clone(),
                config.rate_limit.clone(),
            )
        }
    };
    let csrf = match config.read() {
        Ok(config) => config.csrf.clone(),
        Err(poisoned) => poisoned.into_inner().csrf.clone(),
    };
    if csrf_protected_method(request.method())
        && csrf.is_some_and(|csrf| !csrf_request_is_valid(request.headers(), &csrf))
    {
        return omit_body_for_head(csrf_forbidden_response(), is_head);
    }
    // The route's own limit replaces the server-wide one rather than adding to
    // it: a route that declares a limit has said what its limit is, and making
    // it pass both would mean a route could never be looser than the default.
    if let Some(rate_limiter) = rate_limiter.or(server_rate_limit) {
        if let Err(rejection) = rate_limiter.allow(client) {
            return omit_body_for_head(rate_limit_response(rejection), is_head);
        }
    }
    let method = request.method().to_string();
    let path = request.uri().path().to_string();
    let query = request.uri().query().unwrap_or_default().to_string();
    let params = path_params_json(&route_params, &path);
    let query = query_json(&query);
    let headers = headers_json(request.headers());
    let cookies = cookies_json(request.headers());
    let cookie_names = request_cookie_names(request.headers());
    // A message that carries both `content-length` and `transfer-encoding` has
    // two answers for where its body ends. Every hop is free to believe a
    // different one, which is the whole of request smuggling: the proxy reads
    // one request, the server reads two. The layer beneath resolves the
    // ambiguity silently by preferring the chunked framing, so the refusal has
    // to happen here, before the body is read at all.
    if request
        .headers()
        .contains_key(axum::http::header::CONTENT_LENGTH)
        && request
            .headers()
            .contains_key(axum::http::header::TRANSFER_ENCODING)
    {
        return omit_body_for_head(ambiguous_framing_response(), is_head);
    }
    // A route that declares a JSON body cannot read one written in another
    // format. Refusing it as `415` says the format is the problem; letting it
    // reach the parser would answer `400`, which blames the sender's data for
    // what is a disagreement about the media type.
    if route_flags & ROUTE_EXPECTS_JSON_BODY != 0 {
        if let Some(content_type) = declared_request_content_type(&request) {
            if !is_json_content_type(&content_type) {
                return omit_body_for_head(unsupported_media_type_response(), is_head);
            }
        }
    }
    // A multipart route needs the header even to find the boundary, so an
    // absent one is refused here rather than becoming a parse failure later.
    let multipart_content_type = if route_flags & ROUTE_EXPECTS_MULTIPART_BODY != 0 {
        match declared_request_content_type(&request) {
            Some(content_type) => Some(content_type),
            None => return omit_body_for_head(unsupported_media_type_response(), is_head),
        }
    } else {
        None
    };
    // Waiting for a permit is backpressure, and the request clock is what keeps
    // that wait bounded: a server at its limit answers 503 instead of queueing
    // without end.
    let _permit = match concurrency {
        None => None,
        Some(semaphore) => match acquire_permit(&semaphore, request_timeout).await {
            Some(permit) => Some(permit),
            None => return omit_body_for_head(overloaded_response(), is_head),
        },
    };
    let stream_body = route_flags & ROUTE_EXPECTS_STREAM_BODY != 0;
    let stream_limit = effective_body_limit(body_limit);
    let request_body = request.into_body();
    let (body, body_stream_address) = if stream_body {
        (
            Bytes::new(),
            Some(stream_request_body(request_body, stream_limit) as usize),
        )
    } else {
        let body = match to_bytes(request_body, stream_limit).await {
            Ok(body) => body,
            // A read can fail because the body was too big or because it was not a
            // body at all: chunked framing that does not parse, a connection that
            // ended mid-transfer. Answering `413` to both told a client to send
            // less when the problem was that what it sent could not be read.
            Err(error) if exceeded_body_limit(&error) => {
                return omit_body_for_head(payload_too_large_response(), is_head);
            }
            Err(_) => {
                return omit_body_for_head(malformed_body_response(), is_head);
            }
        };
        (body, None)
    };
    // Parsed before the handler exists, beside the body limit and the content
    // type check: everything it can refuse is a policy of the route, not of the
    // program the route calls.
    let multipart_parts = match multipart_content_type {
        None => Vec::new(),
        Some(content_type) => {
            match crate::http_multipart::parse_multipart(
                body.clone(),
                &content_type,
                crate::http_multipart::DEFAULT_MAX_PART_BYTES,
            )
            .await
            {
                Ok(parts) => unsafe { crate::http_multipart::into_abi_parts(parts) },
                Err(refusal) => {
                    return omit_body_for_head(multipart_refusal_response(refusal), is_head);
                }
            }
        }
    };
    let slot = ResponseSlot::new();
    slot.register_cookie_names(cookie_names.as_ref());
    let writable_signal = register_reply_writable(slot.as_ptr());
    // Keep all request-side raw pointers in a scope that ends before the await.
    // Generated async handlers clone their request argument into the owned frame
    // before returning the Promise; only the heap response slot remains live.
    let promise_address = {
        // Each field used to be copied into a `CString` purely to gain a
        // terminator, and each copy carried a fallback for the case where the
        // text held a NUL, a request body from the network can. That failure
        // no longer exists: the representation describes its length instead of
        // ending at a byte, so a body with a NUL is passed through intact
        // rather than replaced with `""`.
        // A `string` is UTF-8, so a body that is not gets replacement
        // characters rather than being cut short. The old path could not say
        // anything about encoding, it only stopped at the first NUL.
        let body_bytes = body.as_ref();
        let body = String::from_utf8_lossy(body_bytes);
        // SAFETY: every source outlives this scope, which ends before the await.
        let lend =
            |text: &str| unsafe { TyrusString::lend(text) }.unwrap_or_else(TyrusString::null);
        let request = HttpRequest {
            id: lend(&request_id),
            method: lend(&method),
            path: lend(&path),
            body: lend(&body),
            params: lend(&params),
            query: lend(&query),
            headers: lend(&headers),
            cookies: lend(&cookies),
            // The bytes as they were read, before the lossy decode above. A
            // route that declares a binary body reads these; every other route
            // reads `body` and never looks.
            raw_body: body_bytes.as_ptr(),
            raw_body_length: body_bytes.len(),
            // Borrowed for exactly this call, like every other field: the
            // vector below outlives the scope and is released after it.
            parts: multipart_parts.as_ptr(),
            parts_length: multipart_parts.len(),
            body_stream: body_stream_address
                .map(|stream| stream as *const crate::stream::TyrusReadableStream)
                .unwrap_or(std::ptr::null()),
        };
        // Run the preHandler chain: the first one that produces a response
        // short-circuits and its response is served; the handler never runs.
        for pre_handler in &pre_handlers {
            // A pre-handler fills a response of its own. Its slot is this
            // local, which is also the key any reply metadata it sets is filed
            // under, so the key is read here rather than after the value moves.
            let mut pre_response = HttpResponse::empty();
            let pre_key: *const HttpResponse = &pre_response;
            let _cookie_names = PreHandlerCookieNames::register(pre_key, cookie_names.as_ref());
            let produced = unsafe { pre_handler(&request, &mut pre_response) };
            if produced != 0 {
                return finalize_response(
                    pre_response,
                    pre_key,
                    is_head,
                    conditional_get,
                    if_none_match.as_deref(),
                    if_modified_since.as_deref(),
                    accept_encoding.as_deref(),
                );
            }
        }
        (unsafe { handler(&request, slot.as_ptr()) }) as usize
    };
    if let Some(stream) = body_stream_address {
        unsafe {
            crate::stream::tyrus_readable_stream_free(
                stream as *const crate::stream::TyrusReadableStream,
            )
        };
    }
    // The handler has returned, so nothing points into the parts any more. A
    // handler that kept them took its own copy, which is what the language
    // requires of it: reading a non-Copy value out of a borrowed one is refused
    // without `.copy()`.
    unsafe { crate::http_multipart::release_parts(multipart_parts) };
    if promise_address != 0 {
        // Released by the guard however this future ends, because it does not
        // always end: a request that misses its clock is dropped at the await
        // below, by the `timeout` wrapping this whole call, and a release
        // written after that never runs. It used to be written after it, three
        // times over, so every timed-out request leaked its handler's Promise.
        let held = crate::promise::PromiseReference(promise_address);
        // The Promise's waiter list holds a reference to the slot, not this
        // future: a request that was timed out or cancelled drops the future at
        // the await below, and the handler can still write to the slot until
        // its Promise settles. The wait itself occupies no thread, so a slow
        // handler costs its frame and not a thread of the blocking pool.
        let writing = Arc::clone(&slot);
        let mut settled = std::pin::pin!(unsafe {
            crate::promise::settled(promise_address as *mut TyrusPromise, writing)
        });
        // Opening a writable reply is the hand-off point: wait for either the
        // handler to settle normally or for that hand-off, then return the
        // response body while the handler keeps writing to its bounded queue.
        // The predicate is checked before waiting because `Notify` can record
        // an opening that happened between two polls.
        let settled = loop {
            if writable_signal.opened.load(Ordering::Acquire) {
                break None;
            }
            tokio::select! {
                state = &mut settled => break Some(state),
                () = writable_signal.ready.notified() => {}
            }
        };
        if settled.is_none() {
            let response = unsafe { slot.take() };
            return finalize_response(
                response,
                slot.as_ptr(),
                is_head,
                conditional_get,
                if_none_match.as_deref(),
                if_modified_since.as_deref(),
                accept_encoding.as_deref(),
            );
        }
        let promise = held.0 as *mut TyrusPromise;
        let state = settled.expect("the handler settlement is present");
        if state != TYRUS_PROMISE_FULFILLED {
            let reason = unsafe {
                let message = tyrus_promise_error_message(promise);
                if message.is_null() {
                    format!("async handler failed with state {state}")
                } else {
                    message.as_str().to_owned()
                }
            };
            return omit_body_for_head(internal_server_error_response(&reason), is_head);
        }
    }
    // SAFETY: a synchronous handler has returned, and an async one settled its
    // Promise above, so every write to the slot has happened.
    let response = unsafe { slot.take() };
    finalize_response(
        response,
        slot.as_ptr(),
        is_head,
        conditional_get,
        if_none_match.as_deref(),
        if_modified_since.as_deref(),
        accept_encoding.as_deref(),
    )
}

/// Serializes a handler/preHandler-filled [`HttpResponse`] into the outgoing HTTP
/// response, validating the status and applying reply metadata.
pub(crate) fn finalize_response(
    mut response: HttpResponse,
    header_key: *const HttpResponse,
    is_head: bool,
    conditional_get: bool,
    if_none_match: Option<&str>,
    if_modified_since: Option<&str>,
    accept_encoding: Option<&str>,
) -> Response<Body> {
    let streaming_body = response.body.tag == 2;
    let writable_streaming_body = response.body.tag == 3;
    // Both fields are read into owned values *before* either is released:
    // `text` hands back a borrow into the value's own buffer, which must not
    // outlive it.
    let binary_body = response.body.tag == 1 || streaming_body || writable_streaming_body;
    let body = unsafe {
        match response.body.tag {
            0 => response
                .body
                .text()
                .ok_or(())
                .and_then(|body_text| text(body_text).map(|value| value.into_bytes())),
            1 => response.body.bytes().ok_or(()).map(|(data, length)| {
                // An empty binary body has nothing to point at, and building a
                // slice from a null pointer is not allowed even for zero bytes.
                if data.is_null() || length == 0 {
                    Vec::new()
                } else {
                    std::slice::from_raw_parts(data, length).to_vec()
                }
            }),
            // The stream itself moves out below. Keep a harmless placeholder
            // here so the shared buffered-body validation path can continue.
            2 => Ok(Vec::new()),
            3 => Ok(Vec::new()),
            _ => Err(()),
        }
    };
    let content_type = unsafe {
        response
            .content_type
            .as_ref()
            .and_then(|value| text(value).ok())
    };
    let cookies: Vec<HeaderValue> = text(&response.cookies)
        .unwrap_or_default()
        .lines()
        .filter(|cookie| !cookie.trim().is_empty())
        .filter_map(|cookie| HeaderValue::from_str(cookie).ok())
        .collect();
    let mut headers = take_reply_headers(header_key);

    // A stream handle belongs to the response until this point. Move it out
    // before releasing the other response fields, then hand its sole retained
    // reference to the Axum body adapter below.
    let stream = if streaming_body {
        unsafe {
            response
                .body
                .take_stream()
                .map(|stream| crate::stream::take_owned_readable_stream(stream))
        }
    } else {
        None
    };
    let writable = if writable_streaming_body {
        unsafe { response.body.take_writable_stream() }
    } else {
        None
    };

    // Which field was safe to reclaim used to be an open question: `.body` can
    // hold text the handler allocated or text that lives in `.rodata`, and
    // nothing in a bare pointer told the two apart, so freeing it
    // unconditionally risked a crash and not freeing it leaked every allocated
    // body. The ownership bit answers it: releasing a value that owns nothing is
    // a no-op. This is the same release a cancelled request gets from the slot's
    // `Drop`, which is why both paths call one function.
    // SAFETY: every writer has finished, and the values were read above.
    unsafe { response.release() };

    let Ok(body) = body else {
        if let Some(stream) = stream {
            drop(stream);
        }
        if let Some(writable) = writable {
            drop(writable);
        }
        return omit_body_for_head(
            internal_server_error_response("handler returned an invalid body"),
            is_head,
        );
    };
    let mut status = match u16::try_from(response.status)
        .ok()
        .and_then(|status| StatusCode::from_u16(status).ok())
    {
        Some(status) => status,
        None => {
            if let Some(stream) = stream {
                drop(stream);
            }
            if let Some(writable) = writable {
                drop(writable);
            }
            return omit_body_for_head(
                internal_server_error_response("handler returned an invalid status"),
                is_head,
            );
        }
    };
    if !streaming_body
        && !writable_streaming_body
        && conditional_get
        && status.is_success()
        && conditional_request_matches(if_none_match, if_modified_since, &headers)
    {
        status = StatusCode::NOT_MODIFIED;
    }
    let bodyless = http_status_forbids_body(status);
    let content_type = response_content_type(&headers, content_type, binary_body);
    let stream_encoding = (streaming_body || writable_streaming_body)
        .then(|| streaming_response_encoding(accept_encoding, content_type.as_deref(), &headers))
        .flatten();
    if let Some(encoding) = stream_encoding {
        add_or_merge_vary_accept_encoding(&mut headers);
        headers.push((
            axum::http::header::CONTENT_ENCODING,
            HeaderValue::from_static(encoding.header_value()),
        ));
    }
    // HEAD asks what a GET would answer, so the body is still built and still
    // negotiated: it is only left unsent. Skipping the work would change the
    // headers that describe it, starting with the length.
    let body = if bodyless || streaming_body || writable_streaming_body {
        body
    } else {
        maybe_compress_response(body, accept_encoding, content_type.as_deref(), &mut headers)
    };
    let mut builder = Response::builder().status(status);
    if !bodyless
        && !headers
            .iter()
            .any(|(name, _)| *name == axum::http::header::CONTENT_TYPE)
    {
        builder = builder.header("content-type", content_type.unwrap_or_default());
    }
    if is_head && !bodyless && !streaming_body && !writable_streaming_body {
        builder = builder.header(axum::http::header::CONTENT_LENGTH, body.len());
    }
    let mut response = builder
        .body(match stream {
            Some(stream) if !bodyless && !is_head => Body::from_stream(response_stream_body(
                HttpResponseStreamSource::Readable(stream),
                stream_encoding,
            )),
            Some(stream) => {
                drop(stream);
                Body::empty()
            }
            None if writable_streaming_body && !bodyless && !is_head => {
                Body::from_stream(response_stream_body(
                    HttpResponseStreamSource::Writable(writable),
                    stream_encoding,
                ))
            }
            None if writable_streaming_body => {
                drop(writable);
                Body::empty()
            }
            None if bodyless || is_head => Body::empty(),
            None => Body::from(body),
        })
        .unwrap();
    for cookie in cookies {
        response.headers_mut().append("set-cookie", cookie);
    }
    for (name, value) in headers {
        response.headers_mut().append(name, value);
    }
    response
}

fn response_content_type(
    headers: &[(HeaderName, HeaderValue)],
    explicit_content_type: Option<String>,
    binary_body: bool,
) -> Option<String> {
    headers
        .iter()
        .find(|(name, _)| *name == axum::http::header::CONTENT_TYPE)
        .and_then(|(_, value)| value.to_str().ok().map(str::to_owned))
        .or(explicit_content_type)
        .or_else(|| {
            Some(if binary_body {
                "application/octet-stream".to_string()
            } else {
                "text/plain; charset=utf-8".to_string()
            })
        })
}

fn maybe_compress_response(
    body: Vec<u8>,
    accept_encoding: Option<&str>,
    content_type: Option<&str>,
    headers: &mut Vec<(HeaderName, HeaderValue)>,
) -> Vec<u8> {
    let Some(encoding) = preferred_response_encoding(accept_encoding) else {
        return body;
    };
    if body.len() < MIN_COMPRESSIBLE_RESPONSE_BYTES
        || !content_type.is_some_and(is_compressible_content_type)
        || headers
            .iter()
            .any(|(name, _)| *name == axum::http::header::CONTENT_ENCODING)
        || headers.iter().any(|(name, value)| {
            *name == axum::http::header::ETAG
                && value
                    .to_str()
                    .is_ok_and(|etag| valid_entity_tag(etag) && !etag.starts_with("W/"))
        })
    {
        return body;
    }
    let original_len = body.len();
    // Responses are already bounded by the HTTP body limit. Streaming
    // compression moves this work to dedicated workers once the public stream
    // contract supplies cancellation and backpressure; the buffered path must
    // also work on a current-thread Tokio runtime.
    let compressed = match compress_body(&body, encoding) {
        Ok(compressed) => compressed,
        Err(_) => return body,
    };
    // Compression must be a net benefit. This also avoids spending a cache
    // variant on already dense textual or JSON payloads.
    if compressed.len() >= original_len {
        return body;
    }
    add_or_merge_vary_accept_encoding(headers);
    headers.push((
        axum::http::header::CONTENT_ENCODING,
        HeaderValue::from_static(encoding.header_value()),
    ));
    compressed
}

enum HttpResponseStreamSource {
    Readable(Arc<crate::stream::TyrusReadableStream>),
    Writable(Option<Box<crate::stream::ByteStreamConsumer>>),
}

impl Drop for HttpResponseStreamSource {
    fn drop(&mut self) {
        // The route may keep its original readable handle after handing a
        // retained reference to the response. Releasing only this adapter
        // reference would then leave its producer blocked forever after the
        // client disconnects. Closing the reader reaches that producer while
        // leaving the route's handle safe to release normally.
        if let Self::Readable(stream) = self {
            crate::stream::close_owned_byte_stream(stream);
        }
    }
}

impl HttpResponseStreamSource {
    async fn next(&mut self) -> Result<Option<Vec<u8>>, std::io::Error> {
        match self {
            Self::Readable(stream) => crate::stream::read_owned_byte_stream(stream)
                .await
                .map_err(|error| std::io::Error::other(error.message)),
            Self::Writable(writable) => {
                let Some(writable) = writable.as_ref() else {
                    return Ok(None);
                };
                match writable.read().await {
                    Ok(Some(bytes)) => Ok(Some(bytes)),
                    Ok(None) => {
                        writable.close();
                        *self = Self::Writable(None);
                        Ok(None)
                    }
                    Err(error) => {
                        writable.fail();
                        *self = Self::Writable(None);
                        Err(std::io::Error::other(error.message))
                    }
                }
            }
        }
    }
}

/// A response encoder owns one continuous content-coding stream for the whole
/// HTTP body. It releases only newly produced bytes after each input chunk, so
/// response memory remains bounded by the stream queue and encoder window.
enum HttpResponseStreamEncoder {
    Gzip {
        encoder: flate2::write::GzEncoder<Vec<u8>>,
        emitted: usize,
    },
    Brotli {
        // Boxed because the brotli window makes this variant about 5 KiB,
        // which every `HttpResponseStreamEncoder` would otherwise carry.
        encoder: Box<brotli::CompressorWriter<Vec<u8>>>,
        emitted: usize,
    },
}

impl HttpResponseStreamEncoder {
    fn new(encoding: Option<ResponseEncoding>) -> Option<Self> {
        match encoding {
            Some(ResponseEncoding::Gzip) => Some(Self::Gzip {
                encoder: flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default()),
                emitted: 0,
            }),
            Some(ResponseEncoding::Brotli) => Some(Self::Brotli {
                encoder: Box::new(brotli::CompressorWriter::new(Vec::new(), 4096, 5, 22)),
                emitted: 0,
            }),
            None => None,
        }
    }

    fn write_chunk(&mut self, bytes: &[u8]) -> Result<Vec<u8>, std::io::Error> {
        use std::io::Write;

        match self {
            Self::Gzip { encoder, emitted } => {
                encoder.write_all(bytes)?;
                encoder.flush()?;
                let output = encoder.get_ref();
                let produced = output[*emitted..].to_vec();
                *emitted = output.len();
                Ok(produced)
            }
            Self::Brotli { encoder, emitted } => {
                encoder.write_all(bytes)?;
                encoder.flush()?;
                let output = encoder.get_ref();
                let produced = output[*emitted..].to_vec();
                *emitted = output.len();
                Ok(produced)
            }
        }
    }

    fn finish(self) -> Result<Vec<u8>, std::io::Error> {
        match self {
            Self::Gzip { encoder, emitted } => {
                let output = encoder.finish()?;
                Ok(output[emitted..].to_vec())
            }
            Self::Brotli { encoder, emitted } => {
                let output = (*encoder).into_inner();
                Ok(output[emitted..].to_vec())
            }
        }
    }
}

/// Bytes the compression transform holds on each side. A source or encoder
/// chunk larger than this is split, never refused, so the bound limits memory
/// and not the size of a chunk a route may produce.
const RESPONSE_TRANSFORM_CAPACITY_BYTES: usize = 256 * 1024;

impl crate::stream::ByteTransform for HttpResponseStreamEncoder {
    fn transform(&mut self, chunk: &[u8]) -> std::io::Result<Vec<u8>> {
        self.write_chunk(chunk)
    }

    fn finish(self: Box<Self>) -> std::io::Result<Vec<u8>> {
        HttpResponseStreamEncoder::finish(*self)
    }
}

/// Routes a response source through a `TransformStream<u8[], u8[]>` holding
/// one continuous encoder. A feeder task moves source chunks into the
/// transform input; the HTTP body reads the transform output. When the client
/// disconnects, dropping that output reaches the pump, which fails the input,
/// which stops the feeder, whose dropped source then closes the route's
/// stream, even while every stage is idle.
fn compressed_response_source(
    mut source: HttpResponseStreamSource,
    encoder: HttpResponseStreamEncoder,
) -> HttpResponseStreamSource {
    let transform =
        crate::stream::byte_transform_stream(RESPONSE_TRANSFORM_CAPACITY_BYTES, Box::new(encoder));
    let (readable, writable) = transform.sides();
    drop(transform);
    crate::executor::executor().spawn(async move {
        loop {
            let next = tokio::select! {
                next = source.next() => next,
                () = crate::stream::owned_writable_reader_gone(&writable) => return,
            };
            match next {
                Ok(Some(bytes)) => {
                    if crate::stream::write_owned_byte_stream(
                        &writable,
                        bytes,
                        RESPONSE_TRANSFORM_CAPACITY_BYTES,
                    )
                    .await
                    .is_err()
                    {
                        return;
                    }
                }
                Ok(None) => {
                    crate::stream::close_owned_writable_stream(&writable);
                    return;
                }
                Err(_) => {
                    crate::stream::fail_owned_writable_stream(&writable);
                    return;
                }
            }
        }
    });
    HttpResponseStreamSource::Readable(readable)
}

fn response_stream_body(
    source: HttpResponseStreamSource,
    encoding: Option<ResponseEncoding>,
) -> impl futures_util::Stream<Item = Result<Bytes, std::io::Error>> {
    let source = match HttpResponseStreamEncoder::new(encoding) {
        Some(encoder) => compressed_response_source(source, encoder),
        None => source,
    };
    futures_util::stream::unfold(Some(source), |source| async move {
        let mut source = source?;
        loop {
            match source.next().await {
                Ok(Some(bytes)) if bytes.is_empty() => continue,
                Ok(Some(bytes)) => return Some((Ok(Bytes::from(bytes)), Some(source))),
                Ok(None) => return None,
                Err(error) => return Some((Err(error), None)),
            }
        }
    })
}

/// Streaming responses use the same preference rules as buffered responses.
/// A continuous encoder retains only its finite compression window, never the
/// response body, so Brotli is safe here as well as gzip.
fn streaming_response_encoding(
    accept_encoding: Option<&str>,
    content_type: Option<&str>,
    headers: &[(HeaderName, HeaderValue)],
) -> Option<ResponseEncoding> {
    let encoding = preferred_response_encoding(accept_encoding)?;
    if !content_type.is_some_and(is_compressible_content_type)
        || headers
            .iter()
            .any(|(name, _)| *name == axum::http::header::CONTENT_ENCODING)
        || headers.iter().any(|(name, value)| {
            *name == axum::http::header::ETAG
                && value
                    .to_str()
                    .is_ok_and(|etag| valid_entity_tag(etag) && !etag.starts_with("W/"))
        })
    {
        return None;
    }
    Some(encoding)
}

fn compress_body(body: &[u8], encoding: ResponseEncoding) -> std::io::Result<Vec<u8>> {
    match encoding {
        ResponseEncoding::Brotli => brotli_compress(body),
        ResponseEncoding::Gzip => gzip_compress(body),
    }
}

fn gzip_compress(body: &[u8]) -> std::io::Result<Vec<u8>> {
    use std::io::Write;

    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(body)?;
    encoder.finish()
}

fn brotli_compress(body: &[u8]) -> std::io::Result<Vec<u8>> {
    use std::io::Write;

    let mut encoder = brotli::CompressorWriter::new(Vec::new(), 4096, 5, 22);
    encoder.write_all(body)?;
    Ok(encoder.into_inner())
}

fn preferred_response_encoding(accept_encoding: Option<&str>) -> Option<ResponseEncoding> {
    let accept_encoding = accept_encoding?;
    let mut wildcard_quality = None;
    let mut gzip_quality = None;
    let mut brotli_quality = None;
    for entry in accept_encoding.split(',') {
        let mut parts = entry.split(';');
        let encoding = parts.next().unwrap_or_default().trim().to_ascii_lowercase();
        let quality = accept_encoding_quality(parts);
        match encoding.as_str() {
            "gzip" => gzip_quality = Some(quality),
            "br" => brotli_quality = Some(quality),
            "*" => wildcard_quality = Some(quality),
            _ => {}
        }
    }
    let gzip = gzip_quality.or(wildcard_quality).unwrap_or(0.0);
    let brotli = brotli_quality.or(wildcard_quality).unwrap_or(0.0);
    if brotli > 0.0 && brotli >= gzip {
        Some(ResponseEncoding::Brotli)
    } else if gzip > 0.0 {
        Some(ResponseEncoding::Gzip)
    } else {
        None
    }
}

fn accept_encoding_quality<'a>(parts: impl Iterator<Item = &'a str>) -> f32 {
    for part in parts {
        let Some((name, value)) = part.trim().split_once('=') else {
            continue;
        };
        if !name.trim().eq_ignore_ascii_case("q") {
            continue;
        }
        let Ok(quality) = value.trim().parse::<f32>() else {
            return 0.0;
        };
        return if (0.0..=1.0).contains(&quality) {
            quality
        } else {
            0.0
        };
    }
    1.0
}

fn is_compressible_content_type(content_type: &str) -> bool {
    let media_type = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    media_type.starts_with("text/")
        || matches!(
            media_type.as_str(),
            "application/json"
                | "application/problem+json"
                | "application/javascript"
                | "application/xml"
                | "application/xhtml+xml"
                | "application/wasm"
        )
        || media_type.ends_with("+json")
        || media_type.ends_with("+xml")
}

fn add_or_merge_vary_accept_encoding(headers: &mut Vec<(HeaderName, HeaderValue)>) {
    let Some((_, value)) = headers
        .iter_mut()
        .find(|(name, _)| *name == axum::http::header::VARY)
    else {
        headers.push((
            axum::http::header::VARY,
            HeaderValue::from_static("accept-encoding"),
        ));
        return;
    };
    let Ok(existing) = value.to_str() else {
        return;
    };
    if existing
        .split(',')
        .any(|entry| entry.trim().eq_ignore_ascii_case("accept-encoding"))
    {
        return;
    }
    let Ok(merged) = HeaderValue::from_str(&format!("{existing}, accept-encoding")) else {
        return;
    };
    *value = merged;
}

fn conditional_request_matches(
    if_none_match: Option<&str>,
    if_modified_since: Option<&str>,
    response_headers: &[(HeaderName, HeaderValue)],
) -> bool {
    // RFC 9110 gives If-None-Match precedence over If-Modified-Since, even
    // when its tags are malformed or do not match.
    if if_none_match.is_some() {
        return if_none_match_matches(if_none_match, response_headers);
    }
    if_modified_since_matches(if_modified_since, response_headers)
}

/// Applies weak ETag comparison for `If-None-Match`, as required for cache
/// validation on GET and HEAD. Invalid tags never match: a controller must set
/// a syntactically valid, quoted ETag before a conditional response is emitted.
fn if_none_match_matches(
    if_none_match: Option<&str>,
    response_headers: &[(HeaderName, HeaderValue)],
) -> bool {
    let Some(if_none_match) = if_none_match else {
        return false;
    };
    let Some(etag) = response_headers
        .iter()
        .find(|(name, _)| *name == axum::http::header::ETAG)
        .and_then(|(_, value)| value.to_str().ok())
    else {
        return false;
    };
    if !valid_entity_tag(etag) {
        return false;
    }
    if if_none_match.trim() == "*" {
        return true;
    }
    if_none_match
        .split(',')
        .map(str::trim)
        .filter(|candidate| valid_entity_tag(candidate))
        .any(|candidate| weak_entity_tag(candidate) == weak_entity_tag(etag))
}

fn valid_entity_tag(value: &str) -> bool {
    let value = value.strip_prefix("W/").unwrap_or(value);
    value.len() >= 2
        && value.starts_with('"')
        && value.ends_with('"')
        && value[1..value.len() - 1]
            .bytes()
            .all(|byte| byte >= 0x21 && byte != b'"' && byte != 0x7f)
}

fn weak_entity_tag(value: &str) -> &str {
    value.strip_prefix("W/").unwrap_or(value)
}

fn if_modified_since_matches(
    if_modified_since: Option<&str>,
    response_headers: &[(HeaderName, HeaderValue)],
) -> bool {
    let Some(if_modified_since) = if_modified_since else {
        return false;
    };
    let Some(last_modified) = response_headers
        .iter()
        .find(|(name, _)| *name == axum::http::header::LAST_MODIFIED)
        .and_then(|(_, value)| value.to_str().ok())
    else {
        return false;
    };
    let (Ok(last_modified), Ok(if_modified_since)) = (
        httpdate::parse_http_date(last_modified),
        httpdate::parse_http_date(if_modified_since),
    ) else {
        return false;
    };
    last_modified <= if_modified_since
}

/// Reports a rejected reply call and returns the failure code.
///
/// These calls validate a name, a value or an attribute before it reaches the
/// wire, and a rejection used to be invisible: the generated program discards
/// the code, so a cookie the handler believed it had set simply never arrived
/// and no line anywhere said why. Until the module has a recoverable
/// `HttpError` to carry the reason back into the program, stderr is what makes
/// the rejection observable. It never aborts: one malformed value on one
/// request must not end the server.
fn reject_reply(reason: std::fmt::Arguments<'_>) -> i32 {
    eprintln!("error: HTTP reply rejected: {reason}");
    -1
}

fn reply_header_key(response: *const HttpResponse) -> usize {
    response as usize
}

fn reply_headers_lock(
) -> std::sync::MutexGuard<'static, HashMap<usize, Vec<(HeaderName, HeaderValue)>>> {
    match REPLY_HEADERS.lock() {
        Ok(headers) => headers,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn take_reply_headers(response: *const HttpResponse) -> Vec<(HeaderName, HeaderValue)> {
    reply_headers_lock()
        .remove(&reply_header_key(response))
        .unwrap_or_default()
}

/// How many responses currently hold reply metadata. A request that ends,
/// including one the client abandoned, must leave nothing behind here.
#[cfg(test)]
pub(crate) fn reply_headers_len() -> usize {
    reply_headers_lock().len()
}

fn clear_reply_headers(response: *const HttpResponse) {
    let _ = reply_headers_lock().remove(&reply_header_key(response));
}

/// HEAD preserves the equivalent response status and headers, but never sends
/// a message body. Apply this to early errors as well as normal responses.
///
/// "Headers" includes `Content-Length`, which must stay the length the body
/// would have had: a client that asks HEAD for a size and reads `0` was told
/// the resource is empty. So the length is recorded before the body is dropped.
fn omit_body_for_head(response: Response<Body>, is_head: bool) -> Response<Body> {
    if !is_head {
        return response;
    }
    // The runtime's own error responses record their length when they are
    // built, so dropping the body here leaves that header intact.
    let (parts, _) = response.into_parts();
    Response::from_parts(parts, Body::empty())
}

/// RFC-defined status classes whose responses never carry a message body.
/// This is a runtime boundary too: generated code is checked, but native
/// pre-handlers can fill `HttpResponse` directly and must not bypass HTTP.
fn http_status_forbids_body(status: StatusCode) -> bool {
    status.is_informational()
        || matches!(
            status,
            StatusCode::NO_CONTENT | StatusCode::RESET_CONTENT | StatusCode::NOT_MODIFIED
        )
}

#[no_mangle]
pub extern "C" fn tyrus_http_router_new() -> *mut HttpRouter {
    Box::into_raw(Box::new(HttpRouter {
        router: Router::new(),
        cors: None,
        response_hooks: Arc::new(Mutex::new(Vec::new())),
        config: Arc::new(std::sync::RwLock::new(HttpServerConfig::default())),
        openapi_fragments: Arc::new(Mutex::new(Vec::new())),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_free(router: *mut HttpRouter) {
    if !router.is_null() {
        drop(Box::from_raw(router));
    }
}

/// Registers a server-wide callback that observes completed responses.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_on_response(
    router: *mut HttpRouter,
    hook: Option<HttpResponseHook>,
) -> i32 {
    let (Some(router), Some(hook)) = (router.as_mut(), hook) else {
        return -1;
    };
    let mut hooks = match router.response_hooks.lock() {
        Ok(hooks) => hooks,
        Err(poisoned) => poisoned.into_inner(),
    };
    hooks.push(hook);
    0
}

/// Reads the codegen-provided array of `preHandler` function pointers into an
/// owned vector. A null pointer or zero length yields an empty chain.
unsafe fn collect_pre_handlers(
    pre_handlers: *const HttpPreHandler,
    pre_handlers_len: usize,
) -> Vec<HttpPreHandler> {
    if pre_handlers.is_null() || pre_handlers_len == 0 {
        return Vec::new();
    }
    std::slice::from_raw_parts(pre_handlers, pre_handlers_len).to_vec()
}

/// A route declares a JSON `body` schema, so a request carrying content in some
/// other format cannot be read and is refused with `415` rather than parsed
/// into a validation failure that blames the sender's data.
const ROUTE_EXPECTS_JSON_BODY: i64 = 1;

/// A route reads the body as `multipart/form-data` parts. Like the JSON bit
/// above, this is a format the route names and the sender must match, so a body
/// in some other format is `415` rather than a parse failure.
const ROUTE_EXPECTS_MULTIPART_BODY: i64 = 2;

/// A route reads an incremental `ReadableStream<u8[]>` body.
const ROUTE_EXPECTS_STREAM_BODY: i64 = 4;

#[allow(clippy::too_many_arguments)]
unsafe fn add_route(
    router: *mut HttpRouter,
    path: TyrusString,
    handler: Option<HttpHandler>,
    body_limit: i64,
    rate_limit_max: i64,
    rate_limit_window_millis: i64,
    rate_limit_global_max: i64,
    rate_limit_ban: i64,
    rate_limit_ban_window_millis: i64,
    route_flags: i64,
    pre_handlers: *const HttpPreHandler,
    pre_handlers_len: usize,
    method: Method,
) -> i32 {
    let (Some(router), Some(handler), Ok(path)) = (router.as_mut(), handler, text(&path)) else {
        return -1;
    };
    if !path.starts_with('/') {
        eprintln!("error: HTTP route `{path}` must start with `/`");
        return -1;
    }
    // `route_flags` is a bit set the compiler builds, so a value outside the
    // bits that exist never came from a route: it is an argument that arrived
    // in the wrong position. It used to pass silently, and `-1` sets every bit,
    // which makes a route expect a JSON body, a multipart body and a stream at
    // once: a plain route then answered `415` to the content type it declared.
    // Refusing here makes that a failed registration instead.
    const KNOWN_ROUTE_FLAGS: i64 =
        ROUTE_EXPECTS_JSON_BODY | ROUTE_EXPECTS_MULTIPART_BODY | ROUTE_EXPECTS_STREAM_BODY;
    if route_flags & !KNOWN_ROUTE_FLAGS != 0 {
        eprintln!(
            "error: HTTP route `{path}` was registered with unknown body flags `{route_flags}`"
        );
        return -1;
    }
    let route_params = std::sync::Arc::new(RouteParams::parse(&path));
    let rate_limiter = (rate_limit_max >= 0 && rate_limit_window_millis >= 0).then(|| {
        RateLimiter::new_with_ban(
            rate_limit_max,
            rate_limit_window_millis,
            rate_limit_global_max,
            rate_limit_ban,
            rate_limit_ban_window_millis,
        )
    });
    let pre_handlers = collect_pre_handlers(pre_handlers, pre_handlers_len);
    let config = Arc::clone(&router.config);
    let query_route_params = route_params.clone();
    let query_rate_limiter = rate_limiter.clone();
    let query_pre_handlers = pre_handlers.clone();
    let query_config = Arc::clone(&config);
    let service = move |request| {
        invoke_with_timeout(
            handler,
            route_params.clone(),
            body_limit,
            route_flags,
            rate_limiter.clone(),
            pre_handlers.clone(),
            Arc::clone(&config),
            request,
        )
    };
    let current = std::mem::take(&mut router.router);
    let axum_path = axum_route_path(&path);
    router.router = if is_query_method(&method) {
        current.route(
            &axum_path,
            MethodRouter::new().fallback(move |request: Request| {
                let route_params = query_route_params.clone();
                let rate_limiter = query_rate_limiter.clone();
                let pre_handlers = query_pre_handlers.clone();
                let config = Arc::clone(&query_config);
                async move {
                    if is_query_method(request.method()) {
                        invoke_with_timeout(
                            handler,
                            route_params,
                            body_limit,
                            route_flags,
                            rate_limiter,
                            pre_handlers,
                            config,
                            request,
                        )
                        .await
                    } else {
                        Response::builder()
                            .status(StatusCode::METHOD_NOT_ALLOWED)
                            .body(Body::empty())
                            .expect("valid empty method-not-allowed response")
                    }
                }
            }),
        )
    } else {
        match method {
            Method::GET => current.route(&axum_path, get(service)),
            Method::POST => current.route(&axum_path, post(service)),
            Method::PUT => current.route(&axum_path, put(service)),
            Method::PATCH => current.route(&axum_path, patch(service)),
            Method::DELETE => current.route(&axum_path, delete(service)),
            Method::HEAD => current.route(&axum_path, head(service)),
            Method::OPTIONS => current.route(&axum_path, options(service)),
            Method::CONNECT => current.route(&axum_path, connect(service)),
            Method::TRACE => current.route(&axum_path, trace(service)),
            _ => return -1,
        }
    };
    0
}

macro_rules! route_function {
    ($name:ident, $method:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            router: *mut HttpRouter,
            path: TyrusString,
            handler: Option<HttpHandler>,
            body_limit: i64,
            rate_limit_max: i64,
            rate_limit_window_millis: i64,
            rate_limit_global_max: i64,
            rate_limit_ban: i64,
            rate_limit_ban_window_millis: i64,
            route_flags: i64,
            pre_handlers: *const HttpPreHandler,
            pre_handlers_len: usize,
        ) -> i32 {
            add_route(
                router,
                path,
                handler,
                body_limit,
                rate_limit_max,
                rate_limit_window_millis,
                rate_limit_global_max,
                rate_limit_ban,
                rate_limit_ban_window_millis,
                route_flags,
                pre_handlers,
                pre_handlers_len,
                $method,
            )
        }
    };
}

route_function!(tyrus_http_router_get, Method::GET);
route_function!(tyrus_http_router_post, Method::POST);
route_function!(tyrus_http_router_put, Method::PUT);
route_function!(tyrus_http_router_patch, Method::PATCH);
route_function!(tyrus_http_router_delete, Method::DELETE);
route_function!(tyrus_http_router_head, Method::HEAD);
route_function!(tyrus_http_router_options, Method::OPTIONS);
route_function!(tyrus_http_router_connect, Method::CONNECT);
route_function!(tyrus_http_router_query, query_method());
route_function!(tyrus_http_router_trace, Method::TRACE);

/// Records the peers whose forwarding headers this server believes.
///
/// See [`HttpServerConfig::trusted_proxies`]. Rejecting the whole list when one
/// entry is malformed is deliberate: a typo that silently dropped one network
/// would leave those clients sharing the proxy's bucket, which is the failure
/// this setting exists to prevent.
/// Sets the rate limit every route counts against unless it declares its own.
///
/// A policy of the server, so it is set where the other server policies are:
/// on the router, beside `cors` and `trustedProxies`. It used to live in the
/// `listen` options, which put server policy in two places and left a reader of
/// the router unable to see what it enforces.
///
/// Both halves are validated during compilation, so a value arriving here out
/// of range means the caller bypassed the checker; it fails closed.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_rate_limit(
    router: *mut HttpRouter,
    max: i64,
    window_millis: i64,
    global_max: i64,
    ban: i64,
    ban_window_millis: i64,
) -> i32 {
    let Some(router) = router.as_mut() else {
        return -1;
    };
    if max <= 0
        || window_millis <= 0
        || global_max == 0
        || global_max < -1
        || ban < -1
        || (ban >= 0 && ban_window_millis != -1 && ban_window_millis <= 0)
    {
        return -1;
    }
    let mut config = match router.config.write() {
        Ok(config) => config,
        Err(poisoned) => poisoned.into_inner(),
    };
    config.rate_limit = Some(RateLimiter::new_with_ban(
        max,
        window_millis,
        global_max,
        ban,
        ban_window_millis,
    ));
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_trusted_proxies(
    router: *mut HttpRouter,
    proxies: *const TyrusStringArray,
    identity_header: *const TyrusString,
) -> i32 {
    let (Some(router), Some(proxies)) = (router.as_mut(), proxies.as_ref()) else {
        return -1;
    };
    let length = proxies.length;
    if length > proxies.capacity || (length > 0 && proxies.data.is_null()) {
        eprintln!("error: trustedProxies array has an invalid native layout");
        return -1;
    }
    let values = if length == 0 {
        &[][..]
    } else {
        std::slice::from_raw_parts(proxies.data, length)
    };
    let mut parsed = Vec::with_capacity(values.len());
    for value in values {
        let Ok(value) = text(value) else {
            eprintln!("error: trustedProxies contains invalid UTF-8");
            return -1;
        };
        let Some(proxy) = TrustedProxy::parse(&value) else {
            eprintln!(
                "error: `{value}` is not a valid trusted proxy; use an address like `10.0.0.1` or a network like `10.0.0.0/8`"
            );
            return -1;
        };
        parsed.push(proxy);
    }
    let identity_header = match identity_header.as_ref() {
        None => None,
        Some(value) if value.is_null() => None,
        Some(value) => {
            let Ok(value) = text(value) else {
                eprintln!("error: trustedProxies identity header contains invalid UTF-8");
                return -1;
            };
            if axum::http::header::HeaderName::from_bytes(value.as_bytes()).is_err() {
                eprintln!("error: `{value}` is not a valid HTTP header name");
                return -1;
            }
            Some(value.to_ascii_lowercase())
        }
    };
    match router.config.write() {
        Ok(mut config) => {
            config.trusted_proxies = parsed;
            config.trusted_proxy_identity_header = identity_header;
        }
        Err(poisoned) => {
            let mut config = poisoned.into_inner();
            config.trusted_proxies = parsed;
            config.trusted_proxy_identity_header = identity_header;
        }
    }
    0
}

/// Enables a double-submit CSRF check for unsafe requests served by this router.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_csrf(
    router: *mut HttpRouter,
    options: *const CsrfOptions,
) -> i32 {
    let (Some(router), Some(options)) = (router.as_mut(), options.as_ref()) else {
        return -1;
    };
    let (Ok(cookie), Ok(header)) = (text(&options.cookie), text(&options.header)) else {
        return -1;
    };
    let Ok(header) = axum::http::HeaderName::from_bytes(header.as_bytes()) else {
        return -1;
    };
    if !valid_cookie_name(&cookie) {
        return -1;
    }
    match router.config.write() {
        Ok(mut config) => config.csrf = Some(CsrfConfig { cookie, header }),
        Err(poisoned) => poisoned.into_inner().csrf = Some(CsrfConfig { cookie, header }),
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_fallback(
    router: *mut HttpRouter,
    handler: Option<HttpHandler>,
    pre_handlers: *const HttpPreHandler,
    pre_handlers_len: usize,
) -> i32 {
    let (Some(router), Some(handler)) = (router.as_mut(), handler) else {
        return -1;
    };
    let current = std::mem::take(&mut router.router);
    let pre_handlers = collect_pre_handlers(pre_handlers, pre_handlers_len);
    let config = Arc::clone(&router.config);
    router.router = current.fallback(move |request| {
        invoke_with_timeout(
            handler,
            std::sync::Arc::new(RouteParams::default()),
            -1,
            0,
            None,
            pre_handlers.clone(),
            Arc::clone(&config),
            request,
        )
    });
    0
}

/// A running HTTP server, handed to the program as an opaque handle.
///
/// The handle is what makes a server stoppable: `listen` owns its server for
/// the life of the process, while `start` hands this back so the program can
/// close it, and wait for the close, on its own terms.
pub struct TyrusHttpServer {
    /// Tells the accept loop to stop taking new connections. Taken by the
    /// first `close`, so a second one waits on the same shutdown instead of
    /// signalling a channel whose receiver is already gone.
    shutdown: Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    /// Flipped once the accept loop has finished, in-flight requests
    /// included. Every waiter reads it, so a `close` after the server already
    /// stopped resolves at once rather than hanging.
    stopped: tokio::sync::watch::Sender<bool>,
    /// The accept loop, kept so the handle owns its task rather than leaving
    /// it detached. Aborting it does not end requests already accepted: those
    /// run in per-connection tasks of their own, which `hard_stop` ends.
    _task: tokio::task::JoinHandle<()>,
    /// Ends the connections that outlast the shutdown deadline.
    ///
    /// Every connection task waits on this alongside the connection it is
    /// serving, so flipping it drops those futures and closes their sockets.
    /// This is the half of `shutdownTimeout` that acts on the server rather
    /// than on the caller: without it the deadline would only decide when
    /// `close` stops watching, and a handler waiting on something that never
    /// answers would keep the process alive past a deadline that had already
    /// expired.
    hard_stop: tokio::sync::watch::Sender<bool>,
    /// How long `close` waits for in-flight requests before cutting them off.
    /// `None` waits indefinitely, which is the default.
    shutdown_timeout: Option<Duration>,
    /// The requests the router is serving, shared with every route.
    in_flight: Arc<crate::types::InFlight>,
    /// Set on close so the server's open WebSockets close with `1001`.
    websocket_going_away: Arc<tokio::sync::watch::Sender<bool>>,
    /// The port actually bound. Asking for `0` binds an unused port, and this
    /// is the only way the program can learn which one it got.
    port: u16,
}

/// Validates the arguments shared by `listen` and `start` and binds the
/// address, leaving the pending error set on any failure.
///
/// The listener is a `std` one on purpose: binding it here reports "the
/// address is already in use" synchronously, before either entry point
/// commits to running a server, and `from_std` adopts it inside the task that
/// will actually serve.
unsafe fn bind_http_server(
    router: &HttpRouter,
    port: i32,
    options: *const HttpServerOptions,
) -> Option<(std::net::TcpListener, SocketAddr)> {
    let Ok(port) = u16::try_from(port) else {
        set_http_error("ERR_HTTP_LISTEN", "port must be between 0 and 65535");
        return None;
    };
    let host = match unsafe { server_host(options) } {
        Ok(host) => host,
        Err(_) => {
            set_http_error(
                "ERR_HTTP_LISTEN",
                "host is not a valid address; use an address like `127.0.0.1` or `::1`",
            );
            return None;
        }
    };
    if unsafe { apply_server_options(router, options) } != 0 {
        return None;
    }
    let address = SocketAddr::new(host, port);
    let listener = match std::net::TcpListener::bind(address) {
        Ok(listener) => listener,
        Err(error) => {
            set_http_error("ERR_HTTP_LISTEN", bind_failure_message(error.kind()));
            return None;
        }
    };
    if listener.set_nonblocking(true).is_err() {
        set_http_error("ERR_HTTP_LISTEN", "could not prepare the bound socket");
        return None;
    }
    let address = listener.local_addr().unwrap_or(address);
    Some((listener, address))
}

/// Starts serving on the shared executor and returns the handle that can stop it.
///
/// `on_stop` runs on the executor once the accept loop is done, which is how
/// `listen` learns to release the thread it parked.
/// How long a connection may take to send its request headers.
///
/// Without this a client can open a connection, send one header byte per
/// minute, and hold a connection slot indefinitely. That is slowloris, and it
/// costs the attacker nothing: a few hundred such connections exhaust a server
/// that answers real requests in milliseconds. The clock covers only the header
/// block, because a slow body is already bounded by `requestTimeout`.
pub(crate) const DEFAULT_HEADER_READ_TIMEOUT: Duration = Duration::from_secs(10);

/// The smallest header buffer the HTTP/1 parser accepts.
///
/// Not a preference: the parser panics outright below it, so a smaller value
/// written in `listen` options would take the server down on its first
/// connection instead of tightening anything. The type checker refuses such a
/// literal; this constant is what stops a value that reached the runtime some
/// other way from turning a configuration mistake into a crash.
pub(crate) const MIN_MAX_HEADER_BYTES: usize = 8 * 1024;

/// How large the request line and header block may be, together.
///
/// hyper reads headers into a buffer that grows up to this size, so it doubles
/// as the cap on a single header, on their total, and on the request line. The
/// default is generous for real traffic (a browser sends a few kilobytes) and
/// small enough that a client cannot make the server hold megabytes per
/// connection before a single route has run.
pub(crate) const DEFAULT_MAX_HEADER_BYTES: usize = 64 * 1024;

/// Everything a connection needs that the accept loop does not.
///
/// Carried as one value because these settings are read together, once per
/// connection, and passing them apart made the call site a list of positional
/// booleans and durations that only their order told apart.
#[derive(Clone)]
pub(crate) struct ConnectionSettings {
    /// How long a connection may take to send a request's headers.
    header_read_timeout: Duration,
    /// How large the request line and header block may be, together.
    max_header_bytes: usize,
    /// Whether a connection may carry more than one request.
    keep_alive: bool,
    /// Whether completed responses produce a structured access event.
    logger: bool,
    /// The TLS material, when the server serves HTTPS.
    tls: Option<std::sync::Arc<tokio_rustls::TlsAcceptor>>,
}

/// Serves one accepted connection.
///
/// A connection is its own task, which is what makes the header clock and the
/// header size cap enforceable: both belong to the connection, before any
/// request exists to attach them to.
///
/// The permit is held, not used: it is what makes `maxConnections` count
/// connections rather than accepts, and dropping it here is what returns the
/// slot however the connection ends.
async fn serve_http_connection(
    app: Router,
    response_hooks: Arc<[HttpResponseHook]>,
    stream: tokio::net::TcpStream,
    peer: SocketAddr,
    settings: ConnectionSettings,
    permit: Option<tokio::sync::OwnedSemaphorePermit>,
    mut hard_stop: tokio::sync::watch::Receiver<bool>,
) {
    let _permit = permit;
    let connection = serve_one_http_connection(app, response_hooks, stream, peer, settings);
    // The cut is deliberate and it truncates: a response half written stops
    // half written, and the client sees the connection close. That is the
    // point of a shutdown deadline. The alternative is not "a clean response"
    // but "no deadline at all", because the request this is cutting is by
    // definition one that did not finish in the time the operator allowed.
    tokio::select! {
        _ = connection => {}
        _ = hard_stop.changed() => {}
    }
}

/// Serves the connection itself, with no shutdown handling around it.
async fn serve_one_http_connection(
    app: Router,
    response_hooks: Arc<[HttpResponseHook]>,
    stream: tokio::net::TcpStream,
    peer: SocketAddr,
    settings: ConnectionSettings,
) {
    match settings.tls.clone() {
        // The handshake gets the same clock as the header block, and for
        // the same reason: a client that opens a connection and never
        // finishes its half of the handshake holds a slot while having
        // asked for nothing. Without this the TLS port would have the
        // slowloris hole that the plaintext port does not.
        Some(acceptor) => {
            let handshake =
                tokio::time::timeout(settings.header_read_timeout, acceptor.accept(stream));
            let Ok(Ok(stream)) = handshake.await else {
                return;
            };
            serve_http_io(app, response_hooks, stream, peer, settings).await;
        }
        None => serve_http_io(app, response_hooks, stream, peer, settings).await,
    }
}

/// Runs the HTTP protocol over one connection, encrypted or not.
///
/// Generic over the stream so the TLS and plaintext paths share every protocol
/// setting: a limit that applied to only one of the two would be a limit that
/// an attacker chooses to avoid by picking the other port.
async fn serve_http_io<I>(
    app: Router,
    response_hooks: Arc<[HttpResponseHook]>,
    io: I,
    peer: SocketAddr,
    settings: ConnectionSettings,
) where
    I: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    // The address the connection came from is what a rate limit counts against
    // and what `trustedProxies` is compared to, and it exists only here: by the
    // time a request reaches a route, the socket is out of scope.
    let logger = settings.logger;
    let service = hyper::service::service_fn(move |request: Request<hyper::body::Incoming>| {
        let request_id = next_request_id();
        let observe = should_observe_response(logger, &response_hooks);
        let observation = observe.then(|| {
            (
                StdInstant::now(),
                request.method().clone(),
                request.uri().path().to_string(),
                Arc::clone(&response_hooks),
            )
        });
        let mut request = request.map(Body::new);
        request
            .extensions_mut()
            .insert(axum::extract::ConnectInfo(peer));
        request.extensions_mut().insert(request_id.clone());
        let app = app.clone();
        async move {
            let response = tower::Service::call(&mut app.clone(), request).await?;
            let response = match observation {
                Some((started, method, path, hooks)) => observe_response(
                    response,
                    &request_id,
                    &method,
                    &path,
                    started,
                    logger,
                    hooks,
                ),
                None => attach_request_id(response, &request_id),
            };
            Ok::<_, std::convert::Infallible>(response)
        }
    });
    let mut builder =
        hyper_util::server::conn::auto::Builder::new(hyper_util::rt::TokioExecutor::new());
    // hyper refuses to arm a header clock without a timer, and says so by
    // panicking rather than by quietly serving with no limit. Wiring the timer
    // is what makes the timeout real.
    //
    // That clock covers every request on the connection, not only the first, so
    // it is also what bounds an idle kept-alive connection: hyper starts
    // reading the next request as soon as it finishes a response, and the
    // clock starts with the read. There is no second idle timeout for that
    // reason, and adding one would be two clocks over one window.
    builder
        .http1()
        .timer(hyper_util::rt::TokioTimer::new())
        .header_read_timeout(settings.header_read_timeout)
        .max_buf_size(settings.max_header_bytes)
        .keep_alive(settings.keep_alive);
    builder.http2().timer(hyper_util::rt::TokioTimer::new());
    // A connection that fails is not a server failure: a client that hangs up
    // mid-request, or sends something unparseable, is ordinary traffic. Only
    // the accept loop dying means the server stopped serving.
    let _ = builder
        .serve_connection_with_upgrades(hyper_util::rt::TokioIo::new(io), service)
        .await;
}

unsafe fn spawn_http_server(
    router: &HttpRouter,
    listener: std::net::TcpListener,
    address: SocketAddr,
    shutdown_timeout: Option<Duration>,
    on_stop: Option<std::sync::mpsc::Sender<()>>,
) -> Arc<TyrusHttpServer> {
    let app = match &router.cors {
        Some(cors) => router.router.clone().layer(cors.clone()),
        None => router.router.clone(),
    };
    let (in_flight, settings, max_connections) = {
        let config = match router.config.read() {
            Ok(config) => config,
            Err(poisoned) => poisoned.into_inner(),
        };
        (
            Arc::clone(&config.in_flight),
            ConnectionSettings {
                header_read_timeout: config.header_read_timeout,
                max_header_bytes: config.max_header_bytes,
                keep_alive: config.keep_alive,
                logger: config.logger,
                tls: config.tls.clone(),
            },
            config.max_connections.clone(),
        )
    };
    let websocket_going_away = {
        let config = match router.config.read() {
            Ok(config) => config,
            Err(poisoned) => poisoned.into_inner(),
        };
        Arc::clone(&config.websocket_going_away)
    };
    // A router started again after a close must not hand its new sockets the
    // previous server's shutdown.
    websocket_going_away.send_replace(false);
    let response_hooks: Arc<[HttpResponseHook]> = {
        let hooks = match router.response_hooks.lock() {
            Ok(hooks) => hooks,
            Err(poisoned) => poisoned.into_inner(),
        };
        Arc::from(hooks.clone())
    };
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    let (stopped_tx, _) = tokio::sync::watch::channel(false);
    let (hard_stop_tx, hard_stop_rx) = tokio::sync::watch::channel(false);
    let stopped_for_task = stopped_tx.clone();
    let task = executor().spawn(async move {
        // Adopting the already-bound listener keeps the bind error synchronous
        // while the accept loop still runs on the shared executor.
        let listener = match tokio::net::TcpListener::from_std(listener) {
            Ok(listener) => listener,
            Err(_) => {
                let _ = stopped_for_task.send(true);
                if let Some(sender) = &on_stop {
                    let _ = sender.send(());
                }
                return;
            }
        };
        let mut shutdown_rx = shutdown_rx;
        loop {
            // The permit is taken before the accept, not after: waiting here
            // leaves the pending connections in the kernel backlog, which holds
            // them for free, while accepting first and then waiting would mean
            // the server itself is holding every socket over the limit.
            let permit = match &max_connections {
                Some(limit) => {
                    let waiting = std::sync::Arc::clone(limit).acquire_owned();
                    let permit = tokio::select! {
                        biased;
                        _ = &mut shutdown_rx => break,
                        permit = waiting => permit,
                    };
                    // The semaphore is never closed while the server runs, so
                    // this only fails if it were; stopping is the safe reading.
                    let Ok(permit) = permit else {
                        break;
                    };
                    Some(permit)
                }
                None => None,
            };
            let accepted = tokio::select! {
                biased;
                _ = &mut shutdown_rx => break,
                accepted = listener.accept() => accepted,
            };
            let (stream, peer) = match accepted {
                Ok(accepted) => accepted,
                // A single connection failing to complete its handshake is not
                // the server failing. Anything else stops the loop, and that is
                // what `ERR_HTTP_CONNECTION` reports.
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::ConnectionAborted
                            | std::io::ErrorKind::ConnectionReset
                            | std::io::ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                Err(_) => {
                    set_http_error(
                        "ERR_HTTP_CONNECTION",
                        "the server stopped accepting connections",
                    );
                    break;
                }
            };
            executor().spawn(serve_http_connection(
                app.clone(),
                Arc::clone(&response_hooks),
                stream,
                peer,
                settings.clone(),
                permit,
                hard_stop_rx.clone(),
            ));
        }
        let _ = stopped_for_task.send(true);
        if let Some(sender) = &on_stop {
            let _ = sender.send(());
        }
    });
    let server = Arc::new(TyrusHttpServer {
        shutdown: Mutex::new(Some(shutdown_tx)),
        stopped: stopped_tx,
        _task: task,
        hard_stop: hard_stop_tx,
        shutdown_timeout,
        in_flight,
        websocket_going_away,
        port: address.port(),
    });
    register_for_shutdown_signals(&server);
    server
}

/// The shutdown deadline the options asked for, if any.
unsafe fn server_shutdown_timeout(options: *const HttpServerOptions) -> Option<Duration> {
    let options = unsafe { options.as_ref() }?;
    match options.shutdown_timeout_millis {
        millis if millis > 0 => Some(Duration::from_millis(millis as u64)),
        _ => None,
    }
}

/// `app.start(port, options?): HttpServer`, binds and serves without blocking.
///
/// Returns null with the pending error set when the bind fails, which the
/// generated code raises as `HttpError`, exactly as `listen` does.
///
/// # Safety
///
/// `router` must be a valid router handle and `options` a valid pointer or null.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_start(
    router: *mut HttpRouter,
    port: i32,
    options: *const HttpServerOptions,
) -> *const TyrusHttpServer {
    let Some(router) = (unsafe { router.as_ref() }) else {
        set_http_error("ERR_HTTP_LISTEN", "the router was not created");
        return std::ptr::null();
    };
    let Some((listener, address)) = (unsafe { bind_http_server(router, port, options) }) else {
        return std::ptr::null();
    };
    let shutdown_timeout = unsafe { server_shutdown_timeout(options) };
    let server = unsafe { spawn_http_server(router, listener, address, shutdown_timeout, None) };
    Arc::into_raw(server)
}

/// The port the server is actually bound to.
///
/// # Safety
///
/// `server` must be a valid handle returned by `tyrus_http_router_start`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_server_port(server: *const TyrusHttpServer) -> i32 {
    let Some(server) = (unsafe { server.as_ref() }) else {
        return -1;
    };
    i32::from(server.port)
}

/// Adds a reference to the handle.
///
/// # Safety
///
/// `server` must be a valid handle returned by `tyrus_http_router_start`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_server_retain(
    server: *const TyrusHttpServer,
) -> *const TyrusHttpServer {
    if !server.is_null() {
        unsafe { Arc::increment_strong_count(server) };
    }
    server
}

/// Releases one reference to the handle.
///
/// Dropping the last one does not stop the server: a handle that goes out of
/// scope leaves the process serving, the same way `listen` does, and stopping
/// stays something the program asks for explicitly.
///
/// # Safety
///
/// `server` must be a valid handle returned by `tyrus_http_router_start`, or null.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_server_free(server: *const TyrusHttpServer) {
    if !server.is_null() {
        drop(unsafe { Arc::from_raw(server) });
    }
}

/// `HttpServer.closed(): Promise<void>`, settles when the server has stopped.
///
/// # Safety
///
/// `server` must be a valid handle returned by `tyrus_http_router_start`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_server_closed(
    server: *const TyrusHttpServer,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    unsafe { crate::tyrus_promise_retain(promise) };
    let owner = crate::executor::PromiseTaskOwner {
        promise: promise as usize,
    };
    let Some(handle) = (unsafe { server.as_ref() }) else {
        // Reporting success for a close that closed nothing is the worst of the
        // options: the program goes on believing its server is down. There is
        // no handle to stop, so the only honest answer is that the close did
        // not happen.
        unsafe {
            owner.reject_structured("ERR_HTTP_SHUTDOWN", "the server handle was not created")
        };
        return promise;
    };
    let mut stopped = handle.stopped.subscribe();
    executor().spawn(async move {
        // `changed` returns an error once every sender is gone, which also
        // means the server can no longer be running.
        while !*stopped.borrow_and_update() {
            if stopped.changed().await.is_err() {
                break;
            }
        }
        unsafe { owner.fulfill_void() };
    });
    promise
}

/// How a close ended: every request finished, or the deadline cut some.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CloseOutcome {
    Drained,
    Cut,
}

/// Starts closing a server and returns the wait for it to stop.
///
/// Shared by `server.close()` and the shutdown on a signal, so both stop the
/// same way: no new connections, the open WebSockets told they are going away,
/// the requests already running allowed to finish, and `shutdownTimeout`
/// bounding that wait by cutting what outlasts it.
fn begin_close(
    handle: &TyrusHttpServer,
) -> impl std::future::Future<Output = CloseOutcome> + Send + 'static {
    // Only the first close signals; a later one just waits for the same stop.
    let signal = match handle.shutdown.lock() {
        Ok(mut slot) => slot.take(),
        Err(poisoned) => poisoned.into_inner().take(),
    };
    if let Some(signal) = signal {
        let _ = signal.send(());
    }
    handle.websocket_going_away.send_replace(true);
    let mut stopped = handle.stopped.subscribe();
    let deadline = handle.shutdown_timeout;
    let hard_stop = handle.hard_stop.clone();
    let in_flight = Arc::clone(&handle.in_flight);
    async move {
        // Two things have to finish: the accept loop, and the requests already
        // running. Today the first covers the second, because the server layer
        // holds its connections open until they are done before the accept
        // future returns; the counter is waited on anyway so the guarantee
        // belongs to this code rather than to a behaviour of the layer beneath.
        let wait = async {
            while !*stopped.borrow_and_update() {
                if stopped.changed().await.is_err() {
                    break;
                }
            }
            in_flight.wait_idle().await;
        };
        match deadline {
            None => {
                wait.await;
                CloseOutcome::Drained
            }
            // Past the deadline the connections still open are ended, which is
            // what makes this a deadline rather than a preference. The wait
            // ends right after the cut rather than waiting for the counter to
            // fall: a request whose guard outlives its connection is exactly
            // the stuck case the deadline exists for.
            Some(deadline) => match tokio::time::timeout(deadline, wait).await {
                Ok(()) => CloseOutcome::Drained,
                Err(_) => {
                    let _ = hard_stop.send(true);
                    CloseOutcome::Cut
                }
            },
        }
    }
}

/// The servers a SIGINT or SIGTERM closes. Weak, so a server the program
/// released is not kept alive by being listed here.
static RUNNING_SERVERS: LazyLock<Mutex<Vec<std::sync::Weak<TyrusHttpServer>>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));

/// Set once a signal started the shutdown, so a blocking `listen` does not
/// return and let the program end while the requests are still draining.
static SHUTTING_DOWN_ON_SIGNAL: AtomicBool = AtomicBool::new(false);

fn register_for_shutdown_signals(server: &Arc<TyrusHttpServer>) {
    {
        let mut servers = match RUNNING_SERVERS.lock() {
            Ok(servers) => servers,
            Err(poisoned) => poisoned.into_inner(),
        };
        servers.retain(|server| server.strong_count() > 0);
        servers.push(Arc::downgrade(server));
    }
    // Installed with the first server and never before: a program that never
    // serves keeps the operating system's default, where a signal simply ends
    // the process.
    static WATCHER: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    WATCHER.get_or_init(|| {
        executor().spawn(watch_shutdown_signals());
    });
}

fn exit_now(code: i32) -> ! {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    std::process::exit(code)
}

/// Closes every running server on the first signal and ends the process once
/// they have stopped: `0` when every request finished, `1` when
/// `shutdownTimeout` had to cut some. A second signal ends the process at once,
/// with the conventional `128 + signal` status, for the operator who does not
/// want to wait.
async fn shut_down_on_signal<F>(name: &str, second: F)
where
    F: std::future::Future<Output = i32>,
{
    let servers: Vec<Arc<TyrusHttpServer>> = {
        let servers = match RUNNING_SERVERS.lock() {
            Ok(servers) => servers,
            Err(poisoned) => poisoned.into_inner(),
        };
        servers
            .iter()
            .filter_map(std::sync::Weak::upgrade)
            .collect()
    };
    if servers.is_empty() {
        // Every server was already released: behave as the default would.
        exit_now(if name == "SIGTERM" { 143 } else { 130 });
    }
    SHUTTING_DOWN_ON_SIGNAL.store(true, Ordering::Release);
    eprintln!("Received {name}, shutting down");
    let closing: Vec<_> = servers.iter().map(|server| begin_close(server)).collect();
    drop(servers);
    tokio::select! {
        outcomes = futures_util::future::join_all(closing) => {
            let cut = outcomes.contains(&CloseOutcome::Cut);
            exit_now(if cut { 1 } else { 0 });
        }
        code = second => exit_now(code),
    }
}

#[cfg(unix)]
async fn watch_shutdown_signals() {
    use tokio::signal::unix::{signal, SignalKind};
    let (Ok(mut interrupt), Ok(mut terminate)) = (
        signal(SignalKind::interrupt()),
        signal(SignalKind::terminate()),
    ) else {
        return;
    };
    let name = tokio::select! {
        _ = interrupt.recv() => "SIGINT",
        _ = terminate.recv() => "SIGTERM",
    };
    let second = async move {
        tokio::select! {
            _ = interrupt.recv() => 130,
            _ = terminate.recv() => 143,
        }
    };
    shut_down_on_signal(name, second).await;
}

#[cfg(not(unix))]
async fn watch_shutdown_signals() {
    if tokio::signal::ctrl_c().await.is_err() {
        return;
    }
    let second = async {
        let _ = tokio::signal::ctrl_c().await;
        130
    };
    shut_down_on_signal("Ctrl+C", second).await;
}

/// `HttpServer.close(): Promise<void>`, stops accepting, waits for the
/// requests already in flight, and settles when the server has stopped.
///
/// `shutdownTimeout` bounds that wait, and bounds the requests themselves:
/// past the deadline the connections still open are cut, which truncates
/// whatever they were sending. A deadline that only asked politely would not be
/// a deadline, and a handler waiting on something that never answers would keep
/// the process alive forever. Without a `shutdownTimeout` the wait is
/// unbounded and nothing is ever cut.
///
/// # Safety
///
/// `server` must be a valid handle returned by `tyrus_http_router_start`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_server_close(
    server: *const TyrusHttpServer,
) -> *mut TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    unsafe { crate::tyrus_promise_retain(promise) };
    let owner = crate::executor::PromiseTaskOwner {
        promise: promise as usize,
    };
    let Some(handle) = (unsafe { server.as_ref() }) else {
        unsafe { owner.fulfill_void() };
        return promise;
    };
    let closing = begin_close(handle);
    executor().spawn(async move {
        match closing.await {
            CloseOutcome::Drained => unsafe { owner.fulfill_void() },
            // The close is reported as a failure because it was one: a
            // shutdown that had to cut live requests is not the graceful stop
            // the program asked for, and a program that settles its exit code,
            // flushes a log or reports to an orchestrator has no other way to
            // learn the difference. Resolving here would make the deadline
            // invisible to everything except a client whose connection died.
            CloseOutcome::Cut => unsafe {
                owner.reject_structured(
                    "ERR_HTTP_SHUTDOWN_TIMEOUT",
                    "the shutdown deadline expired and the requests still running were ended",
                )
            },
        }
    });
    promise
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_router_listen(
    router: *mut HttpRouter,
    port: i32,
    options: *const HttpServerOptions,
) -> i32 {
    let Some(router) = (unsafe { router.as_ref() }) else {
        set_http_error("ERR_HTTP_LISTEN", "the router was not created");
        return -1;
    };
    let Some((listener, address)) = (unsafe { bind_http_server(router, port, options) }) else {
        return -1;
    };
    // The scheme is read back from the applied configuration rather than from
    // the options: a printed `http://` on a server that is serving TLS sends
    // the operator to a URL their browser cannot open, and the mistake looks
    // like the server being broken.
    let scheme = match router.config.read() {
        Ok(config) => config.tls.is_some(),
        Err(poisoned) => poisoned.into_inner().tls.is_some(),
    };
    let scheme = if scheme { "https" } else { "http" };
    eprintln!("Server started at {scheme}://{address}");
    let shutdown_timeout = unsafe { server_shutdown_timeout(options) };
    // The blocking wait parks this thread on a plain channel rather than on
    // the executor: `listen` may be called from an asynchronous function, and
    // blocking on the runtime that would have to make progress deadlocks.
    let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
    let server =
        unsafe { spawn_http_server(router, listener, address, shutdown_timeout, Some(stop_tx)) };
    let _ = stop_rx.recv();
    // A signal stops the accept loop before the requests already running have
    // finished. Returning here would let the program end and cut them, so the
    // thread waits for the shutdown to end the process once they drain.
    while SHUTTING_DOWN_ON_SIGNAL.load(Ordering::Acquire) {
        std::thread::park_timeout(Duration::from_millis(200));
    }
    drop(server);
    // A server that stopped on an accept error left the reason pending, and
    // the generated code raises it right after this call.
    let failed = LAST_HTTP_ERROR.with(|slot| {
        let pending = slot.take();
        let failed = pending.is_some();
        slot.set(pending);
        failed
    });
    if failed {
        -1
    } else {
        0
    }
}

/// Allocates the optional `content_type` box the response ABI expects.
///
/// The field is freed with `free`, because generated code builds it with
/// `malloc`. Allocating it here with `Box` instead would pair Rust's allocator
/// with libc's: it happens to work while the global allocator is the system
/// one, and is undefined behaviour the moment it is not.
unsafe fn alloc_content_type(value: &'static str) -> *const TyrusString {
    let storage = libc::malloc(std::mem::size_of::<TyrusString>()).cast::<TyrusString>();
    if storage.is_null() {
        return std::ptr::null();
    }
    storage.write(TyrusString::literal(value));
    storage
}

/// The response a client gets when the server could not produce the response it
/// declared, and the line the operator gets instead.
///
/// Split from [`tyrus_http_set_validation_error`] because the two failures
/// belong to different people. A rejected request is the client's to fix, so
/// its body names the field and the rule. A response that does not match its
/// own declared schema is the application's bug: the client did nothing wrong
/// and can do nothing about it, and the field names are the server's internals.
/// So the client gets a generic `500` and the operator gets the detail on
/// stderr, where the rest of the program's diagnostics already go.
///
/// The issue slot is drained either way. It is a thread-local shared with
/// request validation, and leaving entries behind would attach this request's
/// failure to whatever ran next on the same thread.
///
/// # Safety
///
/// `response` must be a valid response slot.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_set_response_error(
    response: *mut HttpResponse,
    status: i32,
    message: TyrusString,
) {
    let Some(response) = response.as_mut() else {
        return;
    };
    let message = text(&message).unwrap_or_else(|_| "response validation failed".to_string());
    let issues = crate::validation::take_validation_issues();
    if issues.is_empty() {
        eprintln!("error: HTTP response does not match its declared schema: {message}");
    } else {
        eprintln!("error: HTTP response does not match its declared schema: {message}");
        for (field, validator, detail) in &issues {
            eprintln!("  field `{field}` failed `{validator}`: {detail}");
        }
    }
    // Deliberately not the issue list: the client cannot act on the server's
    // schema, and the field names describe the server.
    let body = http_error_json(status, "internal_server_error", "Internal server error");
    response.status = status;
    response.body = HttpBody::empty_text();
    unsafe {
        *response.body.payload.as_mut_ptr().cast::<TyrusString>() =
            crate::strings::alloc_string(&body);
    }
    response.content_type = alloc_content_type("application/json; charset=utf-8");
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_set_validation_error(
    response: *mut HttpResponse,
    status: i32,
    message: TyrusString,
) {
    let Some(response) = response.as_mut() else {
        return;
    };
    let message = text(&message).unwrap_or_else(|_| "validation failed".to_string());
    // The decorations that rejected the request recorded what failed as they
    // ran, so the body can name the field and the rule instead of only saying
    // that something was wrong. A rejection that never reached a decoration,
    // malformed JSON, a field of the wrong type, has nothing to list, and the
    // array is empty for the reason it says.
    let issues = crate::validation::take_validation_issues()
        .into_iter()
        .map(|(field, validator, message)| {
            serde_json::json!({
                "field": field,
                "validator": validator,
                "message": message,
            })
        })
        .collect::<Vec<_>>();
    let body = serde_json::json!({
        "code": "validation",
        "issues": issues,
        "message": message,
        "statusCode": status,
    })
    .to_string();
    response.status = status;
    response.body = HttpBody::empty_text();
    unsafe {
        *response.body.payload.as_mut_ptr().cast::<TyrusString>() =
            crate::strings::alloc_string(&body);
    }
    response.content_type = alloc_content_type("application/json; charset=utf-8");
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_set_cookie(
    response: *mut HttpResponse,
    name: TyrusString,
    value: TyrusString,
) -> i32 {
    let (Some(response), Ok(name), Ok(value)) = (response.as_mut(), text(&name), text(&value))
    else {
        return reject_reply(format_args!(
            "`setCookie` received an unreadable name or value"
        ));
    };
    if !valid_cookie_name(&name) {
        return reject_reply(format_args!("`{name}` is not a valid cookie name"));
    }
    if invalid_cookie_value(&value) {
        return reject_reply(format_args!(
            "the value of cookie `{name}` contains a character a cookie cannot carry"
        ));
    }
    append_cookie(response, format!("{name}={value}"));
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_set_cookie_with_options(
    response: *mut HttpResponse,
    name: TyrusString,
    value: TyrusString,
    options: *const CookieOptions,
) -> i32 {
    let (Some(response), Ok(name), Ok(value)) = (response.as_mut(), text(&name), text(&value))
    else {
        return reject_reply(format_args!(
            "`setCookie` received an unreadable name or value"
        ));
    };
    if !valid_cookie_name(&name) {
        return reject_reply(format_args!("`{name}` is not a valid cookie name"));
    }
    if invalid_cookie_value(&value) {
        return reject_reply(format_args!(
            "the value of cookie `{name}` contains a character a cookie cannot carry"
        ));
    }
    let Ok(cookie) = format_cookie_with_options(&name, &value, options) else {
        return reject_reply(format_args!(
            "the options of cookie `{name}` are not a valid combination; \
             `sameSite: \"none\"` requires `secure: true`, `maxAge` cannot be negative, \
             and `domain` and `path` must be well formed"
        ));
    };
    append_cookie(response, cookie);
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_clear_cookie(
    response: *mut HttpResponse,
    name: TyrusString,
) -> i32 {
    let (Some(response), Ok(name)) = (response.as_mut(), text(&name)) else {
        return reject_reply(format_args!("`clearCookie` received an unreadable name"));
    };
    if !valid_cookie_name(&name) {
        return reject_reply(format_args!("`{name}` is not a valid cookie name"));
    }
    append_cookie(response, expired_cookie(&name));
    0
}

/// Sets every cookie of the list, or none of them: each name, value and set of
/// options is validated before the first one is written, so a rejected entry
/// never leaves the reply with half of the list. The list is borrowed.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_set_cookies(
    response: *mut HttpResponse,
    cookies: *const TyrusArray,
) -> i32 {
    let (Some(response), Some(cookies)) = (response.as_mut(), cookies.as_ref()) else {
        return reject_reply(format_args!(
            "`setCookies` received an unreadable list of cookies"
        ));
    };
    if cookies.length == 0 {
        return 0;
    }
    if cookies.data.is_null() {
        return reject_reply(format_args!(
            "`setCookies` received an unreadable list of cookies"
        ));
    }
    let entries = std::slice::from_raw_parts(
        cookies.data.cast::<crate::types::HttpCookie>(),
        cookies.length,
    );
    let mut lines = String::new();
    for entry in entries {
        let (Ok(name), Ok(value)) = (text(&entry.name), text(&entry.value)) else {
            return reject_reply(format_args!(
                "`setCookies` received an unreadable name or value"
            ));
        };
        if !valid_cookie_name(&name) {
            return reject_reply(format_args!("`{name}` is not a valid cookie name"));
        }
        if invalid_cookie_value(&value) {
            return reject_reply(format_args!(
                "the value of cookie `{name}` contains a character a cookie cannot carry"
            ));
        }
        let Ok(cookie) = format_cookie_with_options(&name, &value, entry.options) else {
            return reject_reply(format_args!(
                "the options of cookie `{name}` are not a valid combination; \
                 `sameSite: \"none\"` requires `secure: true`, `maxAge` cannot be negative, \
                 and `domain` and `path` must be well formed"
            ));
        };
        if !lines.is_empty() {
            lines.push('\n');
        }
        lines.push_str(&cookie);
    }
    append_cookie(response, lines);
    0
}

/// Expires every cookie the request carried. A server only knows the cookies a
/// client sent with this request, so those are the ones cleared; a request
/// without cookies leaves the reply unchanged.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_clear_cookies(response: *mut HttpResponse) -> i32 {
    let key = reply_header_key(response);
    let Some(response) = response.as_mut() else {
        return reject_reply(format_args!("`clearCookies` received an unreadable reply"));
    };
    let Some(names) = request_cookie_names_lock().get(&key).cloned() else {
        return 0;
    };
    let mut lines = String::new();
    for name in names.iter() {
        if !lines.is_empty() {
            lines.push('\n');
        }
        lines.push_str(&expired_cookie(name));
    }
    append_cookie(response, lines);
    0
}

fn expired_cookie(name: &str) -> String {
    format!("{name}=; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_header(
    response: *mut HttpResponse,
    name: TyrusString,
    value: TyrusString,
) -> i32 {
    set_reply_header(response, name, value, false)
}

unsafe fn set_reply_etag(response: *mut HttpResponse, value: &TyrusString, weak: bool) -> i32 {
    let (Some(response), Ok(value)) = (response.as_mut(), text(value)) else {
        return reject_reply(format_args!("the cache options carry an unreadable ETag"));
    };
    if value
        .bytes()
        .any(|byte| byte < 0x21 || byte == b'"' || byte == 0x7f)
    {
        return reject_reply(format_args!(
            "`{value}` is not a valid ETag; the runtime supplies the quotes, so the value \
             itself cannot contain a quote, a space or a control character"
        ));
    }
    let value = if weak {
        format!("W/\"{value}\"")
    } else {
        format!("\"{value}\"")
    };
    let Ok(value) = HeaderValue::from_str(&value) else {
        return reject_reply(format_args!("`{value}` is not a valid ETag header value"));
    };
    let mut headers = reply_headers_lock();
    let entries = headers.entry(reply_header_key(response)).or_default();
    entries.retain(|(name, _)| *name != axum::http::header::ETAG);
    entries.push((axum::http::header::ETAG, value));
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_apply_options(
    response: *mut HttpResponse,
    options: *const HttpReplyOptions,
) -> i32 {
    let Some(options) = options.as_ref() else {
        return 0;
    };
    let Some(cache) = options.cache.as_ref() else {
        return 0;
    };
    let weak = cache.weak.as_ref().is_some_and(|weak| *weak);
    if set_reply_etag(response, &cache.etag, weak) != 0 {
        return -1;
    }
    if let Some(last_modified) = cache.last_modified.as_ref() {
        if set_reply_last_modified(response, *last_modified) != 0 {
            return -1;
        }
    }
    if let Some(control) = cache.control.as_ref() {
        if set_reply_cache_control(response, control) != 0 {
            return -1;
        }
    }
    0
}

unsafe fn set_reply_last_modified(response: *mut HttpResponse, value: Instant) -> i32 {
    let timestamp = if value.seconds >= 0 {
        UNIX_EPOCH.checked_add(Duration::from_secs(value.seconds as u64))
    } else {
        UNIX_EPOCH.checked_sub(Duration::from_secs(value.seconds.unsigned_abs()))
    };
    let Some(timestamp) = timestamp else {
        return reject_reply(format_args!(
            "`lastModified` is outside the range an HTTP date can express"
        ));
    };
    let Ok(header_value) = HeaderValue::from_str(&httpdate::fmt_http_date(timestamp)) else {
        return reject_reply(format_args!("`lastModified` is not a valid HTTP date"));
    };
    let Some(response) = response.as_mut() else {
        return reject_reply(format_args!("`lastModified` has no response to apply to"));
    };
    let mut headers = reply_headers_lock();
    let entries = headers.entry(reply_header_key(response)).or_default();
    entries.retain(|(name, _)| *name != axum::http::header::LAST_MODIFIED);
    entries.push((axum::http::header::LAST_MODIFIED, header_value));
    0
}

unsafe fn set_reply_cache_control(response: *mut HttpResponse, value: &TyrusString) -> i32 {
    let (Some(response), Ok(value)) = (response.as_mut(), text(value)) else {
        return reject_reply(format_args!(
            "the cache options carry an unreadable `control` value"
        ));
    };
    let Ok(value) = HeaderValue::from_str(&value) else {
        return reject_reply(format_args!(
            "`{value}` is not a valid `Cache-Control` header value"
        ));
    };
    let mut headers = reply_headers_lock();
    let entries = headers.entry(reply_header_key(response)).or_default();
    entries.retain(|(name, _)| *name != axum::http::header::CACHE_CONTROL);
    entries.push((axum::http::header::CACHE_CONTROL, value));
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_append_header(
    response: *mut HttpResponse,
    name: TyrusString,
    value: TyrusString,
) -> i32 {
    set_reply_header(response, name, value, true)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_remove_header(
    response: *mut HttpResponse,
    name: TyrusString,
) -> i32 {
    let (Some(response), Ok(name)) = (response.as_mut(), text(&name)) else {
        return reject_reply(format_args!("`removeHeader` received an unreadable name"));
    };
    let Ok(name) = HeaderName::from_bytes(name.as_bytes()) else {
        return reject_reply(format_args!("`{name}` is not a valid header name"));
    };
    if protected_reply_header(&name) {
        return reject_reply(format_args!(
            "`{name}` is set by the runtime and cannot be removed by a handler"
        ));
    }
    let mut headers = reply_headers_lock();
    if let Some(entries) = headers.get_mut(&reply_header_key(response)) {
        entries.retain(|(entry_name, _)| *entry_name != name);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_type(
    response: *mut HttpResponse,
    value: TyrusString,
) -> i32 {
    set_reply_header(response, TyrusString::literal("content-type"), value, false)
}

/// Hands a route the request body as bytes it owns.
///
/// The request's own buffer is borrowed and lives only for the handler call,
/// while the `u8[]` a handler receives is a value it may keep, slice, or send
/// back. Copying is what separates the two lifetimes; a program that only reads
/// the body pays one pass over it, which is what parsing it would cost anyway.
///
/// # Safety
///
/// `output` must address writable `TyrusArray` storage, and `data` must be
/// valid for `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_request_body_bytes(
    data: *const u8,
    length: usize,
    output: *mut TyrusArray,
) {
    let Some(output) = output.as_mut() else {
        return;
    };
    if data.is_null() || length == 0 {
        *output = TyrusArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        return;
    }
    let allocation = libc::malloc(length).cast::<u8>();
    if allocation.is_null() {
        crate::panic::tyrus_panic(c"a request body did not fit in memory".as_ptr());
    }
    std::ptr::copy_nonoverlapping(data, allocation, length);
    *output = TyrusArray {
        data: allocation,
        length,
        capacity: length,
    };
}

/// Hands a route the multipart parts as an array it owns.
///
/// The same trade as `tyrus_http_request_body_bytes` beside it: what the
/// request holds is borrowed and lives only for the handler call, and what the
/// handler receives is a value it may keep. Each part is copied whole, strings
/// and bytes included, so nothing in the result points back at the request.
///
/// # Safety
///
/// `parts` must be valid for `length` parts, and `output` must address writable
/// `TyrusArray` storage.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_request_multipart_parts(
    parts: *const crate::types::MultipartPart,
    length: usize,
    output: *mut TyrusArray,
) {
    let Some(output) = output.as_mut() else {
        return;
    };
    let element_size = std::mem::size_of::<crate::types::MultipartPart>();
    if parts.is_null() || length == 0 {
        *output = TyrusArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        return;
    }
    let storage = libc::malloc(length * element_size).cast::<crate::types::MultipartPart>();
    if storage.is_null() {
        crate::panic::tyrus_panic(c"a multipart body did not fit in memory".as_ptr());
    }
    for index in 0..length {
        let source = &*parts.add(index);
        storage.add(index).write(crate::types::MultipartPart {
            name: source.name.share(),
            file_name: clone_optional_string(source.file_name),
            content_type: clone_optional_string(source.content_type),
            bytes: clone_owned_bytes(&source.bytes),
        });
    }
    *output = TyrusArray {
        data: storage.cast::<u8>(),
        length,
        capacity: length,
    };
}

unsafe fn clone_optional_string(value: *const TyrusString) -> *const TyrusString {
    if value.is_null() {
        return std::ptr::null();
    }
    let boxed = libc::malloc(std::mem::size_of::<TyrusString>()).cast::<TyrusString>();
    if boxed.is_null() {
        return std::ptr::null();
    }
    boxed.write((*value).share());
    boxed
}

unsafe fn clone_owned_bytes(source: &TyrusArray) -> TyrusArray {
    if source.data.is_null() || source.length == 0 {
        return TyrusArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
    }
    let data = libc::malloc(source.length).cast::<u8>();
    if data.is_null() {
        crate::panic::tyrus_panic(c"a multipart part did not fit in memory".as_ptr());
    }
    std::ptr::copy_nonoverlapping(source.data, data, source.length);
    TyrusArray {
        data,
        length: source.length,
        capacity: source.length,
    }
}

/// Stores a binary response body, copying it into memory the response owns.
///
/// The copy is what makes ownership unambiguous. A `string` carries a bit that
/// says whether it owns its buffer, so releasing one that owns nothing is a
/// no-op; a `u8[]` carries no such bit, and the array a handler sends may be a
/// local it still uses, a slice of another array, or a literal that lives in
/// read-only memory. Freeing any of those would be wrong, and freeing none of
/// them would leak every body a handler allocates. Copying costs one pass over
/// bytes the runtime is about to write to a socket anyway.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_bytes(
    response: *mut HttpResponse,
    data: *const u8,
    length: usize,
) -> i32 {
    let Some(response) = response.as_mut() else {
        return reject_reply(format_args!("a reply body has no response to store it in"));
    };
    response.body.release();
    if length == 0 || data.is_null() {
        response.body = HttpBody::from_owned_bytes(std::ptr::null_mut(), 0);
        return 0;
    }
    let copy = libc::malloc(length).cast::<u8>();
    if copy.is_null() {
        return reject_reply(format_args!(
            "a reply body of {length} byte(s) did not fit in memory"
        ));
    }
    std::ptr::copy_nonoverlapping(data, copy, length);
    response.body = HttpBody::from_owned_bytes(copy, length);
    0
}

/// Stores a readable byte stream as the response body without buffering it.
/// The response retains its own stream reference because the handler may drop
/// its local handle immediately after `reply.send` returns.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_stream(
    response: *mut HttpResponse,
    stream: *const crate::stream::TyrusReadableStream,
) -> i32 {
    let Some(response) = response.as_mut() else {
        return reject_reply(format_args!("a reply body has no response to store it in"));
    };
    if stream.is_null() {
        return reject_reply(format_args!("a reply stream has no readable source"));
    }
    response.body.release();
    response.body = HttpBody::from_stream(crate::stream::tyrus_readable_stream_retain(stream));
    0
}

/// Opens a bounded byte stream that writes directly into this response. The
/// response head becomes available to the transport immediately after this
/// call, while the handler retains the returned writer until it closes it.
#[no_mangle]
pub unsafe extern "C" fn tyrus_http_reply_writable_stream(
    response: *mut HttpResponse,
    out: *mut *const crate::stream::TyrusWritableStream,
) -> i32 {
    let (Some(response), Some(out)) = (response.as_mut(), out.as_mut()) else {
        return reject_reply(format_args!(
            "a writable reply stream needs a response and output"
        ));
    };
    let (writer, consumer) = crate::stream::byte_writable_stream(HTTP_STREAM_BUFFER_BYTES);
    response.body.release();
    response.body = HttpBody::from_writable_stream(consumer);
    *out = writer;
    notify_reply_writable(response);
    0
}

unsafe fn set_reply_header(
    response: *mut HttpResponse,
    name: TyrusString,
    value: TyrusString,
    append: bool,
) -> i32 {
    let (Some(response), Ok(name), Ok(value)) = (response.as_mut(), text(&name), text(&value))
    else {
        return reject_reply(format_args!(
            "a reply header has an unreadable name or value"
        ));
    };
    let Ok(header_name) = HeaderName::from_bytes(name.as_bytes()) else {
        return reject_reply(format_args!("`{name}` is not a valid header name"));
    };
    let Ok(value) = HeaderValue::from_str(&value) else {
        return reject_reply(format_args!(
            "the value of header `{name}` contains a character a header cannot carry"
        ));
    };
    let name = header_name;
    if protected_reply_header(&name) {
        return reject_reply(format_args!(
            "`{name}` is set by the runtime and cannot be set by a handler"
        ));
    }
    let mut headers = reply_headers_lock();
    let entries = headers.entry(reply_header_key(response)).or_default();
    if !append {
        entries.retain(|(entry_name, _)| *entry_name != name);
    }
    entries.push((name, value));
    0
}

fn protected_reply_header(name: &HeaderName) -> bool {
    matches!(
        name.as_str(),
        "connection" | "content-length" | "set-cookie" | "transfer-encoding"
    )
}

unsafe fn append_cookie(response: &mut HttpResponse, cookie: String) {
    let mut current = text(&response.cookies).unwrap_or_default();
    if !current.is_empty() {
        current.push('\n');
    }
    current.push_str(&cookie);
    // `response.cookies` is only ever produced by this function (via
    // `into_raw`) or left null, so any prior value here is always our own
    // heap allocation, never borrowed/static, safe to reclaim before the
    // overwrite below, unlike `response.body`, which codegen and native
    // handlers can also point at static memory.
    let previous = std::mem::replace(
        &mut response.cookies,
        crate::strings::alloc_string(&current),
    );
    previous.release();
}

unsafe fn format_cookie_with_options(
    name: &str,
    value: &str,
    options: *const CookieOptions,
) -> Result<String, ()> {
    let mut cookie = format!("{name}={value}");
    if options.is_null() {
        return Ok(cookie);
    }
    let options = &*options;
    let domain = optional_cookie_string(options.domain)?;
    let path = optional_cookie_string(options.path)?;
    let same_site = optional_cookie_string(options.same_site)?;
    let max_age = options.max_age.as_ref().copied();
    let secure = options.secure.as_ref().copied().unwrap_or(false);
    let http_only = options.http_only.as_ref().copied().unwrap_or(false);

    if let Some(domain) = domain {
        if !valid_cookie_domain(&domain) {
            return Err(());
        }
        cookie.push_str("; Domain=");
        cookie.push_str(&domain);
    }
    if let Some(path) = path {
        if !valid_cookie_path(&path) {
            return Err(());
        }
        cookie.push_str("; Path=");
        cookie.push_str(&path);
    }
    if let Some(max_age) = max_age {
        if max_age < 0 {
            return Err(());
        }
        cookie.push_str("; Max-Age=");
        cookie.push_str(&max_age.to_string());
    }
    if let Some(same_site) = same_site.as_deref() {
        if !matches!(same_site, "lax" | "strict" | "none") || (same_site == "none" && !secure) {
            return Err(());
        }
        cookie.push_str("; SameSite=");
        cookie.push_str(match same_site {
            "lax" => "Lax",
            "strict" => "Strict",
            "none" => "None",
            _ => unreachable!("same-site values are validated above"),
        });
    }
    if secure {
        cookie.push_str("; Secure");
    }
    if http_only {
        cookie.push_str("; HttpOnly");
    }
    HeaderValue::from_str(&cookie).map_err(|_| ())?;
    Ok(cookie)
}

unsafe fn optional_cookie_string(value: *const TyrusString) -> Result<Option<String>, ()> {
    if value.is_null() {
        return Ok(None);
    }
    text(&*value).map(Some)
}

fn valid_cookie_domain(domain: &str) -> bool {
    !domain.is_empty()
        && domain
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
}

fn valid_cookie_path(path: &str) -> bool {
    path.starts_with('/')
        && !path
            .bytes()
            .any(|byte| byte.is_ascii_control() || matches!(byte, b';' | b','))
}

fn valid_cookie_name(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|byte| {
            matches!(
                byte,
                b'!' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b'-' | b'.' | b'0'..=b'9' | b'A'..=b'Z' | b'^' | b'_' | b'`' | b'a'..=b'z' | b'|' | b'~'
            )
        })
}

fn invalid_cookie_value(value: &str) -> bool {
    value.bytes().any(|byte| {
        byte < 0x21 || byte == b'"' || byte == b',' || byte == b';' || byte == b'\\' || byte == 0x7f
    })
}

#[cfg(test)]
mod route_params_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A body that arrives in one piece larger than the stream's capacity has
    /// to be split, not refused.
    ///
    /// How the transport groups a body is not something the program chooses:
    /// it coalesces, so a busy machine that reads the socket late is handed
    /// bigger pieces. Failing on a piece wider than the buffer made a transfer
    /// succeed or fail by timing alone, which is what a stream's capacity must
    /// never mean.
    #[tokio::test]
    async fn a_request_body_piece_wider_than_the_capacity_is_split_rather_than_refused() {
        let oversized = vec![7_u8; HTTP_STREAM_BUFFER_BYTES * 3 + 11];
        let readable = stream_request_body(Body::from(oversized.clone()), oversized.len() + 1);
        let stream = unsafe { crate::stream::take_owned_readable_stream(readable) };

        let mut received = Vec::new();
        while let Some(chunk) = crate::stream::read_owned_byte_stream(&stream)
            .await
            .unwrap()
        {
            assert!(
                chunk.len() <= HTTP_STREAM_BUFFER_BYTES,
                "a chunk wider than the capacity reached the reader"
            );
            received.extend_from_slice(&chunk);
        }
        assert_eq!(received, oversized);
    }

    /// A route's shape is fixed, so its parameters are resolved once at
    /// registration. What a request then does is index its own segments.
    #[test]
    fn parameters_are_resolved_from_the_route_once() {
        let params = RouteParams::parse("/users/:id/posts/:slug");
        assert_eq!(
            params.names,
            vec![(2, "id".to_string()), (4, "slug".to_string())]
        );

        let json = path_params_json(&params, "/users/42/posts/hello");
        assert!(json.contains("\"id\""), "{json}");
        assert!(json.contains("42"), "{json}");
        assert!(json.contains("hello"), "{json}");
    }

    #[test]
    fn url_components_are_decoded_before_schema_validation() {
        let params = RouteParams::parse("/users/:name");
        let params: serde_json::Value =
            serde_json::from_str(&path_params_json(&params, "/users/Ada%20Lovelace")).unwrap();
        assert_eq!(params["name"], "Ada Lovelace");

        let query: serde_json::Value =
            serde_json::from_str(&query_json("term=type%20safe&plus=a%2Bb&space=hello+world"))
                .unwrap();
        assert_eq!(query["term"], "type safe");
        assert_eq!(query["plus"], "a+b");
        assert_eq!(query["space"], "hello world");
    }

    /// Repetition is the one thing a query string does say by itself, so it
    /// still becomes an array. What it does not say is a type: `limit=25` and
    /// `enabled=true` stay text here, and the schema that declares `i32` or
    /// `boolean` is what reads them as one.
    #[test]
    fn repeated_query_keys_are_preserved_as_arrays_of_text() {
        let query: serde_json::Value = serde_json::from_str(&query_json(
            "tag=rust&tag=llvm&tag=wasm&limit=25&enabled=true",
        ))
        .unwrap();
        assert_eq!(query["tag"], serde_json::json!(["rust", "llvm", "wasm"]));
        assert_eq!(query["limit"], "25");
        assert_eq!(query["enabled"], "true");
    }

    #[test]
    fn malformed_accept_encoding_quality_never_enables_a_coding() {
        assert_eq!(
            preferred_response_encoding(Some("br;q=invalid, gzip;q=0.5")),
            Some(ResponseEncoding::Gzip)
        );
        assert_eq!(preferred_response_encoding(Some("br;q=2")), None);
    }

    /// A static route answers with a constant instead of splitting two paths
    /// and building an empty object per request.
    #[test]
    fn a_static_route_has_no_parameters() {
        let params = RouteParams::parse("/health");
        assert!(params.is_empty());
        assert_eq!(path_params_json(&params, "/health"), empty_json_object());
    }

    /// A `:` with no name after it is not a parameter, and a request shorter
    /// than the route yields an empty value rather than panicking on the index.
    #[test]
    fn malformed_and_short_paths_do_not_panic() {
        let bare = RouteParams::parse("/users/:");
        assert!(bare.is_empty());

        let params = RouteParams::parse("/users/:id/posts/:slug");
        let json = path_params_json(&params, "/users/42");
        assert!(json.contains("\"id\""), "{json}");
        assert!(json.contains("\"slug\""), "{json}");
    }

    #[test]
    fn rate_limiter_never_exceeds_maximum_under_concurrent_requests() {
        let limiter = RateLimiter::new_with_global(32, 60_000, -1);
        let accepted = Arc::new(AtomicUsize::new(0));
        let workers: Vec<_> = (0..8)
            .map(|_| {
                let limiter = Arc::clone(&limiter);
                let accepted = Arc::clone(&accepted);
                std::thread::spawn(move || {
                    for _ in 0..32 {
                        if limiter.allow(IpAddr::V4(Ipv4Addr::LOCALHOST)).is_ok() {
                            accepted.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                })
            })
            .collect();
        for worker in workers {
            worker.join().unwrap();
        }
        assert_eq!(accepted.load(Ordering::Relaxed), 32);
    }

    /// A full table must not answer 429 to a client it has never seen. Filling
    /// it from many addresses would otherwise be a denial of service delivered
    /// by the limiter itself.
    #[test]
    fn a_full_rate_limiter_still_serves_a_new_client() {
        let limiter = RateLimiter::new_with_global(1, 60_000, -1);
        let start = StdInstant::now();
        for index in 0..MAX_RATE_LIMIT_BUCKETS {
            let peer = IpAddr::V4(Ipv4Addr::from((index as u32).to_be_bytes()));
            assert!(limiter.allow_at(peer, start).is_ok());
        }
        let newcomer = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 9));
        assert!(
            limiter.allow_at(newcomer, start).is_ok(),
            "a full table refused a client it had never seen"
        );
    }

    /// A ban has to outlive the pressure that provoked it. The banned bucket is
    /// the stalest record in the table by construction, because a refused
    /// request never reaches the refill that moves its clock, so both sweeps
    /// that keep the table bounded used to remove it first and hand the
    /// attacker an early pardon for the cost of arriving from more addresses.
    #[test]
    fn a_ban_survives_a_table_full_of_other_clients() {
        // One request per minute, banned after a single exceeded request, for
        // an hour: a ban far longer than the window, which is the point.
        let limiter = RateLimiter::new_with_ban(1, 60_000, -1, 0, 3_600_000);
        let start = StdInstant::now();
        let offender = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 9));

        assert!(limiter.allow_at(offender, start).is_ok());
        assert!(matches!(
            limiter.allow_at(offender, start),
            Err(RateLimitRejection::Banned(_))
        ));

        // The table fills from elsewhere, well past the window, which is what
        // triggers both the expiry sweep and the batch eviction.
        let later = start + Duration::from_millis(120_000);
        for index in 0..MAX_RATE_LIMIT_BUCKETS {
            let peer = IpAddr::V4(Ipv4Addr::from((index as u32).to_be_bytes()));
            let _ = limiter.allow_at(peer, later);
        }

        assert!(
            matches!(
                limiter.allow_at(offender, later),
                Err(RateLimitRejection::Banned(_))
            ),
            "a banned client was pardoned by the table filling up"
        );
    }

    #[test]
    fn a_trusted_proxy_matches_only_its_own_network() {
        let network = TrustedProxy::parse("10.0.0.0/8").unwrap();
        assert!(network.contains("10.1.2.3".parse().unwrap()));
        assert!(!network.contains("11.0.0.1".parse().unwrap()));

        let single = TrustedProxy::parse("192.168.0.7").unwrap();
        assert!(single.contains("192.168.0.7".parse().unwrap()));
        assert!(!single.contains("192.168.0.8".parse().unwrap()));

        // A prefix that ends inside a byte still compares that byte.
        let partial = TrustedProxy::parse("192.168.128.0/17").unwrap();
        assert!(partial.contains("192.168.200.1".parse().unwrap()));
        assert!(!partial.contains("192.168.127.1".parse().unwrap()));

        // A v6 network never matches a v4 address.
        let v6 = TrustedProxy::parse("::1/128").unwrap();
        assert!(v6.contains("::1".parse().unwrap()));
        assert!(!v6.contains("127.0.0.1".parse().unwrap()));

        assert!(TrustedProxy::parse("10.0.0.0/33").is_none());
        assert!(TrustedProxy::parse("not-an-address").is_none());
    }

    /// The header is evidence only when the machine that sent it is one the
    /// operator listed. Otherwise a caller could present a new address per
    /// request and never reach a limit.
    #[test]
    fn a_forwarded_client_is_read_only_from_a_trusted_peer() {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("x-forwarded-for", "203.0.113.9".parse().unwrap());

        let untrusted = std::sync::RwLock::new(HttpServerConfig::default());
        let peer: IpAddr = "127.0.0.1".parse().unwrap();
        assert_eq!(client_address(peer, &headers, &untrusted), peer);

        let trusted = std::sync::RwLock::new(HttpServerConfig {
            trusted_proxies: vec![TrustedProxy::parse("127.0.0.0/8").unwrap()],
            ..HttpServerConfig::default()
        });
        assert_eq!(
            client_address(peer, &headers, &trusted),
            "203.0.113.9".parse::<IpAddr>().unwrap()
        );
    }

    /// A selected header replaces the conventional forwarding headers, but
    /// only after the peer itself has passed the trusted-proxy check.
    #[test]
    fn a_custom_identity_header_is_trusted_only_from_a_trusted_peer() {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("x-client-ip", "203.0.113.9".parse().unwrap());
        headers.insert("x-forwarded-for", "198.51.100.7".parse().unwrap());
        let peer: IpAddr = "127.0.0.1".parse().unwrap();

        let untrusted = std::sync::RwLock::new(HttpServerConfig {
            trusted_proxy_identity_header: Some("x-client-ip".to_string()),
            ..HttpServerConfig::default()
        });
        assert_eq!(client_address(peer, &headers, &untrusted), peer);

        let trusted = std::sync::RwLock::new(HttpServerConfig {
            trusted_proxies: vec![TrustedProxy::parse("127.0.0.0/8").unwrap()],
            trusted_proxy_identity_header: Some("x-client-ip".to_string()),
            ..HttpServerConfig::default()
        });
        assert_eq!(
            client_address(peer, &headers, &trusted),
            "203.0.113.9".parse::<IpAddr>().unwrap()
        );
    }

    /// Only the hops the trusted chain vouched for count. Anything further left
    /// was written by the caller.
    #[test]
    fn forwarded_chains_stop_at_the_first_untrusted_hop() {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            "1.2.3.4, 203.0.113.9, 10.0.0.5".parse().unwrap(),
        );
        let config = std::sync::RwLock::new(HttpServerConfig {
            trusted_proxies: vec![
                TrustedProxy::parse("127.0.0.0/8").unwrap(),
                TrustedProxy::parse("10.0.0.0/8").unwrap(),
            ],
            ..HttpServerConfig::default()
        });
        assert_eq!(
            client_address("127.0.0.1".parse().unwrap(), &headers, &config),
            "203.0.113.9".parse::<IpAddr>().unwrap()
        );
    }

    /// Both spellings are read, each as its own chain, and both tolerate a port
    /// and a bracketed IPv6 literal.
    #[test]
    fn forwarded_addresses_are_read_in_every_shape_they_arrive_in() {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("x-forwarded-for", "198.51.100.1".parse().unwrap());
        headers.insert(
            axum::http::header::FORWARDED,
            r#"for="[2001:db8::1]:8080";proto=https"#.parse().unwrap(),
        );
        assert_eq!(
            forwarded_chains(&headers),
            vec![
                vec!["2001:db8::1".parse::<IpAddr>().unwrap()],
                vec!["198.51.100.1".parse::<IpAddr>().unwrap()],
            ]
        );

        let mut ports = axum::http::HeaderMap::new();
        ports.insert("x-forwarded-for", "198.51.100.1:4321".parse().unwrap());
        assert_eq!(
            forwarded_chains(&ports),
            vec![vec!["198.51.100.1".parse::<IpAddr>().unwrap()]]
        );
    }

    /// A caller behind a trusted proxy must not be able to choose its own
    /// identity by sending the forwarding header the proxy leaves alone.
    #[test]
    fn forwarding_headers_that_disagree_fall_back_to_the_peer() {
        let peer: IpAddr = "127.0.0.1".parse().unwrap();
        let config = std::sync::RwLock::new(HttpServerConfig {
            trusted_proxies: vec![TrustedProxy::parse("127.0.0.0/8").unwrap()],
            ..HttpServerConfig::default()
        });

        // The proxy appended the real client; the caller wrote the other
        // header itself, naming an address of its choosing.
        let mut forged = axum::http::HeaderMap::new();
        forged.insert("x-forwarded-for", "203.0.113.9".parse().unwrap());
        forged.insert(
            axum::http::header::FORWARDED,
            "for=198.51.100.7".parse().unwrap(),
        );
        assert_eq!(client_address(peer, &forged, &config), peer);

        // Both spellings naming the same client is a proxy writing both, and
        // it is believed.
        let mut agreeing = axum::http::HeaderMap::new();
        agreeing.insert("x-forwarded-for", "203.0.113.9".parse().unwrap());
        agreeing.insert(
            axum::http::header::FORWARDED,
            "for=203.0.113.9".parse().unwrap(),
        );
        assert_eq!(
            client_address(peer, &agreeing, &config),
            "203.0.113.9".parse::<IpAddr>().unwrap()
        );

        // A declared identity header is the only one read, so the caller's
        // spare header has nothing to disagree with.
        let declared = std::sync::RwLock::new(HttpServerConfig {
            trusted_proxies: vec![TrustedProxy::parse("127.0.0.0/8").unwrap()],
            trusted_proxy_identity_header: Some("x-client-ip".to_string()),
            ..HttpServerConfig::default()
        });
        let mut mixed = axum::http::HeaderMap::new();
        mixed.insert("x-client-ip", "203.0.113.9".parse().unwrap());
        mixed.insert(
            axum::http::header::FORWARDED,
            "for=198.51.100.7".parse().unwrap(),
        );
        assert_eq!(
            client_address(peer, &mixed, &declared),
            "203.0.113.9".parse::<IpAddr>().unwrap()
        );
    }

    #[test]
    fn rate_limiter_refills_one_token_over_its_window() {
        let limiter = RateLimiter::new_with_global(1, 1_000, -1);
        let peer = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let start = StdInstant::now();
        assert!(limiter.allow_at(peer, start).is_ok());
        assert!(limiter
            .allow_at(peer, start + Duration::from_millis(999))
            .is_err());
        assert!(limiter
            .allow_at(peer, start + Duration::from_millis(1_000))
            .is_ok());
    }

    #[test]
    fn rate_limiter_refills_continuously_without_a_window_edge_burst() {
        let limiter = RateLimiter::new_with_global(2, 1_000, -1);
        let peer = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let start = StdInstant::now();
        assert!(limiter.allow_at(peer, start).is_ok());
        assert!(limiter.allow_at(peer, start).is_ok());
        // Half a window creates exactly one token, not a new two-request
        // window as the old fixed-window implementation did.
        assert!(limiter
            .allow_at(peer, start + Duration::from_millis(500))
            .is_ok());
        assert!(limiter
            .allow_at(peer, start + Duration::from_millis(999))
            .is_err());
        assert!(limiter
            .allow_at(peer, start + Duration::from_millis(1_000))
            .is_ok());
    }

    #[test]
    fn rate_limiter_enforces_global_maximum_across_client_identities() {
        let limiter = RateLimiter::new_with_global(2, 1_000, 3);
        let first = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
        let second = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 2));
        let start = StdInstant::now();
        assert!(limiter.allow_at(first, start).is_ok());
        assert!(limiter.allow_at(first, start).is_ok());
        assert!(limiter.allow_at(second, start).is_ok());
        assert!(limiter.allow_at(second, start).is_err());
    }

    #[test]
    fn rate_limiter_bans_after_configured_identity_exceedances() {
        let limiter = RateLimiter::new_with_ban(1, 1_000, -1, 2, 5_000);
        let peer = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let start = StdInstant::now();
        assert!(limiter.allow_at(peer, start).is_ok());
        assert_eq!(
            limiter.allow_at(peer, start),
            Err(RateLimitRejection::Limited(Duration::from_secs(1)))
        );
        assert!(matches!(
            limiter.allow_at(peer, start),
            Err(RateLimitRejection::Limited(_))
        ));
        assert_eq!(
            limiter.allow_at(peer, start),
            Err(RateLimitRejection::Banned(Duration::from_secs(5)))
        );
        assert!(matches!(
            limiter.allow_at(peer, start + Duration::from_secs(1)),
            Err(RateLimitRejection::Banned(_))
        ));
    }

    #[test]
    fn global_limit_does_not_accumulate_identity_ban_strikes() {
        let limiter = RateLimiter::new_with_ban(2, 1_000, 1, 0, 5_000);
        let first = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
        let second = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 2));
        let start = StdInstant::now();
        assert!(limiter.allow_at(first, start).is_ok());
        assert!(matches!(
            limiter.allow_at(second, start),
            Err(RateLimitRejection::Limited(_))
        ));
        assert!(matches!(
            limiter.allow_at(second, start),
            Err(RateLimitRejection::Limited(_))
        ));
        assert_eq!(
            limiter.state.lock().unwrap().buckets[&second].exceedances,
            0
        );
    }

    #[test]
    fn rejected_global_limit_does_not_spend_the_identity_token() {
        let limiter = RateLimiter::new_with_global(2, 1_000, 1);
        let first = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
        let second = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 2));
        let start = StdInstant::now();
        assert!(limiter.allow_at(first, start).is_ok());
        assert!(limiter.allow_at(second, start).is_err());
        let state = limiter.state.lock().unwrap();
        assert_eq!(state.buckets.get(&second).unwrap().credit, limiter.capacity);
        drop(state);
        // At one second both buckets have refilled, and the second identity can
        // use its original credit because the rejected request did not spend it.
        assert!(limiter
            .allow_at(second, start + Duration::from_millis(1_000))
            .is_ok());
    }

    #[test]
    fn rate_limit_numeric_helpers_cap_credit_and_round_retry_up() {
        assert_eq!(refill_credit(3, 10, 2, 20), 20);
        assert_eq!(refill_credit(3, 2, 2, 20), 7);
        assert_eq!(retry_after_nanos(3, 8, 2), Some(3));
        assert_eq!(retry_after_nanos(8, 8, 2), None);
    }

    #[test]
    fn csrf_requires_matching_cookie_and_header_only_for_unsafe_methods() {
        let csrf = CsrfConfig {
            cookie: "__Host-csrf".to_string(),
            header: axum::http::HeaderName::from_static("x-csrf-token"),
        };
        let mut matching = axum::http::HeaderMap::new();
        matching.insert(
            "cookie",
            "session=abc; __Host-csrf=token-123".parse().unwrap(),
        );
        matching.insert("x-csrf-token", "token-123".parse().unwrap());
        assert!(csrf_request_is_valid(&matching, &csrf));
        assert!(csrf_protected_method(&Method::POST));
        assert!(csrf_protected_method(&Method::DELETE));
        assert!(!csrf_protected_method(&Method::GET));
        assert!(!csrf_protected_method(&Method::HEAD));
        assert!(!csrf_protected_method(&Method::OPTIONS));

        let mut mismatching = matching.clone();
        mismatching.insert("x-csrf-token", "token-124".parse().unwrap());
        assert!(!csrf_request_is_valid(&mismatching, &csrf));
        assert!(!csrf_request_is_valid(&axum::http::HeaderMap::new(), &csrf));
    }

    #[test]
    fn csrf_comparison_handles_different_lengths_without_accepting_prefixes() {
        assert!(csrf_tokens_match("same", "same"));
        assert!(!csrf_tokens_match("same", "same-but-longer"));
        assert!(!csrf_tokens_match("same-but-longer", "same"));
        assert!(!csrf_tokens_match("same", "sane"));
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::{refill_credit, retry_after_nanos};

    #[kani::proof]
    fn rate_limit_refill_never_exceeds_capacity() {
        let credit: u128 = kani::any();
        let elapsed_nanos: u128 = kani::any();
        let max: u64 = kani::any();
        let capacity: u128 = kani::any();
        kani::assume(credit <= capacity);

        let refilled = refill_credit(credit, elapsed_nanos, max, capacity);

        assert!(refilled <= capacity);
        assert!(refilled >= credit);
    }

    #[kani::proof]
    fn rate_limit_retry_after_is_precise_or_absent() {
        let credit: u128 = kani::any();
        let cost: u128 = kani::any();
        let max: u64 = kani::any();

        match retry_after_nanos(credit, cost, max) {
            None => assert!(credit >= cost),
            Some(delay) => {
                assert!(credit < cost);
                assert!(delay > 0);
            }
        }
    }
}
