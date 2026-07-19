---
title: RegExp
description: Expressões regulares nativas, literais, construtor, flags, métodos, integração com string, validators e limitações.
---

# RegExp

`RegExp` é um tipo nativo do tyrus. Ele mantém a sintaxe no estilo TypeScript enquanto usa um motor de runtime implementado em Rust.

## Construção

```tyrus
const literal: RegExp = /^[a-z0-9-]+$/i;
const dynamic: RegExp = new RegExp("^[a-z0-9-]+$", "i");
```

Padrões literais e argumentos literais do construtor são validados durante a checagem de tipos. Valores dinâmicos passados ao construtor são validados pelo runtime antes do uso.

## Flags

As flags suportadas são `i` para correspondência sem distinção entre maiúsculas e minúsculas, `m` para âncoras multilinha, `s` para dot-all e `x` para o modo free-spacing. As flags `g`, `u`, `y` e `d` do JavaScript não são suportadas intencionalmente.

## Métodos

```tyrus
const email: RegExp = /^([a-z]+)@([a-z]+)\.([a-z]{2,})$/;
const result: string[]? = email.exec("hello@example.com");

if (result) {
    console.log(result[0]); // "hello@example.com"
    console.log(result[1]); // "hello"
}
```

`test(str)` retorna `boolean`. `exec(str)` retorna `string[]?`. `execAll(str)` retorna `string[][]?`. Métodos de string como `.match(re)`, `.matchAll(re)`, `.search(re)`, `.replace(re, replacement)` e `.split(re)` aceitam `RegExp`.

## Limitações

O tyrus não replica o `RegExp` do JavaScript byte a byte. Não existe `lastIndex` mutável, nem flag `g`, nem hooks de símbolos well-known, nem objeto `RegExpExecArray`, nem look-around ou backreferences.
