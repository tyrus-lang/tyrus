---
title: Ownership e Borrowing
description: Semântica de move, valores Copy, borrows imutáveis e mutáveis, lifetimes, valores nullable e inicialização adiada.
---

# Ownership e Borrowing

tyrus mantém sintaxe TypeScript-like, mas aplica regras de ownership inspiradas em Rust em tempo de compilação.

## Move e Copy

Valores non-Copy como `string` movem em atribuição. O binding original fica inválido depois do move.

```tyrus
const a: string = "hello";
const b: string = a;
console.log(b);
// console.log(a); // error: use of moved value
```

Valores primitivos como `i32`, `i64`, `f32`, `f64` e `boolean` são Copy e continuam utilizáveis depois da atribuição.

```tyrus
const x: i32 = 10;
const y: i32 = x;
console.log(x);
console.log(y);
```

Chamadas de função passam argumentos read-only sem consumir bindings comuns non-Copy do chamador, mantendo APIs usuais próximas de TypeScript. Referências explícitas estão disponíveis quando uma API precisa expor borrowing.

## Borrowing

```tyrus
const name: string = "tyrus";
const borrowed: &string = &name;
console.log(borrowed);

let counter: i32 = 0;
const mutable: &mut i32 = &mut counter;
```

Você pode ter vários borrows imutáveis ou um borrow mutável, nunca ambos ao mesmo tempo. Borrows temporários terminam no fim do statement. Borrows armazenados continuam ativos até o binding sair de escopo. Referências não podem viver mais que o valor para o qual apontam.

## Valores Nullable

tyrus não tem `undefined`, e código de usuário não deve usar `null` como inicializador normal. Valores nullable usam `T?`, campos opcionais, parâmetros opcionais, fronteiras externas, narrowing e `??`.

```tyrus
interface Profile {
    nickname?: string;
}

const profile: Profile = {};
const nickname: string? = profile.nickname;
const label: string = nickname ?? "anonymous";

if (nickname) {
    const present: string = nickname;
    console.log(present);
}
```

Forced unwrap (`value!`) é intencionalmente desencorajado e diagnosticado pelo tooling da linguagem; prefira narrowing explícito ou valores fallback.

## Inicialização Adiada

```tyrus
let label: string;

if (score >= 90) {
    label = "A";
} else {
    label = "B";
}

console.log(label);
```

O compilador roda definite-assignment analysis e rejeita leitura de um binding `let x: T;` antes de todo caminho atribuí-lo. Bindings `const` devem ser inicializados onde são declarados.
