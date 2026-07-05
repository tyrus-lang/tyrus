# Implementação - Serialização JSON nativa da rsts usando Serde

## Objetivo

A rsts não deve implementar um serializador JSON próprio.

O compilador deve gerar automaticamente o código Rust necessário para utilizar o ecossistema oficial do Rust, delegando a serialização ao `serde` e `serde_json`.

---

## Filosofia

Sempre que existir uma crate Rust madura e amplamente utilizada, a rsts deve utilizá-la por baixo dos panos.

Exemplos:

- HTTP → Axum
- Runtime assíncrono → Tokio
- JSON → Serde / serde_json
- TLS → Rustls
- UUID → uuid
- Hash de senha → Argon2
- Regex → regex
- Compressão → flate2 / brotli / zstd

---

## Exemplo

Código rsts:

```rsts
interface User {
    id: i64;
    name: string;
    email: string;

    @secret()
    password: string;
}
```

O compilador gera internamente uma struct Rust equivalente:

```rust
#[derive(serde::Serialize, serde::Deserialize)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,

    #[serde(skip_serializing)]
    pub password: String,
}
```

---

## Envio de resposta

Código rsts:

```rsts
reply.status(HttpStatus.Ok).send(user);
```

Equivalente conceitual em Rust:

```rust
(StatusCode::OK, Json(user))
```

O `Json(user)` utiliza automaticamente o `serde_json`.

---

## Papel do compilador

O compilador **não implementa JSON**.

Ele apenas:

- gera as structs Rust;
- adiciona `Serialize` e `Deserialize`;
- aplica atributos do Serde quando necessário;
- gera o código de integração com Axum.

---

## Papel do Serde

O Serde é responsável por:

- serializar para JSON;
- desserializar JSON;
- conversão de tipos;
- desempenho;
- compatibilidade.

---

## Integração com Metadata Decorations

### `@secret()`

Campos marcados como secretos não devem ser serializados.

Exemplo:

```rsts
interface User {
    id: i64;

    @secret()
    password: string;
}
```

Resultado esperado:

- não aparece nas respostas HTTP;
- não aparece no OpenAPI de resposta;
- pode continuar existindo no model interno.

No backend Rust isso pode ser implementado com:

```rust
#[serde(skip_serializing)]
```

ou por geração de uma struct de resposta específica.

---

## Benefícios

- desempenho do ecossistema Rust;
- nenhuma implementação manual de JSON;
- menor manutenção;
- integração natural com Axum;
- suporte às futuras Metadata Decorations.

---

## Roadmap

### Fase 1

- gerar structs Rust;
- adicionar derives `Serialize` e `Deserialize`.

### Fase 2

- integrar `reply.send()` com Axum + `Json<T>`.

### Fase 3

- suportar `@secret()`.

### Fase 4

- suportar futuras metadata como:
  - `@jsonName()`
  - `@ignore()`
  - `@readonly()`

---

## Decisão final

A rsts delega completamente a serialização JSON ao Serde.

O compilador apenas gera o código Rust necessário para utilizar esse recurso, sem reinventar um serializador próprio.
