---
title: Text, Formatting and Encoding
description: Format numbers and dates, encode and escape text, convert colors, and hash or generate random values in tyrus:web.
---

# Text, Formatting and Encoding

These functions transform values and do not touch the page.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `currentDate` | `() => WebDate` | Returns the current date and time in the time zone of the visitor, as a [`WebDate`](./types/webdate.md). |
| `formatDate` | `(epochMs: f64, locale?: string, dateStyle?: string) => string` | Formats the date of a timestamp, without the time. `dateStyle` is `"full"`, `"long"`, `"medium"` (the default), or `"short"`. |
| `formatDateTime` | `(epochMs: f64, locale?: string, dateStyle?: string) => string` | Formats a timestamp into localized date and time representation. |
| `formatRelativeTime` | `(value: f64, unit: string, locale?: string) => string` | Formats relative time difference using Intl.RelativeTimeFormat. |
| `formatNumber` | `(value: f64, locale?: string, currency?: string) => string` | Formats a numeric value with internationalization rules via Intl.NumberFormat. |
| `truncate` | `(text: string, maxLength: i32, suffix?: string) => string` | Truncates text to at most `maxLength` UTF-16 code units, including the suffix. |
| `slugify` | `(text: string) => string` | Converts text to a lowercase URL-friendly slug and folds common Latin diacritics. |
| `escapeHtml` | `(raw: string) => string` | Escapes special HTML characters to prevent cross-site scripting (XSS). |
| `unescapeHtml` | `(escaped: string) => string` | Decodes one pass of the `amp`, `lt`, `gt`, `quot`, and `#039` entities to text. |
| `stripHtml` | `(html: string) => string` | Removes all HTML tags returning clean plain text content. |
| `base64Encode` | `(raw: string) => string` | Encodes a string's UTF-8 bytes as Base64; returns an empty string if encoding is unavailable or fails. |
| `base64Decode` | `(encoded: string) => string` | Decodes Base64 bytes as UTF-8; returns an empty string for invalid input or unavailable decoding APIs. |
| `encodeUri` | `(str: string) => string` | Encodes URI component replacing special characters with hex escapes. |
| `decodeUri` | `(str: string) => string` | Decodes encoded URI component back to normal string. |
| `encodeUriComponent` | `(val: string) => string` | Encodes a URI component escaping all non-alphanumeric URI delimiters. |
| `decodeUriComponent` | `(val: string) => string` | Decodes a previously encoded URI component back to its original characters. |
| `compressString` | `(data: string, format?: string) => Promise<Result<string, WebError>>` | Compresses text using CompressionStream and returns base64; unsupported APIs, formats, and operation failures return structured errors. |
| `decompressString` | `(base64Data: string, format?: string) => Promise<Result<string, WebError>>` | Decompresses base64 text using DecompressionStream; invalid data, unsupported APIs or formats, and operation failures return structured errors. |
| `hexToRgb` | `(hex: string) => string` | Converts a valid three- or six-digit hexadecimal color to CSS `rgb`; invalid input returns black. |
| `rgbToHex` | `(r: i32, g: i32, b: i32) => string` | Converts red, green and blue integer components to hex color code. |
| `isDarkColor` | `(hex: string) => boolean` | Computes perceived luminance for a valid three- or six-digit hexadecimal color; invalid input returns `false`. |
| `adjustBrightness` | `(hex: string, percent: i32) => string` | Adjusts brightness of a valid three- or six-digit hexadecimal color; invalid input returns black. |
| `cryptoRandomUUID` | `() => string` | Generates a cryptographically secure v4 UUID string. |
| `cryptoRandomBytes` | `(length: i32) => string` | Generates cryptographically secure random bytes as hex string. |
| `cryptoDigest` | `(algorithm: string, data: string) => Promise<Result<string, WebError>>` | Computes a cryptographic digest in hexadecimal via Web Crypto API; unsupported contexts and digest failures return structured errors. |
| `cryptoHmacSha256` | `(key: string, message: string) => Promise<Result<string, WebError>>` | Generates a SHA-256 HMAC authentication digest in hexadecimal via Web Crypto API; unsupported contexts and signing failures return structured errors. |
| `secureErase` | `(selector: string) => void` | Clears and zeroes sensitive form inputs and passwords from memory and DOM tree. |
