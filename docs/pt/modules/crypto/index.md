---
title: Crypto
description: Primitivas criptográficas nativas com limites explícitos e criptografia autenticada.
---

# Crypto

Importe utilitários criptográficos de `rsts:crypto`. Entrada inválida, falha de autenticação, violação de limite de recursos e dados criptográficos malformados são escritos em stderr e encerram o processo com status diferente de zero. Erros de crypto não são capturáveis na API atual.

## Bytes e limites

`encodeUtf8(s: string): u8[]` converte texto em bytes UTF-8. `decodeUtf8(bytes: u8[]): string` rejeita UTF-8 inválido com `ERR_CRYPTO_INVALID_UTF8`. Entradas gerais de crypto são limitadas a 64 MiB, e `rand.randomBytes` é limitado a 16 MiB por chamada.

<!-- @include: ../../../.fragments/modules/crypto/basic-usage.md -->

## Digest e HMAC

`digest.sha256`, `digest.sha384` e `digest.sha512` aceitam `string | u8[]` e retornam os bytes brutos do digest. `digest.md5` existe apenas para checksums de compatibilidade; MD5 possui colisões conhecidas e não deve proteger senhas, assinaturas, certificados ou integridade sensível à segurança.

`hmac.sha256`, `hmac.sha384` e `hmac.sha512` aceitam `string | u8[]` tanto para dados quanto para a chave. Cópias temporárias de chave controladas pelo runtime são zeroizadas após o uso.

`digest.create("sha256" | "sha384" | "sha512")` retorna um `DigestStream`. Chame `update(data)`, `digest()` e `reset()` conforme necessário. O handle nativo é liberado automaticamente ao final do escopo léxico; `dispose()` permite liberação antecipada determinística e deve ser chamado no máximo uma vez. Algoritmos desconhecidos são rejeitados com `ERR_CRYPTO_DIGEST_ALGORITHM`.

## Comparação em tempo constante

`timingSafeEqual(a: string | u8[], b: string | u8[]): boolean` compara dados de mesmo tamanho em tempo constante. Tamanhos diferentes retornam `false` imediatamente; a função não oculta o tamanho dos dados.

## Criptografia autenticada

`cipher.aes.encrypt(data: string | u8[], key: u8[]): u8[]` cria um envelope AES-256-GCM versionado. `decryptText` autentica antes de decodificar UTF-8, enquanto `decryptBytes` autentica antes de retornar bytes. A chave deve conter exatamente 32 bytes.

`encryptWithAad`, `decryptTextWithAad` e `decryptBytesWithAad` vinculam dados autenticados adicionais ao envelope. A descriptografia deve receber AAD idêntico byte a byte. O envelope autentica magic, versão, identificador do algoritmo, nonce, ciphertext, tag e o AAD fornecido.

<!-- @include: ../../../.fragments/modules/crypto/cipher-usage.md -->

## Hashing de senhas

`argon2.hash(password: string | u8[], options?): Promise<string>` usa Argon2id com salt aleatório de 16 bytes, saída de 32 bytes e o perfil padrão `m=65536`, `t=3`, `p=4`. As opções podem definir `type: "argon2id"`, `memoryCost` de 19.456 a 262.144 KiB, `timeCost` de 2 a 10, `parallelism` de 1 a 16 e um `secret` binário não vazio de até 1.024 bytes. Senhas textuais e binárias são limitadas a 1.024 bytes. `argon2.verify(hash, password: string | u8[], options?): Promise<boolean>` limita strings PHC a 4 KiB e valida parâmetros não confiáveis antes de alocar trabalho. Um hash com pepper contém um marcador autenticado não secreto; omitir `secret` ao verificá-lo rejeita com `ERR_CRYPTO_ARGON2_PEPPER_REQUIRED`, enquanto fornecer um secret incorreto retorna `false`. Armazene e rotacione o pepper separadamente dos hashes de senha. `argon2.needsRehash(hash: string): boolean` valida a string PHC e informa se algoritmo, versão, parâmetros, tamanho do salt ou tamanho da saída diferem do perfil padrão.

No máximo quatro operações Argon2 executam simultaneamente. Chamadas adicionais são rejeitadas com `ERR_CRYPTO_ARGON2_BUSY` em vez de formar uma fila ilimitada de CPU ou memória.

## JWT

`jwt.sign(payloadJson: string, secret: string): string` e `jwt.verify(token, secret): string` suportam apenas HS256. Payloads e tokens JWT são limitados a 1 MiB; segredos devem conter de 32 a 65.536 bytes. A assinatura adiciona `iat` quando ausente, mas nunca inventa `exp`; aplicações que exigem expiração devem incluir e validar um claim `exp`. A verificação informa códigos distintos para tokens malformados, assinaturas, algoritmos, claims e expiração inválidos.

`jwt.decodeUnverified(token): string` analisa claims sem autenticá-los. Seu resultado é controlado pelo atacante e nunca deve autorizar acesso, estabelecer identidade ou tomar uma decisão de segurança.

<!-- @include: ../../../.fragments/modules/crypto/async-usage.md -->

## Aleatoriedade segura

`rand.randomBytes(length)`, `rand.randomInt(min, max)` e `rand.randomFloat()` usam aleatoriedade criptograficamente segura. `randomInt` é inclusivo e rejeita `min > max`. `rand.uuidv4()` cria UUIDs aleatórios, `rand.uuidv7()` cria UUIDs ordenados por tempo e `rand.ulid()` usa um gerador sincronizado global ao processo para permanecer estritamente monotônico em chamadas consecutivas.
