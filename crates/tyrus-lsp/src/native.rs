//! Native module signatures, parameter names, and usage examples.

use super::*;
use tyrus_core::ast::{expr_display, lit_display};
use tyrus_core::doc_comments::DocComment;

pub(super) fn native_import_type(module: &str, name: &str) -> Option<Type> {
    if module == "tyrus:crypto" {
        return tyrus_core::module_loader::native_export_info(module, name).map(|(ty, _, _)| ty);
    }
    match (module, name) {
        ("tyrus:fs", "readFileSync") => Some(Type::Function {
            params: vec![Type::Str, Type::Str],
            ret: Box::new(Type::Str),
        }),
        ("tyrus:fs", "writeFileSync") => Some(Type::Function {
            params: vec![Type::Str, Type::Str, Type::Str],
            ret: Box::new(Type::Void),
        }),
        ("tyrus:http", "createRouter") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Named("HttpRouter".to_string())),
        }),
        ("tyrus:http", "HttpStatus") => Some(Type::Named("HttpStatus".to_string())),
        ("tyrus:http", "HttpReply") => Some(Type::Named("HttpReply".to_string())),
        ("tyrus:http", "HttpError") => Some(Type::Named("HttpError".to_string())),
        // `styleText` is polymorphic (three syntaxes), so it carries the marker
        // type the analyzer recognizes rather than a plain function signature.
        ("tyrus:utils", "styleText") => Some(Type::Named(
            tyrus_core::style_text::STYLE_TEXT_MARKER.to_string(),
        )),
        // `figlet` validates its font literals in the analyzer, so it carries
        // the same marker type as the compiler import table.
        ("tyrus:utils", "figlet") => {
            Some(Type::Named(tyrus_core::figlet::FIGLET_MARKER.to_string()))
        }
        ("tyrus:cli", name) => tyrus_core::cli::prompt_builtins()
            .iter()
            .find(|builtin| builtin.name == name)
            .map(tyrus_core::cli::prompt_type),
        ("tyrus:tasks", "cancel") => Some(tyrus_core::tasks::cancel_type()),
        ("tyrus:tasks", "sleep") => Some(tyrus_core::tasks::sleep_type()),
        ("tyrus:algorithm", "UnionFind") => Some(Type::Function {
            params: vec![Type::Usize],
            ret: Box::new(Type::Named("UnionFind".to_string())),
        }),
        ("tyrus:algorithm", "BinaryHeap") => Some(Type::Function {
            params: vec![],
            ret: Box::new(Type::Named("BinaryHeap".to_string())),
        }),
        ("tyrus:algorithm", "BinomialHeap") => Some(Type::Function {
            params: vec![],
            ret: Box::new(Type::Named("BinomialHeap".to_string())),
        }),
        ("tyrus:algorithm", "Counter") => Some(Type::Function {
            params: vec![],
            ret: Box::new(Type::Named("Counter".to_string())),
        }),
        ("tyrus:algorithm", "Deque") => Some(Type::Function {
            params: vec![],
            ret: Box::new(Type::Named("Deque".to_string())),
        }),
        ("tyrus:algorithm", "FenwickTree") => Some(Type::Function {
            params: vec![Type::Usize],
            ret: Box::new(Type::Named("FenwickTree".to_string())),
        }),
        ("tyrus:algorithm", "SegmentTree") => Some(Type::Function {
            params: vec![Type::Array(Box::new(Type::I32))],
            ret: Box::new(Type::Named("SegmentTree".to_string())),
        }),
        ("tyrus:algorithm", "SparseTable") => Some(Type::Function {
            params: vec![Type::Array(Box::new(Type::I32))],
            ret: Box::new(Type::Named("SparseTable".to_string())),
        }),
        ("tyrus:algorithm", "SegmentTreeLazy") => Some(Type::Function {
            params: vec![Type::Array(Box::new(Type::I32))],
            ret: Box::new(Type::Named("SegmentTreeLazy".to_string())),
        }),
        ("tyrus:algorithm", "SortedSet") => Some(Type::Function {
            params: vec![],
            ret: Box::new(Type::Named("SortedSet".to_string())),
        }),
        ("tyrus:algorithm", "SkipList") => Some(Type::Function {
            params: vec![],
            ret: Box::new(Type::Named("SkipList".to_string())),
        }),
        ("tyrus:algorithm", "SortedMap") => Some(Type::Function {
            params: vec![],
            ret: Box::new(Type::Named("SortedMap".to_string())),
        }),
        ("tyrus:algorithm", "Trie") => Some(Type::Function {
            params: vec![],
            ret: Box::new(Type::Named("Trie".to_string())),
        }),
        ("tyrus:algorithm", "suffixTreeUkkonen") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::SuffixTree),
        }),
        ("tyrus:algorithm", "SuffixTree") => Some(Type::Named("SuffixTree".to_string())),
        ("tyrus:algorithm", "lcaBinaryLifting") => Some(Type::Function {
            params: vec![
                Type::Array(Box::new(Type::Array(Box::new(Type::Usize)))),
                Type::Usize,
            ],
            ret: Box::new(Type::Lca),
        }),
        ("tyrus:algorithm", "Lca") => Some(Type::Named("Lca".to_string())),
        ("tyrus:algorithm", "heavyLightDecomposition") => Some(Type::Function {
            params: vec![
                Type::Array(Box::new(Type::Array(Box::new(Type::Usize)))),
                Type::Usize,
            ],
            ret: Box::new(Type::Hld),
        }),
        ("tyrus:algorithm", "Hld") => Some(Type::Named("Hld".to_string())),
        ("tyrus:algorithm", "centroidDecomposition") => Some(Type::Function {
            params: vec![Type::Array(Box::new(Type::Array(Box::new(Type::Usize))))],
            ret: Box::new(Type::Centroid),
        }),
        ("tyrus:algorithm", "Centroid") => Some(Type::Named("Centroid".to_string())),
        ("tyrus:algorithm", "BloomFilter") => Some(Type::Function {
            params: vec![Type::Usize, Type::Usize],
            ret: Box::new(Type::BloomFilter),
        }),
        ("tyrus:algorithm", "suffixArray") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Array(Box::new(Type::Usize))),
        }),
        _ => None,
    }
}

pub(super) fn native_import_detail(module: &str, name: &str) -> Option<&'static str> {
    match (module, name) {
        ("tyrus:fs", "readFileSync") => Some("(path: string, encoding: string) => string"),
        ("tyrus:fs", "writeFileSync") => {
            Some("(path: string, data: string, encoding: string) => void")
        }
        ("tyrus:http", "createRouter") => Some("() => HttpRouter"),
        ("tyrus:http", "HttpStatus") => Some("enum HttpStatus"),
        ("tyrus:http", "HttpReply") => Some("type HttpReply<T>"),
        ("tyrus:http", "HttpError") => {
            Some("HttpError.BadRequest(message: string) | HttpError.custom(status: HttpStatus, errorCode: string, message: string)")
        }
        ("tyrus:utils", "styleText") => {
            Some("styleText(format, text) | styleText.<style>...(text) — ANSI text styling")
        }
        ("tyrus:utils", "figlet") => {
            Some("(text: string, font?: \"standard\" | \"small\" | \"big\" | \"slant\") => string")
        }
        ("tyrus:cli", "input") => Some("(options: InputOptions) => string"),
        ("tyrus:cli", "password") => Some("(options: PasswordOptions) => string"),
        ("tyrus:cli", "confirm") => Some("(options: ConfirmOptions) => boolean"),
        ("tyrus:cli", "select") => Some("(options: SelectOptions) => string"),
        ("tyrus:cli", "multiselect") => Some("(options: MultiSelectOptions) => string[]"),
        ("tyrus:cli", "number") => Some("(options: NumberOptions) => f64"),
        ("tyrus:cli", "integer") => Some("(options: IntegerOptions) => i64"),
        ("tyrus:tasks", "cancel") => Some("<T>(promise: Promise<T>, reason: string) => boolean"),
        ("tyrus:tasks", "sleep") => Some("(ms: u64) => Promise<void>"),
        ("tyrus:crypto", "timingSafeEqual") => Some("(a: string | u8[], b: string | u8[]) => boolean — constant-time for equal lengths; length is not concealed"),
        ("tyrus:crypto", "encodeUtf8") => Some("(s: string) => u8[]"),
        ("tyrus:crypto", "decodeUtf8") => Some("(bytes: u8[]) => string"),
        ("tyrus:crypto", "digest") => Some("namespace — create, sha256, sha384, sha512, md5 (legacy checksums only)"),
        ("tyrus:crypto", "hmac") => Some("namespace — sha256, sha384, sha512"),
        ("tyrus:crypto", "cipher") => Some("namespace — versioned AES-256-GCM envelopes, 32-byte keys, and optional authenticated AAD"),
        ("tyrus:crypto", "rand") => Some("namespace — uuidv7, uuidv4, ulid, randomBytes, randomInt, randomFloat"),
        ("tyrus:crypto", "argon2") => Some("namespace — bounded asynchronous Argon2id hash/verify and work-factor migration checks"),
        ("tyrus:crypto", "jwt") => Some("namespace — allowlisted HMAC, RSA, ECDSA, and EdDSA signing/verification plus hardened JWK/JWKS verification; decodeUnverified returns attacker-controlled claims"),
        ("tyrus:algorithm", "UnionFind") => Some("<T: unsigned>(n: T) => UnionFind<T> — disjoint set with path compression and union by rank"),
        ("tyrus:algorithm", "BinaryHeap") => Some("<T>() => BinaryHeap<T> — binary max-heap priority queue"),
        ("tyrus:algorithm", "BinomialHeap") => Some("<T>() => BinomialHeap<T> — binomial max-heap priority queue"),
        ("tyrus:algorithm", "Counter") => Some("<T>() => Counter<T> — frequency counter (hash map T → i32)"),
        ("tyrus:algorithm", "Deque") => Some("<T>() => Deque<T> — double-ended queue (pushFront, pushBack, popFront, popBack)"),
        ("tyrus:algorithm", "FenwickTree") => Some("(n: usize) => FenwickTree — binary indexed tree for prefix sums (add, sum, len, isEmpty)"),
        ("tyrus:algorithm", "SegmentTree") => Some("(data: i32[]) => SegmentTree — segment tree for range queries and point updates (update, query, len, isEmpty)"),
        ("tyrus:algorithm", "SparseTable") => Some("(data: i32[]) => SparseTable — immutable RMQ table for range minimum queries (query, len, isEmpty)"),
        ("tyrus:algorithm", "SegmentTreeLazy") => Some("(data: i32[]) => SegmentTreeLazy — segment tree with lazy range updates (updateRange, query, len, isEmpty)"),
        ("tyrus:algorithm", "SortedSet") => Some("<T: ordered>() => SortedSet<T> — balanced ordered set (insert, remove, contains, min, max, len, isEmpty, clear)"),
        ("tyrus:algorithm", "SkipList") => Some("<T: ordered>() => SkipList<T> — probabilistic ordered set with skip pointers (insert, remove, contains, min, max, len, isEmpty, clear)"),
        ("tyrus:algorithm", "SortedMap") => Some("<K: ordered, V>() => SortedMap<K, V> — balanced ordered key → value map (set, get, has, delete, min, max, len, isEmpty, clear)"),
        ("tyrus:algorithm", "Trie") => Some("() => Trie — prefix tree for string word storage (insert, search, startsWith, len, isEmpty, clear)"),
        ("tyrus:algorithm", "suffixTreeUkkonen") => Some("(text: string) => SuffixTree — suffix tree over a string built with Ukkonen's linear-time algorithm (getSuffixArray)"),
        ("tyrus:algorithm", "SuffixTree") => Some("type SuffixTree — suffix tree over a string; built by suffixTreeUkkonen(text) (getSuffixArray)"),
        ("tyrus:algorithm", "lcaBinaryLifting") => Some("(adj: usize[][], root: usize) => Lca — lowest common ancestor tables built with binary lifting (query)"),
        ("tyrus:algorithm", "Lca") => Some("type Lca — lowest common ancestor tables over a tree; built by lcaBinaryLifting(adj, root) (query)"),
        ("tyrus:algorithm", "heavyLightDecomposition") => Some("(adj: usize[][], root: usize) => Hld — heavy-light decomposition over a tree (queryPath, position, head)"),
        ("tyrus:algorithm", "Hld") => Some("type Hld — heavy-light decomposition over a tree; built by heavyLightDecomposition(adj, root) (queryPath, position, head)"),
        ("tyrus:algorithm", "centroidDecomposition") => Some("(adj: usize[][]) => Centroid — centroid decomposition over a tree (parentOf, depth)"),
        ("tyrus:algorithm", "Centroid") => Some("type Centroid — centroid decomposition over a tree; built by centroidDecomposition(adj) (parentOf, depth)"),
        ("tyrus:algorithm", "BloomFilter") => Some("(k: usize, m: usize) => BloomFilter — probabilistic set membership over strings (insert, contains)"),
        ("tyrus:algorithm", "suffixArray") => Some("(text: string) => usize[] — starting indices of every suffix sorted lexicographically (direct O(n² log n) construction)"),
        _ => None,
    }
}

pub(super) fn native_parameter_names(module: &str, name: &str) -> Option<Vec<String>> {
    let parameters = match (module, name) {
        ("tyrus:fs", "readFileSync") => &["path", "encoding"][..],
        ("tyrus:fs", "writeFileSync") => &["path", "data", "encoding"][..],
        ("tyrus:http", "createRouter") => &[][..],
        ("tyrus:http", "HttpStatus") => &[][..],
        ("tyrus:http", "HttpReply") => &[][..],
        ("tyrus:http", "HttpError") => &[][..],
        ("tyrus:utils", "styleText") => &[][..],
        ("tyrus:utils", "figlet") => &["text", "font"][..],
        (
            "tyrus:cli",
            "input" | "password" | "confirm" | "select" | "multiselect" | "number" | "integer",
        ) => &["options"][..],
        ("tyrus:tasks", "cancel") => &["promise", "reason"][..],
        ("tyrus:tasks", "sleep") => &["ms"][..],
        ("tyrus:crypto", "timingSafeEqual") => &["a", "b"][..],
        ("tyrus:crypto", "encodeUtf8") => &["s"][..],
        ("tyrus:crypto", "decodeUtf8") => &["bytes"][..],
        ("tyrus:crypto", "digest" | "hmac" | "cipher" | "rand" | "argon2" | "jwt") => &[][..],
        ("tyrus:algorithm", "UnionFind") => &["n"][..],
        ("tyrus:algorithm", "BinaryHeap") => &[][..],
        ("tyrus:algorithm", "BinomialHeap") => &[][..],
        ("tyrus:algorithm", "Counter") => &[][..],
        ("tyrus:algorithm", "Deque") => &[][..],
        ("tyrus:algorithm", "FenwickTree") => &["n"][..],
        ("tyrus:algorithm", "SegmentTree") => &["data"][..],
        ("tyrus:algorithm", "SparseTable") => &["data"][..],
        ("tyrus:algorithm", "SegmentTreeLazy") => &["data"][..],
        (
            "tyrus:algorithm",
            "SortedSet" | "SkipList" | "SortedMap" | "Trie" | "SuffixTree" | "Lca" | "Hld"
            | "Centroid",
        ) => &[][..],
        ("tyrus:algorithm", "suffixTreeUkkonen") => &["text"][..],
        ("tyrus:algorithm", "lcaBinaryLifting") => &["adj", "root"][..],
        ("tyrus:algorithm", "heavyLightDecomposition") => &["adj", "root"][..],
        ("tyrus:algorithm", "centroidDecomposition") => &["adj"][..],
        ("tyrus:algorithm", "BloomFilter") => &["k", "m"][..],
        ("tyrus:algorithm", "suffixArray") => &["text"][..],
        _ => return None,
    };
    Some(
        parameters
            .iter()
            .map(|parameter| (*parameter).to_string())
            .collect(),
    )
}

pub(super) fn native_import_example(module: &str, imported: &str, local: &str) -> Option<String> {
    match (module, imported) {
        ("tyrus:fs", "readFileSync") => Some(format!(
            "const content: string = {local}(\"file.txt\", \"utf8\");"
        )),
        ("tyrus:fs", "writeFileSync") => Some(format!(
            "{local}(\"file.txt\", \"Hello from tyrus\", \"utf8\");"
        )),
        ("tyrus:http", "createRouter") => Some(format!("const app: HttpRouter = {local}();")),
        ("tyrus:http", "HttpStatus") => {
            Some(format!("const status: {local} = {local}.Ok;"))
        }
        ("tyrus:http", "HttpReply") => Some(format!("reply: {local}<UserResponse>")),
        ("tyrus:http", "HttpError") => Some(format!(
            "return reply.error({local}.NotFound(\"User not found\"));"
        )),
        ("tyrus:utils", "figlet") => Some(format!("const banner: string = {local}(\"HELLO\", \"slant\");")),
        ("tyrus:cli", "input") => Some(format!(
            "const name: string = {local}({{ message: \"Project name?\", pattern: /^[a-z][a-z0-9-]*$/, patternMessage: \"lowercase, start with a letter\" }});"
        )),
        ("tyrus:cli", "password") => Some(format!(
            "const secret: string = {local}({{ message: \"Type a password\", confirm: true, confirmMessage: \"Confirm password\" }});"
        )),
        ("tyrus:cli", "confirm") => Some(format!(
            "const ok: boolean = {local}({{ message: \"Continue?\", default: true, yes: \"Yes\", no: \"No\" }});"
        )),
        ("tyrus:tasks", "cancel") => Some(format!("const cancelled: boolean = {local}(operation, \"Cancelled by caller\");")),
        ("tyrus:tasks", "sleep") => Some(format!("await {local}(500);")),
        ("tyrus:crypto", "timingSafeEqual") => Some(format!("const equal: boolean = {local}(a, b);")),
        ("tyrus:crypto", "encodeUtf8") => Some(format!("const bytes: u8[] = {local}(\"hello\");")),
        ("tyrus:crypto", "decodeUtf8") => Some(format!("const text: string = {local}(bytes);")),
        ("tyrus:crypto", "digest") => Some(format!("const hash: u8[] = {local}.sha256(\"data\");")),
        ("tyrus:crypto", "hmac") => Some(format!("const mac: u8[] = {local}.sha256(\"data\", \"key\");")),
        ("tyrus:crypto", "cipher") => Some(format!("const enc: u8[] = {local}.aes.encrypt(\"text\", key);")),
        ("tyrus:crypto", "rand") => Some(format!("const id: string = {local}.uuidv7();")),
        ("tyrus:crypto", "argon2") => Some(format!("const hash: string = await {local}.hash(\"password\");\nconst migrate: boolean = {local}.needsRehash(hash);")),
        ("tyrus:crypto", "jwt") => Some(format!("const token: string = {local}.sign(payload, \"0123456789abcdef0123456789abcdef\");")),
        ("tyrus:cli", "select") => Some(format!(
            "const target: string = {local}({{ message: \"Target?\", choices: [\"script\", \"cli\"] }});"
        )),
        ("tyrus:cli", "multiselect") => Some(format!(
            "const features: string[] = {local}({{ message: \"Features?\", choices: [\"a\", \"b\"] }});"
        )),
        ("tyrus:cli", "number") => Some(format!(
            "const ratio: f64 = {local}({{ message: \"Ratio?\", default: 1.5 }});"
        )),
        ("tyrus:cli", "integer") => Some(format!(
            "const port: i64 = {local}({{ message: \"Port?\", default: 3000, min: 1, max: 65535 }});"
        )),
        ("tyrus:algorithm", "UnionFind") => Some(format!(
            "const uf: {local}<u32> = {local}<u32>(10);"
        )),
        ("tyrus:algorithm", "BinaryHeap") => Some(format!(
            "const bh: {local}<i32> = {local}<i32>();"
        )),
        ("tyrus:algorithm", "BinomialHeap") => Some(format!(
            "const binh: {local}<i32> = {local}<i32>();"
        )),
        ("tyrus:algorithm", "Counter") => Some(format!(
            "const counter: {local}<string> = {local}<string>();"
        )),
        ("tyrus:algorithm", "Deque") => Some(format!(
            "const dq: {local}<i32> = {local}<i32>();"
        )),
        ("tyrus:algorithm", "FenwickTree") => Some(format!(
            "const bit: {local} = {local}(10);"
        )),
        ("tyrus:algorithm", "SegmentTree") => Some(format!(
            "const st: {local} = {local}([1, 2, 3]);"
        )),
        ("tyrus:algorithm", "SparseTable") => Some(format!(
            "const st: {local} = {local}([1, 2, 3]);"
        )),
        ("tyrus:algorithm", "SegmentTreeLazy") => Some(format!(
            "const st: {local} = {local}([1, 2, 3]);"
        )),
        ("tyrus:algorithm", "SortedSet") => Some(format!(
            "const sset: {local}<i32> = {local}<i32>();"
        )),
        ("tyrus:algorithm", "SortedMap") => Some(format!(
            "const smap: {local}<i32, string> = {local}<i32, string>();"
        )),
        ("tyrus:algorithm", "Trie") => Some(format!("const trie: {local} = {local}();")),
        ("tyrus:algorithm", "suffixTreeUkkonen") => Some(format!(
            "const tree: SuffixTree = {local}(\"banana\");"
        )),
        ("tyrus:algorithm", "lcaBinaryLifting") => Some(format!(
            "const lca: Lca = {local}([[1], [0, 2], [1]], 0);"
        )),
        ("tyrus:algorithm", "heavyLightDecomposition") => Some(format!(
            "const hld: Hld = {local}([[1], [0, 2], [1]], 0);"
        )),
        ("tyrus:algorithm", "centroidDecomposition") => Some(format!(
            "const ct: Centroid = {local}([[1], [0, 2], [1]]);"
        )),
        ("tyrus:algorithm", "BloomFilter") => Some(format!(
            "const bf: BloomFilter = {local}(4, 128);"
        )),
        ("tyrus:algorithm", "suffixArray") => Some(format!(
            "const indices: usize[] = {local}(\"banana\");"
        )),
        _ => None,
    }
}

pub(super) fn native_enum_member_names(module: &str, name: &str) -> Option<Vec<String>> {
    match (module, name) {
        ("tyrus:http", "HttpStatus") => Some(
            tyrus_core::module_loader::http_status_enum()
                .members
                .into_iter()
                .map(|(member, _)| member)
                .collect(),
        ),
        _ => None,
    }
}

pub(super) fn native_static_member_names(
    module: &str,
    name: &str,
) -> Option<Vec<(String, String)>> {
    if module == "tyrus:crypto" {
        let (_, fields, _) = tyrus_core::module_loader::native_export_info(module, name)?;
        return Some(
            fields?
                .into_iter()
                .map(|field| (field.name, field.ty.to_string()))
                .collect(),
        );
    }
    match (module, name) {
        ("tyrus:http", "HttpError") => Some(vec![
            (
                "BadRequest".to_string(),
                "(message: string) => HttpError".to_string(),
            ),
            (
                "Unauthorized".to_string(),
                "(message: string) => HttpError".to_string(),
            ),
            (
                "Forbidden".to_string(),
                "(message: string) => HttpError".to_string(),
            ),
            (
                "NotFound".to_string(),
                "(message: string) => HttpError".to_string(),
            ),
            (
                "Conflict".to_string(),
                "(message: string) => HttpError".to_string(),
            ),
            (
                "UnprocessableEntity".to_string(),
                "(message: string) => HttpError".to_string(),
            ),
            (
                "InternalServerError".to_string(),
                "(message: string) => HttpError".to_string(),
            ),
            (
                "custom".to_string(),
                "(status: HttpStatus, errorCode: string, message: string) => HttpError".to_string(),
            ),
        ]),
        _ => None,
    }
}

pub(super) fn native_crypto_member_documentation(
    namespace: &str,
    member: &str,
) -> Option<&'static str> {
    match (namespace, member) {
        ("digest", "md5") => Some("Legacy compatibility only. MD5 is cryptographically broken and must not be used for signatures, password hashing, integrity, or security decisions."),
        ("digest", "create") => Some("Creates an incremental digest handle. The handle is dropped automatically at lexical scope exit; call `dispose()` only for deterministic early release."),
        ("hmac", _) => Some("Use an independently generated secret key with sufficient entropy. HMAC authenticates data; a plain digest does not."),
        ("cipher", _) => Some("AES-256-GCM requires a 32-byte key and authenticates the versioned envelope plus optional AAD before exposing plaintext. Rotate keys and never reuse externally managed nonces."),
        ("argon2", "hash" | "verify") => Some("Argon2id runs on a bounded blocking pool with explicit password, pepper, PHC, parameter, memory, and concurrency limits. A peppered hash carries a non-secret marker, so verify rejects a missing `secret` instead of silently returning false. Pepper material must be stored separately from password hashes."),
        ("argon2", "needsRehash") => Some("Call only after successful password verification. This inexpensive check compares the stored PHC profile with the current Argon2id profile."),
        ("jwt", "decodeUnverified") => Some("Danger: this generic method validates the requested claims layout but does not authenticate the token. Its attacker-controlled claims must never be used for authorization or trusted decisions."),
        ("jwt", "sign" | "verify") => Some("Claims use typed objects; verification requires an explicit type argument and rejects missing, mismatched, or out-of-range fields. Algorithms are allowlisted and must match the key family. HMAC secrets require at least 32 bytes; asymmetric signing uses a private PEM key, while verification accepts public PEM or JWK JSON."),
        ("jwt", "fetchJwks") => Some("Fetches a bounded JWKS document over HTTPS with validated public DNS addresses, no proxy or redirects, pinned resolution, timeouts, a size/key limit, bounded caching, and single-flight request coalescing."),
        ("jwt", "verifyWithJwks") => Some("Selects exactly one verification key by `kid`, rejects duplicate identifiers and incompatible key metadata, enforces the configured algorithm allowlist, and validates the explicitly typed claims object."),
        ("rand", "randomBytes") => Some("Returns operating-system-backed cryptographic random bytes and rejects requests above the configured resource limit."),
        _ => None,
    }
}

pub(super) fn native_crypto_member_hover_at(
    source: &str,
    offset: usize,
) -> Option<(std::ops::Range<usize>, String)> {
    let tokens = tyrus_core::lexer::lex_spanned(source).ok()?;
    for import in scan_imports(source) {
        if import.source != "tyrus:crypto" {
            continue;
        }
        for (imported, local) in import.specifiers {
            let prefixes = if imported == "cipher" {
                vec![(format!("{local}.aes."), "cipher")]
            } else {
                vec![(format!("{local}."), imported.as_str())]
            };
            for (prefix, namespace) in prefixes {
                for (start, _) in source.match_indices(&prefix) {
                    let member_start = start + prefix.len();
                    let member_end = source[member_start..]
                        .find(|character: char| {
                            !(character.is_ascii_alphanumeric() || character == '_')
                        })
                        .map(|length| member_start + length)
                        .unwrap_or(source.len());
                    let range = member_start..member_end;
                    if !(range.contains(&offset) || offset == range.end) || range.is_empty() {
                        continue;
                    }
                    if !tokens.iter().any(|(token, token_range)| {
                        matches!(token, tyrus_core::lexer::Token::Ident(_)) && token_range == &range
                    }) {
                        continue;
                    }
                    let member = &source[range.clone()];
                    let documentation = native_crypto_member_documentation(namespace, member)?;
                    let detail = if namespace == "cipher" {
                        tyrus_core::crypto::cipher_aes_namespace_fields()
                            .into_iter()
                            .find(|field| field.name == member)
                            .map(|field| field.ty.to_string())
                    } else {
                        native_static_member_names("tyrus:crypto", namespace).and_then(|members| {
                            members
                                .into_iter()
                                .find(|(name, _)| name == member)
                                .map(|(_, detail)| detail)
                        })
                    }?;
                    return Some((
                        range,
                        format!("```tyrus\n{namespace}.{member}: {detail}\n```\n\n{documentation}"),
                    ));
                }
            }
        }
    }
    None
}

pub(super) fn function_usage_example(name: &str, symbol: &Symbol) -> Option<String> {
    if symbol.kind != SymbolKind::Function {
        return None;
    }
    let arguments = symbol
        .parameters
        .iter()
        .map(|parameter| {
            let param_name = parameter
                .pattern
                .binding_names()
                .first()
                .copied()
                .unwrap_or("param")
                .to_string();
            match &parameter.ty {
                Type::Infer => param_name,
                Type::I8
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
                | Type::Usize => "0".to_string(),
                Type::F32 | Type::F64 | Type::F128 => "0.0".to_string(),
                Type::Bool => "false".to_string(),
                Type::Char => "'a'".to_string(),
                Type::Regex => "/pattern/".to_string(),
                Type::Str => "\"text\"".to_string(),
                Type::Optional(_) => "null".to_string(),
                Type::Ref(_) => format!("&{param_name}"),
                Type::MutRef(_) => format!("&mut {param_name}"),
                Type::Function { .. } => "callback".to_string(),
                Type::Named(name) => name.to_ascii_lowercase(),
                Type::Generic(name) => name.to_ascii_lowercase(),
                Type::GenericFunction { .. } => "callback".to_string(),
                Type::Array(_) => "[]".to_string(),
                Type::Tuple(elements) => format!(
                    "[{}]",
                    elements
                        .iter()
                        .map(|_| "value")
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                Type::Readonly(inner) if matches!(inner.as_ref(), Type::Array(_)) => {
                    "[]".to_string()
                }
                Type::Readonly(_) => param_name,
                Type::Object(_) => "{{\"key\": value}}".to_string(),
                Type::Union(_) => param_name,
                Type::Unknown => param_name,
                Type::Never => param_name,
                Type::Lit(e) => lit_display(e),
                Type::Void => "value".to_string(),
                Type::TypeQuery(expr) => format!("typeof {}", expr_display(expr)),
                Type::Apply { .. }
                | Type::KeyOf(_)
                | Type::Conditional { .. }
                | Type::InferVar(_)
                | Type::Map(_, _)
                | Type::Set(_)
                | Type::BinaryHeap(_)
                | Type::BinomialHeap(_)
                | Type::UnionFind(_)
                | Type::Counter(_)
                | Type::Deque(_)
                | Type::FenwickTree
                | Type::SegmentTree
                | Type::SparseTable
                | Type::SegmentTreeLazy
                | Type::BitSet
                | Type::Trie
                | Type::BloomFilter
                | Type::SuffixTree
                | Type::Lca
                | Type::Hld
                | Type::Centroid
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
                | Type::Range(_) => param_name,
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!("{name}({arguments});"))
}

pub(super) fn hover_markdown(
    name: &str,
    detail: &str,
    example: Option<&str>,
    documentation: Option<&DocComment>,
) -> String {
    let mut sections = Vec::new();
    if let Some(doc) = documentation {
        let markdown = doc.to_markdown();
        if !markdown.is_empty() {
            sections.push(markdown);
        }
    }
    let signature = format!("```tyrus\n{name}: {detail}\n```");
    sections.push(signature);
    if let Some(example) = example {
        sections.push(format!("Example:\n\n```tyrus\n{example}\n```"));
    }
    sections.join("\n\n")
}

/// Render an interface for hover: the full declaration with its fields, plus an
/// optional clickable link that opens the definition file at the declaration
/// line.
pub(super) fn interface_hover_markdown(
    name: &str,
    fields: &[Field],
    documentation: Option<&DocComment>,
    definition_link: Option<&str>,
) -> String {
    let mut sections = Vec::new();
    if let Some(doc) = documentation {
        let markdown = doc.to_markdown();
        if !markdown.is_empty() {
            sections.push(markdown);
        }
    }

    let mut body = format!("interface {name} {{");
    if fields.is_empty() {
        body.push('}');
    } else {
        for field in fields {
            let readonly = if field.readonly { "readonly " } else { "" };
            let optional = if field.optional { "?" } else { "" };
            body.push_str(&format!(
                "\n    {readonly}{}{optional}: {};",
                field.name, field.ty
            ));
        }
        body.push_str("\n}");
    }
    sections.push(format!("```tyrus\n{body}\n```"));

    if let Some(link) = definition_link {
        sections.push(format!("[Go to definition]({link})"));
    }
    sections.join("\n\n")
}

pub(super) fn native_exports() -> Vec<IndexedExport> {
    [
        ("tyrus:fs", "readFileSync"),
        ("tyrus:fs", "writeFileSync"),
        ("tyrus:http", "createRouter"),
        ("tyrus:http", "HttpStatus"),
        ("tyrus:http", "HttpReply"),
        ("tyrus:http", "HttpError"),
        ("tyrus:utils", "styleText"),
        ("tyrus:utils", "figlet"),
        ("tyrus:cli", "input"),
        ("tyrus:cli", "password"),
        ("tyrus:cli", "confirm"),
        ("tyrus:cli", "select"),
        ("tyrus:cli", "multiselect"),
        ("tyrus:cli", "number"),
        ("tyrus:cli", "integer"),
        ("tyrus:tasks", "cancel"),
        ("tyrus:tasks", "sleep"),
        ("tyrus:crypto", "timingSafeEqual"),
        ("tyrus:crypto", "encodeUtf8"),
        ("tyrus:crypto", "decodeUtf8"),
        ("tyrus:crypto", "digest"),
        ("tyrus:crypto", "hmac"),
        ("tyrus:crypto", "cipher"),
        ("tyrus:crypto", "rand"),
        ("tyrus:crypto", "argon2"),
        ("tyrus:crypto", "jwt"),
        ("tyrus:algorithm", "UnionFind"),
        ("tyrus:algorithm", "BinaryHeap"),
        ("tyrus:algorithm", "BinomialHeap"),
        ("tyrus:algorithm", "Counter"),
        ("tyrus:algorithm", "Deque"),
        ("tyrus:algorithm", "FenwickTree"),
        ("tyrus:algorithm", "SegmentTree"),
        ("tyrus:algorithm", "SparseTable"),
        ("tyrus:algorithm", "SegmentTreeLazy"),
        ("tyrus:algorithm", "Trie"),
        ("tyrus:algorithm", "suffixTreeUkkonen"),
        ("tyrus:algorithm", "SuffixTree"),
        ("tyrus:algorithm", "suffixArray"),
        ("tyrus:algorithm", "lcaBinaryLifting"),
        ("tyrus:algorithm", "Lca"),
        ("tyrus:algorithm", "heavyLightDecomposition"),
        ("tyrus:algorithm", "Hld"),
        ("tyrus:algorithm", "centroidDecomposition"),
        ("tyrus:algorithm", "Centroid"),
        ("tyrus:algorithm", "BloomFilter"),
    ]
    .into_iter()
    .map(|(module, name)| {
        let kind = match (module, name) {
            ("tyrus:http", "HttpStatus") => SymbolKind::Enum,
            ("tyrus:http", "HttpReply") | ("tyrus:http", "HttpError") => SymbolKind::TypeAlias,
            ("tyrus:algorithm", "SuffixTree") => SymbolKind::TypeAlias,
            ("tyrus:algorithm", "Lca") => SymbolKind::TypeAlias,
            ("tyrus:algorithm", "Hld") => SymbolKind::TypeAlias,
            ("tyrus:algorithm", "Centroid") => SymbolKind::TypeAlias,
            ("tyrus:crypto", "digest" | "hmac" | "cipher" | "rand" | "argon2" | "jwt") => {
                SymbolKind::TypeAlias
            }
            _ => SymbolKind::Function,
        };
        IndexedExport {
            name: name.to_string(),
            ty: native_import_detail(module, name)
                .expect("native export must have signature details")
                .to_string(),
            parameters: native_parameter_names(module, name)
                .expect("native export must have parameter names"),
            kind,
            uri: Url::parse(module).expect("native module URI must be valid"),
        }
    })
    .collect()
}
