```tyrus
interface ApiPayload {
    id: i32;
    name: string;
    validate: () => boolean;
}

type Data = DataOnly<ApiPayload>;
const bad: Data = { id: 1, name: "Ada", validate: () => true }; // [!code error]
```

```text
error[E0401]: object literal contains unknown field `validate`
  --> src/main.tyr:7:35
   |
 7 | const bad: Data = { id: 1, name: "Ada", validate: () => true };
   |                                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^ field `validate` is a function and was excluded by `DataOnly`
   |
help: remove `validate` from the object literal
```
