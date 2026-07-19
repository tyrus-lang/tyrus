---
title: Tipos
description: Tipos primitivos, numéricos, opcionais, objeto, array, tupla, union e função em tyrus.
---

# Tipos

tyrus usa anotações de tipo com forma TypeScript e semântica nativa aplicada pelo compilador. Valores geralmente podem ser inferidos a partir dos inicializadores, mas anotações explícitas são recomendadas em fronteiras de API e quando a largura numérica importa.

::: tip Inferência é local e previsível
`const answer = 42;` é inferido a partir do literal. Use `const answer: i64 = 42;` quando a largura faz parte do contrato.
:::

::: warning Um literal de objeto nomeia sua interface
Interfaces são nominais, então um literal declara a interface que constrói em vez de ter uma adivinhada pela forma: `const user: User = { id: 1 };`. Um literal de objeto sem anotação é erro, e o `help:` nomeia toda interface de forma compatível, oferecida no editor como Quick Fix. Adivinhar pela forma faria o significado de um arquivo depender de todas as interfaces do programa.
:::

## Tipos primitivos

| Tipo | Use para | Exemplo |
|------|----------|---------|
| `boolean` | Valores de verdade e condições de branch. | `const enabled: boolean = true;` |
| `i8` | Bytes e valores assinados pequenos, com um byte de largura. | `const delta: i8 = -8;` |
| `i16` | Valores assinados pequenos, com dois bytes de largura. | `const offset: i16 = -1024;` |
| `i32` | Inteiro assinado default para contadores, IDs e a maioria da aritmética. | `const count: i32 = 42;` |
| `i64` | Inteiros assinados grandes, timestamps e identificadores persistidos. | `const micros: i64 = 1720000000000;` |
| `i128` | Cálculos inteiros assinados muito grandes. | `const ledger: i128 = 9000000000000000000;` |
| `isize` | Índices assinados pointer-sized e valores de tamanho nativo. | `const offset: isize = -1;` |
| `u8` | Bytes, códigos de protocolo e canais de cor. | `const red: u8 = 255;` |
| `u16` | Portas, code points e campos de protocolo de dois bytes. | `const port: u16 = 8080;` |
| `u32` | Contadores e tamanhos unsigned que cabem em 32 bits. | `const size: u32 = 4096;` |
| `u64` | Contadores e identificadores unsigned grandes. | `const sequence: u64 = 10000000000;` |
| `u128` | Cálculos inteiros unsigned muito grandes. | `const mask: u128 = 340282366920938463463374607431768211455;` |
| `usize` | Índices, comprimentos e capacidades unsigned pointer-sized. | `const length: usize = names.length;` |
| `f32` | Valores de ponto flutuante compactos quando a troca de precisão é aceitável. | `const ratio: f32 = 0.75;` |
| `f64` | Cálculos de ponto flutuante default. | `const total: f64 = 19.99;` |
| `f128` | Cálculos de ponto flutuante estendidos e constantes nativas min/max. | `const largest: f128 = f128.MAX;` |
| `char` | Um único caractere Unicode, para percorrer texto caractere a caractere. | `const letter: char = 'A';` |
| `string` | Texto UTF-8 com ownership. | `const label: string = "tyrus";` |
| `void` | Funções que não retornam valor. | `function log(): void { console.log("ok"); }` |
| `unknown` | Valores que precisam de narrowing antes do uso. | `const payload: unknown = readInput();` |
| `never` | Caminhos de código que não retornam normalmente. | `function fail(message: string): never { throw message; }` |

## Tipos numéricos

Use inteiros assinados (`i*`) quando valores podem ser negativos. Use inteiros unsigned (`u*`) para bytes, tamanhos, campos de protocolo e valores que nunca podem ser negativos. Use `f32`/`f64` para valores fracionários, não para dinheiro ou contadores exatos.

```tyrus
const inferredInteger = 42;
const inferredFloat = 3.14;
const explicitId: i64 = 42;
const byte: u8 = 255;
const price: f64 = 19.99;
```

::: warning Largura numérica faz parte do tipo
Passar um `i64` onde um `i32` é esperado exige conversão explícita de narrowing. O compilador rejeita narrowing implícito porque pode perder dados.
:::

```tyrus
function takesI32(value: i32): void {
    console.log(value); // value
}

const large: i64 = 9000;
takesI32(large); // [!code error]
takesI32(large as i32);
```

```text
error[E0308]: mismatched types
  --> src/main.tyr:6:12
   |
 4 | const large: i64 = 9000;
   |            --- expected because of this
 5 |
 6 | takesI32(large);
   |            ^^^^^ expected `i32`, found `i64`
   |
help: try converting the value: `large as i32`
```

## Constantes numéricas

Tipos numéricos expõem constantes `MIN` e `MAX` por sintaxe de propriedade no nome do tipo.

```tyrus
const lower: i64 = i64.MIN;
const upper: u128 = u128.MAX;
const largestFloat: f128 = f128.MAX;
```

`MIN` de inteiro unsigned é sempre zero. `isize` e `usize` têm a largura de um ponteiro na máquina para a qual o programa é compilado, então seus limites não são fixados pela linguagem: eles não expõem `MIN` nem `MAX`, e um tipo de largura fixa deve ser usado quando o limite em si importa.


::: warning Um literal inteiro precisa caber no seu tipo
`const byte: u8 = 300;` é erro de compilação (`E0706`) ancorado no literal, nunca um valor que dá a volta silenciosamente. O editor oferece um quick fix que alarga o tipo para o menor que comporta o valor.
:::
## Caracteres

Um `char` guarda exatamente um caractere Unicode e nunca é inferido: ele chega por anotação, e o valor é escrito como um literal de um caractere. Texto de qualquer outro tamanho é `string`.

```tyrus
const letter: char = 'A';
const emoji: char = '😀';
const upper: char = letter.toUpperCase();
const isLetter: boolean = letter.isAlphabetic();
const code: u32 = letter as u32;
const back: char = code as char;
const maybe: char? = 55296 as char?;
const letters: char[] = "héllo".chars();
```

As aspas não têm significado — quem faz o valor ser um `char` é a anotação —, mas o `tyrus fmt` escreve um `char` com aspas simples e uma `string` com o estilo de aspas configurado, então os dois se distinguem à primeira vista.

O `char` oferece `toUpperCase`, `toLowerCase`, `isDigit`, `isAlphabetic`, `isAlphanumeric`, `isWhitespace` e `toString`. Caixa e classificação seguem as regras do Unicode, não as do ASCII, então `'ç'.toUpperCase()` é `'Ç'`. Converter um inteiro em `char` é checado: um valor que não é um caractere Unicode aborta, e `as char?` devolve ausência.

## Tipos opcionais

`T?` representa um valor que pode estar ausente. tyrus não tem `undefined` nem valor `null`: ausência não é um valor, e sim o estado de um `T?` que não tem valor.

```tyrus
const name: string? = getName();
const label: string = name ?? "anonymous";
```

Como ausência não é um valor, você a produz de quatro formas: omitir um campo ou parâmetro opcional, escrever um `return;` vazio numa função cujo retorno é `T?`, declarar um binding opcional sem inicializador (`let x: T?;` começa vazio) ou chamar um método nativo que não encontra nada (`array.find`). Não há literal `null` para escrever.

```tyrus
const findAccount = (found: boolean): Account? => {
    if (found) {
        return { id: 1 };
    }
    return; // absence, with no `null` value
};

let pending: i32?;          // starts empty
const size: usize? = pending?.length;
console.log(size ?? 0); // 0
```

Leia membros de um valor opcional com `?.`. O acesso faz short-circuit quando o receiver está ausente, e o resultado continua opcional: `name?.length` é `usize?`, não `usize`.

```tyrus
const size: usize? = name?.length;
const shouted: string? = name?.toUpperCase();
console.log(size ?? 0); // 0
```

::: danger Trate valores opcionais antes do uso
Unwrap forçado com `value!` é rejeitado pelo compilador (`E0716`) porque pode transformar ausência em falha de runtime. Faça narrowing do valor com `if (value)` ou forneça um fallback com `??`.
:::

Tipos opcionais se compõem com coleções e retornos de função:

```tyrus
const findFirst = <T>(items: T[], predicate: (item: T) => boolean): T? => {
    for (const item of items) {
        if (predicate(item)) {
            return item;
        }
    }
    return;
};

const numbers: i32[] = [1, 2, 3, 4, 5];
const first: i32? = findFirst(numbers, n => n > 3);
console.log(first ?? -1); // 4

// Optional chaining through nested access
interface Company {
    ceo?: User;
}

const company: Company = {};
const ceoName: string? = company.ceo?.name;
console.log(ceoName ?? "no CEO"); // "no CEO"
```

## Tipos de objeto

```tyrus
interface Account {
    id: i64;
    email: string;
    displayName?: string;
}

const account: Account = {
    id: 1,
    email: "ada@example.com",
};
```

Literais de objeto são checados estruturalmente contra declarações de interface. Campos opcionais são acessados como valores opcionais.

## Arrays e tuplas

```tyrus
const scores: i32[] = [10, 20, 30];
const point: [i32, i32] = [10, 20];
```

Arrays guardam um tipo de elemento repetido. Tuplas guardam uma forma fixa com um tipo conhecido por posição.

## Tipos de função

```tyrus
function double(value: i32): i32 {
    return value * 2;
}

const predicate: (value: i32) => boolean = (value: i32): boolean => value > 10;
```

Assinaturas de função incluem tipos de parâmetros e retorno. O compilador usa essas assinaturas para checagem de chamadas, completion, hover e signature help.

Tipos de função se compõem com outros construtos de tipo:

```tyrus
type Callback = (result: string) => void;
type AsyncOp = (url: string) => Promise<string>;
type Predicate<T> = (value: T) => boolean;

const process = (items: i32[], predicate: Predicate<i32>): i32[] => {
    return items.filter(predicate);
};

const isEven = (n: i32): boolean => n % 2 === 0;
const evens: i32[] = process([1, 2, 3, 4, 5, 6], isEven);
```

Funções podem ser armazenadas em arrays e maps, habilitando registries de callbacks e sistemas de eventos:

```tyrus
type Handler = (message: string) => void;

const handlers: Record<string, Handler[]> = {};

const on = (event: string, handler: Handler): void => {
    if (handlers[event] === undefined) {
        handlers[event] = [];
    }
    handlers[event].push(handler);
};

on("error", (msg) => console.error(msg));
on("error", (msg) => logToFile(msg));
```
