---
title: Validator Decorations
description: Anotações nativas de validação para interfaces, tipos de objeto, parâmetros de função, fronteiras HTTP e checagens de runtime.
---

# Validator Decorations

Validator Decorations são anotações nativas de validação do tyrus. Elas podem ser anexadas a campos de interface, campos de tipos de objeto e parâmetros de função. O compilador verifica se cada validator existe, mira um tipo compatível e recebe argumentos literais do tipo esperado.

## Exemplo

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

Validação em tempo de compilação roda quando o compilador vê um valor literal. Validação em runtime é emitida para valores dinâmicos em parâmetros decorados, literais de objeto e updates de objeto.

## Mensagens de erro

Todo validator tem uma mensagem de erro padrão. Você pode sobrescrevê-la passando sua própria mensagem string literal como o último argumento aceito por aquele validator.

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

A mesma regra funciona em parâmetros de função decorados.

```tyrus
const divide = (value: f64, @notEqual(0, "division by zero is not allowed") divisor: f64): f64 => {
    return value / divisor;
};
```

::: tip Prefira mensagens customizadas em fronteiras com usuário
Mensagens padrão são úteis durante o desenvolvimento. Mensagens customizadas são melhores para fronteiras de API, prompts de CLI e falhas de validação que podem aparecer para usuários.
:::

## Famílias de Validators

| Família | Exemplos |
| --- | --- |
| Numéricos | `@min`, `@max`, `@range`, `@positive`, `@negative`, `@nonNegative`, `@nonPositive`, `@multipleOf`, `@powerOfTwo`, `@integer`, `@safeInteger`, `@port`, `@statusCode` |
| String | `@minLength`, `@maxLength`, `@length`, `@notEmpty`, `@notBlank`, `@isTrimmed`, `@isLowercase`, `@isUppercase`, `@startsWith`, `@endsWith`, `@includes`, `@regex` |
| Formato | `@email`, `@url`, `@uuid`, `@ip`, `@ipv4`, `@ipv6`, `@e164`, `@cep`, `@cpf`, `@cnpj` |
| Arrays e valores | `@minItems`, `@maxItems`, `@lengthItems`, `@notEmptyItems`, `@unique`, `@in`, `@notIn`, `@equal`, `@notEqual`, `@notNull`, `@optional`, `@required` |

## Alvos dos Validators

Um validator numérico é checado na aritmética do tipo que ele decora: um campo `i64` é comparado como inteiro e um campo `f64` como float. Um número inteiro acima de 2^53 mantém, portanto, seu valor exato, e o veredito de tempo de compilação sempre concorda com o check emitido para o mesmo valor.

`@port`, `@powerOfTwo` e `@statusCode` miram apenas tipos inteiros, porque suas regras não têm leitura sobre um valor fracionário. Uma porta não é `8080.5`.

`@unique` compara elementos por valor, então aceita arrays de números, strings, booleanos, enums, tuplas, tipos de objeto e interfaces nomeadas cujos campos também sejam comparados por valor. Um array de arrays é rejeitado em tempo de compilação: arrays são comparados por endereço, então `[[1, 2], [1, 2]]` seria reportado como único.

## Operação do Validator

```tyrus
interface ProductFilter {
    @min(5)
    pageSize: i32;
}

const buildFilter = (pageSize: i32): ProductFilter => {
    return { pageSize: pageSize };
};
```

A validação é aplicada automaticamente quando objetos tipados são criados ou atualizados e quando funções decoradas são chamadas. O comportamento de schemas de rota pertence ao roadmap HTTP e não faz parte deste mecanismo no nível da linguagem.

## Alvos Opcionais

Um validator colocado em um alvo opcional se aplica ao valor que o opcional carrega, então ele só roda quando há um valor presente. Um opcional ausente passa em todos os validators, exceto `@notNull` e `@required`, que testam a própria presença e por isso se aplicam ao opcional, não ao valor que ele carrega.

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

Nem o campo `email` omitido nem o argumento `age` omitido falham na validação: não há valor a verificar. Fornecer um valor inválido faz os mesmos validators falharem exatamente como fariam em um alvo obrigatório.

## Validação Recuperável em Runtime

Falhas de validação dinâmica lançam `ValidationError`; elas não encerram a aplicação quando são tratadas. `ValidationError.issues` está sempre presente e contém pelo menos um `ValidationIssue` somente de leitura, portanto o mesmo tratamento funciona quando uma regra ou várias regras falham. Uma função decorada declara esse efeito implicitamente. Uma função intermediária deve tratá-lo ou propagá-lo com `throws ValidationError`, enquanto `main` deve tratar todo erro alcançável e não pode declarar `throws`.

O alvo de cada issue é um caminho lógico determinístico. Campos aninhados usam notação de ponto, como `profile.address.zipCode`, e elementos de array incluem seu índice baseado em zero, como `members[0].address.zipCode`.

O caminho tem como raiz o valor que a operação valida, e não um tipo mais externo qualquer. Construir um objeto aninhado antes, numa variável própria, torna aquela construção uma operação de validação por si só, então as issues dela têm como raiz aquele objeto: o alvo é `zipCode`, e não `members[0].address.zipCode`.

Uma operação de validação coleta todas as regras que falharam antes de lançar: a criação ou atualização de um objeto coleta issues de todos os campos decorados, e uma chamada de função decorada coleta issues de todos os parâmetros decorados. As issues preservam a ordem de declaração e avaliação. Operações separadas lançam valores `ValidationError` separados e nunca são mescladas.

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

`ValidationIssue` normalmente é inferido quando um item é lido de `error.issues`; o desenvolvedor não o constrói nem o lança. Passar um issue para um helper somente de leitura não exige escrever `&`.

Ler e iterar `error.issues` dentro do `catch` é o padrão usual. Um move ou retorno direto de `error.issues` também é seguro: a propriedade acompanha o array retornado em vez de ser liberada com o erro capturado.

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

A validação de `.env` tipado é a exceção: uma configuração inicial inválida é fatal porque a aplicação não pode iniciar com um ambiente inválido.

`@in` e `@notIn` aceitam um array homogêneo inline ou um array `const` de nível de módulo que possa ser completamente resolvido em tempo de compilação. O array pode conter membros de enum. Variáveis runtime, bindings `let`, chamadas de função e valores de API são rejeitados porque os argumentos de decorations são metadados de compilação. Schemas `.env` tipados continuam usando arrays inline porque arquivos `.env` não possuem escopo de símbolos ou imports do tyrus.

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

## Validators com RegExp

```tyrus
interface SlugInput {
    @regex(/^[a-z0-9-]+$/)
    slug: string;
}
```

`@regex` usa o tipo nativo `RegExp`. As flags suportadas são `i`, `m`, `s` e `x`; look-around e backreferences não são suportados intencionalmente porque o runtime usa Rust `regex`.
