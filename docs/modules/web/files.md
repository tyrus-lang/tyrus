---
title: Files and Downloads
description: Read files chosen by the visitor, accept dropped files, and start downloads in tyrus:web.
---

# Files and Downloads

These functions read files the visitor chooses or drops on the page, and hand data back to the visitor as a download.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `readFileAsText` | `(file: WebFile) => Promise<Result<string, WebError>>` | Reads a file as text. Fails with `ERR_WEB_FILE_READ_FAILED` or `ERR_WEB_FILE_READ_UNSUPPORTED`. |
| `readFileAsDataUrl` | `(file: WebFile) => Promise<Result<string, WebError>>` | Reads any file, such as an image, as a `data:` URL that `src` accepts. Fails with `ERR_WEB_FILE_READ_FAILED` or `ERR_WEB_FILE_READ_UNSUPPORTED`. |
| `createFileDropZone` | `(selector: string, onFiles: (manifestJson: string) => void) => () => void` | Drag-and-drop file upload target extracting file names, sizes, and MIME types. |
| `createFileDropReader` | `(selector: string, onRead: (fileName: string, content: string) => void) => () => void` | Handles drag-and-drop file operations reading dropped text files asynchronously. |
| `downloadFile` | `(filename: string, content: string, mimeType: string) => void` | Triggers a virtual browser download for client-generated content. |
| `downloadBlob` | `(content: string, filename: string, mimeType?: string) => void` | Triggers client-side browser file download from string content. |
| `createBlobUrl` | `(content: string, mimeType?: string) => string` | Creates a unique blob URL representing the string content. |
| `revokeBlobUrl` | `(url: string) => void` | Releases an existing blob object URL. |
