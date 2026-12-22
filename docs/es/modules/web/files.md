---
title: Archivos y Descargas
description: Lea archivos elegidos por el visitante, acepte archivos soltados en la página e inicie descargas en tyrus:web.
---

# Archivos y Descargas

Estas funciones leen archivos que el visitante elige o suelta en la página y devuelven datos al visitante como descarga.

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `readFileAsText` | `(file: WebFile) => Promise<Result<string, WebError>>` | Lee un archivo como texto. Falla con `ERR_WEB_FILE_READ_FAILED` o `ERR_WEB_FILE_READ_UNSUPPORTED`. |
| `readFileAsDataUrl` | `(file: WebFile) => Promise<Result<string, WebError>>` | Lee cualquier archivo, como una imagen, como una URL `data:` que `src` acepta. Falla con `ERR_WEB_FILE_READ_FAILED` o `ERR_WEB_FILE_READ_UNSUPPORTED`. |
| `createFileDropZone` | `(selector: string, onFiles: (manifestJson: string) => void) => () => void` | Zona para soltar archivos extrayendo nombres, tamanos y tipos MIME. |
| `createFileDropReader` | `(selector: string, onRead: (fileName: string, content: string) => void) => () => void` | Gestiona arrastrar y soltar archivos leyendo archivos de texto arrastrados de forma asincrona. |
| `downloadFile` | `(filename: string, content: string, mimeType: string) => void` | Inicia una descarga virtual de contenido generado en el cliente. |
| `downloadBlob` | `(content: string, filename: string, mimeType?: string) => void` | Activa la descarga de archivos en el navegador a partir de texto. |
| `createBlobUrl` | `(content: string, mimeType?: string) => string` | Crea una URL de blob exclusiva representando el contenido indicado. |
| `revokeBlobUrl` | `(url: string) => void` | Libera una URL de blob existente creada en el navegador. |
