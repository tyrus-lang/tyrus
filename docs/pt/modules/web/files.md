---
title: Arquivos e Downloads
description: Leia arquivos escolhidos pelo visitante, aceite arquivos soltos na página e inicie downloads no tyrus:web.
---

# Arquivos e Downloads

Estas funções leem arquivos que o visitante escolhe ou solta na página e devolvem dados ao visitante como download.

## Funções

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `readFileAsText` | `(file: WebFile) => Promise<Result<string, WebError>>` | Lê um arquivo como texto. Falha com `ERR_WEB_FILE_READ_FAILED` ou `ERR_WEB_FILE_READ_UNSUPPORTED`. |
| `readFileAsDataUrl` | `(file: WebFile) => Promise<Result<string, WebError>>` | Lê qualquer arquivo, como uma imagem, como uma URL `data:` que `src` aceita. Falha com `ERR_WEB_FILE_READ_FAILED` ou `ERR_WEB_FILE_READ_UNSUPPORTED`. |
| `createFileDropZone` | `(selector: string, onFiles: (manifestJson: string) => void) => () => void` | Zona de soltar arquivos extraindo nomes, tamanhos e tipos MIME. |
| `createFileDropReader` | `(selector: string, onRead: (fileName: string, content: string) => void) => () => void` | Gerencia arrastar e soltar de arquivos lendo arquivos de texto soltos assincronamente. |
| `downloadFile` | `(filename: string, content: string, mimeType: string) => void` | Dispara download virtual de conteúdo gerado no cliente. |
| `downloadBlob` | `(content: string, filename: string, mimeType?: string) => void` | Dispara download de arquivo no navegador do cliente a partir de texto. |
| `createBlobUrl` | `(content: string, mimeType?: string) => string` | Cria uma URL de blob exclusiva representando o conteudo fornecido. |
| `revokeBlobUrl` | `(url: string) => void` | Libera uma URL de blob existente criada no navegador. |
