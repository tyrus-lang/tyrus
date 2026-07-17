//! Native module signatures, parameter names, and usage examples.

use super::*;
use rsts_core::ast::{expr_display, lit_display};
use rsts_core::doc_comments::DocComment;

pub(super) fn native_import_type(module: &str, name: &str) -> Option<Type> {
    if module == "rsts:crypto" {
        return rsts_core::module_loader::native_export_info(module, name).map(|(ty, _, _)| ty);
    }
    match (module, name) {
        ("rsts:fs", "readFileSync") => Some(Type::Function {
            params: vec![Type::Str, Type::Str],
            ret: Box::new(Type::Str),
        }),
        ("rsts:fs", "writeFileSync") => Some(Type::Function {
            params: vec![Type::Str, Type::Str, Type::Str],
            ret: Box::new(Type::Void),
        }),
        ("rsts:http", "createRouter") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Named("HttpRouter".to_string())),
        }),
        ("rsts:http", "HttpStatus") => Some(Type::Named("HttpStatus".to_string())),
        ("rsts:http", "HttpReply") => Some(Type::Named("HttpReply".to_string())),
        ("rsts:http", "HttpError") => Some(Type::Named("HttpError".to_string())),
        // `styleText` is polymorphic (three syntaxes), so it carries the marker
        // type the analyzer recognizes rather than a plain function signature.
        ("rsts:utils", "styleText") => Some(Type::Named(
            rsts_core::style_text::STYLE_TEXT_MARKER.to_string(),
        )),
        // `figlet` validates its font literals in the analyzer, so it carries
        // the same marker type as the compiler import table.
        ("rsts:utils", "figlet") => Some(Type::Named(rsts_core::figlet::FIGLET_MARKER.to_string())),
        ("rsts:cli", name) => rsts_core::cli::prompt_builtins()
            .iter()
            .find(|builtin| builtin.name == name)
            .map(rsts_core::cli::prompt_type),
        ("rsts:tasks", "cancel") => Some(rsts_core::tasks::cancel_type()),
        ("rsts:tasks", "sleep") => Some(rsts_core::tasks::sleep_type()),
        _ => None,
    }
}

pub(super) fn native_import_detail(module: &str, name: &str) -> Option<&'static str> {
    match (module, name) {
        ("rsts:fs", "readFileSync") => Some("(path: string, encoding: string) => string"),
        ("rsts:fs", "writeFileSync") => {
            Some("(path: string, data: string, encoding: string) => void")
        }
        ("rsts:http", "createRouter") => Some("() => HttpRouter"),
        ("rsts:http", "HttpStatus") => Some("enum HttpStatus"),
        ("rsts:http", "HttpReply") => Some("type HttpReply<T>"),
        ("rsts:http", "HttpError") => {
            Some("HttpError.BadRequest(message: string) | HttpError.custom(status: HttpStatus, errorCode: string, message: string)")
        }
        ("rsts:utils", "styleText") => {
            Some("styleText(format, text) | styleText.<style>...(text) — ANSI text styling")
        }
        ("rsts:utils", "figlet") => {
            Some("(text: string, font?: \"standard\" | \"small\" | \"big\" | \"slant\") => string")
        }
        ("rsts:cli", "input") => Some("(options: InputOptions) => string"),
        ("rsts:cli", "password") => Some("(options: PasswordOptions) => string"),
        ("rsts:cli", "confirm") => Some("(options: ConfirmOptions) => boolean"),
        ("rsts:cli", "select") => Some("(options: SelectOptions) => string"),
        ("rsts:cli", "multiselect") => Some("(options: MultiSelectOptions) => string[]"),
        ("rsts:cli", "number") => Some("(options: NumberOptions) => f64"),
        ("rsts:cli", "integer") => Some("(options: IntegerOptions) => i64"),
        ("rsts:tasks", "cancel") => Some("<T>(promise: Promise<T>, reason: string) => boolean"),
        ("rsts:tasks", "sleep") => Some("(ms: u64) => Promise<void>"),
        ("rsts:crypto", "timingSafeEqual") => Some("(a: string | u8[], b: string | u8[]) => boolean — constant-time for equal lengths; length is not concealed"),
        ("rsts:crypto", "encodeUtf8") => Some("(s: string) => u8[]"),
        ("rsts:crypto", "decodeUtf8") => Some("(bytes: u8[]) => string"),
        ("rsts:crypto", "digest") => Some("namespace — create, sha256, sha384, sha512, md5 (legacy checksums only)"),
        ("rsts:crypto", "hmac") => Some("namespace — sha256, sha384, sha512"),
        ("rsts:crypto", "cipher") => Some("namespace — versioned AES-256-GCM envelopes, 32-byte keys, and optional authenticated AAD"),
        ("rsts:crypto", "rand") => Some("namespace — uuidv7, uuidv4, ulid, randomBytes, randomInt, randomFloat"),
        ("rsts:crypto", "argon2") => Some("namespace — bounded asynchronous Argon2id hash/verify and work-factor migration checks"),
        ("rsts:crypto", "jwt") => Some("namespace — allowlisted HMAC, RSA, ECDSA, and EdDSA signing/verification plus hardened JWK/JWKS verification; decodeUnverified returns attacker-controlled claims"),
        _ => None,
    }
}

pub(super) fn native_parameter_names(module: &str, name: &str) -> Option<Vec<String>> {
    let parameters = match (module, name) {
        ("rsts:fs", "readFileSync") => &["path", "encoding"][..],
        ("rsts:fs", "writeFileSync") => &["path", "data", "encoding"][..],
        ("rsts:http", "createRouter") => &[][..],
        ("rsts:http", "HttpStatus") => &[][..],
        ("rsts:http", "HttpReply") => &[][..],
        ("rsts:http", "HttpError") => &[][..],
        ("rsts:utils", "styleText") => &[][..],
        ("rsts:utils", "figlet") => &["text", "font"][..],
        (
            "rsts:cli",
            "input" | "password" | "confirm" | "select" | "multiselect" | "number" | "integer",
        ) => &["options"][..],
        ("rsts:tasks", "cancel") => &["promise", "reason"][..],
        ("rsts:tasks", "sleep") => &["ms"][..],
        ("rsts:crypto", "timingSafeEqual") => &["a", "b"][..],
        ("rsts:crypto", "encodeUtf8") => &["s"][..],
        ("rsts:crypto", "decodeUtf8") => &["bytes"][..],
        ("rsts:crypto", "digest" | "hmac" | "cipher" | "rand" | "argon2" | "jwt") => &[][..],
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
        ("rsts:fs", "readFileSync") => Some(format!(
            "const content: string = {local}(\"file.txt\", \"utf8\");"
        )),
        ("rsts:fs", "writeFileSync") => Some(format!(
            "{local}(\"file.txt\", \"Hello from rsts\", \"utf8\");"
        )),
        ("rsts:http", "createRouter") => Some(format!("const app: HttpRouter = {local}();")),
        ("rsts:http", "HttpStatus") => {
            Some(format!("const status: {local} = {local}.Ok;"))
        }
        ("rsts:http", "HttpReply") => Some(format!("reply: {local}<UserResponse>")),
        ("rsts:http", "HttpError") => Some(format!(
            "return reply.error({local}.NotFound(\"User not found\"));"
        )),
        ("rsts:utils", "figlet") => Some(format!("const banner: string = {local}(\"HELLO\", \"slant\");")),
        ("rsts:cli", "input") => Some(format!(
            "const name: string = {local}({{ message: \"Project name?\", pattern: /^[a-z][a-z0-9-]*$/, patternMessage: \"lowercase, start with a letter\" }});"
        )),
        ("rsts:cli", "password") => Some(format!(
            "const secret: string = {local}({{ message: \"Type a password\", confirm: true, confirmMessage: \"Confirm password\" }});"
        )),
        ("rsts:cli", "confirm") => Some(format!(
            "const ok: boolean = {local}({{ message: \"Continue?\", default: true, yes: \"Yes\", no: \"No\" }});"
        )),
        ("rsts:tasks", "cancel") => Some(format!("const cancelled: boolean = {local}(operation, \"Cancelled by caller\");")),
        ("rsts:tasks", "sleep") => Some(format!("await {local}(500);")),
        ("rsts:crypto", "timingSafeEqual") => Some(format!("const equal: boolean = {local}(a, b);")),
        ("rsts:crypto", "encodeUtf8") => Some(format!("const bytes: u8[] = {local}(\"hello\");")),
        ("rsts:crypto", "decodeUtf8") => Some(format!("const text: string = {local}(bytes);")),
        ("rsts:crypto", "digest") => Some(format!("const hash: u8[] = {local}.sha256(\"data\");")),
        ("rsts:crypto", "hmac") => Some(format!("const mac: u8[] = {local}.sha256(\"data\", \"key\");")),
        ("rsts:crypto", "cipher") => Some(format!("const enc: u8[] = {local}.aes.encrypt(\"text\", key);")),
        ("rsts:crypto", "rand") => Some(format!("const id: string = {local}.uuidv7();")),
        ("rsts:crypto", "argon2") => Some(format!("const hash: string = await {local}.hash(\"password\");\nconst migrate: boolean = {local}.needsRehash(hash);")),
        ("rsts:crypto", "jwt") => Some(format!("const token: string = {local}.sign(payload, \"0123456789abcdef0123456789abcdef\");")),
        ("rsts:cli", "select") => Some(format!(
            "const target: string = {local}({{ message: \"Target?\", choices: [\"script\", \"cli\"] }});"
        )),
        ("rsts:cli", "multiselect") => Some(format!(
            "const features: string[] = {local}({{ message: \"Features?\", choices: [\"a\", \"b\"] }});"
        )),
        ("rsts:cli", "number") => Some(format!(
            "const ratio: f64 = {local}({{ message: \"Ratio?\", default: 1.5 }});"
        )),
        ("rsts:cli", "integer") => Some(format!(
            "const port: i64 = {local}({{ message: \"Port?\", default: 3000, min: 1, max: 65535 }});"
        )),
        _ => None,
    }
}

pub(super) fn native_enum_member_names(module: &str, name: &str) -> Option<Vec<String>> {
    match (module, name) {
        ("rsts:http", "HttpStatus") => Some(
            rsts_core::module_loader::http_status_enum()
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
    if module == "rsts:crypto" {
        let (_, fields, _) = rsts_core::module_loader::native_export_info(module, name)?;
        return Some(
            fields?
                .into_iter()
                .map(|field| (field.name, field.ty.to_string()))
                .collect(),
        );
    }
    match (module, name) {
        ("rsts:http", "HttpError") => Some(vec![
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
    let tokens = rsts_core::lexer::lex_spanned(source).ok()?;
    for import in scan_imports(source) {
        if import.source != "rsts:crypto" {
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
                        matches!(token, rsts_core::lexer::Token::Ident(_)) && token_range == &range
                    }) {
                        continue;
                    }
                    let member = &source[range.clone()];
                    let documentation = native_crypto_member_documentation(namespace, member)?;
                    let detail = if namespace == "cipher" {
                        rsts_core::crypto::cipher_aes_namespace_fields()
                            .into_iter()
                            .find(|field| field.name == member)
                            .map(|field| field.ty.to_string())
                    } else {
                        native_static_member_names("rsts:crypto", namespace).and_then(|members| {
                            members
                                .into_iter()
                                .find(|(name, _)| name == member)
                                .map(|(_, detail)| detail)
                        })
                    }?;
                    return Some((
                        range,
                        format!("```rsts\n{namespace}.{member}: {detail}\n```\n\n{documentation}"),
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
                | Type::Set(_) => param_name,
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
    let signature = format!("```rsts\n{name}: {detail}\n```");
    sections.push(signature);
    if let Some(example) = example {
        sections.push(format!("Example:\n\n```rsts\n{example}\n```"));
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
    sections.push(format!("```rsts\n{body}\n```"));

    if let Some(link) = definition_link {
        sections.push(format!("[Go to definition]({link})"));
    }
    sections.join("\n\n")
}

pub(super) fn native_exports() -> Vec<IndexedExport> {
    [
        ("rsts:fs", "readFileSync"),
        ("rsts:fs", "writeFileSync"),
        ("rsts:http", "createRouter"),
        ("rsts:http", "HttpStatus"),
        ("rsts:http", "HttpReply"),
        ("rsts:http", "HttpError"),
        ("rsts:utils", "styleText"),
        ("rsts:utils", "figlet"),
        ("rsts:cli", "input"),
        ("rsts:cli", "password"),
        ("rsts:cli", "confirm"),
        ("rsts:cli", "select"),
        ("rsts:cli", "multiselect"),
        ("rsts:cli", "number"),
        ("rsts:cli", "integer"),
        ("rsts:tasks", "cancel"),
        ("rsts:tasks", "sleep"),
        ("rsts:crypto", "timingSafeEqual"),
        ("rsts:crypto", "encodeUtf8"),
        ("rsts:crypto", "decodeUtf8"),
        ("rsts:crypto", "digest"),
        ("rsts:crypto", "hmac"),
        ("rsts:crypto", "cipher"),
        ("rsts:crypto", "rand"),
        ("rsts:crypto", "argon2"),
        ("rsts:crypto", "jwt"),
    ]
    .into_iter()
    .map(|(module, name)| {
        let kind = match (module, name) {
            ("rsts:http", "HttpStatus") => SymbolKind::Enum,
            ("rsts:http", "HttpReply") | ("rsts:http", "HttpError") => SymbolKind::TypeAlias,
            ("rsts:crypto", "digest" | "hmac" | "cipher" | "rand" | "argon2" | "jwt") => {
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
