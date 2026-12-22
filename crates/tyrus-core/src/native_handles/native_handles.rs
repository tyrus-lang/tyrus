use crate::ast::Type;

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

pub fn is_opaque_handle_name(name: &str) -> bool {
    OPAQUE_HANDLE_NAMES.contains(&name)
}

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

/// Whether `ty` is an opaque native collection handle, a pointer the runtime
/// allocated and only the runtime can free.
///
/// The companion of `emit_owned_native_value_free`'s collection
/// arms: this answers *whether* one of them applies, that match answers *which*
/// one. The two lists have to agree, and a type present there but missing here
/// is a leak rather than a crash, a handle nobody claims is a handle nobody
/// releases, which is exactly how a `SortedSet` returned out of a function
/// leaked (`tests/leaks/`). The match has no wildcard arm for that reason: a
/// `Type` variant added later stops compiling here until someone says which
/// side it belongs to, rather than defaulting to the silent, leaking one.
///
/// These types are deliberately outside `async_owned_value_supported`: that
/// predicate also drives frame layout and deep-clone glue, neither of which an
/// opaque handle has. Widening it was tried and reverted for exactly that
/// reason; ownership at a call boundary is a separate question and gets this
/// separate answer.
pub fn is_collection_handle(ty: &Type) -> bool {
    match ty {
        Type::Throws { function, .. } => is_collection_handle(function),
        Type::Map(_, _)
        | Type::Set(_)
        | Type::BinaryHeap(_)
        | Type::BinomialHeap(_)
        | Type::UnionFind(_)
        | Type::Counter(_)
        | Type::Deque(_)
        | Type::FenwickTree
        | Type::BubbleSort
        | Type::SegmentTree
        | Type::SparseTable
        | Type::SegmentTreeLazy
        | Type::BitSet
        | Type::LinkedList(_)
        | Type::DoubleLinkedList(_)
        | Type::AvlTree(_)
        | Type::RedBlackTree(_)
        | Type::SplayTree(_)
        | Type::Treap(_)
        | Type::SortedSet(_)
        | Type::SkipList(_)
        | Type::SortedMap(_, _)
        | Type::Graph(_, _)
        | Type::Trie
        | Type::BloomFilter
        | Type::SuffixTree
        | Type::Lca
        | Type::Hld
        | Type::Centroid => true,
        Type::Infer
        | Type::I8
        | Type::I16
        | Type::I32
        | Type::I64
        | Type::I128
        | Type::Isize
        | Type::U8
        | Type::U16
        | Type::U32
        | Type::U64
        | Type::U128
        | Type::Usize
        | Type::F32
        | Type::F64
        | Type::F128
        | Type::Decimal
        | Type::Bool
        | Type::Char
        | Type::Regex
        | Type::Str
        | Type::Void
        | Type::Named(_)
        | Type::Generic(_)
        | Type::Array(_)
        | Type::Tuple(_)
        | Type::Readonly(_)
        | Type::Ref(_)
        | Type::MutRef(_)
        | Type::Optional(_)
        | Type::Result { .. }
        | Type::Range(_)
        | Type::Function { .. }
        | Type::GenericFunction { .. }
        | Type::Object(_)
        | Type::Union(_)
        | Type::Unknown
        | Type::Never
        | Type::Lit(_)
        | Type::TypeQuery(_)
        | Type::Apply { .. }
        | Type::KeyOf(_)
        | Type::Conditional { .. }
        | Type::InferVar(_) => false,
    }
}

/// A collection with one owner and no copy, such as `Trie`. A `Map` or a `Set`
/// is copied entry by entry instead.
pub fn is_single_owner_collection(ty: &Type) -> bool {
    match ty {
        Type::Readonly(inner) => is_single_owner_collection(inner),
        Type::Map(_, _) | Type::Set(_) => false,
        _ => is_collection_handle(ty),
    }
}
