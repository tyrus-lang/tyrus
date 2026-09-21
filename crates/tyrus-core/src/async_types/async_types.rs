//! Public native types shared by async analysis, code generation, and editors.

use crate::ast::{Expr, ExprKind, Field, Type};
use crate::span::Span;
use std::collections::HashMap;

fn field(name: &str, ty: Type) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: true,
        optional: false,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

pub fn error_interfaces() -> HashMap<String, Vec<Field>> {
    HashMap::from([
        // `message` stays first so the layout generated code already reads
        // (`message` at index 0) is unchanged; `code` is the stable identifier a
        // handler compares without parsing the text.
        (
            "Error".to_string(),
            vec![field("message", Type::Str), field("code", Type::Str)],
        ),
        (
            "AggregateError".to_string(),
            vec![
                field("message", Type::Str),
                field(
                    "errors",
                    Type::Array(Box::new(Type::Named("Error".to_string()))),
                ),
            ],
        ),
    ])
}

/// Whether a string initializer is lowered by a runtime operation that always
/// returns a newly allocated buffer. Async frame cleanup may only take ownership
/// when this proof is syntactic; arbitrary string-returning functions can still
/// return static or borrowed storage.
pub fn owned_string_frame_method(method: &str) -> bool {
    matches!(
        method,
        // `copy()` is the deep clone itself: it lowers to the same walk the
        // frame uses to take ownership, so its result is always a buffer of its
        // own. Leaving it out was worth a diagnostic of its own, because it is
        // the expression the compiler tells you to write: `E3081` refuses to
        // read a non-Copy field out of a value and points at `.copy()`, which
        // then could not be held across an `await`.
        "copy"
            // Builds the one-character text from the code point it found, so
            // the result is always a buffer of its own.
            | "charAt"
            | "slice"
            | "substring"
            | "trim"
            | "trimStart"
            | "trimEnd"
            | "toLowerCase"
            | "toUpperCase"
            | "concat"
            | "replace"
            | "repeat"
            | "padStart"
            | "padEnd"
            | "toSlugCase"
            | "toDashCase"
            | "toKebabCase"
            | "toPascalCase"
            | "toCamelCase"
            | "toSnakeCase"
            | "truncate"
            | "truncateEllipsis"
            | "stripHtml"
            | "escapeHtml"
            | "urlEncode"
            | "urlDecode"
    )
}

/// Whether an array method returns a newly allocated array the caller owns.
///
/// Methods that mutate in place (`push`, `sort`, `reverse`) hand back the same
/// buffer the receiver already owns, and freeing that would be a double free.
/// Methods returning a scalar (`length`, `indexOf`, `includes`) allocate
/// nothing.
///
/// `join` builds a fresh `string`, not an array, its result is `Type::Str`,
/// not `Type::Array`/`Type::Tuple`, so the call site widens its own type
/// filter to cover it too; the name only needs to be here.
///
/// `at`/`pop`/`shift`/`find`/`findLast` box a fresh `T?` (the compiler's
/// nullable-pointer representation), for any element type including a
/// `Copy` one, the call site picks the release plan per method, since
/// `pop`/`shift` genuinely remove the element (full ownership transfers to
/// the box) while `at`/`find`/`findLast` leave the array unchanged (the box
/// is a fresh allocation, but a `string` element inside it is still an alias
/// the array itself will free later, only the box may be released, never
/// what it points to).
pub fn array_method_allocates(method: &str) -> bool {
    matches!(
        method,
        "map"
            | "filter"
            | "zip"
            | "toSorted"
            | "partition"
            | "windows"
            | "scan"
            | "unique"
            | "uniqueBy"
            | "groupBy"
            | "cartesianProduct"
            | "transpose"
            | "slice"
            | "concat"
            | "flat"
            | "flatMap"
            | "toReversed"
            | "shuffle"
            | "sample"
            | "sortedBy"
            | "with"
            | "splice"
            | "values"
            | "splitAt"
            | "join"
            | "keys"
            | "entries"
            | "at"
            | "random"
            | "first"
            | "last"
            | "avg"
            | "avgBy"
            | "pop"
            | "shift"
            | "find"
            | "findLast"
    )
}

/// Whether an array-producing method returns a fresh element buffer. This is
/// sufficient ownership proof for arrays whose elements are Copy values.
pub fn owned_copy_array_frame_method(method: &str) -> bool {
    // Asked *through* `array_method_allocates` rather than beside it. This was
    // a second, smaller list of the same knowledge, and it had drifted: it was
    // missing `unique`, `partition`, `scan`, `groupBy`, `splice`, `sortedBy`
    // and more, so a local holding any of those could not cross an `await` even
    // though the synchronous side had always released it correctly. One list.
    //
    // Names in the shared list that do not return an array at all (`join`
    // returns a string, `pop` and `find` return a `T?`) are harmless here: the
    // caller reaches this only for a local whose type is already an array of
    // Copy elements, so the type decides and the name only has to be present.
    //
    // The three additions are not array methods. `Array.of` and `Array.from`
    // are constructors, and `copy` is the automatic deep clone: it lowers to
    // the same walk the frame itself uses to take ownership, which is the
    // strongest proof this list can be given.
    matches!(method, "of" | "from" | "copy") || array_method_allocates(method)
}

/// Whether a method on a native handle returns a string the caller owns.
///
/// Separate from [`owned_string_frame_method`] because that list is about
/// methods *on a string*, and asks for a `Str` receiver: a `TcpListener` never
/// matches it, so adding a name there would have been inert. All four natives
/// that answer an address build the text from it and hand back a fresh
/// allocation every time. Without this, reading an address into a local made an
/// `async` function refuse to compile at all.
pub fn owned_string_handle_method(method: &str) -> bool {
    // `text` is the response body rendered as text, built fresh on each call
    // rather than stored beside the bytes: two views of one body, not two
    // copies of it.
    matches!(method, "localAddress" | "peerAddress" | "text")
}

/// Whether a method on a native handle returns an array the caller owns.
///
/// The array counterpart of [`owned_string_handle_method`], and separate from
/// the array-method list for the same reason: that one asks for an array
/// receiver, and a handle is not one.
pub fn owned_array_handle_method(method: &str) -> bool {
    matches!(method, "bytes")
}

/// Whether a string method returns an array whose buffer and every string
/// element are newly allocated and may therefore receive deep cleanup.
pub fn owned_string_array_frame_method(method: &str) -> bool {
    // Through the shared list, for the same reason as
    // `owned_string_array_frame_method`'s Copy sibling: this was a third copy
    // of the same knowledge and it had drifted furthest, missing `map`,
    // `filter`, `toSorted`, `unique` and the rest.
    //
    // The deep cleanup this list authorizes is correct because every one of
    // these builds its result through `tyrus_array_push_owned_string`, which
    // takes a reference of its own for each element rather than aliasing the
    // source's. So the result owns its elements whether the source is a
    // literal, another array, or a closure that returned one of its inputs
    // unchanged.
    //
    // `split` is a `string` method rather than an array one, and `copy` is the
    // automatic deep clone, so neither is in the shared list.
    matches!(method, "split" | "copy") || array_method_allocates(method)
}

/// Whether an array literal owns only its pointer buffer while every string
/// element refers to static literal storage.
pub fn static_string_array_frame_literal(expression: &Expr) -> bool {
    matches!(
        expression.kind(),
        ExprKind::ArrayLit(values)
            if values.iter().all(|value| matches!(value.kind(), ExprKind::StrLit(_)))
    )
}
