```tyrus
interface Mutable {
    name: string;
}

type Immutable = Readonly<Mutable>;
const obj: Immutable = { name: "tyrus" };
```

```tyrus
interface Mutable {
    name: string;
}

type Immutable = Readonly<Mutable>;
const obj: Immutable = { name: "tyrus" };
obj.name = "new"; // [!code error]
```

```text
error[E0502]: cannot assign to readonly field
  --> src/main.tyr:5:1
   |
 5 | obj.name = "new";
   | ^^^^^^^^^^^^^^^^ field `name` is readonly
   |
help: create a new object with a spread update instead
```
