---
title: RegExp
description: Expresiones regulares nativas, literales, constructor, flags, métodos, integración con string, validators y limitaciones.
---

# RegExp

`RegExp` es un tipo nativo de tyrus. Conserva la sintaxis al estilo TypeScript mientras usa un motor de runtime implementado en Rust.

## Construcción

```tyrus
const literal: RegExp = /^[a-z0-9-]+$/i;
const dynamic: RegExp = new RegExp("^[a-z0-9-]+$", "i");
```

Los patrones literales y los argumentos literales del constructor se validan durante la comprobación de tipos. Los valores dinámicos pasados al constructor los valida el runtime antes de usarlos.

## Flags

Las flags admitidas son `i` para coincidencia sin distinción entre mayúsculas y minúsculas, `m` para anclas multilínea, `s` para dot-all y `x` para el modo free-spacing. Las flags `g`, `u`, `y` y `d` de JavaScript no se admiten de forma intencional.

## Métodos

```tyrus
const email: RegExp = /^([a-z]+)@([a-z]+)\.([a-z]{2,})$/;
const result: string[]? = email.exec("hello@example.com");

if (result) {
    console.log(result[0]); // "hello@example.com"
    console.log(result[1]); // "hello"
}
```

`test(str)` devuelve `boolean`. `exec(str)` devuelve `string[]?`. `execAll(str)` devuelve `string[][]?`. Los métodos de string como `.match(re)`, `.matchAll(re)`, `.search(re)`, `.replace(re, replacement)` y `.split(re)` aceptan `RegExp`.

## Limitaciones

tyrus no replica el `RegExp` de JavaScript byte a byte. No existe `lastIndex` mutable, ni flag `g`, ni hooks de símbolos well-known, ni objeto `RegExpExecArray`, ni look-around o backreferences.
