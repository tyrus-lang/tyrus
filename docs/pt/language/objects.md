---
title: Objetos e Interfaces
description: Interfaces, type aliases, campos opcionais e readonly, updates de objeto, unions e type utilities.
---

# Objetos e Interfaces

tyrus usa sintaxe de objeto no estilo TypeScript, mas interfaces nomeadas e aliases de objeto fazem lowering para layouts de struct nativos.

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

`readonly` impede reatribuição do campo. Campos opcionais leem como `T?` e devem ser tratados com narrowing ou `??`. Literais de objeto são checados para campos ausentes, extras e com tipo incorreto. Object spread cria updates imutáveis com o mesmo layout de interface do objeto de origem.

## Atribuição de campo

Um campo pode ser atribuído no lugar com `object.field = value`, incluindo as formas compostas como `+=`, através de receptores aninhados e em elementos indexados.

```tyrus
interface Point {
    x: i64;
    y: i64;
}

let point: Point = { x: 1, y: 2 };
point.x = 10;
point.y += 5;
```

A atribuição no lugar exige um binding mutável: um binding `const` é profundamente imutável, e um campo `readonly` ou um valor de um tipo `readonly` rejeita a escrita. A atribuição no lugar hoje funciona para campos de número, booleano e char; para trocar um campo `string`, um array ou um objeto aninhado, construa um novo valor com object spread.

## Herança de Interface

Uma interface pode `extend` uma ou mais outras interfaces para herdar seus campos. A interface filha exige todos os campos herdados mais os próprios, então um valor do tipo filho precisa fornecer todos eles. A herança só faz merge de campos — ela não torna a filha atribuível à pai (veja o layout nominal abaixo).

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

Diferente de TypeScript, tyrus não trata todo formato de objeto compatível como intercambiável. Interfaces são tipos produto nativos nomeados, então passar um `CompleteUser` onde `SummaryUser` é esperado exige um objeto de conversão explícito.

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

Para guardar valores de várias formas numa mesma coleção, use uma tagged union com um campo discriminante literal e `match` em vez de uma interface base compartilhada — ela preserva os campos de cada variante e mantém a exaustividade:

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

Para formatos de objeto, `type` e `interface` são equivalentes no layout nativo. Um alias `type` também pode nomear unions, tuplas, tipos de função e utility types.

## Type Utilities

tyrus fornece utilities em tempo de compilação como `keyof`, `Partial<T>`, `Required<T>`, `Readonly<T>`, `Pick<T, K>`, `Omit<T, K>`, `Record<K, T>`, conditional types, `infer`, `ReturnType<T>`, `Parameters<T>`, `Exclude<T, U>` e `Extract<T, U>`.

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

Type utilities se compõem para criar tipos precisos a partir de definições existentes:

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

Tagged unions fazem narrowing por checagens de discriminante literal. O compilador rastreia branches positivos e negativos para que cada branch exponha os campos disponíveis no conjunto de variantes narrow.

Unions também funcionam com enums para payloads de eventos tipados:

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
