---
title: Operadores y Expresiones
description: Numéricos, lógicos, bitwise, ternario, pipeline, typeof, type assertions, spread, conversión, parsing y process exit.
---

# Operadores y Expresiones

rsts mantiene operadores familiares cuando la semántica puede comprobarse estáticamente y bajarse a código nativo.

## Grupos de Operadores

| Categoría | Operadores |
| --- | --- |
| Aritméticos | `+` `-` `*` `/` `%` `**` |
| Unarios | `-` `+` `++` `--` `!` `~` |
| Bitwise | `&` `|` `^` `~` `<<` `>>` `>>>` |
| Comparación | `>` `<` `>=` `<=` `===` `!==` |
| Lógicos | `&&` `||` |
| Ternario | `? :` |
| Asignación | `=` `+=` `-=` `*=` `/=` `%=` `**=` `&=` `|=` `^=` `<<=` `>>=` `>>>=` `&&=` `||=` `??=` |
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

Sin `%`, el valor izquierdo se inserta como primer argumento de la llamada derecha. Con `%`, el valor izquierdo se inserta exactamente en la posición del topic. El operador es azúcar en tiempo de compilación y no crea objeto de pipeline en runtime.

## Ternario y Typeof

```rsts
const label: string = score >= 90 ? "A" : "B";
const typeName: string = typeof label;
type LabelType = typeof label;
```

La condición ternaria debe ser `boolean` y ambos branches deben tener el mismo tipo. `typeof` retorna nombres de tipos nativos de rsts en runtime y también puede usarse como type query.

## Type Assertions

```rsts
const value: i32 = 42;
const converted: f64 = value as f64;
const wrapped: u32 = u64.MAX as u32;
```

Las assertions numéricas primitivas siguen la semántica de conversión de LLVM. Las assertions non-primitive son casts de identidad y deben usarse con cuidado.

## Conversión y Parsing

```rsts
const label: string = (42).toString();
const flag: string = String(true);
const port: i64? = parseInt("8080/tcp");
const ratio: f64? = parseFloat("3.5e2!");
const strict: f64? = Number("2.5abc");
```

Parsing retorna valores opcionales en vez de `NaN`, preservando null safety.
