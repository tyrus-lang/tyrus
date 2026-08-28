---
title: Memory
description: Operações explícitas de ciclo de vida para valores sensíveis.
---

# Memory

`tyrus:memory` fornece operações explícitas de ciclo de vida para valores que contêm dados sensíveis. A API inicial é `zeroize`, que consome uma `string` dinâmica ou `u8[]` de posse exclusiva, sobrescreve sua alocação com zeros usando escritas não elimináveis e a libera.

## API

- [drop](./drop): libera um valor de posse antes do fim do seu escopo.
- [zeroize](./zeroize): apaga e libera uma `string` ou `u8[]` com posse exclusiva.
- [MemoryError](./errors): o erro lançado quando um valor é estático, emprestado, compartilhado ou inválido para apagamento seguro.
