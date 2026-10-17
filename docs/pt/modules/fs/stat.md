---
title: stat
description: Obtém estatísticas de um arquivo.
---

# stat

Retorna estatísticas de um arquivo ou diretório. Se o caminho não existir ou não puder ser acessado, retorna uma struct `FileStats` zerada (nenhum erro é lançado).

<SignatureBlock label="Assinatura">stat(path: string): FileStats</SignatureBlock>

## Campos

| Campo | Tipo | Descrição |
|-------|------|-------------|
| `size` | `u64` | Tamanho do arquivo em bytes. |
| `isFile` | `boolean` | `true` se o caminho for um arquivo. |
| `isDirectory` | `boolean` | `true` se o caminho for um diretório. |
| `isSymlink` | `boolean` | `true` se o caminho for um link simbólico. |
| `modified` | `u64` | Horário da última modificação (segundos desde a época Unix). |
| `created` | `u64` | Horário de criação (segundos desde a época Unix). |
| `permissions` | `u32` | Bits de permissões do arquivo. |

## Exemplo

<!-- @include: ../../../.fragments/modules/fs/stat/example.md -->
