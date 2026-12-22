---
title: Pattern Matching
description: Expressões match, arms com guard, wildcard, narrowing de unions e exaustividade.
---

# Pattern Matching

`match` é uma forma nativa de fluxo de controle do tyrus. O checker garante que todos os padrões sejam cobertos ou que exista um caso padrão.

Arms usam diretamente `pattern => body`. Para uma única expressão retornada, use a forma compacta `pattern => expression;`; o ponto e vírgula é obrigatório. Arms com bloco continuam suportadas, e seu ponto e vírgula final é opcional. Parênteses ao redor de um padrão são opcionais para todos os padrões suportados, portanto `"ready" =>` e `("ready") =>` são equivalentes.

<!-- @include: ../../.fragments/language/pattern-matching/pattern-matching.md -->

::: warning Um arm compacto é um `return`
`pattern => expression;` retorna `expression` da função que o contém, exatamente como `return expression;`. Por isso, dentro de um laço, ele sai da função inteira, não só do laço, e nada depois do `match` executa. O programa abaixo imprime apenas `one`. Para executar o arm e continuar, use um arm com bloco, `1 => { print("one"); }`.

<!-- @include: ../../.fragments/language/pattern-matching/compact-arm-returns.md -->
:::

## Match como valor

Um `match` pode ser o inicializador de um `const` ou de um `let`. Nesse caso os braços são separados por `,`, e `padrão => valor` entrega o valor à declaração em vez de retorná-lo. Os parênteses em volta do valor examinado são opcionais nessa forma.

<!-- @include: ../../.fragments/language/pattern-matching/match-value.md -->

Todo braço entrega um valor ou sai: um braço escrito como bloco termina com `return`, `throw` ou `continue`. Algum braço sempre precisa casar, então um valor com mais casos do que os braços citam precisa de um `_` final. Sem anotação, o primeiro braço que entrega um valor define o tipo, e os outros são verificados contra ele.

Um braço que não faz nem um nem outro é recusado, porque a declaração ficaria sem valor ali:

::: danger error
<!-- @include: ../../.fragments/language/pattern-matching/match-value-error.md -->
:::

`match` só entrega um valor a uma declaração. Para usá-lo como argumento ou como parte de uma expressão, declare o valor antes.

## Match em Unions

<!-- @include: ../../.fragments/language/pattern-matching/match-over-unions.md -->

Padrões suportados incluem matches de literal, wildcard `_`, bindings de captura, arms com guard, destructuring de objeto com match de campo literal e padrões de array.

## Padrões Alternativos

Separe alternativas com `|` para usar o mesmo arm com padrões literais, de faixa, estruturais ou de variantes unitárias. Por enquanto, alternativas não podem declarar bindings; o checker emite `E0658` quando uma delas declara um.

<!-- @include: ../../.fragments/language/pattern-matching/or-patterns.md -->

## Padrões de Array

Padrões de array desestruturam valores `Array<T>` e `readonly Array<T>`. `[]` corresponde somente a um array vazio, `[first, second]` corresponde exatamente a dois elementos e `[head, ...tail]` corresponde a um ou mais elementos. Bindings de elementos têm tipo `T`; `tail` é um novo `Array<T>` com posse dos elementos restantes, equivalente a `values.slice(1)`, e não uma view emprestada. Um padrão de array permite no máximo um padrão de resto, ele deve estar no fim e deve ser um binding ou `_`. Elementos literais devem ser atribuíveis a `T`. Padrões de array aninhados e exaustividade por comprimento ainda não estão disponíveis porque arrays comuns não carregam o comprimento no tipo.

<!-- @include: ../../.fragments/language/pattern-matching/array-patterns.md -->

## Match de Literal

Compare diretamente contra valores constantes como strings, números ou booleanos.

Um literal precisa ser um valor que o subject possa ter: um subject de ponto flutuante é comparado com `2.0`, e não com `2`, e um número que não cabe no tipo do subject é recusado. Números podem ser negativos. Quando o subject é uma união ou um opcional, o literal casa apenas com o membro do próprio tipo, e um literal nunca conta como cobertura do tipo inteiro.

<!-- @include: ../../.fragments/language/pattern-matching/literal-match.md -->

## Padrões de Range

Compare um valor numérico ou `char` contra um intervalo limitado: `a..b` exclui `b`, `a..=b` inclui, e qualquer um dos limites pode ser omitido para um range aberto (`..b`, `a..`). Um limite do range deve ser atribuível ao próprio tipo do sujeito, comparar uma `string` contra um range numérico é erro de compilação.

<!-- @include: ../../.fragments/language/pattern-matching/range-pattern.md -->

Um range vazio ou invertido (`10..5`) é um warning, não um erro, ele simplesmente nunca dá match, igual a qualquer outra arm inalcançável. Detectar arms sobrepostas e verificar exaustividade para um tipo numérico finito (`u8`, por exemplo) são decisões deliberadas de escopo, não lacunas: os dois continuam em aberto, como refinamentos rastreados, não comportamento obrigatório.

## Padrões de Binding

Capture valores correspondidos em variáveis para usar no corpo da arm.

<!-- @include: ../../.fragments/language/pattern-matching/binding-pattern.md -->

## Padrão Wildcard

Use `_` para corresponder a qualquer valor que não foi correspondido por arms anteriores.

<!-- @include: ../../.fragments/language/pattern-matching/wildcard-pattern.md -->

## Arms com Guard

Adicione condições `if` em arms para correspondência mais específica.

O guard de um arm só é executado quando o padrão desse arm casa, então ele pode ler os bindings.

<!-- @include: ../../.fragments/language/pattern-matching/guard-pattern.md -->

## Destructuring de Objeto

Desestruture objetos e corresponda a valores específicos de campos.

Um padrão nomeia os campos de que precisa e pode deixar os outros de fora. Um campo opcional mantém o tipo `T?` no binding. Um padrão sem literais casa com todo valor de uma interface, então pode ser o último arm. Sobre uma união, o padrão precisa descrever exatamente um membro: compare o campo que diferencia os membros, como em `{ kind: "circle", radius }`.

<!-- @include: ../../.fragments/language/pattern-matching/object-destructure.md -->

## Padrões Combinados

Combine narrowing de tipo, guards e match de literal para lógica complexa.

<!-- @include: ../../.fragments/language/pattern-matching/combined-patterns.md -->

## Padrões de Variante de Enum

Faça match de um enum algébrico por variante e ligue um nome para cada campo do payload. Uma variante com dois campos exige dois bindings: um único nome para um payload de vários campos é recusado, pois não há como ler os campos de volta a partir dele. Uma variante sem payload não aceita binding algum.

<!-- @include: ../../.fragments/language/pattern-matching/enum-variant-pattern.md -->

## Exaustividade

Para subjects fechados como enum, boolean, literal union e tagged union, `match` deve cobrir toda variante ou incluir `_`. Arms inalcançáveis são reportados como warnings.

::: tip Switch está documentado em Fluxo de controle
Use [`switch`](./control-flow.md#switch-e-match) para dispatch literal sobre valores primitivos. Use `match` quando destructuring, narrowing ou exaustividade importam.
:::
