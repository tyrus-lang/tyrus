---
title: Operadores y Expresiones
description: Numéricos, lógicos, bitwise, ternario, pipeline, typeof, type assertions, spread, conversión, parsing y process exit.
---

# Operadores y Expresiones

tyrus mantiene operadores familiares cuando la semántica puede comprobarse estáticamente y bajarse a código nativo.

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

```tyrus
const double = (n: i64): i64 => n * 2;
const increment = (n: i64): i64 => n + 1;
const clamp = (n: i64, max: i64): i64 => (n > max ? max : n);

const value: i64 = 5
    |> double
    |> clamp(%, 50)
    |> increment;
```

Sin `%`, el valor izquierdo se inserta como primer argumento de la llamada derecha. Con `%`, el valor izquierdo se inserta exactamente en la posición del topic. El operador es azúcar en tiempo de compilación y no crea objeto de pipeline en runtime.

## Ternario

```tyrus
const label: string = score >= 90 ? "A" : "B";
```

La condición ternaria debe ser `boolean` y ambos branches deben tener el mismo tipo.

## typeof

El operador `typeof` retorna una `string` que describe el tipo nativo tyrus de un valor en runtime. Los tipos numéricos conservan sus nombres nativos en lugar de colapsar a `"number"` como en JavaScript.

```tyrus
const t1: string = typeof 42;
const t2: string = typeof "hello";
const t3: string = typeof true;
const t4: string = typeof [1, 2];
```

`typeof` también puede usarse como type query.

```tyrus
const count: i32 = 42;
type CountType = typeof count;
const other: CountType = 7;
```

Las comparaciones con `typeof` hacen narrowing de valores union en el flujo de control.

```tyrus
function print(value: string | i32): void {
    if (typeof value === "string") {
        console.log(value.length);
    } else if (typeof value === "i32") {
        console.log(value + 1);
    }
}
```

## Type Assertions

```tyrus
const value: i32 = 42;
const converted: f64 = value as f64;
const narrowed: u32 = 4294967295 as u32;
```

Una assertion numérica preserva el valor o aborta; nunca wrappea. Las comprobaciones se ejecutan en todos los perfiles, así que una ejecución en debug predice lo que hace el binario publicado. Las assertions non-primitive son casts de identidad y deben usarse con cuidado.

## Conversión y Parsing

```tyrus
const label: string = (42).toString();
const flag: string = String(true);
const parsedCount: i64? = parseInt("42 items");
const ratio: f64? = parseFloat("3.5e2!");
const strict: f64? = Number("2.5abc");
```

Parsing retorna valores opcionales en vez de `NaN`, preservando null safety.

La anotación elige el ancho del parseo, reflejando el `str::parse::<T>()` de Rust. `parseInt` estrecha a cualquier tipo entero y `parseFloat`/`Number` a `f32` o `f64`; sin anotación, permanecen `i64?` y `f64?`. Un texto cuyo valor no cabe en el tipo objetivo simplemente no parsea como ese tipo, por lo que el resultado es ausencia en vez de un valor truncado.

```tyrus
const port: i32? = parseInt("8080");
const overflowed: i32? = parseInt("9999999999");
const count: u32? = parseInt("-5");
const single: f32? = parseFloat("3.5");
```

Un `as T` simple preserva el valor o aborta; nunca da la vuelta. Lo que cabe depende de los límites de ambos tipos, y no de su ancho, así que un `u32` guarda un valor por encima de `i32::MAX` mientras que un número negativo nunca cabe en un `u32`, ni siquiera en uno del mismo ancho.

`as T?` es un cast falible y sigue la misma regla, salvo que un valor fuera del rango de `T` se convierte en ausencia en vez de abortar, y así es como un programa se recupera de eso. Un cast de float a entero trunca hacia cero, y `NaN` produce ausencia.

```tyrus
const wide: i64 = 9999999999;
const narrowed = wide as i32?;                  // empty — does not fit an i32
const fits = 7 as i32?;                         // 7
const truncated = parseFloat("2.9") as i32?;    // 2
const unbounded = parseFloat("1e30") as i32?;   // empty
```

El `as` convierte entre números; nunca reinterpreta un valor como un tipo sin relación. Un enum se lee de vuelta como el primitivo que lo representa, pero nada más cruza: una cadena no es un número, y una interfaz no es otra ni cuando sus campos coinciden. Un valor del tipo objetivo debe ser *construido*, y afirmarlo en su lugar es un error.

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

Esto importa sobre todo donde el tipo lleva validators. Un `User` tiene la garantía de satisfacer `@min(18)`, y es esa garantía la que permite al resto del programa saltarse la comprobación. Una conversión que produjera un `User` sin ejecutar sus validators convertiría la garantía en una mentira, así que se rechaza: construye el `User` — y maneja el `ValidationError` que puede lanzar.
