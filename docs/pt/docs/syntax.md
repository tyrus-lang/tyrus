---
title: Visão Geral da Sintaxe
description: Uma visão geral curta da sintaxe TypeScript-like usada pelo tyrus.
---

# Visão Geral da Sintaxe

tyrus mantém sintaxe familiar de TypeScript onde isso não enfraquece as garantias da linguagem. O parser aceita uma superfície com formato TypeScript, enquanto a análise semântica aplica checagens nativas de inicialização, nullability, ownership e fluxo de controle.

## Variáveis

<!-- @include: ../../.fragments/docs/syntax-variables.md -->

Bindings `const` são imutáveis depois da inicialização. Bindings `let` podem ser reatribuídos quando o novo valor é compatível com o tipo declarado.

## Funções

<!-- @include: ../../.fragments/docs/syntax-functions.md -->

Funções usam tipos explícitos para parâmetros e retorno. Uma função que não retorna `void` deve retornar um valor em todo caminho alcançável.

## Valores Result

`Result<T, E>` representa um payload de sucesso exatamente `T` ou um payload de erro exatamente `E`. Uma função pode retornar qualquer um dos payloads diretamente; use `Ok(value)` ou `Err(value)` quando os tipos dos dois payloads forem idênticos. O postfix `?` extrai o payload de sucesso e retorna o erro pela função atual quando necessário.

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

Os tipos dos payloads devem ser exatos, e payloads opcionais como `Result<User?, string>` são rejeitados. `Result<void, E>` aceita tanto `return;` quanto `return void;`. Um result é estreitado com `match`; seu braço de sucesso é o primeiro e o braço de erro é o segundo.

## Objetos

<!-- @include: ../../.fragments/docs/syntax-objects.md -->

Interfaces descrevem formatos de objetos. Literais de objeto são checados estruturalmente contra os campos declarados.

## Módulos

Um módulo publica nomes com `export`, seja na própria declaração, seja por uma cláusula separada que pode renomeá-los. Um nome por módulo pode ser o export default.

<!-- @include: ../../.fragments/docs/syntax/module-exports.md -->

O lado do import tem as formas correspondentes. Um import default liga o export default do módulo de origem a qualquer nome local, um import por namespace liga todos os exports de uma vez, e ambos podem ser combinados com imports nomeados em uma única declaração.

<!-- @include: ../../.fragments/docs/syntax/module-imports.md -->

Um namespace é resolvido em tempo de compilação: `math.add(1, 2)` vira uma chamada direta à função daquele módulo, e nenhum valor de namespace existe em runtime. Citar um membro que o módulo não exporta é erro de compilação, e a mensagem nomeia tanto o módulo quanto o membro.

Um módulo também pode encaminhar os exports de outro módulo sem ligá-los localmente.

<!-- @include: ../../.fragments/docs/syntax/module-reexports.md -->

::: warning `export *` nunca encaminha um default
`export *` encaminha apenas exports nomeados. O export default do módulo de origem fica para trás, como no ECMAScript. Dois exports publicando o mesmo nome público são erro de compilação, e não um último-vence silencioso.
:::

APIs nativas de runtime são importadas por nomes de módulo estáveis `tyrus:*` quando a superfície está implementada. Imports são resolvidos recursivamente em tempo de compilação; imports circulares, nomes duplicados e imports de símbolos não exportados são erros de compilação.

## Padrões de Segurança

- Variáveis devem ser inicializadas antes do uso.
- A ausência é representada explicitamente por `None` e por tipos opcionais como `string?`; `null` nunca é um valor.
- Valores non-Copy seguem regras de ownership e move.

## Diferenças Intencionais em Relação ao TypeScript

- tyrus não depende de Node.js nem do compilador TypeScript em runtime.
- APIs de runtime como filesystem, HTTP e futuros helpers com formato ECMAScript são recursos nativos do runtime.
- Valores opcionais usam a sintaxe familiar `T?`, `None`, `??` e narrowing; `null` não é um valor e `Optional<T>` é a forma equivalente por extenso.
- Algumas sintaxes compatíveis com TypeScript são parseadas antes de terem lowering completo para código nativo; páginas experimentais apontam isso explicitamente.
