---
title: Estado y validación de formularios
description: Gestiona valores reactivos, errores, campos tocados y estado de envío en tyrus:web.
---

# Estado y validación de formularios

`createForm` proporciona estado reactivo para valores, errores, campos tocados, validez, cambios y estado de envío. Devuelve un controlador invocable con acciones explícitas.

## Crear un formulario

Pasa los valores iniciales como una cadena JSON. Las actualizaciones son objetos JSON; se ignoran los payloads no válidos. El controlador usa registros sin prototipo e ignora las claves `__proto__`, `prototype` y `constructor`.

```tyrus
import { createForm } from "tyrus:web";

const form = createForm("{\"email\":\"\",\"age\":0}");
form("setValue", "{\"email\":\"ada@example.com\"}");
form("setTouched", "email");
const email: string = form("getValue", "email");
const dirty: boolean = form("isDirty") === "true";
```

## Acciones

| Acción | Payload | Resultado o efecto |
|--------|---------|--------------------|
| `getValue` | Nombre del campo | Devuelve el valor como texto o una cadena vacía si falta. |
| `setValue` | Objeto JSON | Combina campos propios con los valores actuales. |
| `getValues` | Ninguno | Devuelve los valores actuales como JSON. |
| `getError` | Nombre del campo | Devuelve el error del campo o una cadena vacía. |
| `setError` | Objeto JSON | Combina errores de campo con los errores actuales. |
| `clearErrors` | Ninguno | Borra todos los errores de campo. |
| `getTouched` | Nombre del campo | Devuelve `"true"` o `"false"`. |
| `setTouched` | Nombre del campo | Marca un campo como tocado. |
| `touchAll` | Ninguno | Marca como tocados todos los campos con valor actual. |
| `isValid` | Ninguno | Devuelve `"true"` cuando ningún campo tiene un error no vacío. |
| `isDirty` | Ninguno | Devuelve `"true"` cuando los valores difieren de los iniciales. |
| `setSubmitting` | `"true"` o `"false"` | Actualiza el estado de envío. |
| `isSubmitting` | Ninguno | Devuelve el estado de envío como `"true"` o `"false"`. |
| `reset` | Ninguno | Restaura los valores iniciales y borra errores, campos tocados y estado de envío. |

Todas las acciones devuelven una cadena para mantener estable el tipo invocable del controlador. Las acciones de lectura rastrean los signals subyacentes al usarse en JSX, effects y computed.

## Validación de campos

`createFieldValidator` ofrece `required`, `email`, `minLength`, `maxLength`, `min`, `max` y `regex`. Las reglas numéricas rechazan valores no numéricos y parámetros no válidos. Cero es un límite válido para las cuatro reglas numéricas. Un patrón de expresión regular no válido no produce un error de validación.

```tyrus
import { createFieldValidator, createForm } from "tyrus:web";

const form = createForm("{\"email\":\"\",\"age\":\"\"}");
const validateEmail = createFieldValidator("email");
const validateAge = createFieldValidator("min", "18");
const emailError: string = validateEmail(form("getValue", "email"));
const ageError: string = validateAge(form("getValue", "age"));
form("setError", "{\"email\":\"Invalid email address\"}");
```

## Datos de formulario del navegador

`getFormData(selector)` devuelve JSON para el formulario coincidente. Los nombres de controles repetidos se convierten en arrays. Los controles de archivo se convierten en objetos con metadatos `name`, `type`, `size` y `lastModified`; no se incluyen los bytes del archivo. `serializeForm(selector)` devuelve datos codificados para URL y conserva los campos repetidos.

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `createForm` | `(initialValuesJson: string) => (action: string, payload?: string) => string` | Controlador reactivo con valores seguros, errores, campos tocados, validez, reinicio y estado de envío. |
| `createFieldValidator` | `(ruleName: string, param?: string) => (val: string) => string` | Regla de validacion componible que devuelve mensaje de error o cadena vacia. |
| `resetForm` | `(selector: string) => void` | Restablece los campos del formulario que coincide con el selector. |
| `getFormData` | `(selector: string) => string` | Devuelve las entradas como JSON, conserva los nombres repetidos como arrays y los archivos como objetos de metadatos. |
| `serializeForm` | `(selector: string) => string` | Serializa campos en una cadena de consulta y conserva los nombres repetidos. |
