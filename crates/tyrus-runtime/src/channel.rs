//! Typed channels for `tyrus:tasks` (`channel<T>`).
//!
//! A channel message is a boxed payload plus its drop function — exactly the
//! convention `Promise<T>` already uses (`TyrusPromiseDrop`, see
//! `promise.rs`): the codegen heap-allocates the value being sent and hands
//! the runtime the same pointer/drop pair it would give `tyrus_promise_
//! resolve`. This is why channel payloads are restricted to the same subset
//! `Promise<T>` supports today — strings, Copy arrays, and Copy scalars —
//! not arbitrary interfaces; codegen picks the drop function from the same
//! match arms `emit_promise_instance_method` uses for a resolved payload.
//!
//! `recv(): Promise<T?>` needs one more level of boxing than it looks like it
//! should: an `Optional<T>` is, at the LLVM level, always a pointer that is
//! null for `None` and a boxed `T` for `Some` (see `llvm_type`'s `Type::
//! Optional` arm) — but a *resolved* `Promise<P>`'s payload pointer is
//! itself a box holding a `P`-shaped value (`await` loads `llvm_type(P)`
//! from it, see `core.rs`'s await codegen). With `P = Optional<T>`, that
//! means the resolve payload must be a box *containing* the `T?` pointer,
//! not the `T?` pointer forwarded directly as if it already were that box —
//! passing it directly lets a present value's own bytes be read back as this
//! outer pointer instead, corrupting the very first non-`None` receive.
//! `box_recv_payload`/`drop_recv_payload` below do that extra wrapping.

use std::ffi::c_void;
use std::sync::Arc;

use tokio::sync::{mpsc, Mutex as AsyncMutex};

use crate::abi::TyrusPromiseDrop;
use crate::executor::executor;
use crate::promise::{tyrus_promise_fulfill, tyrus_promise_pending, tyrus_promise_retain};
use crate::TyrusPromise;
use tyrus_string::TyrusString;

/// One value moving through a channel: the boxed payload and how to free it,
/// exactly `TyrusPromiseDrop`'s pair.
struct ChannelMessage {
    value: *mut c_void,
    drop_value: TyrusPromiseDrop,
}

// SAFETY: `value` is a pointer to data the sender heap-allocated specifically
// to hand off through this channel; ownership transfers to the receiver, so
// nothing else touches it concurrently while it is in flight.
unsafe impl Send for ChannelMessage {}

impl Drop for ChannelMessage {
    fn drop(&mut self) {
        // A message dropped without being received (the channel was closed
        // and discarded with pending values) still owns its payload and must
        // release it, the same way an unawaited rejected Promise's boxed
        // error would leak otherwise.
        if !self.value.is_null() {
            if let Some(drop_value) = self.drop_value {
                unsafe { drop_value(self.value) };
            }
        }
    }
}

/// The outer box `recv`'s resolved `Promise<T?>` payload points to: the `T?`
/// pointer itself (null for `None`, a boxed `T` for `Some`) plus the drop
/// function that frees that inner box, if any. A plain `await` only ever
/// reads the first word (the `inner` pointer, matching `llvm_type(T?)`) and
/// frees the whole allocation with `free()` once done — `inner_drop` exists
/// only so `drop_recv_payload` can also release the inner box on the other
/// path, a promise dropped without ever being awaited.
#[repr(C)]
struct BoxedRecvPayload {
    inner: *mut c_void,
    inner_drop: TyrusPromiseDrop,
}

fn box_recv_payload(inner: *mut c_void, inner_drop: TyrusPromiseDrop) -> *mut c_void {
    let storage =
        unsafe { libc::malloc(std::mem::size_of::<BoxedRecvPayload>()) } as *mut BoxedRecvPayload;
    if storage.is_null() {
        return std::ptr::null_mut();
    }
    // `write`, not assignment: the slot is uninitialized `malloc` memory.
    unsafe { std::ptr::write(storage, BoxedRecvPayload { inner, inner_drop }) };
    storage.cast()
}

unsafe extern "C" fn drop_recv_payload(payload: *mut c_void) {
    if payload.is_null() {
        return;
    }
    let boxed = payload as *mut BoxedRecvPayload;
    // SAFETY: only ever called on a pointer `box_recv_payload` produced.
    let value = unsafe { std::ptr::read(boxed) };
    if !value.inner.is_null() {
        if let Some(inner_drop) = value.inner_drop {
            unsafe { inner_drop(value.inner) };
        }
    }
    unsafe { libc::free(payload) };
}

enum SenderKind {
    Bounded(mpsc::Sender<ChannelMessage>),
    Unbounded(mpsc::UnboundedSender<ChannelMessage>),
}

enum ReceiverKind {
    Bounded(mpsc::Receiver<ChannelMessage>),
    Unbounded(mpsc::UnboundedReceiver<ChannelMessage>),
}

/// The `Sender<T>` runtime handle. Reference-counted like `TyrusPromise` and
/// `JoinHandle<T>`'s underlying promise, so codegen can retain/free it the
/// same way.
pub struct TyrusChannelSender {
    kind: SenderKind,
}

/// The `Receiver<T>` runtime handle. `recv`/`tryRecv` need exclusive access
/// to the underlying tokio receiver; `tokio::sync::Mutex` (not `std::sync::
/// Mutex`) is required because `recv()`'s own wait holds the lock across a
/// real `.await`, which a blocking mutex must never do.
pub struct TyrusChannelReceiver {
    kind: AsyncMutex<ReceiverKind>,
}

/// Returned by value from `tyrus_channel_new_*`: two owned opaque handles,
/// matching the `[Sender<T>, Receiver<T>]` tuple `channel<T>()` returns.
#[repr(C)]
pub struct TyrusChannelPair {
    pub sender: *const TyrusChannelSender,
    pub receiver: *const TyrusChannelReceiver,
}

// SAFETY: `out` must point to a valid, writable `TyrusChannelPair`.
unsafe fn new_pair(capacity: Option<usize>, out: *mut TyrusChannelPair) {
    let (sender_kind, receiver_kind) = match capacity {
        Some(capacity) => {
            let (tx, rx) = mpsc::channel(capacity.max(1));
            (SenderKind::Bounded(tx), ReceiverKind::Bounded(rx))
        }
        None => {
            let (tx, rx) = mpsc::unbounded_channel();
            (SenderKind::Unbounded(tx), ReceiverKind::Unbounded(rx))
        }
    };
    let sender = Arc::new(TyrusChannelSender { kind: sender_kind });
    let receiver = Arc::new(TyrusChannelReceiver {
        kind: AsyncMutex::new(receiver_kind),
    });
    unsafe {
        *out = TyrusChannelPair {
            sender: Arc::into_raw(sender),
            receiver: Arc::into_raw(receiver),
        };
    }
}

/// Create a channel — `channel<T>(capacity?)`. `capacity` is `usize?`'s own
/// native ABI shape: null for the omitted/`None` case (unbounded), or a
/// pointer to a boxed `usize` otherwise (bounded) — the same "an `Optional`
/// is always a pointer, whatever it boxes" representation every other
/// `T?`-typed native parameter already uses (see `tyrus_net_resolve`'s own
/// `timeoutMs?: u64`), which matters here because `capacity?` is not only
/// omittable at the call site: `const cap: usize? = ...; channel<T>(cap)`
/// passes a value whose presence is decided at runtime, not by how many
/// arguments the call has syntactically. Writes the result through `out` (a
/// single out-param, not a returned struct: see the `<Módulo>Error`
/// convention in `AGENTS.md` — this avoids depending on how a multi-field
/// aggregate crosses the `extern "C"` ABI on every target, native and WASM
/// alike).
///
/// # Safety
///
/// `out` must point to a valid, writable `TyrusChannelPair`. `capacity` must
/// be null or point to a valid `usize`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_channel_new(capacity: *const usize, out: *mut TyrusChannelPair) {
    let capacity = if capacity.is_null() {
        None
    } else {
        Some(unsafe { *capacity })
    };
    unsafe { new_pair(capacity, out) };
}

/// # Safety
///
/// `sender` must be a valid handle returned by `tyrus_channel_new_unbounded`/`tyrus_channel_new_bounded`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_channel_sender_retain(
    sender: *const TyrusChannelSender,
) -> *const TyrusChannelSender {
    Arc::increment_strong_count(sender);
    sender
}

/// # Safety
///
/// `sender` must be a valid handle returned by `tyrus_channel_new_unbounded`/`tyrus_channel_new_bounded`, or null.
#[no_mangle]
pub unsafe extern "C" fn tyrus_channel_sender_free(sender: *const TyrusChannelSender) {
    if !sender.is_null() {
        drop(Arc::from_raw(sender));
    }
}

/// # Safety
///
/// `receiver` must be a valid handle returned by `tyrus_channel_new_unbounded`/`tyrus_channel_new_bounded`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_channel_receiver_retain(
    receiver: *const TyrusChannelReceiver,
) -> *const TyrusChannelReceiver {
    Arc::increment_strong_count(receiver);
    receiver
}

/// # Safety
///
/// `receiver` must be a valid handle returned by `tyrus_channel_new_unbounded`/`tyrus_channel_new_bounded`, or null.
#[no_mangle]
pub unsafe extern "C" fn tyrus_channel_receiver_free(receiver: *const TyrusChannelReceiver) {
    if !receiver.is_null() {
        drop(Arc::from_raw(receiver));
    }
}

/// `Sender<T>.send(value): Promise<void>` — waits for space when the
/// channel is bounded and full; settles immediately once accepted (an
/// unbounded channel, or a bounded one with room). Rejects if every
/// `Receiver<T>` has already been dropped.
///
/// # Safety
///
/// `sender` must be a valid handle; `value`/`drop_value` must be a pointer this
/// process heap-allocated (or null with a no-op drop) and its matching drop function.
#[no_mangle]
pub unsafe extern "C" fn tyrus_channel_send(
    sender: *const TyrusChannelSender,
    value: *mut c_void,
    drop_value: TyrusPromiseDrop,
) -> *mut TyrusPromise {
    let sender = unsafe { Arc::from_raw(sender) };
    let sender = std::mem::ManuallyDrop::new(sender);
    let sender: Arc<TyrusChannelSender> = Arc::clone(&sender);
    let promise = tyrus_promise_pending();
    unsafe { tyrus_promise_retain(promise) };
    let message = ChannelMessage { value, drop_value };
    let promise_address = promise as usize;
    executor().spawn(async move {
        let sent = match &sender.kind {
            SenderKind::Bounded(tx) => tx.send(message).await.is_ok(),
            SenderKind::Unbounded(tx) => tx.send(message).is_ok(),
        };
        let promise = promise_address as *mut TyrusPromise;
        unsafe {
            if sent {
                tyrus_promise_fulfill(promise, std::ptr::null_mut(), None);
            } else {
                crate::promise::tyrus_promise_reject_pending(
                    promise,
                    TyrusString::literal("channel is closed"),
                );
            }
            crate::promise::tyrus_promise_free(promise);
        }
    });
    promise
}

/// `Sender<T>.trySend(value): boolean` — never waits: `true` when the value
/// was accepted immediately, `false` when the channel is full (bounded only)
/// or every `Receiver<T>` has already been dropped. On `false` the caller
/// keeps ownership of `value` — codegen must not treat it as consumed the
/// way `send`'s always-accepted payload is.
///
/// # Safety
///
/// `sender` must be a valid handle; `value`/`drop_value` must be a pointer this
/// process heap-allocated (or null with a no-op drop) and its matching drop function.
#[no_mangle]
pub unsafe extern "C" fn tyrus_channel_try_send(
    sender: *const TyrusChannelSender,
    value: *mut c_void,
    drop_value: TyrusPromiseDrop,
) -> i32 {
    let sender = unsafe { &*sender };
    let message = ChannelMessage { value, drop_value };
    let result = match &sender.kind {
        SenderKind::Bounded(tx) => tx.try_send(message).is_ok(),
        SenderKind::Unbounded(tx) => tx.send(message).is_ok(),
    };
    i32::from(result)
}

/// `Receiver<T>.recv(): Promise<T?>` — waits for the next message, or
/// resolves to `None` (a null payload) once every `Sender<T>` has been
/// dropped and no message remains buffered.
///
/// # Safety
///
/// `receiver` must be a valid handle returned by `tyrus_channel_new_unbounded`/`tyrus_channel_new_bounded`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_channel_recv(
    receiver: *const TyrusChannelReceiver,
) -> *mut TyrusPromise {
    let receiver = unsafe { Arc::from_raw(receiver) };
    let receiver = std::mem::ManuallyDrop::new(receiver);
    let receiver: Arc<TyrusChannelReceiver> = Arc::clone(&receiver);
    let promise = tyrus_promise_pending();
    unsafe { tyrus_promise_retain(promise) };
    let promise_address = promise as usize;
    executor().spawn(async move {
        let mut guard = receiver.kind.lock().await;
        let received = match &mut *guard {
            ReceiverKind::Bounded(rx) => rx.recv().await,
            ReceiverKind::Unbounded(rx) => rx.recv().await,
        };
        drop(guard);
        let promise = promise_address as *mut TyrusPromise;
        unsafe {
            let outer = match received {
                Some(message) => {
                    let message = std::mem::ManuallyDrop::new(message);
                    box_recv_payload(message.value, message.drop_value)
                }
                None => box_recv_payload(std::ptr::null_mut(), None),
            };
            tyrus_promise_fulfill(promise, outer, Some(drop_recv_payload));
            crate::promise::tyrus_promise_free(promise);
        }
    });
    promise
}

/// `Receiver<T>.tryRecv(): T?` — never waits: the boxed next message if one
/// is already buffered, or null (`None`) if the channel is empty right now
/// (whether or not it is closed — a caller cannot tell those two apart from
/// `tryRecv` alone, matching `Promise<T>`'s own settle-once semantics: there
/// is no separate "closed" signal here, only "nothing available yet").
///
/// # Safety
///
/// `receiver` must be a valid handle returned by `tyrus_channel_new_unbounded`/`tyrus_channel_new_bounded`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_channel_try_recv(
    receiver: *const TyrusChannelReceiver,
) -> *mut c_void {
    let receiver = unsafe { &*receiver };
    // `try_lock` rather than a blocking lock: `tryRecv` is a synchronous,
    // best-effort call with no execution context guaranteed (unlike `recv`,
    // which always runs inside a spawned task), and a real owner of a
    // `Receiver<T>` never has two callers contending for it at once (the
    // borrow checker only lets one binding hold it, mirroring Rust's own
    // `mpsc::Receiver`, which is not `Clone`) — so a lock that is briefly
    // held elsewhere is treated the same as "nothing available yet" rather
    // than risking a synchronous block on the caller's thread.
    let Ok(mut guard) = receiver.kind.try_lock() else {
        return std::ptr::null_mut();
    };
    let received = match &mut *guard {
        ReceiverKind::Bounded(rx) => rx.try_recv().ok(),
        ReceiverKind::Unbounded(rx) => rx.try_recv().ok(),
    };
    match received {
        Some(message) => {
            let message = std::mem::ManuallyDrop::new(message);
            message.value
        }
        None => std::ptr::null_mut(),
    }
}

/// `Receiver<T>.close(): void` — the canonical close point for a channel
/// (see `../tyrus-roadmaps/tasks.md`, Fase 5). Chosen over `Sender<T>.
/// close()` because it maps directly onto tokio's own `Receiver::close()`/
/// `UnboundedReceiver::close()`: tokio has no sender-side close at all (a
/// bounded/unbounded `Sender` only stops accepting once every clone drops),
/// so closing from the sender side would mean hand-rolling a second
/// synchronization mechanism instead of reusing a tested one. After `close`,
/// `send`/`trySend` start failing, and `recv`/`tryRecv` still drain whatever
/// was already buffered before settling to `None`/null.
///
/// # Safety
///
/// `receiver` must be a valid handle returned by `tyrus_channel_new_unbounded`/`tyrus_channel_new_bounded`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_channel_close(receiver: *const TyrusChannelReceiver) {
    let receiver = unsafe { &*receiver };
    // `try_lock`, not a blocking lock: this can run on a tokio worker thread,
    // where a real blocking lock is unsound, and — like `tryRecv` — a
    // `Receiver<T>` has exactly one owner under the borrow checker's move
    // semantics, so contention here should not arise in a well-typed program.
    let Ok(mut guard) = receiver.kind.try_lock() else {
        return;
    };
    match &mut *guard {
        ReceiverKind::Bounded(rx) => rx.close(),
        ReceiverKind::Unbounded(rx) => rx.close(),
    }
}
