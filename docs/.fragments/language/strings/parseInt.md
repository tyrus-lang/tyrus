```tyrus
const count: i64? = parseInt("42 items");     // 42
const port: i32? = parseInt("8080");          // 8080
const overflow: i64? = parseInt("9999999999"); // value
const negative: u32? = parseInt("-5");        // empty — negative does not fit u32
```
