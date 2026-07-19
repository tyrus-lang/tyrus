---
title: Validator Decorations
description: Anotaciones nativas de validación para interfaces, tipos de objeto, parámetros de función, fronteras HTTP y comprobaciones de runtime.
---

# Validator Decorations

Validator Decorations son anotaciones nativas de validación de tyrus. Pueden adjuntarse a campos de interface, campos de tipos de objeto y parámetros de función. El compilador verifica que cada validator exista, apunte a un tipo compatible y reciba argumentos literales del tipo esperado.

## Ejemplo

```tyrus
interface UserInput {
    @minLength(3)
    name: string;

    @email("invalid e-mail")
    primaryEmail: string;

    @min(18)
    age: i32;
}

const divide = (a: f64, @notEqual(0, "division by zero is not allowed") b: f64): f64 => a / b;
```

La validación en tiempo de compilación corre cuando el compilador ve un valor literal. La validación en runtime se emite para valores dinámicos en parámetros decorados, literales de objeto y updates de objeto.

## Mensajes de error

Todo validator tiene un mensaje de error default. Puedes sobrescribirlo pasando tu propio mensaje string literal como el último argumento aceptado por ese validator.

```tyrus
interface SignupInput {
    @minLength(3)
    username: string;

    @minLength(8, "password must have at least 8 characters")
    password: string;

    @email("use a valid company e-mail")
    email: string;
}
```

La misma regla funciona en parámetros de función decorados.

```tyrus
const divide = (value: f64, @notEqual(0, "division by zero is not allowed") divisor: f64): f64 => {
    return value / divisor;
};
```

::: tip Prefiere mensajes customizados en fronteras con usuario
Los mensajes default son útiles durante el desarrollo. Los mensajes customizados son mejores para fronteras de API, prompts de CLI y fallas de validación que pueden aparecer para usuarios.
:::

## Familias de Validators

| Familia | Ejemplos |
| --- | --- |
| Numéricos | `@min`, `@max`, `@range`, `@positive`, `@negative`, `@nonNegative`, `@nonPositive`, `@multipleOf`, `@powerOfTwo`, `@integer`, `@safeInteger`, `@port`, `@statusCode` |
| String | `@minLength`, `@maxLength`, `@length`, `@notEmpty`, `@notBlank`, `@isTrimmed`, `@isLowercase`, `@isUppercase`, `@startsWith`, `@endsWith`, `@includes`, `@regex` |
| Formato | `@email`, `@url`, `@uuid`, `@ip`, `@ipv4`, `@ipv6`, `@e164`, `@cep`, `@cpf`, `@cnpj` |
| Arrays y valores | `@minItems`, `@maxItems`, `@lengthItems`, `@notEmptyItems`, `@unique`, `@in`, `@notIn`, `@equal`, `@notEqual`, `@notNull`, `@optional`, `@required` |

## Objetivos de los Validators

Un validator numérico se comprueba en la aritmética del tipo que decora: un campo `i64` se compara como entero y un campo `f64` como float. Un número entero por encima de 2^53 conserva, por lo tanto, su valor exacto, y el veredicto en tiempo de compilación siempre coincide con la comprobación emitida para el mismo valor.

`@port`, `@powerOfTwo` y `@statusCode` apuntan solo a tipos enteros, porque sus reglas no tienen lectura sobre un valor fraccionario. Un puerto no es `8080.5`.

`@unique` compara elementos por valor, así que acepta arrays de números, strings, booleanos, enums, tuplas, tipos de objeto e interfaces nombradas cuyos campos también se comparen por valor. Un array de arrays se rechaza en tiempo de compilación: los arrays se comparan por dirección, así que `[[1, 2], [1, 2]]` sería reportado como único.

## Operación del Validator

```tyrus
interface ProductFilter {
    @min(5)
    pageSize: i32;
}

const buildFilter = (pageSize: i32): ProductFilter => {
    return { pageSize: pageSize };
};
```

La validación se aplica automáticamente cuando se crean o actualizan objetos tipados y cuando se llaman funciones decoradas. El comportamiento de schemas de ruta pertenece al roadmap HTTP y no forma parte de este mecanismo a nivel de lenguaje.

## Objetivos Opcionales

Un validator colocado en un objetivo opcional se aplica al valor que el opcional lleva, así que solo se ejecuta cuando hay un valor presente. Un opcional ausente pasa todos los validators, excepto `@notNull` y `@required`, que comprueban la presencia misma y por eso se aplican al opcional y no al valor que lleva.

```tyrus
interface Contact {
    @email()
    email?: string;
}

const acceptAge = (@min(18) age?: i32): void => {
    console.log(age ?? -1); // -1
};

const main = (): void => {
    const empty: Contact = {};
    console.log(empty.email ?? "no e-mail"); // "no e-mail"
    try {
        acceptAge();
    } catch (error: ValidationError) {
        console.log(error.issues[0].validator); // "min"
    }
};
```

Ni el campo `email` omitido ni el argumento `age` omitido fallan la validación: no hay valor que comprobar. Suministrar un valor inválido hace que los mismos validators fallen exactamente como lo harían en un objetivo obligatorio.

## Validación Recuperable en Runtime

Las fallas de validación dinámica lanzan `ValidationError`; no terminan la aplicación cuando son tratadas. `ValidationError.issues` siempre está presente y contiene al menos un `ValidationIssue` de solo lectura, por lo que el mismo tratamiento funciona cuando falla una regla o varias reglas. Una función decorada declara este efecto implícitamente. Una función intermedia debe tratarlo o propagarlo con `throws ValidationError`, mientras que `main` debe tratar todos los errores alcanzables y no puede declarar `throws`.

El destino de cada issue es una ruta lógica determinista. Los campos anidados usan notación de punto, como `profile.address.zipCode`, y los elementos de array incluyen su índice basado en cero, como `members[0].address.zipCode`.

La ruta tiene como raíz el valor que la operación valida, y no un tipo más externo cualquiera. Construir un objeto anidado antes, en su propia variable, convierte esa construcción en una operación de validación por sí misma, así que sus issues tienen como raíz ese objeto: el destino es `zipCode`, y no `members[0].address.zipCode`.

Una operación de validación recopila todas las reglas que fallaron antes de lanzar: la creación o actualización de un objeto recopila issues de todos los campos decorados, y una llamada de función decorada recopila issues de todos los parámetros decorados. Las issues preservan el orden de declaración y evaluación. Operaciones separadas lanzan valores `ValidationError` separados y nunca se combinan.

```tyrus
interface SignupInput {
    @minLength(3)
    username: string;

    @email()
    email: string;
}

const readUsername = (): string => "a";
const readEmail = (): string => "invalid";

const buildSignup = (): SignupInput throws ValidationError => {
    return {
        username: readUsername(),
        email: readEmail(),
    };
};

const main = (): void => {
    try {
        const input: SignupInput = buildSignup();
        console.log(input.username); // "a"
    } catch (error: ValidationError) {
        match (error.issues.length === (1 as usize)) {
            when (true) => {
                const issue = error.issues[0];
                console.log(issue.target); // "username"
                console.log(issue.message); // "must be at least 3 characters"
            }
            _ => {
                for (const issue of error.issues) {
                    console.log(issue.target); // field name
                    console.log(issue.message); // validation message
                }
            }
        }
    }
};
```

`ValidationIssue` normalmente se infiere cuando se lee un elemento de `error.issues`; el desarrollador no lo construye ni lo lanza. Pasar un issue a un helper de solo lectura no requiere escribir `&`.

Leer e iterar `error.issues` dentro del `catch` es el patrón habitual. Un move o retorno directo de `error.issues` también es seguro: la propiedad acompaña al array retornado en lugar de liberarse con el error capturado.

```tyrus
const printIssue = (issue: ValidationIssue): void => {
    console.log(issue.validator); // "email"
    console.log(issue.message); // "invalid e-mail"
};

const printValidation = (error: ValidationError): void => {
    for (const issue of error.issues) {
        printIssue(issue);
    }
};
```

La validación de `.env` tipado es la excepción: una configuración inicial inválida es fatal porque la aplicación no puede iniciar con un entorno inválido.

`@in` y `@notIn` aceptan un array homogéneo inline o un array `const` de nivel de módulo que pueda resolverse completamente en tiempo de compilación. El array puede contener miembros de enum. Variables runtime, bindings `let`, llamadas de función y valores de API son rechazados porque los argumentos de decorations son metadatos de compilación. Los schemas `.env` tipados continúan usando arrays inline porque los archivos `.env` no tienen scope de símbolos ni imports de tyrus.

```tyrus
enum Role: string {
    Admin = "admin",
    User = "user",
}

const allowedRoles: Role[] = [Role.Admin, Role.User];

const authorize = (@in(allowedRoles) role: Role): void => {
    console.log(role); // Role.Admin or Role.User
};
```

## Validators con RegExp

```tyrus
interface SlugInput {
    @regex(/^[a-z0-9-]+$/)
    slug: string;
}
```

`@regex` usa el tipo nativo `RegExp`. Las flags soportadas son `i`, `m`, `s` y `x`; look-around y backreferences no son soportados intencionalmente porque el runtime usa Rust `regex`.
