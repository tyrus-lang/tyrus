---
title: Área de Transferência
description: Leia e escreva na área de transferência e observe cópia e colagem no tyrus:web.
---

# Área de Transferência

Estas funções leem e escrevem na área de transferência do sistema. Cada operação que pode falhar retorna um `Result` com um `WebError`.

## Funções

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `clipboardWriteText` | `(text: string) => Promise<Result<void, WebError>>` | Escreve texto de forma assíncrona na área de transferência do sistema e retorna erros estruturados do navegador. |
| `clipboardReadText` | `() => Promise<Result<string, WebError>>` | Lê texto de forma assíncrona da área de transferência do sistema e retorna erros estruturados do navegador. |
| `copyToClipboard` | `(text: string) => Promise<Result<boolean, WebError>>` | Grava texto na área de transferência via Async Clipboard API e retorna sucesso ou falha estruturados. |
| `readFromClipboard` | `() => Promise<Result<string, WebError>>` | Lê texto da área de transferência via Async Clipboard API e retorna sucesso ou falha estruturados. |
| `copyElementText` | `(selector: string) => Promise<Result<boolean, WebError>>` | Le o conteudo textual do elemento e copia para a area de transferencia; falhas de seletor, suporte, seguranca, permissao e navegador sao retornadas como `WebError`. |
| `clipboardWriteBlob` | `(blobData: string, mimeType: string) => Promise<Result<boolean, WebError>>` | Escreve midia rica ou imagens diretamente na area de transferencia via Async Clipboard API; navegadores sem suporte e falhas de escrita sao retornados como `WebError`. |
| `createClipboardListener` | `(onPaste: (text: string) => void) => () => void` | Escuta eventos globais de colar e extrai o texto da area de transferencia com limpeza. |

`clipboardWriteText`, `clipboardReadText`, `copyToClipboard`, `readFromClipboard`, `copyElementText` e `clipboardWriteBlob` retornam `Ok(value)` em caso de sucesso e `Err(WebError)` em caso de falha. Os códigos distinguem contexto inseguro (`ERR_WEB_CLIPBOARD_SECURE_CONTEXT`), leitura ou escrita não suportada (`ERR_WEB_CLIPBOARD_READ_UNSUPPORTED`, `ERR_WEB_CLIPBOARD_WRITE_UNSUPPORTED`, `ERR_WEB_CLIPBOARD_RICH_WRITE_UNSUPPORTED`), seletor inválido ou sem elemento correspondente (`ERR_WEB_CLIPBOARD_INVALID_SELECTOR`, `ERR_WEB_CLIPBOARD_ELEMENT_NOT_FOUND`), permissão negada (`ERR_WEB_CLIPBOARD_PERMISSION_DENIED`), cancelamento (`ERR_WEB_CLIPBOARD_ABORTED`) e outras falhas de leitura ou escrita. Chame as operações diretamente a partir de um gesto do usuário, como um clique, pois os navegadores podem exigir ativação transitória. As APIs exigem um contexto seguro, normalmente HTTPS ou localhost.

```tyrus
import { copyToClipboard, WebError } from "tyrus:web";

const copyText = async (): Promise<void> => {
    const result = await copyToClipboard("Copied from Tyrus");
    match (result) {
        Ok(_) => print("Clipboard updated");
        Err(error) => printError(error.code);
    }
};
```
