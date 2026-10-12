---
title: watch
description: Observa um diretório por mudanças.
---

# watch

Começa a observar um arquivo ou diretório por mudanças no sistema de arquivos. Retorna um manipulador `FSWatcher` que pode ser usado para parar de observar.

## FSWatcher

O tipo `FSWatcher` tem um único método:

- `close(): void`, para de observar e libera todos os recursos.

<SignatureBlock>watch(path: string): Result&lt;FSWatcher, FsError&gt;</SignatureBlock>

## Exemplo

<!-- @include: ../../../.fragments/modules/fs/watch/example.md -->
