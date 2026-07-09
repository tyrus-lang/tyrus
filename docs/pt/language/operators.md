---
title: Operadores e Expressões
description: Numéricos, lógicos, bitwise, ternário, pipeline, typeof, type assertions, spread, conversão, parsing e process exit.
---

# Operadores e Expressões

rsts mantém operadores familiares quando a semântica pode ser checada estaticamente e baixada para código nativo.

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

```rsts
const double = (n: i64): i64 => n * 2;
const increment = (n: i64): i64 => n + 1;
const clamp = (n: i64, max: i64): i64 => (n > max ? max : n);

const value: i64 = 5
    |> double
    |> clamp(%, 50)
    |> increment;
```

Sem `%`, o valor à esquerda é inserido como primeiro argumento da chamada à direita. Com `%`, o valor à esquerda é inserido exatamente na posição do topic. O operador é açúcar em tempo de compilação e não cria objeto de pipeline em runtime.

## Ternário e Typeof

```rsts
const label: string = score >= 90 ? "A" : "B";
const typeName: string = typeof label;
type LabelType = typeof label;
```

A condição ternária deve ser `boolean` e os dois branches devem ter o mesmo tipo. `typeof` retorna nomes de tipos nativos do rsts em runtime e também pode ser usado como type query.

## Type Assertions

```rsts
const value: i32 = 42;
const converted: f64 = value as f64;
const wrapped: u32 = u64.MAX as u32;
```

Assertions numéricas primitivas seguem a semântica de conversão do LLVM. Assertions non-primitive são casts de identidade e devem ser usadas com cuidado.

## Conversão e Parsing

```rsts
const label: string = (42).toString();
const flag: string = String(true);
const port: i64? = parseInt("8080/tcp");
const ratio: f64? = parseFloat("3.5e2!");
const strict: f64? = Number("2.5abc");
```

Parsing retorna valores opcionais em vez de `NaN`, preservando null safety.
