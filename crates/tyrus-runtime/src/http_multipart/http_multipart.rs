//! Reading a `multipart/form-data` request body into parts.
//!
//! The parse happens here, in the runtime's request dispatch, rather than in
//! generated code. Everything it decides is a policy the runtime already owns
//! for every other body: which content type a route accepts, how large a body
//! may be, and which refusal a sender gets. Splitting those between two places
//! is how two rules that must agree stop agreeing.
//!
//! Parts are held in memory, bounded by the route's `bodyLimit` before a single
//! byte is read and by a per-part limit while reading. Spilling large parts to
//! temporary files belongs with streaming, which needs a cancellation and
//! backpressure contract this does not have yet.

use crate::abi::TyrusArray;
use crate::types::MultipartPart;
use axum::body::Bytes;
use tyrus_string::TyrusString;

/// How many parts a body may carry.
///
/// A body under the size limit can still be thousands of empty parts, and each
/// one costs allocations and an element the handler walks. The cap is on the
/// count because the byte limit cannot see it.
pub const MAX_MULTIPART_PARTS: usize = 128;

/// How large a single part may be, when the route does not say.
///
/// This is not redundant with `bodyLimit`, which bounds the whole body: a route
/// that raises the body limit to accept several files still wants each one
/// bounded on its own.
pub const DEFAULT_MAX_PART_BYTES: u64 = 2 * 1024 * 1024;

/// Why a multipart body was refused, and with which status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultipartRefusal {
    /// The route reads parts and the sender did not send any: a different
    /// format entirely, which is `415` and not a complaint about the data.
    NotMultipart,
    /// Well-formed enough to have a boundary, and then not.
    Malformed,
    /// More parts, or a larger part, than the route allows.
    TooLarge,
}

impl MultipartRefusal {
    pub const fn status(self) -> u16 {
        match self {
            Self::NotMultipart => 415,
            Self::Malformed => 400,
            Self::TooLarge => 413,
        }
    }
}

/// A parsed part, owning its own storage.
pub struct OwnedPart {
    pub name: String,
    pub file_name: Option<String>,
    pub content_type: Option<String>,
    pub bytes: Vec<u8>,
}

/// The file name a part claims, reduced to something that cannot name a
/// directory.
///
/// Only the last segment survives, and both separators are cut regardless of
/// the platform this runs on: a name is chosen by the sender, and a sender on
/// Windows writes `\` where the server may be reading on Linux. A name that is
/// empty, `.` or `..` after that names nothing and is reported as absent, which
/// is a state the program already has to handle.
///
/// This does not make a name safe to use as a path on its own. It makes it
/// impossible for the name to *escape* a directory the program chooses, which
/// is the part the program cannot check for itself once the name reaches it.
fn base_file_name(raw: &str) -> Option<String> {
    let name = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .trim()
        .to_string();
    if name.is_empty() || name == "." || name == ".." {
        return None;
    }
    Some(name)
}

/// Parses a buffered `multipart/form-data` body.
///
/// `content_type` is the header as the sender wrote it, boundary included.
pub async fn parse_multipart(
    body: Bytes,
    content_type: &str,
    max_part_bytes: u64,
) -> Result<Vec<OwnedPart>, MultipartRefusal> {
    let Ok(boundary) = multer::parse_boundary(content_type) else {
        return Err(MultipartRefusal::NotMultipart);
    };
    let constraints =
        multer::Constraints::new().size_limit(multer::SizeLimit::new().per_field(max_part_bytes));
    let stream = futures_util::stream::once(async move { Ok::<Bytes, std::io::Error>(body) });
    let mut multipart = multer::Multipart::with_constraints(stream, boundary, constraints);
    let mut parts = Vec::new();
    loop {
        let field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(error) => return Err(refusal_for(&error)),
        };
        if parts.len() == MAX_MULTIPART_PARTS {
            return Err(MultipartRefusal::TooLarge);
        }
        // A part with no name is not addressable: the program reads parts by
        // the name the form gave them, and one without a name could only be
        // found by position, which no sender guarantees.
        let name = field.name().unwrap_or_default().to_string();
        let file_name = field.file_name().and_then(base_file_name);
        let content_type = field.content_type().map(|value| value.to_string());
        let bytes = match field.bytes().await {
            Ok(bytes) => bytes.to_vec(),
            Err(error) => return Err(refusal_for(&error)),
        };
        parts.push(OwnedPart {
            name,
            file_name,
            content_type,
            bytes,
        });
    }
    Ok(parts)
}

/// Which refusal a parser error is.
///
/// A size limit is the sender being told to send less; anything else is a body
/// that could not be read. Answering one for the other tells a client to change
/// something that was never the problem.
fn refusal_for(error: &multer::Error) -> MultipartRefusal {
    match error {
        multer::Error::FieldSizeExceeded { .. } | multer::Error::StreamSizeExceeded { .. } => {
            MultipartRefusal::TooLarge
        }
        multer::Error::NoMultipart | multer::Error::NoBoundary => MultipartRefusal::NotMultipart,
        _ => MultipartRefusal::Malformed,
    }
}

/// Moves parsed parts into the C layout generated code reads.
///
/// The values are leaked deliberately: this vector is handed to the handler as
/// a borrowed pointer and length, exactly like the raw body beside it, and it
/// is reclaimed by [`release_parts`] once the call that borrowed it returns.
///
/// # Safety
///
/// The returned parts borrow nothing; the caller owns them and must pass them
/// to [`release_parts`].
pub unsafe fn into_abi_parts(parts: Vec<OwnedPart>) -> Vec<MultipartPart> {
    parts
        .into_iter()
        .map(|part| MultipartPart {
            name: crate::strings::alloc_string(&part.name),
            file_name: optional_string(part.file_name),
            content_type: optional_string(part.content_type),
            bytes: owned_bytes(part.bytes),
        })
        .collect()
}

/// Frees everything [`into_abi_parts`] allocated.
///
/// # Safety
///
/// The parts must be the ones that function produced, and nothing may still
/// hold a pointer into them.
pub unsafe fn release_parts(parts: Vec<MultipartPart>) {
    for mut part in parts {
        std::mem::replace(&mut part.name, TyrusString::null()).release();
        release_optional_string(part.file_name);
        release_optional_string(part.content_type);
        if !part.bytes.data.is_null() {
            libc::free(part.bytes.data.cast());
        }
    }
}

/// An absent `string?` is the null pointer; a present one is a boxed value, the
/// same shape generated code builds for an optional field.
unsafe fn optional_string(value: Option<String>) -> *const TyrusString {
    let Some(value) = value else {
        return std::ptr::null();
    };
    let boxed = libc::malloc(std::mem::size_of::<TyrusString>()).cast::<TyrusString>();
    if boxed.is_null() {
        return std::ptr::null();
    }
    boxed.write(crate::strings::alloc_string(&value));
    boxed
}

unsafe fn release_optional_string(value: *const TyrusString) {
    if value.is_null() {
        return;
    }
    let owned = &mut *(value as *mut TyrusString);
    std::mem::replace(owned, TyrusString::null()).release();
    libc::free(value.cast_mut().cast());
}

unsafe fn owned_bytes(bytes: Vec<u8>) -> TyrusArray {
    if bytes.is_empty() {
        return TyrusArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
    }
    let length = bytes.len();
    let data = libc::malloc(length).cast::<u8>();
    if data.is_null() {
        return TyrusArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), data, length);
    TyrusArray {
        data,
        length,
        capacity: length,
    }
}
