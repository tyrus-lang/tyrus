---
title: Objects and Interfaces
description: Interfaces, type aliases, optional and readonly fields, object updates, unions, and type utilities.
---

# Objects and Interfaces

tyrus uses TypeScript-style object syntax, but named interfaces and object aliases lower to native struct layouts.

## Interfaces

```tyrus
interface User {
    readonly id: i32;
    name: string;
    nickname?: string;
    active: boolean;
}

const user: User = {
    id: 1,
    name: "Ada",
    active: true,
};

const renamed: User = {
    ...user,
    name: "Grace",
};
```

`readonly` prevents field reassignment. Optional fields read as `T?` and must be handled with narrowing or `??`. Object literals are checked for missing, extra and incorrectly typed fields. Object spread creates immutable updates with the same interface layout as the source object.

## Field assignment

A field can be assigned in place with `object.field = value`, including compound forms such as `+=`, through nested receivers, and on indexed elements.

```tyrus
interface Point {
    x: i64;
    y: i64;
}

let point: Point = { x: 1, y: 2 };
point.x = 10;
point.y += 5;
```

In-place assignment requires a mutable binding: a `const` binding is deeply immutable, and a `readonly` field or a value of a `readonly` type rejects the write. In-place assignment currently works for number, boolean and char fields; to change a `string`, an array or a nested object field, build a new value with object spread.

## Interface Inheritance

An interface can `extend` one or more other interfaces to inherit their fields. The child interface requires every inherited field plus its own, so a value of the child type must provide all of them. Inheritance only merges fields — it does not make the child assignable to the parent (see the nominal layout below).

```tyrus
interface Age {
    age: u32;
}

interface Person extends Age {
    name: string;
}

// `Person` requires both the inherited `age` and its own `name`.
const person: Person = { age: 30, name: "Ada" };

// An interface that extends another and adds nothing has just the inherited
// fields.
interface JustAge extends Age {}
const onlyAge: JustAge = { age: 25 };
```

## Nominal Native Layout

Unlike TypeScript, tyrus does not treat every matching object shape as interchangeable. Interfaces are native named product types, so passing a `CompleteUser` where `SummaryUser` is expected requires an explicit conversion object.

```tyrus
interface SummaryUser {
    id: i32;
}

interface CompleteUser {
    id: i32;
    name: string;
}

const complete: CompleteUser = { id: 99, name: "TitenQ" };
const summary: SummaryUser = { id: complete.id };
```

To hold values of several shapes in one collection, use a tagged union with a literal discriminant field and `match` instead of a shared base interface — it keeps every variant's fields and stays exhaustive:

```tyrus
type User =
    | { kind: "admin"; name: string; permissions: string }
    | { kind: "guest"; name: string; expiresAt: i64 };

const nameOf = (user: User): string => {
    match (user) {
        when ({ kind: "admin", name }) => { return name; }
        when ({ kind: "guest", name }) => { return name; }
    }
    return "";
};

const users: User[] = [
    { kind: "admin", name: "Ada", permissions: "root" },
    { kind: "guest", name: "Bob", expiresAt: 999 },
];
```

## Type Aliases

```tyrus
type Point = {
    x: i32;
    y: i32;
};
```

For object shapes, `type` and `interface` are equivalent in native layout. A `type` alias can also name unions, tuples, function types and utility types.

## Type Utilities

tyrus provides compile-time utilities such as `keyof`, `Partial<T>`, `Required<T>`, `Readonly<T>`, `Pick<T, K>`, `Omit<T, K>`, `Record<K, T>`, conditional types, `infer`, `ReturnType<T>`, `Parameters<T>`, `Exclude<T, U>` and `Extract<T, U>`.

```tyrus
interface Account {
    id: i32;
    email: string;
    active: boolean;
}

type AccountKey = keyof Account;
type AccountPatch = Partial<Account>;
type PublicAccount = Omit<Account, "active">;
type Handler = (i32) => string;
type HandlerResult = ReturnType<Handler>;
```

Type utilities compose to create precise types from existing definitions:

```tyrus
interface User {
    id: i32;
    name: string;
    email: string;
    role: "admin" | "user" | "guest";
}

// Pick only the fields you need for an API response
type UserSummary = Pick<User, "id" | "name">;

// Make all fields optional for updates
type UserUpdate = Partial<User>;

// Extract only the string fields
type StringFields = Extract<User[keyof User], string>;

// Create a record of handlers for each role
type RoleHandlers = Record<User["role"], () => void>;
```

## Union Types

```tyrus
type Shape =
    | { kind: "circle"; radius: f64 }
    | { kind: "square"; size: f64 }
    | { kind: "rect"; width: f64; height: f64 };

const printShape = (shape: Shape): void => {
    if (shape.kind === "circle") {
        console.log(shape.radius); // radius value
    } else if (shape.kind === "square") {
        console.log(shape.size); // size value
    } else {
        console.log(shape.width); // width value
        console.log(shape.height); // height value
    }
};
```

Tagged unions narrow through literal discriminant checks. The compiler tracks positive and negative branches so each branch exposes the fields available for the narrowed variant set.

Unions also work with enums for type-safe event payloads:

```tyrus
enum EventKind {
    Click,
    KeyPress,
    Submit,
}

type Event =
    | { kind: EventKind.Click; x: i32; y: i32 }
    | { kind: EventKind.KeyPress; key: string }
    | { kind: EventKind.Submit; formId: string };

const handleEvent = (event: Event): void => {
    match (event) {
        when ({ kind: EventKind.Click, x, y }) => {
            console.log(`Click at (${x}, ${y})`); // "Click at (10, 20)"
        }
        when ({ kind: EventKind.KeyPress, key }) => {
            console.log(`Key: ${key}`); // "Key: enter"
        }
        when ({ kind: EventKind.Submit, formId }) => {
            console.log(`Submit: ${formId}`); // "Submit: login"
        }
    }
};
```
