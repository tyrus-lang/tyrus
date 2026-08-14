---
title: Vista General de la Sintaxis
description: Una vista general corta de la sintaxis TypeScript-like usada por tyrus.
---

# Vista General de la Sintaxis

tyrus mantiene sintaxis familiar de TypeScript cuando eso no debilita las garantías del lenguaje. El parser acepta una superficie con forma de TypeScript, mientras el análisis semántico aplica comprobaciones nativas de inicialización, nullability, ownership y flujo de control.

## Variables

<!-- @include: ../../.fragments/docs/syntax-variables.md -->

Los bindings `const` son inmutables después de la inicialización. Los bindings `let` pueden reasignarse cuando el nuevo valor es compatible con el tipo declarado.

## Funciones

<!-- @include: ../../.fragments/docs/syntax-functions.md -->

Las funciones usan tipos explícitos para parámetros y retorno. Una función que no retorna `void` debe retornar un valor en todo camino alcanzable.

## Valores Result

`Result<T, E>` representa un payload de éxito exactamente `T` o un payload de error exactamente `E`. Una función puede retornar cualquiera de los payloads directamente; usa `Ok(value)` o `Err(value)` cuando los tipos de ambos payloads son idénticos. El postfix `?` extrae el payload de éxito y retorna el error desde la función actual cuando es necesario.

```tyrus
function loadUser(): Result<User, string> {
    return fetchUser();
}

function render(): Result<void, string> {
    const user = loadUser()?;
    console.log(user.name);
    return;
}

function explicit(): Result<string, string> {
    return Ok("ready");
}
```

Los tipos de los payloads deben ser exactos, y los payloads opcionales como `Result<User?, string>` son rechazados. `Result<void, E>` acepta tanto `return;` como `return void;`. Un result se estrecha con `match`; su brazo de éxito es el primero y el brazo de error es el segundo.

## Objetos

<!-- @include: ../../.fragments/docs/syntax-objects.md -->

Las interfaces describen formas de objetos. Los literales de objeto se comprueban estructuralmente contra los campos declarados.

## Módulos

Un módulo publica nombres con `export`, ya sea en la propia declaración o mediante una cláusula separada que puede renombrarlos. Un nombre por módulo puede ser la exportación default.

<!-- @include: ../../.fragments/docs/syntax/module-exports.md -->

El lado de la importación tiene las formas correspondientes. Una importación default vincula la exportación default del módulo de origen a cualquier nombre local, una importación por namespace vincula todas las exportaciones a la vez, y ambas pueden combinarse con importaciones nombradas en una sola declaración.

<!-- @include: ../../.fragments/docs/syntax/module-imports.md -->

Un namespace se resuelve en tiempo de compilación: `math.add(1, 2)` se convierte en una llamada directa a la función de ese módulo, y ningún valor de namespace existe en runtime. Nombrar un miembro que el módulo no exporta es un error de compilación, y el mensaje nombra tanto el módulo como el miembro.

Un módulo también puede reenviar las exportaciones de otro módulo sin vincularlas localmente.

<!-- @include: ../../.fragments/docs/syntax/module-reexports.md -->

::: warning `export *` nunca reenvía un default
`export *` reenvía solo exportaciones nombradas. La exportación default del módulo de origen se queda atrás, igual que en ECMAScript. Dos exportaciones que publican el mismo nombre público son un error de compilación, no un último-gana silencioso.
:::

Las APIs nativas de runtime se importan por nombres de módulo estables `tyrus:*` cuando la superficie está implementada. Las importaciones se resuelven recursivamente en tiempo de compilación; las importaciones circulares, los nombres duplicados y las importaciones de símbolos no exportados son errores de compilación.

## Valores Predeterminados de Seguridad

- Las variables deben inicializarse antes del uso.
- La ausencia se representa explícitamente con `None` y con tipos opcionales como `string?`; `null` nunca es un valor.
- Los valores non-Copy siguen reglas de ownership y move.

## Diferencias Intencionales con TypeScript

- tyrus no depende de Node.js ni del compilador TypeScript en runtime.
- APIs de runtime como filesystem, HTTP y futuros helpers con forma ECMAScript son recursos nativos del runtime.
- Los valores opcionales usan la sintaxis familiar `T?`, `None`, `??` y narrowing; `null` no es un valor y `Optional<T>` es la forma equivalente completa.
- Algunas sintaxis compatibles con TypeScript se parsean antes de tener lowering completo a código nativo; las páginas experimentales lo indican explícitamente.
