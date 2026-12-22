---
title: Form State and Validation
description: Manage reactive form values, validation errors, touched fields, and submission state in tyrus:web.
---

# Form State and Validation

`createForm` provides reactive state for field values, errors, touched fields, validity, dirty state, and submission state. It returns a callable controller with explicit actions.

## Create a form

Pass initial values as a JSON string. Updates are JSON objects; malformed payloads are ignored. The controller uses prototype-free records and ignores `__proto__`, `prototype`, and `constructor` keys.

```tyrus
import { createForm } from "tyrus:web";

const form = createForm("{\"email\":\"\",\"age\":0}");
form("setValue", "{\"email\":\"ada@example.com\"}");
form("setTouched", "email");
const email: string = form("getValue", "email");
const dirty: boolean = form("isDirty") === "true";
```

## Actions

| Action | Payload | Result or effect |
|--------|---------|------------------|
| `getValue` | Field name | Returns the value as a string, or an empty string when absent. |
| `setValue` | JSON object | Merges own fields into current values. |
| `getValues` | None | Returns current values as JSON. |
| `getError` | Field name | Returns the field error, or an empty string. |
| `setError` | JSON object | Merges field errors into current errors. |
| `clearErrors` | None | Clears all field errors. |
| `getTouched` | Field name | Returns `"true"` or `"false"`. |
| `setTouched` | Field name | Marks one field as touched. |
| `touchAll` | None | Marks every current value field as touched. |
| `isValid` | None | Returns `"true"` when no field has a non-empty error. |
| `isDirty` | None | Returns `"true"` when current values differ from initial values. |
| `setSubmitting` | `"true"` or `"false"` | Updates submission state. |
| `isSubmitting` | None | Returns submission state as `"true"` or `"false"`. |
| `reset` | None | Restores initial values and clears errors, touched fields, and submission state. |

Every action returns a string to keep the controller callable type stable. Read actions track their underlying signals inside JSX, effects, and computed values.

## Field validation

`createFieldValidator` supports `required`, `email`, `minLength`, `maxLength`, `min`, `max`, and `regex`. Numeric rules reject non-numeric field values and invalid rule parameters. Zero is a valid bound for all four numeric rules. An invalid regular-expression pattern produces no validation error.

```tyrus
import { createFieldValidator, createForm } from "tyrus:web";

const form = createForm("{\"email\":\"\",\"age\":\"\"}");
const validateEmail = createFieldValidator("email");
const validateAge = createFieldValidator("min", "18");
const emailError: string = validateEmail(form("getValue", "email"));
const ageError: string = validateAge(form("getValue", "age"));
form("setError", "{\"email\":\"Invalid email address\"}");
```

## Browser form data

`getFormData(selector)` returns JSON for a matching form. Repeated control names become arrays. File controls become metadata objects with `name`, `type`, `size`, and `lastModified`; file bytes are not included. `serializeForm(selector)` returns URL-encoded data and preserves repeated fields.

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `createForm` | `(initialValuesJson: string) => (action: string, payload?: string) => string` | Reactive form controller with safe values, errors, touched state, validation status, reset, and submission tracking. |
| `createFieldValidator` | `(ruleName: string, param?: string) => (val: string) => string` | Composable client validation rule returning an error message or empty string. |
| `resetForm` | `(selector: string) => void` | Resets form elements matched by the selector. |
| `getFormData` | `(selector: string) => string` | Returns form entries as JSON, preserving repeated names as arrays and files as metadata objects. |
| `serializeForm` | `(selector: string) => string` | Serializes form fields into a URL-encoded query string and preserves repeated names. |
