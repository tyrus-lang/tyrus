---
title: Objetos e Interfaces
description: Interfaces, type aliases, campos opcionales y readonly, updates de objeto, unions y type utilities.
---

# Objetos e Interfaces

tyrus usa sintaxis de objeto estilo TypeScript, pero interfaces nombradas y aliases de objeto hacen lowering a layouts de struct nativos.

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

`readonly` impide reasignar el campo. Los campos opcionales se leen como `T?` y deben tratarse con narrowing o `??`. Los literales de objeto se comprueban para campos ausentes, extra y con tipo incorrecto. Object spread crea updates inmutables con el mismo layout de interface del objeto fuente.

## Asignación de campo

Un campo puede asignarse en el lugar con `object.field = value`, incluidas las formas compuestas como `+=`, a través de receptores anidados y en elementos indexados.

```tyrus
interface Point {
    x: i64;
    y: i64;
}

let point: Point = { x: 1, y: 2 };
point.x = 10;
point.y += 5;
```

La asignación en el lugar exige un binding mutable: un binding `const` es profundamente inmutable, y un campo `readonly` o un valor de un tipo `readonly` rechaza la escritura. La asignación en el lugar hoy funciona para campos de número, booleano y char; para cambiar un campo `string`, un array o un objeto anidado, construye un nuevo valor con object spread.

## Herencia de Interface

Una interface puede `extend` una o más interfaces para heredar sus campos. La interface hija exige todos los campos heredados más los propios, así que un valor del tipo hijo debe proporcionarlos todos. La herencia solo hace merge de campos — no hace que la hija sea asignable a la padre (ver el layout nominal abajo).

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

## Layout Nativo Nominal

A diferencia de TypeScript, tyrus no trata toda forma de objeto compatible como intercambiable. Las interfaces son tipos producto nativos nombrados, así que pasar un `CompleteUser` donde se espera `SummaryUser` exige un objeto de conversión explícito.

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

Para guardar valores de varias formas en una misma colección, usa una tagged union con un campo discriminante literal y `match` en lugar de una interface base compartida — conserva los campos de cada variante y mantiene la exhaustividad:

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

Para formas de objeto, `type` e `interface` son equivalentes en layout nativo. Un alias `type` también puede nombrar unions, tuplas, tipos de función y utility types.

## Type Utilities

tyrus proporciona utilities en tiempo de compilación como `keyof`, `Partial<T>`, `Required<T>`, `Readonly<T>`, `Pick<T, K>`, `Omit<T, K>`, `Record<K, T>`, conditional types, `infer`, `ReturnType<T>`, `Parameters<T>`, `Exclude<T, U>` y `Extract<T, U>`.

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

Los type utilities componen para crear tipos precisos a partir de definiciones existentes:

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

Tagged unions hacen narrowing mediante comprobaciones de discriminante literal. El compilador rastrea branches positivos y negativos para que cada branch exponga los campos disponibles del conjunto de variantes narrowed.

Las unions también funcionan con enums para payloads de eventos tipados:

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
