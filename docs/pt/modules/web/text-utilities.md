---
title: Texto, Formatação e Codificação
description: Formate números e datas, codifique e escape texto, converta cores e gere hashes ou valores aleatórios no tyrus:web.
---

# Texto, Formatação e Codificação

Estas funções transformam valores e não tocam na página.

## Funções

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `currentDate` | `() => WebDate` | Retorna a data e a hora atuais no fuso horário do visitante, como um [`WebDate`](./types/webdate.md). |
| `formatDate` | `(epochMs: f64, locale?: string, dateStyle?: string) => string` | Formata a data de um timestamp, sem a hora. `dateStyle` é `"full"`, `"long"`, `"medium"` (o padrão) ou `"short"`. |
| `formatDateTime` | `(epochMs: f64, locale?: string, dateStyle?: string) => string` | Formata timestamp em representacao localizada de data e hora. |
| `formatRelativeTime` | `(value: f64, unit: string, locale?: string) => string` | Formata diferenca de tempo relativo usando Intl.RelativeTimeFormat. |
| `formatNumber` | `(value: f64, locale?: string, currency?: string) => string` | Formata valor numerico com regras de internacionalizacao via Intl.NumberFormat. |
| `truncate` | `(text: string, maxLength: i32, suffix?: string) => string` | Trunca o texto para no máximo `maxLength` unidades UTF-16, incluindo o sufixo. |
| `slugify` | `(text: string) => string` | Converte texto em slug minúsculo para URL e remove diacríticos latinos comuns. |
| `escapeHtml` | `(raw: string) => string` | Escapa caracteres especiais HTML para prevenir ataques de injecao XSS. |
| `unescapeHtml` | `(escaped: string) => string` | Decodifica uma passagem das entidades `amp`, `lt`, `gt`, `quot` e `#039` para texto. |
| `stripHtml` | `(html: string) => string` | Remove todas as tags HTML retornando conteudo em texto simples limpo. |
| `base64Encode` | `(raw: string) => string` | Codifica os bytes UTF-8 de uma string em Base64; retorna string vazia se a codificação não estiver disponível ou falhar. |
| `base64Decode` | `(encoded: string) => string` | Decodifica bytes Base64 como UTF-8; retorna string vazia para entrada inválida ou APIs de decodificação indisponíveis. |
| `encodeUri` | `(str: string) => string` | Codifica componente de URI substituindo caracteres especiais por escapes hex. |
| `decodeUri` | `(str: string) => string` | Decodifica componente de URI de volta para string legivel. |
| `encodeUriComponent` | `(val: string) => string` | Codifica um componente de URI escapando todos os delimitadores nao alfanumericos. |
| `decodeUriComponent` | `(val: string) => string` | Decodifica um componente de URI previamente codificado de volta aos caracteres originais. |
| `compressString` | `(data: string, format?: string) => Promise<Result<string, WebError>>` | Comprime texto com CompressionStream e retorna base64; APIs e formatos sem suporte e falhas retornam erros estruturados. |
| `decompressString` | `(base64Data: string, format?: string) => Promise<Result<string, WebError>>` | Descomprime texto base64 com DecompressionStream; dados inválidos, APIs ou formatos sem suporte e falhas retornam erros estruturados. |
| `hexToRgb` | `(hex: string) => string` | Converte uma cor hexadecimal válida de três ou seis dígitos para CSS `rgb`; entrada inválida retorna preto. |
| `rgbToHex` | `(r: i32, g: i32, b: i32) => string` | Converte componentes inteiros vermelho, verde e azul em codigo hexadecimal. |
| `isDarkColor` | `(hex: string) => boolean` | Calcula a luminância percebida de uma cor hexadecimal válida de três ou seis dígitos; entrada inválida retorna `false`. |
| `adjustBrightness` | `(hex: string, percent: i32) => string` | Ajusta o brilho de uma cor hexadecimal válida de três ou seis dígitos; entrada inválida retorna preto. |
| `cryptoRandomUUID` | `() => string` | Gera um identificador UUID v4 criptograficamente seguro. |
| `cryptoRandomBytes` | `(length: i32) => string` | Gera bytes aleatorios criptograficamente seguros em string hexadecimal. |
| `cryptoDigest` | `(algorithm: string, data: string) => Promise<Result<string, WebError>>` | Calcula um digest criptográfico em hexadecimal via Web Crypto API; contextos sem suporte e falhas retornam erros estruturados. |
| `cryptoHmacSha256` | `(key: string, message: string) => Promise<Result<string, WebError>>` | Gera uma assinatura HMAC SHA-256 em hexadecimal via Web Crypto API; contextos sem suporte e falhas de assinatura retornam erros estruturados. |
| `secureErase` | `(selector: string) => void` | Limpa e zera entradas sensiveis de formularios e senhas da memoria e arvore DOM. |
