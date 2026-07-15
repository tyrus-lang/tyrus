---
title: Crypto
description: Primitivas criptográficas nativas con límites explícitos y cifrado autenticado.
---

# Crypto

Importa utilidades criptográficas desde `rsts:crypto`. Entrada inválida, fallo de autenticación, violación de límites de recursos y datos criptográficos malformados se escriben en stderr y terminan el proceso con estado distinto de cero. Los errores de crypto no se pueden capturar en la API actual.

## Bytes y límites

`encodeUtf8(s: string): u8[]` convierte texto en bytes UTF-8. `decodeUtf8(bytes: u8[]): string` rechaza UTF-8 inválido con `ERR_CRYPTO_INVALID_UTF8`. Las entradas generales de crypto están limitadas a 64 MiB, y `rand.randomBytes` está limitado a 16 MiB por llamada.

<!-- @include: ../../../.fragments/modules/crypto/basic-usage.md -->

## Digest y HMAC

`digest.sha256`, `digest.sha384` y `digest.sha512` aceptan `string | u8[]` y devuelven los bytes crudos del digest. `digest.md5` existe solo para checksums de compatibilidad; MD5 tiene colisiones conocidas y no debe proteger contraseñas, firmas, certificados ni integridad sensible a la seguridad.

`hmac.sha256`, `hmac.sha384` y `hmac.sha512` aceptan `string | u8[]` tanto para datos como para la clave. Las copias temporales de claves controladas por el runtime se ponen a cero después de usarlas.

`digest.create("sha256" | "sha384" | "sha512")` devuelve un `DigestStream`. Llama a `update(data)`, `digest()` y `reset()` según sea necesario. El handle nativo se libera automáticamente al final de su ámbito léxico; `dispose()` permite la liberación anticipada determinista y debe llamarse como máximo una vez. Los algoritmos desconocidos se rechazan con `ERR_CRYPTO_DIGEST_ALGORITHM`.

## Comparación en tiempo constante

`timingSafeEqual(a: string | u8[], b: string | u8[]): boolean` compara datos del mismo tamaño en tiempo constante. Tamaños diferentes devuelven `false` inmediatamente; la función no oculta el tamaño de los datos.

## Cifrado autenticado

`cipher.aes.encrypt(data: string | u8[], key: u8[]): u8[]` crea un envelope AES-256-GCM versionado. `decryptText` autentica antes de decodificar UTF-8, mientras que `decryptBytes` autentica antes de devolver bytes. La clave debe contener exactamente 32 bytes.

`encryptWithAad`, `decryptTextWithAad` y `decryptBytesWithAad` vinculan datos autenticados adicionales al envelope. El descifrado debe recibir AAD idéntico byte por byte. El envelope autentica magic, versión, identificador del algoritmo, nonce, ciphertext, tag y el AAD proporcionado.

<!-- @include: ../../../.fragments/modules/crypto/cipher-usage.md -->

## Hashing de contraseñas

`argon2.hash(password: string | u8[], options?): Promise<string>` usa Argon2id con salt aleatorio de 16 bytes, salida de 32 bytes y el perfil predeterminado `m=65536`, `t=3`, `p=4`. Las opciones pueden definir `type: "argon2id"`, `memoryCost` de 19.456 a 262.144 KiB, `timeCost` de 2 a 10, `parallelism` de 1 a 16 y un `secret` binario no vacío de hasta 1.024 bytes. Las contraseñas textuales y binarias se limitan a 1.024 bytes. `argon2.verify(hash, password: string | u8[], options?): Promise<boolean>` limita las cadenas PHC a 4 KiB y valida los parámetros no confiables antes de asignar trabajo. Un hash con pepper contiene un marcador autenticado no secreto; omitir `secret` al verificarlo rechaza con `ERR_CRYPTO_ARGON2_PEPPER_REQUIRED`, mientras que proporcionar un secret incorrecto devuelve `false`. Almacene y rote el pepper por separado de los hashes de contraseña. `argon2.needsRehash(hash: string): boolean` valida la cadena PHC e indica si el algoritmo, la versión, los parámetros, la longitud del salt o la longitud de salida difieren del perfil predeterminado.

Como máximo cuatro operaciones Argon2 se ejecutan simultáneamente. Las llamadas adicionales se rechazan con `ERR_CRYPTO_ARGON2_BUSY` en vez de formar una cola ilimitada de CPU o memoria.

## JWT

`jwt.sign(payloadJson: string, secret: string): string` y `jwt.verify(token, secret): string` solo soportan HS256. Los payloads y tokens JWT se limitan a 1 MiB; los secretos deben contener entre 32 y 65.536 bytes. La firma añade `iat` cuando falta, pero nunca inventa `exp`; las aplicaciones que requieran expiración deben incluir y validar un claim `exp`. La verificación informa códigos distintos para tokens malformados, firmas, algoritmos, claims y expiración inválidos.

`jwt.decodeUnverified(token): string` analiza claims sin autenticarlos. Su resultado está controlado por el atacante y nunca debe autorizar acceso, establecer identidad ni tomar una decisión de seguridad.

<!-- @include: ../../../.fragments/modules/crypto/async-usage.md -->

## Aleatoriedad segura

`rand.randomBytes(length)`, `rand.randomInt(min, max)` y `rand.randomFloat()` usan aleatoriedad criptográficamente segura. `randomInt` es inclusivo y rechaza `min > max`. `rand.uuidv4()` crea UUIDs aleatorios, `rand.uuidv7()` crea UUIDs ordenados por tiempo y `rand.ulid()` usa un generador sincronizado global al proceso para mantenerse estrictamente monotónico en llamadas consecutivas.
