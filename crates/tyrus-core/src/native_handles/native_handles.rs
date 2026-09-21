//! The types that are a bare handle to something the runtime owns.
//!
//! A handle has no fields to lay out: it is one pointer, and the value in a
//! program is a name for something living on the other side of the FFI
//! boundary. Three questions are answered from this one list, and they used to
//! be answered from three separate ones that had drifted apart: how the type is
//! laid out, whether an asynchronous frame can hold it across a suspension, and
//! whether the checker should refuse a local of that type in an `async`
//! function. A name present in one list and missing from another is a program
//! the checker accepts and code generation refuses, or the reverse.

use crate::ast::Type;

/// Handles written as a plain name.
const OPAQUE_HANDLE_NAMES: &[&str] = &[
    "DigestStream",
    "FSWatcher",
    "HttpClientResponse",
    "HttpClientStreamResponse",
    "HttpRouter",
    "HttpServer",
    "ChildProcess",
    "Semaphore",
    "SemaphorePermit",
    "TcpListener",
    "TcpStream",
    "UdpSocket",
    "WebSocket",
];

/// Handles written with a payload type, as in `Sender<i32>`.
const GENERIC_HANDLE_NAMES: &[&str] = &[
    "Mutex",
    "MutexGuard",
    "Receiver",
    "RwLock",
    "RwReadGuard",
    "RwWriteGuard",
    "Sender",
    "ReadableStream",
    "WritableStream",
];

const TWO_ARGUMENT_GENERIC_HANDLE_NAMES: &[&str] = &["DuplexStream", "TransformStream"];

/// Whether a bare name is one of the opaque handles.
pub fn is_opaque_handle_name(name: &str) -> bool {
    OPAQUE_HANDLE_NAMES.contains(&name)
}

/// Whether `ty` is a handle, ignoring any `?` around it.
///
/// The optional form is still one pointer, and absence is the null one, so a
/// frame that can hold `HttpServer` can hold `HttpServer?` without learning
/// anything new. Reading through the `?` here is what makes the two agree; they
/// did not, and a `let server: HttpServer?;` was refused while the same
/// declaration without the `?` compiled.
pub fn is_handle_type(ty: &Type) -> bool {
    match ty {
        Type::Optional(inner) => is_handle_type(inner),
        Type::Readonly(inner) | Type::Ref(inner) | Type::MutRef(inner) => is_handle_type(inner),
        Type::Named(name) => is_opaque_handle_name(name),
        Type::Apply { name, args } => {
            (GENERIC_HANDLE_NAMES.contains(&name.as_str()) && args.len() == 1)
                || (TWO_ARGUMENT_GENERIC_HANDLE_NAMES.contains(&name.as_str()) && args.len() == 2)
        }
        _ => false,
    }
}
