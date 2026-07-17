---
title: Crypto
description: Primitivas criptográficas nativas com limites explícitos e criptografia autenticada.
---

# Crypto

Importe utilitários criptográficos de `tyrus:crypto`. Falhas síncronas que podem surgir de entrada não confiável lançam um `Error` capturável cuja `message` é um código `ERR_CRYPTO_*` estável; falhas assíncronas rejeitam sua `Promise` com os mesmos códigos. Uma falha não capturada é escrita em stderr e encerra o processo com status diferente de zero.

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

O perfil padrão mediu 127,93–145,24 ms em uma baseline Criterion otimizada em um Intel Core i5-10400F de seis cores. Esta é uma referência reproduzível para esse host, não uma promessa universal de latência; faça benchmark no hardware de produção e reduza a concorrência quando o orçamento de memória ou latência exigir.

## JWT

`jwt.sign<T>(claims: T, key: string, options?): string` aceita um objeto tipado de claims e suporta HS256/384/512 com um segredo de 32 a 65.536 bytes e RS256/384/512, ES256/384 ou EdDSA com uma chave privada PEM. `T` é inferido de `claims`; os campos suportados são `string`, `boolean`, `f32`/`f64` finitos e `i32`/`i64`/`u32`/`u64`. As opções selecionam `algorithm`, `audience`, `expiresIn`, `issuer`, `jwtId`, `keyId`, `noTimestamp` e `subject`. A assinatura adiciona `iat` salvo quando desabilitado e adiciona `exp` somente quando `expiresIn` está presente. Payloads e tokens são limitados a 1 MiB.

`jwt.verify<T>(token, key, options?): T` aceita um segredo simétrico, uma chave pública PEM ou uma JWK pública assimétrica codificada como JSON; valores JWK simétricos `oct` são rejeitados para impedir que secrets sejam introduzidos pelo caminho de chave pública. O argumento de tipo explícito obrigatório torna inequívoco o layout esperado dos claims; o runtime analisa o payload uma única vez, valida cada campo declarado e intervalo numérico, ignora claims registrados adicionais e lança `ERR_CRYPTO_JWT_INVALID_CLAIMS` para campos ausentes, incompatíveis ou fora do intervalo. A allowlist padrão contém somente HS256; aplicações que usam outro algoritmo devem passar `algorithms`, e o algoritmo do token, a família da chave, `alg`, `use` e `key_ops` da JWK devem concordar. A verificação aplica `exp` e `nbf` quando presentes. As opções também restringem `audience`, `issuer`, `subject`, `clockTolerance` e `maxAge`; audience, issuer ou subject configurado exige que o claim correspondente esteja presente e corresponda, e `clockTolerance` se aplica aos claims temporais registrados. Um header JOSE `crit` é rejeitado porque o runtime não implementa extensões críticas de header.

`jwt.fetchJwks(url, options?): Promise<string>` obtém um documento JWKS limitado por HTTPS na porta 443. Ele rejeita credenciais, fragments, destinos por IP literal e não públicos, fixa resultados DNS validados para impedir rebinding, desabilita proxies e redirects, aplica timeouts de conexão e total, limita o corpo a 256 KiB e o conjunto a 64 chaves públicas assimétricas de verificação com identificadores únicos e usa cache de dez minutos limitado a 32 entradas com coalescência single-flight. Passe `{ forceRefresh: true }` após um sinal controlado de rotação de chave para ignorar uma entrada de cache ainda válida. `jwt.verifyWithJwks<T>(token, jwksJson, options?): T` exige exatamente uma chave pública assimétrica compatível correspondente ao `kid` do header.

`jwt.decodeUnverified<T>(token): T` analisa e verifica os tipos dos claims sem autenticá-los. Seu resultado é controlado pelo atacante e nunca deve autorizar acesso, estabelecer identidade ou tomar uma decisão de segurança.

<!-- @include: ../../../.fragments/modules/crypto/async-usage.md -->

## Aleatoriedade segura

`rand.randomBytes(length)`, `rand.randomInt(min, max)` e `rand.randomFloat()` usam aleatoriedade criptograficamente segura. `randomInt` é inclusivo e rejeita `min > max`. `rand.uuidv4()` cria UUIDs aleatórios, `rand.uuidv7()` cria UUIDs ordenados por tempo e `rand.ulid()` usa um gerador sincronizado global ao processo para permanecer estritamente monotônico em chamadas consecutivas.
