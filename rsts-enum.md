# Implementação de `enum` na rsts

## Objetivo

Permitir uma sintaxe simples, parecida com TypeScript:

```rsts
enum Status {
    Success,
    Error,
    Pending,
}

enum HttpStatus {
    Ok = 200,
    NotFound = 404,
}

enum Role {
    Admin = "admin",
    User = "user",
}
```

Mas por baixo dos panos tratar semanticamente como o padrão moderno do TypeScript (`const` + `as const` + `typeof`), porém compilado nativamente via LLVM, sem gerar objetos JavaScript.

## Regras

### 1. Enum nominal puro

```rsts
enum Status {
    Success,
    Error,
    Pending,
}
```

- Sem tipo explícito.
- Sem valores explícitos.
- Discriminantes internos automáticos.
- Sem conversão implícita para inteiro.

---

### 2. Enum primitivo inferido

Inteiros:

```rsts
enum HttpStatus {
    Ok = 200,
    NotFound = 404,
}
```

→ inferir `i32`.

Strings:

```rsts
enum Role {
    Admin = "admin",
    User = "user",
}
```

→ inferir `string`.

Booleanos:

```rsts
enum FeatureFlag {
    Enabled = true,
    Disabled = false,
}
```

→ inferir `bool`.

---

### 3. Enum tipado explicitamente

```rsts
enum HttpStatus: i64 {
    Ok = 200,
    NotFound = 404,
}

enum Permission: i128 {
    Root = 999999999999999999999,
}

enum Role: string {
    Admin = "admin",
    User = "user",
}

enum Flag: bool {
    Enabled = true,
    Disabled = false,
}
```

Tipos permitidos:

- i32
- i64
- i128
- string
- bool

Float (`f64`, `f128`) não será permitido.

---

### 4. Regras de validação

- Não permitir enum heterogêneo.
- Não permitir misturar membros automáticos e membros com valores.
- Todos os membros de enum primitivo devem possuir valor explícito.
- Não permitir conversão implícita enum → primitivo.
- Conversão somente com `as`.
- Se inferir `i32` e algum valor não couber, emitir erro sugerindo `i64` ou `i128`.

---

## Modelo interno

Todo enum primitivo é tratado conceitualmente como:

```ts
const Role = {
    Admin: "admin",
    User: "user",
} as const;

type Role = typeof Role[keyof typeof Role];
```

Na rsts isso vira:

- Namespace de constantes (`Role.Admin`)
- Tipo fechado (`Role`)
- Sem objeto JavaScript em runtime
- Codegen nativo LLVM

---

## Pipeline

1. Lexer
2. Parser (`EnumDeclaration`)
3. AST
4. Resolução de símbolos
5. Inferência do tipo do enum
6. Validação semântica
7. Type Checker
8. Borrow Checker
9. Codegen LLVM
10. LSP
11. Formatter
12. Testes positivos
13. Testes negativos

---

## Ordem de inferência

Sem tipo declarado:

- sem valores → enum nominal
- inteiros → `i32`
- strings → `string`
- booleanos → `bool`

Com tipo declarado:

- utilizar exatamente o tipo informado.

---

## Objetivo final

Oferecer a simplicidade da sintaxe do TypeScript, mas com semântica segura, previsível e compilação nativa inspirada em Rust.
