```json
{ "trailing_comma": "es5" }
```

```tyrus
const items = [
    "a",
    "b",
    "c",
];

const config = {
    host: "localhost",
    port: 8080,
};
```

With `"es5"`, trailing commas are added in multi-line arrays and objects.

```json
{ "trailing_comma": "none" }
```

```tyrus
const items = [
    "a",
    "b",
    "c"
];

const config = {
    host: "localhost",
    port: 8080
};
```

With `"none"`, no trailing commas are added.
