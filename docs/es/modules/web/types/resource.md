---
title: Tipo Resource
description: Datos reactivos asíncronos con estado de carga y error.
---

# Resource

`Resource<T>` representa un recurso reactivo asíncrono gestionado por `resource()`. Su descriptor invocable expone las propiedades reactivas `loading`, `error` y `status`; `status` puede ser `"pending"`, `"success"` o `"error"` según se resuelva la Promise. Una `Promise<Result<T, E>>` resuelta tiene estado `"success"` incluso cuando su valor es `Err`; inspecciona ese `Result` por separado. Durante una nueva carga, los datos anteriores siguen disponibles mientras el estado es `"pending"`; tras un rechazo, permanecen disponibles con estado `"error"` y el último error. Su fetcher recibe un valor opaco `unknown` que puede pasarse como señal de cancelación. El valor opcional `initial` está disponible mientras la primera solicitud está pendiente y sigue disponible si se rechaza. `refetch` cancela la solicitud anterior cuando es posible. Al llamar a `mutate(value)`, se cancela la solicitud activa, se almacena `value`, se borra el error, `loading` pasa a `false` y `status` a `"success"`; se ignoran los resultados de la solicitud cancelada. Después de descartar el ámbito propietario, `mutate` no hace nada.

| Miembro | Tipo | Descripción |
|---------|------|-------------|
| `()` | `() => T` | Lee reactivamente el valor más reciente del recurso. |
| `loading` | `boolean` | Indica si la solicitud actual está pendiente. |
| `error` | `unknown?` | El error de la solicitud rechazada más reciente, si existe. |
| `status` | `string` | `"pending"`, `"success"` o `"error"` para la solicitud actual. |
| `refetch` | `() => void` | Inicia una solicitud nueva y cancela la anterior cuando es posible. |
| `mutate` | `(value: T) => void` | Confirma un valor local como dato correcto y cancela la solicitud activa cuando es posible. |

Las solicitudes simultáneas siguen la semántica de prevalencia de la solicitud más reciente, y se ignoran los resultados que se completan después de descartar el ámbito reactivo propietario. Al descartar el owner se envía una señal de cancelación cuando `AbortController` está disponible; un fetcher o una operación de red que ignore la señal puede continuar, pero su resultado no puede actualizar el recurso descartado.



<!-- @include: ../../../../.fragments/modules/web/types/resource.md -->
