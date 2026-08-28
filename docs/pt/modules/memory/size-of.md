---
title: sizeOf
description: Tamanho em bytes, em tempo de compilação, de um tipo primitivo.
---

# sizeOf

<SignatureBlock>sizeOf&lt;T&gt;(): usize</SignatureBlock>

`sizeOf` retorna a quantidade de bytes ocupada por um tipo primitivo. Ela é avaliada em tempo de compilação.

```tyrus
import { sizeOf } from "tyrus:memory";

print(sizeOf<i32>()); // 4
```

Ela aceita tipos inteiros, tipos de ponto flutuante, `boolean` e `char`. Valores gerenciados, como `string` e arrays dinâmicos, são rejeitados.
