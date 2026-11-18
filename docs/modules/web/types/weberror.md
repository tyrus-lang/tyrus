---
title: Type WebError
description: Stable error code and readable message from web runtime failures.
---

# WebError

`WebError` represents a browser runtime failure, including DOM mounting, signal dispatch, HTTP requests, clipboard operations, and permission queries made through the web APIs.

| Field | Type | Description |
|-------|------|-------------|
| `code` | `string` | Stable error identifier (such as `ERR_WEB_MOUNT_TARGET_NOT_FOUND`). |
| `message` | `string` | Human-readable explanation of the failure. |

The JSON fetch helpers return these errors inside `Result`, not as rejected promises. Stable request codes include `ERR_WEB_FETCH_REQUEST`, `ERR_WEB_FETCH_HTTP`, `ERR_WEB_FETCH_ABORTED`, `ERR_WEB_FETCH_JSON`, `ERR_WEB_POST_REQUEST`, `ERR_WEB_POST_HTTP`, `ERR_WEB_POST_ABORTED`, `ERR_WEB_POST_SERIALIZE`, and `ERR_WEB_POST_JSON`.

Clipboard helpers return errors inside `Result` with stable codes for unsupported capabilities, insecure contexts, denied permissions, cancelled operations, invalid selectors, missing elements, and operation failures.



<!-- @include: ../../../.fragments/modules/web/types/weberror.md -->
