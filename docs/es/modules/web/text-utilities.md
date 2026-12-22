---
title: Texto, Formato y Codificación
description: Formatee números y fechas, codifique y escape texto, convierta colores y genere hashes o valores aleatorios en tyrus:web.
---

# Texto, Formato y Codificación

Estas funciones transforman valores y no tocan la página.

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `currentDate` | `() => WebDate` | Devuelve la fecha y la hora actuales en la zona horaria del visitante, como un [`WebDate`](./types/webdate.md). |
| `formatDate` | `(epochMs: f64, locale?: string, dateStyle?: string) => string` | Formatea la fecha de una marca de tiempo, sin la hora. `dateStyle` es `"full"`, `"long"`, `"medium"` (el predeterminado) o `"short"`. |
| `formatDateTime` | `(epochMs: f64, locale?: string, dateStyle?: string) => string` | Da formato a una marca de tiempo en representacion localizada. |
| `formatRelativeTime` | `(value: f64, unit: string, locale?: string) => string` | Da formato a diferencia de tiempo relativo usando Intl.RelativeTimeFormat. |
| `formatNumber` | `(value: f64, locale?: string, currency?: string) => string` | Da formato a un valor numerico con reglas de internacionalizacion. |
| `truncate` | `(text: string, maxLength: i32, suffix?: string) => string` | Trunca el texto a un máximo de `maxLength` unidades UTF-16, incluido el sufijo. |
| `slugify` | `(text: string) => string` | Convierte texto en un slug URL en minúsculas y pliega diacríticos latinos comunes. |
| `escapeHtml` | `(raw: string) => string` | Escapa caracteres HTML especiales para evitar ataques de inyeccion XSS. |
| `unescapeHtml` | `(escaped: string) => string` | Decodifica una pasada de las entidades `amp`, `lt`, `gt`, `quot` y `#039` a texto. |
| `stripHtml` | `(html: string) => string` | Elimina todas las etiquetas HTML devolviendo contenido de texto limpio. |
| `base64Encode` | `(raw: string) => string` | Codifica los bytes UTF-8 de una cadena en Base64; devuelve una cadena vacía si la codificación no está disponible o falla. |
| `base64Decode` | `(encoded: string) => string` | Decodifica bytes Base64 como UTF-8; devuelve una cadena vacía para entradas inválidas o APIs de decodificación no disponibles. |
| `encodeUri` | `(str: string) => string` | Codifica componente de URI reemplazando caracteres especiales. |
| `decodeUri` | `(str: string) => string` | Descodifica componente de URI al texto original. |
| `encodeUriComponent` | `(val: string) => string` | Codifica un componente de URI escapando todos los delimitadores no alfanumericos. |
| `decodeUriComponent` | `(val: string) => string` | Decodifica un componente de URI previamente codificado de vuelta a sus caracteres originales. |
| `compressString` | `(data: string, format?: string) => Promise<Result<string, WebError>>` | Comprime texto con CompressionStream y devuelve base64; las API y formatos no compatibles y los fallos devuelven errores estructurados. |
| `decompressString` | `(base64Data: string, format?: string) => Promise<Result<string, WebError>>` | Descomprime texto base64 con DecompressionStream; los datos no válidos, las API o formatos no compatibles y los fallos devuelven errores estructurados. |
| `hexToRgb` | `(hex: string) => string` | Convierte un color hexadecimal válido de tres o seis dígitos a CSS `rgb`; la entrada inválida devuelve negro. |
| `rgbToHex` | `(r: i32, g: i32, b: i32) => string` | Convierte componentes enteros rojo, verde y azul a codigo de color hexadecimal. |
| `isDarkColor` | `(hex: string) => boolean` | Calcula la luminancia percibida de un color hexadecimal válido de tres o seis dígitos; la entrada inválida devuelve `false`. |
| `adjustBrightness` | `(hex: string, percent: i32) => string` | Ajusta el brillo de un color hexadecimal válido de tres o seis dígitos; la entrada inválida devuelve negro. |
| `cryptoRandomUUID` | `() => string` | Genera un identificador UUID v4 criptograficamente seguro. |
| `cryptoRandomBytes` | `(length: i32) => string` | Genera bytes aleatorios criptograficamente seguros en cadena hexadecimal. |
| `cryptoDigest` | `(algorithm: string, data: string) => Promise<Result<string, WebError>>` | Calcula un resumen criptográfico en hexadecimal mediante Web Crypto API; los contextos no compatibles y los fallos devuelven errores estructurados. |
| `cryptoHmacSha256` | `(key: string, message: string) => Promise<Result<string, WebError>>` | Genera un resumen de autenticación HMAC SHA-256 en hexadecimal mediante Web Crypto API; los contextos no compatibles y los fallos de firma devuelven errores estructurados. |
| `secureErase` | `(selector: string) => void` | Limpia y borra entradas sensibles de formularios y contrasenas de la memoria y DOM. |
