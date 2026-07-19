---
title: Operadores e Expressões
description: Numéricos, lógicos, bitwise, ternário, pipeline, typeof, type assertions, spread, conversão, parsing e process exit.
---

# Operadores e Expressões

tyrus mantém operadores familiares quando a semântica pode ser checada estaticamente e baixada para código nativo.

## Grupos de Operadores

| Categoria | Operadores |
| --- | --- |
| Aritméticos | `+` `-` `*` `/` `%` `**` |
| Unários | `-` `+` `++` `--` `!` `~` |
| Bitwise | `&` `|` `^` `~` `<<` `>>` `>>>` |
| Comparação | `>` `<` `>=` `<=` `===` `!==` |
| Lógicos | `&&` `||` |
| Ternário | `? :` |
| Atribuição | `=` `+=` `-=` `*=` `/=` `%=` `**=` `&=` `|=` `^=` `<<=` `>>=` `>>>=` `&&=` `||=` `??=` |
| Null safety | `??` `?.` |
| Borrow | `&` `&mut` |

## Pipeline

```tyrus
const double = (n: i64): i64 => n * 2;
const increment = (n: i64): i64 => n + 1;
const clamp = (n: i64, max: i64): i64 => (n > max ? max : n);

const value: i64 = 5
    |> double
    |> clamp(%, 50)
    |> increment;
```

Sem `%`, o valor à esquerda é inserido como primeiro argumento da chamada à direita. Com `%`, o valor à esquerda é inserido exatamente na posição do topic. O operador é açúcar em tempo de compilação e não cria objeto de pipeline em runtime.

Cadeias de pipeline se compõem com closures e métodos funcionais, fazendo transformações de dados serem lidas de cima para baixo:

```tyrus
const sanitize = (input: string): string => input.trim().toLowerCase();
const slugify = (text: string): string => text.replace(" ", "-");
const validate = (slug: string): string => (slug.length > 0 ? slug : "untitled");

const title: string = "  Hello World  ";
const slug: string = title |> sanitize |> slugify |> validate;

console.log(slug); // "hello-world"
```

O token de topic `%` é útil quando uma função precisa do valor pipeado em uma posição diferente do primeiro argumento:

```tyrus
const log = (label: string, value: i64): void => {
    console.log(`${label}: ${value}`);
};

const result: void = 42 |> log("answer", %);
```

## Ternário

```tyrus
const label: string = score >= 90 ? "A" : "B";
```

A condição ternária deve ser `boolean` e os dois branches devem ter o mesmo tipo.

## typeof

O operador `typeof` retorna uma `string` descrevendo o tipo nativo tyrus de um valor em runtime. Tipos numéricos preservam seus nomes nativos em vez de colapsarem para `"number"` como em JavaScript.

```tyrus
const t1: string = typeof 42;        // "i64"
const t2: string = typeof "hello";   // "string"
const t3: string = typeof true;      // "boolean"
const t4: string = typeof [1, 2];    // "i64[]"
const t5: string = typeof 3.14;      // "f64"
```

`typeof` também pode ser usado como type query.

```tyrus
const count: i32 = 42;
type CountType = typeof count;
const other: CountType = 7;
```

Comparações com `typeof` fazem narrowing de valores union no fluxo de controle.

```tyrus
function print(value: string | i32): void {
    if (typeof value === "string") {
        console.log(value.length); // string length
    } else if (typeof value === "i32") {
        console.log(value + 1); // value + 1
    }
}
```

Isto também funciona com enums — `typeof` retorna a representação subjacente:

```tyrus
enum Status: string {
    Active = "active",
    Inactive = "inactive",
}

const current: Status = Status.Active;
const kind: string = typeof current; // "string" — the enum's backing type
```

## Type Assertions

```tyrus
const value: i32 = 42;
const converted: f64 = value as f64;
const narrowed: u32 = 4294967295 as u32;
```

Uma assertion numérica preserva o valor ou aborta; ela nunca wrappa. As checagens rodam em todos os perfis, então uma execução em debug prevê o que o binário publicado faz. Assertions non-primitive são casts de identidade e devem ser usadas com cuidado.

## Conversão e Parsing

```tyrus
const label: string = (42).toString();
const flag: string = String(true);
const parsedCount: i64? = parseInt("42 items");
const ratio: f64? = parseFloat("3.5e2!");
const strict: f64? = Number("2.5abc");
```

Parsing retorna valores opcionais em vez de `NaN`, preservando null safety.

A anotação escolhe a largura do parse, espelhando o `str::parse::<T>()` do Rust. `parseInt` estreita para qualquer tipo inteiro e `parseFloat`/`Number` para `f32` ou `f64`; sem anotação, permanecem `i64?` e `f64?`. Um texto cujo valor não cabe no tipo alvo simplesmente não parseia como aquele tipo, então o resultado é ausência em vez de um valor truncado.

```tyrus
const port: i32? = parseInt("8080");
const overflowed: i32? = parseInt("9999999999");
const count: u32? = parseInt("-5");
const single: f32? = parseFloat("3.5");
```

Um `as T` simples preserva o valor ou aborta; ele nunca dá a volta. O que cabe depende dos limites dos dois tipos, e não da largura deles, então um `u32` guarda um valor acima de `i32::MAX` enquanto um número negativo nunca cabe num `u32`, nem mesmo num da mesma largura.

`as T?` é um cast falível e segue a mesma regra, exceto que um valor fora do intervalo de `T` vira ausência em vez de abortar, e é assim que um programa se recupera disso. Um cast de float para inteiro trunca em direção ao zero, e `NaN` produz ausência.

```tyrus
const wide: i64 = 9999999999;
const narrowed = wide as i32?;                  // empty — does not fit an i32
const fits = 7 as i32?;                         // 7
const truncated = parseFloat("2.9") as i32?;    // 2
const unbounded = parseFloat("1e30") as i32?;   // empty
```

O `as` converte entre números; ele nunca reinterpreta um valor como um tipo sem relação. Um enum é lido de volta como o primitivo que o representa, mas nada além disso atravessa: uma string não é um número, e uma interface não é outra nem quando os campos coincidem. Um valor do tipo alvo precisa ser *construído*, e afirmá-lo no lugar disso é um erro.

```tyrus
interface Loose {
    age: i32;
}

interface User {
    @min(18)
    age: i32;
}

const loose: Loose = { age: 1 };
const user: User = loose as User;   // [!code error]
```

```text
error[E0001]: validation failed for `age`
  --> src/main.tyr:10:32
   |
 6 |     @min(18)
   |           - minimum value is 18
 7 |     age: i32;
   |           --- field declared here
10 | const user: User = loose as User;
   |                                ^^^^ cannot assert `Loose` as `User`: field `age` value `1` fails `@min(18)`
   |
help: build the `User` through a validated constructor
```

Isto importa sobretudo onde o tipo carrega validators. Um `User` tem a garantia de satisfazer `@min(18)`, e é essa garantia que permite ao resto do programa dispensar a checagem. Uma conversão que produzisse um `User` sem rodar os validators dele tornaria a garantia uma mentira, então ela é rejeitada: construa o `User` — e trate o `ValidationError` que ele pode lançar.

## Spread e Rest

O operador spread expande arrays e objetos em elementos ou campos individuais:

```tyrus
const first: i32[] = [1, 2, 3];
const second: i32[] = [4, 5, 6];
const merged: i32[] = [...first, ...second];

interface Config {
    host: string;
    port: i32;
}

const base: Config = { host: "localhost", port: 8080 };
const overrides: Partial<Config> = { port: 3000 };
const merged_config: Config = { ...base, ...overrides };
```

Parâmetros rest coletam argumentos finais em um array:

```tyrus
const log = (level: string, ...messages: string[]): void => {
    for (const msg of messages) {
        console.log(`[${level}] ${msg}`); // "[info] server started", "[info] listening on port 3000"
    }
};

log("info", "server started", "listening on port 3000");
```
