---
title: Storage
description: Keep data in local storage, session storage, cookies, IndexedDB, and the Cache API in tyrus:web.
---

# Storage

These functions keep data in the browser between renders and visits. Reads return absence when an entry is missing or the storage is unavailable.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `getStorageItem` | `(key: string) => string?` | Reads an entry from browser `localStorage`; returns absence when access is unavailable or denied. |
| `setStorageItem` | `(key: string, value: string) => void` | Writes an entry to browser `localStorage`. |
| `removeStorageItem` | `(key: string) => void` | Removes an entry from browser `localStorage`. |
| `clearStorage` | `() => void` | Clears all entries from browser `localStorage`. |
| `getSessionItem` | `(key: string) => string?` | Reads an entry from browser `sessionStorage`. |
| `setSessionItem` | `(key: string, value: string) => void` | Writes an entry to browser `sessionStorage`. |
| `removeSessionItem` | `(key: string) => void` | Removes an entry from browser `sessionStorage`. |
| `clearSession` | `() => void` | Clears all entries from browser `sessionStorage`. |
| `getCookie` | `(name: string) => string?` | Reads percent-encoded cookie names and values from `document.cookie`; malformed value escapes return absence. |
| `setCookie` | `(name: string, value: string) => void` | Writes a cookie to `document.cookie`. |
| `removeCookie` | `(name: string) => void` | Deletes a cookie by setting its expiration in the past. |
| `createCookieStore` | `(cookieName: string) => (action: string, value?: string, maxAgeSecs?: i32) => string` | Provides a scoped cookie accessor with percent-encoded names and values; `has` returns the string `true` or `false`, and malformed stored values return an empty string. |
| `createLocalStorageStore` | `(key: string, initialValue: string) => (action: string, val?: string) => string` | Creates reactive local storage accessor with get, set, delete, and clear actions. |
| `createSessionStorageStore` | `(key: string, initialValue: string) => (action: string, val?: string) => string` | Creates reactive session storage accessor with get, set, delete, and clear actions. |
| `idbSet` | `(key: string, value: string) => Promise<Result<boolean, WebError>>` | Stores a string key-value pair in the shared `tyrus_storage_db/keyval` store and returns structured errors on failure. |
| `idbGet` | `(key: string) => Promise<Result<string, WebError>>` | Retrieves a value from the shared `tyrus_storage_db/keyval` store; a missing key resolves to an empty string. |
| `idbDelete` | `(key: string) => Promise<Result<boolean, WebError>>` | Deletes an entry from the shared `tyrus_storage_db/keyval` store and returns structured errors on failure. |
| `idbClear` | `() => Promise<Result<boolean, WebError>>` | Clears the shared `tyrus_storage_db/keyval` store and returns structured errors on failure. |
| `idbGetAllKeys` | `() => Promise<Result<string[], WebError>>` | Retrieves all keys from the shared `tyrus_storage_db/keyval` store or returns a structured error. |
| `idbCount` | `() => Promise<Result<i32, WebError>>` | Counts records in the shared `tyrus_storage_db/keyval` store or returns a structured error. |
| `createIndexedDbClient` | `(dbName: string, storeName: string) => (action: string, key?: string, value?: string) => Promise<Result<string, WebError>>` | Asynchronous IndexedDB key-value client; successful reads and mutations return `Ok`, including `Ok("")` for a cache miss, while invalid configuration or actions and browser failures return a structured `Err`; it creates a missing store by upgrading the database version, closes each transaction connection, and retries version conflicts caused by concurrent upgrades. |
| `cachePut` | `(cacheName: string, url: string, content: string) => Promise<Result<boolean, WebError>>` | Stores text in Cache Storage and returns structured support, security, and write errors. |
| `cacheMatch` | `(cacheName: string, url: string) => Promise<Result<string, WebError>>` | Reads text from Cache Storage; a missing entry resolves to an empty string and browser failures are structured. |
| `cacheDelete` | `(cacheName: string, url: string) => Promise<Result<boolean, WebError>>` | Deletes a Cache Storage entry; a missing entry resolves to `false` and browser failures are structured. |
| `getStorageEstimate` | `() => Promise<Result<StorageEstimate, WebError>>` | Retrieves quota and usage via StorageManager and reports unsupported browsers, insecure contexts, and operation failures as `WebError`. |
| `isStoragePersisted` | `() => Promise<Result<boolean, WebError>>` | Checks whether persistent storage permission has been granted. |
| `requestStoragePersistence` | `() => Promise<Result<boolean, WebError>>` | Requests persistent storage permission to prevent automatic browser eviction. |
| `isIndexedDbSupported` | `() => boolean` | Checks whether the IndexedDB client database system is available. |
| `isLocalStorageSupported` | `() => boolean` | Checks whether persistent localStorage is accessible without security restrictions. |
| `isSessionStorageSupported` | `() => boolean` | Checks whether tab-scoped sessionStorage is accessible. |
