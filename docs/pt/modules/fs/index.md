---
title: tyrus:fs
description: APIs nativas de filesystem com suporte a async, respaldadas pelo runtime do tyrus.
---

# tyrus:fs

`tyrus:fs` expõe operações nativas de filesystem baseadas em Rust `std::fs`. Ele fornece variantes síncronas e assíncronas com `FsError` recuperável.

## Imports

<!-- @include: ../../../.fragments/modules/fs/imports.md -->

## Funções

| Função | Assinatura | Finalidade |
|--------|------------|------------|
| [`readFile`](./read-file.md) | `(path: string) => Promise<string>` | Lê um arquivo UTF-8 de forma assíncrona. |
| [`readFileStream`](./read-file-stream.md) | `(path: string) => ReadableStream<u8[]>` | Lê chunks binários limitados progressivamente. |
| [`readFileSync`](./read-file-sync.md) | `(path: string) => string` | Lê um arquivo UTF-8 de forma síncrona. |
| [`writeFile`](./write-file.md) | `(path: string, data: string) => Promise<void>` | Escreve uma string em um arquivo de forma assíncrona. |
| [`writeFileStream`](./write-file-stream.md) | `(path: string) => WritableStream<u8[]>` | Escreve chunks binários limitados progressivamente. |
| [`writeFileSync`](./write-file-sync.md) | `(path: string, data: string) => void` | Escreve uma string em um arquivo de forma síncrona. |
| [`exists`](./exists.md) | `(path: string) => boolean` | Verifica se um caminho existe. |
| [`appendFile`](./append-file.md) | `(path: string, data: string) => Promise<void>` | Acrescenta dados a um arquivo de forma assíncrona. |
| [`readdir`](./readdir.md) | `(path: string, options?: ReaddirOptions) => DirEntry[]` | Lê entradas de um diretório. |
| [`mkdir`](./mkdir.md) | `(path: string) => void` | Cria um diretório. |
| [`rm`](./rm.md) | `(path: string, options?: RmOptions) => void` | Remove um arquivo ou diretório. |
| [`cp`](./cp.md) | `(src: string, dest: string, options?: CpOptions) => void` | Copia um arquivo ou diretório. |
| [`mv`](./mv.md) | `(src: string, dest: string) => void` | Move um arquivo ou diretório. |
| [`removeAll`](./remove-all.md) | `(path: string) => void` | Remove recursivamente um diretório. |
| [`stat`](./stat.md) | `(path: string) => FileStats` | Obtém estatísticas do arquivo. |
| [`metadata`](./metadata.md) | `(path: string) => Metadata` | Obtém metadados detalhados. |
| [`diskUsage`](./disk-usage.md) | `(path: string) => DiskUsage` | Obtém informações de uso de disco. |
| [`mime`](./mime.md) | `(path: string) => string?` | Obtém tipo MIME da extensão. |
| [`chmod`](./chmod.md) | `(path: string, mode: FileMode) => void` | Altera permissões do arquivo. |
| [`chown`](./chown.md) | `(path: string, uid: u32, gid: u32) => void` | Altera propriedade do arquivo. |
| [`readlink`](./readlink.md) | `(path: string) => string` | Lê o alvo de um link simbólico. |
| [`symlink`](./symlink.md) | `(original: string, link: string) => void` | Cria um link simbólico. |
| [`hardLink`](./hard-link.md) | `(original: string, link: string) => void` | Cria um link físico. |
| [`canonicalize`](./canonicalize.md) | `(path: string) => string` | Resolve para um caminho absoluto. |
| [`glob`](./glob.md) | `(pattern: string) => string[]` | Encontra arquivos por padrão glob. |
| [`search`](./search.md) | `(pattern: string, options?: SearchOptions) => string[]` | Busca arquivos por padrão. |
| [`diff`](./diff.md) | `(path1: string, path2: string) => DiffResult` | Compara dois arquivos ou diretórios. |
| [`atomicWrite`](./atomic-write.md) | `(path: string, data: string) => void` | Escreve atomicamente. |
| [`tempDir`](./temp-dir.md) | `() => TempDir` | Retorna o diretório temporário. |
| [`tempFile`](./temp-file.md) | `() => string` | Cria um arquivo temporário. |
| [`watch`](./watch.md) | `(path: string) => FSWatcher` | Começa a observar um arquivo ou diretório. |

::: warning Erros recuperáveis
`readFile`, `readFileStream`, `readFileSync`, `writeFile`, `writeFileStream`, `writeFileSync`, `appendFile`, `readdir`, `mkdir`, `rm`, `cp`, `mv`, `removeAll`, `metadata`, `diskUsage`, `chmod`, `chown`, `canonicalize`, `search`, `diff`, `atomicWrite`, `tempFile` e `watch` lançam um `FsError` em caso de falha. O erro possui um campo `code` estável (ex: `ERR_FS_NOT_FOUND`) e uma `message` legível. Trate-os com `try`/`catch` ou declare `throws FsError` na função envolvente.
:::

## Caminhos multiplataforma

Todo caminho passado a qualquer função `fs` é resolvido de forma transparente antes de chegar ao sistema operacional, sem exigir nenhum import de módulo `path`:

- **Separadores**: uma contrabarra escrita no estilo Windows (`"data\\file.txt"`) é normalizada para barra normal no Linux/macOS. O próprio Windows já aceita nativamente as duas formas, então nada muda lá.
- **Segmentos relativos**: `./` e `../` são resolvidos contra o diretório de trabalho atual, `sub/../file.txt` e `file.txt` apontam para o mesmo lugar, e nenhum dos dois exige que `sub` de fato exista no disco.

Esta é uma resolução **lexical**, a mesma semântica de `path.resolve` do Node, não uma canonicalização de sistema de arquivos: ela nunca toca o sistema de arquivos e nunca exige que o caminho já exista. Exigir existência quebraria toda chamada que cria um arquivo novo, que é o caso comum de `writeFileSync`.

## Exemplo

<!-- @include: ../../../.fragments/modules/fs/example.md -->
