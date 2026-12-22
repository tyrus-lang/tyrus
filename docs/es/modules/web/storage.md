---
title: Almacenamiento
description: Guarde datos en local storage, session storage, cookies, IndexedDB y la Cache API en tyrus:web.
---

# Almacenamiento

Estas funciones guardan datos en el navegador entre renderizados y visitas. Las lecturas devuelven ausencia cuando la entrada no existe o el almacenamiento no está disponible.

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `getStorageItem` | `(key: string) => string?` | Lee una entrada de `localStorage` del navegador; devuelve ausencia cuando el acceso no está disponible o se deniega. |
| `setStorageItem` | `(key: string, value: string) => void` | Escribe una entrada en `localStorage` del navegador. |
| `removeStorageItem` | `(key: string) => void` | Elimina una entrada de `localStorage` del navegador. |
| `clearStorage` | `() => void` | Limpia todas las entradas de `localStorage` del navegador. |
| `getSessionItem` | `(key: string) => string?` | Lee una entrada de `sessionStorage` del navegador. |
| `setSessionItem` | `(key: string, value: string) => void` | Escribe una entrada en `sessionStorage` del navegador. |
| `removeSessionItem` | `(key: string) => void` | Elimina una entrada de `sessionStorage` del navegador. |
| `clearSession` | `() => void` | Limpia todas las entradas de `sessionStorage` del navegador. |
| `getCookie` | `(name: string) => string?` | Lee nombres y valores de cookie codificados por porcentaje desde `document.cookie`; los escapes de valor malformados devuelven ausencia. |
| `setCookie` | `(name: string, value: string) => void` | Escribe una cookie en `document.cookie`. |
| `removeCookie` | `(name: string) => void` | Elimina una cookie fijando su caducidad en el pasado. |
| `createCookieStore` | `(cookieName: string) => (action: string, value?: string, maxAgeSecs?: i32) => string` | Proporciona un descriptor de cookie con nombres y valores codificados por porcentaje; `has` devuelve la cadena `true` o `false`, y los valores almacenados malformados devuelven una cadena vacía. |
| `createLocalStorageStore` | `(key: string, initialValue: string) => (action: string, val?: string) => string` | Crea descriptor de acceso reactivo a local storage con acciones get, set, delete y clear. |
| `createSessionStorageStore` | `(key: string, initialValue: string) => (action: string, val?: string) => string` | Crea descriptor de acceso reactivo a session storage con acciones get, set, delete y clear. |
| `idbSet` | `(key: string, value: string) => Promise<Result<boolean, WebError>>` | Almacena un par de cadenas en el almacén compartido `tyrus_storage_db/keyval` y devuelve errores estructurados si falla. |
| `idbGet` | `(key: string) => Promise<Result<string, WebError>>` | Recupera un valor del almacén compartido `tyrus_storage_db/keyval`; una clave ausente se resuelve como una cadena vacía. |
| `idbDelete` | `(key: string) => Promise<Result<boolean, WebError>>` | Elimina una entrada del almacén compartido `tyrus_storage_db/keyval` y devuelve errores estructurados si falla. |
| `idbClear` | `() => Promise<Result<boolean, WebError>>` | Limpia el almacén compartido `tyrus_storage_db/keyval` y devuelve errores estructurados si falla. |
| `idbGetAllKeys` | `() => Promise<Result<string[], WebError>>` | Recupera todas las claves del almacén compartido `tyrus_storage_db/keyval` o devuelve un error estructurado. |
| `idbCount` | `() => Promise<Result<i32, WebError>>` | Cuenta los registros del almacén compartido `tyrus_storage_db/keyval` o devuelve un error estructurado. |
| `createIndexedDbClient` | `(dbName: string, storeName: string) => (action: string, key?: string, value?: string) => Promise<Result<string, WebError>>` | Cliente clave-valor asíncrono de IndexedDB; las lecturas y mutaciones correctas devuelven `Ok`, incluido `Ok("")` cuando no hay valor, mientras que la configuración o acción inválida y los fallos del navegador devuelven un `Err` estructurado; crea una tienda ausente al actualizar la versión de la base de datos, cierra cada conexión de transacción y reintenta los conflictos de versión causados por actualizaciones simultáneas. |
| `cachePut` | `(cacheName: string, url: string, content: string) => Promise<Result<boolean, WebError>>` | Guarda texto en Cache Storage y devuelve errores estructurados de compatibilidad, seguridad y escritura. |
| `cacheMatch` | `(cacheName: string, url: string) => Promise<Result<string, WebError>>` | Lee texto de Cache Storage; una entrada ausente se resuelve como cadena vacía y los fallos del navegador se estructuran. |
| `cacheDelete` | `(cacheName: string, url: string) => Promise<Result<boolean, WebError>>` | Elimina una entrada de Cache Storage; una entrada ausente se resuelve como `false` y los fallos del navegador se estructuran. |
| `getStorageEstimate` | `() => Promise<Result<StorageEstimate, WebError>>` | Consulta cuota y uso mediante StorageManager e informa APIs no compatibles, contextos inseguros y fallos de operación mediante `WebError`. |
| `isStoragePersisted` | `() => Promise<Result<boolean, WebError>>` | Verifica si el almacenamiento persistente fue concedido al sitio. |
| `requestStoragePersistence` | `() => Promise<Result<boolean, WebError>>` | Solicita persistencia permanente de datos frente a desalojo automatico. |
| `isIndexedDbSupported` | `() => boolean` | Comprueba si el sistema de base de datos del cliente IndexedDB esta disponible. |
| `isLocalStorageSupported` | `() => boolean` | Comprueba si el localStorage persistente es accesible sin restricciones de seguridad. |
| `isSessionStorageSupported` | `() => boolean` | Comprueba si el sessionStorage vinculado a la pestana es accesible. |
