---
title: Clipboard
description: Read and write the clipboard and listen to copy and paste in tyrus:web.
---

# Clipboard

These functions read and write the system clipboard. Each operation that can fail returns a `Result` with a `WebError`.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `clipboardWriteText` | `(text: string) => Promise<Result<void, WebError>>` | Writes text asynchronously to the system clipboard and returns structured browser errors. |
| `clipboardReadText` | `() => Promise<Result<string, WebError>>` | Reads text asynchronously from the system clipboard and returns structured browser errors. |
| `copyToClipboard` | `(text: string) => Promise<Result<boolean, WebError>>` | Writes string data to the system clipboard via Async Clipboard API and returns a structured success or failure. |
| `readFromClipboard` | `() => Promise<Result<string, WebError>>` | Reads plain text from the system clipboard via Async Clipboard API and returns a structured success or failure. |
| `copyElementText` | `(selector: string) => Promise<Result<boolean, WebError>>` | Reads element text content and writes it directly to system clipboard; selector, support, security, permission, and browser failures are returned as `WebError`. |
| `clipboardWriteBlob` | `(blobData: string, mimeType: string) => Promise<Result<boolean, WebError>>` | Writes rich media or image blobs directly to the system clipboard via Async Clipboard API; unsupported browsers and write failures are returned as `WebError`. |
| `createClipboardListener` | `(onPaste: (text: string) => void) => () => void` | Listens for global paste events and extracts clipboard text content with cleanup teardown. |

`clipboardWriteText`, `clipboardReadText`, `copyToClipboard`, `readFromClipboard`, `copyElementText` and `clipboardWriteBlob` return `Ok(value)` on success and `Err(WebError)` on failure. Error codes distinguish an insecure context (`ERR_WEB_CLIPBOARD_SECURE_CONTEXT`), unsupported read or write (`ERR_WEB_CLIPBOARD_READ_UNSUPPORTED`, `ERR_WEB_CLIPBOARD_WRITE_UNSUPPORTED`, `ERR_WEB_CLIPBOARD_RICH_WRITE_UNSUPPORTED`), invalid or missing selector (`ERR_WEB_CLIPBOARD_INVALID_SELECTOR`, `ERR_WEB_CLIPBOARD_ELEMENT_NOT_FOUND`), denied permission (`ERR_WEB_CLIPBOARD_PERMISSION_DENIED`), cancellation (`ERR_WEB_CLIPBOARD_ABORTED`) and other read or write failures. Call clipboard operations directly from a user gesture such as a click because browsers may require transient activation. The APIs require a secure context, normally HTTPS or localhost.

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
