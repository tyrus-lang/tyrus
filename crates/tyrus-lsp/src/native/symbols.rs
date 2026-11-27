use super::*;

pub(crate) fn native_enum_member_names(module: &str, name: &str) -> Option<Vec<String>> {
    match (module, name) {
        ("tyrus:http", "HttpStatus") => Some(
            tyrus_core::module_loader::http_status_enum()
                .members
                .into_iter()
                .map(|(member, _)| member)
                .collect(),
        ),
        ("tyrus:archive", "ArchiveEntryKind") => Some(
            tyrus_core::archive::archive_entry_kind_enum()
                .members
                .into_iter()
                .map(|(member, _)| member)
                .collect(),
        ),
        ("tyrus:archive", "ArchiveFormat") => Some(
            tyrus_core::archive::archive_format_enum()
                .members
                .into_iter()
                .map(|(member, _)| member)
                .collect(),
        ),
        ("tyrus:compress", "CompressFormat") => Some(
            tyrus_core::compress::compress_format_enum()
                .members
                .into_iter()
                .map(|(member, _)| member)
                .collect(),
        ),
        ("tyrus:os", "OsPlatform") => Some(
            tyrus_core::os::os_platform_enum()
                .members
                .into_iter()
                .map(|(member, _)| member)
                .collect(),
        ),
        ("tyrus:os", "OsArch") => Some(
            tyrus_core::os::os_arch_enum()
                .members
                .into_iter()
                .map(|(member, _)| member)
                .collect(),
        ),
        ("tyrus:os", "NotifyUrgency") => Some(
            tyrus_core::os::notify_urgency_enum()
                .members
                .into_iter()
                .map(|(member, _)| member)
                .collect(),
        ),
        ("tyrus:os", "SystemCapability") => Some(
            tyrus_core::os::system_capability_enum()
                .members
                .into_iter()
                .map(|(member, _)| member)
                .collect(),
        ),
        ("tyrus:temporal", "TimeZone") => Some(
            tyrus_core::temporal::time_zone_enum()
                .members
                .into_iter()
                .map(|(member, _)| member)
                .collect(),
        ),
        _ => None,
    }
}

pub(crate) fn native_static_member_names(
    module: &str,
    name: &str,
) -> Option<Vec<(String, String)>> {
    if module == "tyrus:crypto" || module == "tyrus:encoding" {
        let (_, fields, _) = tyrus_core::module_loader::native_export_info(module, name)?;
        return Some(
            fields?
                .into_iter()
                .map(|field| (field.name, field.ty.to_string()))
                .collect(),
        );
    }
    None
}

pub(crate) fn native_namespace_member_documentation(
    module: &str,
    namespace: &str,
    member: &str,
) -> Option<&'static str> {
    match (module, namespace, member) {
        ("tyrus:encoding", "utf8", "encode") => {
            Some("Encodes the string as its UTF-8 byte sequence.")
        }
        ("tyrus:encoding", "utf8", "decode") => Some(
            "Decodes valid UTF-8 bytes. Invalid byte sequences return `Err(EncodingError)`; use `decodeLossy` to replace invalid sequences.",
        ),
        ("tyrus:encoding", "utf8", "decodeLossy") => Some(
            "Decodes UTF-8 bytes and replaces every invalid sequence with the Unicode replacement character.",
        ),
        ("tyrus:encoding", "utf16", "encode") => Some("Encodes the string as UTF-16 code units."),
        ("tyrus:encoding", "utf16", "encodeLE" | "encodeBE") => {
            Some("Encodes the string as UTF-16 bytes in the explicitly selected byte order.")
        }
        ("tyrus:encoding", "utf16", "decode" | "decodeLE" | "decodeBE") => Some(
            "Decodes valid UTF-16 input. Invalid surrogate sequences or odd byte lengths return `Err(EncodingError)`; use the matching lossy method to replace invalid sequences.",
        ),
        ("tyrus:encoding", "utf16", "decodeLossy" | "decodeLELossy" | "decodeBELossy") => Some(
            "Decodes UTF-16 input and replaces invalid surrogate sequences with the Unicode replacement character.",
        ),
        ("tyrus:encoding", "hex", "encode") => {
            Some("Encodes the bytes as a lowercase hexadecimal string with no `0x` prefix.")
        }
        ("tyrus:encoding", "hex", "decode") => Some(
            "Decodes a pair of ASCII hexadecimal digits to one byte. Odd lengths, whitespace, prefixes, and invalid characters return `Err(EncodingError)`.",
        ),
        ("tyrus:encoding", "base64", "encode" | "decode") => Some(
            "Encodes to the standard base64 alphabet (`+/`) with mandatory `=` padding, or decodes it back. Padding must be canonical, folded case is rejected, and any stray character returns `Err(EncodingError)` with `ERR_ENCODING_INVALID_BASE64`.",
        ),
        ("tyrus:encoding", "base64Url", "encode" | "decode") => Some(
            "Encodes to the URL-safe base64 alphabet (`-_`) without padding, or decodes it back. Padding and standard-alphabet characters are rejected, and malformed input returns `Err(EncodingError)` with `ERR_ENCODING_INVALID_BASE64`.",
        ),
        ("tyrus:encoding", "base32", "encode" | "decode") => Some(
            "Encodes to the canonical uppercase base32 alphabet (`A`-`Z`, `2`-`7`) with mandatory `=` padding, or decodes it back. Lowercase letters, stray padding, and non-zero trailing bits return `Err(EncodingError)` with `ERR_ENCODING_INVALID_BASE32`.",
        ),
        ("tyrus:encoding", "radix", "format") => Some(
            "Formats the integer in the given base with lowercase digits. Negative values keep a leading `-`; the signature is `format(value: i64, base: 2 | 8 | 10 | 16)`, so any other base is a type error and `format` never throws.",
        ),
        ("tyrus:encoding", "radix", "parseI64" | "parseU64") => Some(
            "Parses a canonical integer in the given base (2, 8, 10, or 16). Only lowercase digits are accepted, `parseI64` allows one leading `-` and rejects `+`, and `parseU64` rejects any sign. Syntax errors return `Err(EncodingError)` with `ERR_ENCODING_INVALID_RADIX`; overflow uses `ERR_ENCODING_INPUT_TOO_LARGE`.",
        ),
        ("tyrus:crypto", "digest", "md5") => Some(
            "Legacy compatibility only. MD5 is cryptographically broken and must not be used for signatures, password hashing, integrity, or security decisions.",
        ),
        ("tyrus:crypto", "digest", "create") => Some(
            "Creates an incremental digest handle. The handle is dropped automatically at lexical scope exit; call `dispose()` only for deterministic early release.",
        ),
        ("tyrus:crypto", "hmac", _) => Some(
            "Use an independently generated secret key with sufficient entropy. HMAC authenticates data; a plain digest does not.",
        ),
        ("tyrus:crypto", "cipher", _) => Some(
            "AES-256-GCM requires a 32-byte key and authenticates the versioned envelope plus optional AAD before exposing plaintext. Rotate keys and never reuse externally managed nonces.",
        ),
        ("tyrus:crypto", "argon2", "hash" | "verify") => Some(
            "Argon2id runs on a bounded blocking pool with explicit password, pepper, PHC, parameter, memory, and concurrency limits. A peppered hash carries a non-secret marker, so verify rejects a missing `secret` instead of silently returning false. Pepper material must be stored separately from password hashes.",
        ),
        ("tyrus:crypto", "argon2", "needsRehash") => Some(
            "Call only after successful password verification. This inexpensive check compares the stored PHC profile with the current Argon2id profile.",
        ),
        ("tyrus:crypto", "jwt", "decodeUnverified") => Some(
            "Danger: this generic method validates the requested claims layout but does not authenticate the token. Its attacker-controlled claims must never be used for authorization or trusted decisions.",
        ),
        ("tyrus:crypto", "jwt", "sign" | "verify") => Some(
            "Claims use typed objects; verification requires an explicit type argument and rejects missing, mismatched, or out-of-range fields. Algorithms are allowlisted and must match the key family. HMAC secrets require at least 32 bytes; asymmetric signing uses a private PEM key, while verification accepts public PEM or JWK JSON.",
        ),
        ("tyrus:crypto", "jwt", "fetchJwks") => Some(
            "Fetches a bounded JWKS document over HTTPS with validated public DNS addresses, no proxy or redirects, pinned resolution, timeouts, a size/key limit, bounded caching, and single-flight request coalescing.",
        ),
        ("tyrus:crypto", "jwt", "verifyWithJwks") => Some(
            "Selects exactly one verification key by `kid`, rejects duplicate identifiers and incompatible key metadata, enforces the configured algorithm allowlist, and validates the explicitly typed claims object.",
        ),
        ("tyrus:crypto", "rand", "randomBytes") => Some(
            "Returns operating-system-backed cryptographic random bytes and rejects requests above the configured resource limit.",
        ),
        _ => None,
    }
}

pub(crate) fn native_namespace_member_hover_at(
    source: &str,
    offset: usize,
) -> Option<(std::ops::Range<usize>, String)> {
    let tokens = tyrus_core::lexer::lex_spanned(source).ok()?;
    for import in scan_imports(source) {
        if import.source != "tyrus:crypto" && import.source != "tyrus:encoding" {
            continue;
        }
        for (imported, local) in import.specifiers {
            let prefixes = if import.source == "tyrus:crypto" && imported == "cipher" {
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
                        .map_or(source.len(), |length| member_start + length);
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
                    let documentation =
                        native_namespace_member_documentation(&import.source, namespace, member)?;
                    let detail = if import.source == "tyrus:crypto" && namespace == "cipher" {
                        tyrus_core::crypto::cipher_aes_namespace_fields()
                            .into_iter()
                            .find(|field| field.name == member)
                            .map(|field| field.ty.to_string())
                    } else {
                        native_static_member_names(&import.source, namespace).and_then(|members| {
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
