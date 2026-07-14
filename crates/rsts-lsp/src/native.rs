//! Native module signatures, parameter names, and usage examples.

use super::*;
use rsts_core::ast::{expr_display, lit_display};
use rsts_core::doc_comments::DocComment;

pub(super) fn native_import_type(module: &str, name: &str) -> Option<Type> {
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
        ("rsts:crypto", "timingSafeEqual") => Some(Type::Function {
            params: vec![
                Type::Union(vec![Type::Str, Type::Array(Box::new(Type::U8))]),
                Type::Union(vec![Type::Str, Type::Array(Box::new(Type::U8))]),
            ],
            ret: Box::new(Type::Bool),
        }),
        ("rsts:crypto", "encodeUtf8") => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Array(Box::new(Type::U8))),
        }),
        ("rsts:crypto", "decodeUtf8") => Some(Type::Function {
            params: vec![Type::Array(Box::new(Type::U8))],
            ret: Box::new(Type::Str),
        }),
        ("rsts:crypto", "digest") => Some(Type::Named("DigestNamespace".to_string())),
        ("rsts:crypto", "hmac") => Some(Type::Named("HmacNamespace".to_string())),
        ("rsts:crypto", "cipher") => Some(Type::Named("CipherNamespace".to_string())),
        ("rsts:crypto", "rand") => Some(Type::Named("RandNamespace".to_string())),
        ("rsts:crypto", "argon2") => Some(Type::Named("Argon2Namespace".to_string())),
        ("rsts:crypto", "jwt") => Some(Type::Named("JwtNamespace".to_string())),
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
        ("rsts:crypto", "timingSafeEqual") => Some("(a: string | u8[], b: string | u8[]) => boolean"),
        ("rsts:crypto", "encodeUtf8") => Some("(s: string) => u8[]"),
        ("rsts:crypto", "decodeUtf8") => Some("(bytes: u8[]) => string"),
        ("rsts:crypto", "digest") => Some("namespace — create, sha256, sha384, sha512, md5"),
        ("rsts:crypto", "hmac") => Some("namespace — sha256, sha384, sha512"),
        ("rsts:crypto", "cipher") => Some("namespace — aes (encrypt, decrypt)"),
        ("rsts:crypto", "rand") => Some("namespace — uuidv7, uuidv4, ulid, randomBytes, randomInt, randomFloat"),
        ("rsts:crypto", "argon2") => Some("namespace — hash, verify"),
        ("rsts:crypto", "jwt") => Some("namespace — sign, verify, decode"),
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
        ("rsts:crypto", "argon2") => Some(format!("const hash: string = await {local}.hash(\"password\");")),
        ("rsts:crypto", "jwt") => Some(format!("const token: string = {local}.sign(payload, \"secret\");")),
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
) -> Option<Vec<(&'static str, &'static str)>> {
    match (module, name) {
        ("rsts:http", "HttpError") => Some(vec![
            ("BadRequest", "(message: string) => HttpError"),
            ("Unauthorized", "(message: string) => HttpError"),
            ("Forbidden", "(message: string) => HttpError"),
            ("NotFound", "(message: string) => HttpError"),
            ("Conflict", "(message: string) => HttpError"),
            ("UnprocessableEntity", "(message: string) => HttpError"),
            ("InternalServerError", "(message: string) => HttpError"),
            (
                "custom",
                "(status: HttpStatus, errorCode: string, message: string) => HttpError",
            ),
        ]),
        ("rsts:crypto", "digest") => Some(vec![
            ("create", "(algorithm: string) => DigestStream"),
            ("sha256", "(data: string | u8[]) => u8[]"),
            ("sha384", "(data: string | u8[]) => u8[]"),
            ("sha512", "(data: string | u8[]) => u8[]"),
            ("md5", "(data: string | u8[]) => u8[]"),
        ]),
        ("rsts:crypto", "hmac") => Some(vec![
            (
                "sha256",
                "(data: string | u8[], key: string | u8[]) => u8[]",
            ),
            (
                "sha384",
                "(data: string | u8[], key: string | u8[]) => u8[]",
            ),
            (
                "sha512",
                "(data: string | u8[], key: string | u8[]) => u8[]",
            ),
        ]),
        ("rsts:crypto", "cipher") => Some(vec![("aes", "namespace — encrypt, decrypt")]),
        ("rsts:crypto", "rand") => Some(vec![
            ("uuidv7", "() => string"),
            ("uuidv4", "() => string"),
            ("ulid", "() => string"),
            ("randomBytes", "(length: u32) => u8[]"),
            ("randomInt", "(min: i64, max: i64) => i64"),
            ("randomFloat", "() => f64"),
        ]),
        ("rsts:crypto", "argon2") => Some(vec![
            ("hash", "(password: string) => Promise<string>"),
            (
                "verify",
                "(hash: string, password: string) => Promise<boolean>",
            ),
        ]),
        ("rsts:crypto", "jwt") => Some(vec![
            ("sign", "(payload: string, secret: string) => string"),
            ("verify", "(token: string, secret: string) => string"),
            ("decode", "(token: string) => string"),
        ]),
        _ => None,
    }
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
