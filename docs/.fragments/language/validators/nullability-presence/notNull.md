```tyrus
interface Example {
    @notNull()
    nickName?: string;
}

function main(): void {
    const valid: Example = { nickName: "Ada" };
    print(valid.nickName ?? ""); // Ada

    const invalid: Example = {};
}
```

The omitted field stops the program when the object is built:

```text
uncaught exception: ValidationError: `@notNull()` failed for `nickName`: value must not be null
```
