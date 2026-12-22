---
title: Portapapeles
description: Lea y escriba en el portapapeles y escuche las acciones de copiar y pegar en tyrus:web.
---

# Portapapeles

Estas funciones leen y escriben en el portapapeles del sistema. Cada operación que puede fallar devuelve un `Result` con un `WebError`.

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `clipboardWriteText` | `(text: string) => Promise<Result<void, WebError>>` | Escribe texto de forma asíncrona en el portapapeles del sistema y devuelve errores estructurados del navegador. |
| `clipboardReadText` | `() => Promise<Result<string, WebError>>` | Lee texto de forma asíncrona desde el portapapeles del sistema y devuelve errores estructurados del navegador. |
| `copyToClipboard` | `(text: string) => Promise<Result<boolean, WebError>>` | Escribe texto en el portapapeles mediante Async Clipboard API y devuelve un éxito o error estructurado. |
| `readFromClipboard` | `() => Promise<Result<string, WebError>>` | Lee texto del portapapeles mediante Async Clipboard API y devuelve un éxito o error estructurado. |
| `copyElementText` | `(selector: string) => Promise<Result<boolean, WebError>>` | Lee el contenido textual del elemento y lo copia al portapapeles; los errores de selector, compatibilidad, seguridad, permisos y navegador se devuelven como `WebError`. |
| `clipboardWriteBlob` | `(blobData: string, mimeType: string) => Promise<Result<boolean, WebError>>` | Escribe contenido multimedia o imagenes directamente en el portapapeles mediante Async Clipboard API; la falta de compatibilidad y los errores de escritura se devuelven como `WebError`. |
| `createClipboardListener` | `(onPaste: (text: string) => void) => () => void` | Escucha eventos globales de pegar y extrae el texto del portapapeles con limpieza. |

`clipboardWriteText`, `clipboardReadText`, `copyToClipboard`, `readFromClipboard`, `copyElementText` y `clipboardWriteBlob` devuelven `Ok(value)` cuando tienen éxito y `Err(WebError)` cuando fallan. Los códigos distinguen un contexto inseguro (`ERR_WEB_CLIPBOARD_SECURE_CONTEXT`), lectura o escritura no compatible (`ERR_WEB_CLIPBOARD_READ_UNSUPPORTED`, `ERR_WEB_CLIPBOARD_WRITE_UNSUPPORTED`, `ERR_WEB_CLIPBOARD_RICH_WRITE_UNSUPPORTED`), selector no válido o sin elemento correspondiente (`ERR_WEB_CLIPBOARD_INVALID_SELECTOR`, `ERR_WEB_CLIPBOARD_ELEMENT_NOT_FOUND`), permiso denegado (`ERR_WEB_CLIPBOARD_PERMISSION_DENIED`), cancelación (`ERR_WEB_CLIPBOARD_ABORTED`) y otros fallos de lectura o escritura. Llama a estas operaciones directamente desde un gesto del usuario, como un clic, porque los navegadores pueden exigir activación transitoria. Las API requieren un contexto seguro, normalmente HTTPS o localhost.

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
