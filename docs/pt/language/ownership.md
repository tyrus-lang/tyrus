---
title: Ownership e Borrowing
description: Semântica de move, valores Copy, borrows imutáveis e mutáveis, lifetimes, valores nullable e inicialização adiada.
---

# Ownership e Borrowing

Tyrus aplica regras de ownership em tempo de compilação, mantendo uma sintaxe concisa.

## Move e Copy

Valores non-Copy como `string` movem em atribuição. O binding original fica inválido depois do move.

::: danger error
<!-- @include: ../../.fragments/language/ownership/move-copy.md -->
:::

::: danger error
<!-- @include: ../../.fragments/language/ownership/moved-value-diagnostic.md -->
:::

Valores primitivos como `i32`, `i64`, `f32`, `f64` e `boolean` são Copy e continuam utilizáveis depois da atribuição.

<!-- @include: ../../.fragments/language/ownership/copy-primitives.md -->

Chamadas de função passam argumentos read-only sem consumir bindings comuns non-Copy do chamador, mantendo APIs usuais concisas. Referências explícitas estão disponíveis quando uma API precisa expor borrowing.

### Mover um campo

Ler um elemento, como em `const first = items[0];`, não o move para fora do array. O binding mantém o valor lido: substituir o elemento, removê-lo ou atribuir um novo array a `items` depois disso não altera `first`. Um valor atribuído a um binding declarado fora do bloco atual também continua válido depois que o bloco termina.

Associar um campo non-Copy a um binding, como em `const path = current.pathname;`, move esse campo para fora de `current`. Os outros campos continuam utilizáveis, mas `current` como um todo não: passar `&current` ou chamar um método dele depois é `E0382`, que aponta o uso e marca a expressão que moveu o campo. Ler um campo no lugar, como argumento de `print`, numa template string ou como texto JSX, não o move. Para manter o valor inteiro utilizável, empreste o campo em vez de movê-lo; o editor oferece isso como Quick Fix:

<!-- @include: ../../.fragments/language/ownership/moving-a-field.md -->

### Closures possuem o que capturam

Um closure que pode sobreviver à função que o cria toma posse de todo binding non-Copy que menciona, então o binding é movido quando o closure é criado. Usá-lo depois é `E0382`, com a menção dentro do closure marcada como a captura. Use o binding antes de criar o closure, ou dê ao closure a sua própria cópia:

<!-- @include: ../../.fragments/language/ownership/closure-captures.md -->

Um closure que toda menção apenas chama permanece dentro da sua função e, por isso, pega emprestado: ele lê e escreve os próprios bindings, que continuam utilizáveis depois que ele é criado. O mesmo vale para o callback de um método de array, como `forEach`. Um closure captura de toda função ao seu redor, em qualquer profundidade.

## Borrowing

<!-- @include: ../../.fragments/language/ownership/borrowing.md -->


Um empréstimo pode tomar uma parte do valor: `&basket.label` empresta o campo. A referência lê através de `basket`, então é `basket` que fica emprestado, e atribuir a ele enquanto a referência está viva é recusado. Emprestar dois campos diferentes ao mesmo tempo é recusado pelo mesmo motivo, o que é mais restrito do que precisaria ser e nunca está errado.

<!-- @include: ../../.fragments/language/ownership/borrowing-a-field.md -->
Você pode ter vários borrows imutáveis ou um borrow mutável, nunca ambos ao mesmo tempo. Borrows temporários terminam no fim do statement. Um borrow armazenado termina no último ponto em que seu binding é mencionado, não na chave de fechamento: assim que nada mais lê a referência, o valor apontado fica livre para ser atribuído, emprestado de forma mutável ou movido, mesmo com o binding ainda em escopo. Uma menção dentro do corpo de um laço ou capturada por uma closure conta, e mantém o borrow vivo enquanto aquela construção puder executar. Uma menção dentro de um corpo de `defer` ou `errdefer` mantém o borrow vivo até a chave de fechamento, onde quer que o finalizador esteja escrito, porque é ali que ele roda. Referências não podem viver mais que o valor para o qual apontam.

Dentro de uma função `async` um empréstimo se comporta do mesmo jeito, com uma regra a mais: ele não pode continuar vivo num `await`. Segurar um através de uma suspensão é rejeitado, "borrow `b` of `a` crosses `await`", e é justamente isso que torna empréstimos baratos ali, já que a máquina de estados guarda os bytes emprestados no frame dela e não libera nenhum deles.

### Escrevendo Através de uma Referência Mutável

Um parâmetro ou binding `&mut T` aponta para o valor que ele empresta, então toda escrita através dele chega a esse valor: atribuir a ele, atribuir a um de seus campos ou elementos, chamar um método que modifica, como `push`, ou substituí-lo inteiro. Para isso o parâmetro não precisa de `mut`, já que `mut` só torna gravável a cópia própria da função. Um binding `&mut` é repassado como está, como em `transfer(account, 5)` dentro de uma função que recebeu `account: &mut Account`. Atribuir a um binding `&mut T` exige um valor do tipo `T`.

<!-- @include: ../../.fragments/language/ownership/writing-through-a-mutable-reference.md -->

Uma referência compartilhada `&T` só lê: escrever através dela é `E0384`, mesmo quando o parâmetro é declarado `mut`. Declare-a como `&mut T` e empreste o valor com `&mut` para alterá-lo.

::: danger error
<!-- @include: ../../.fragments/language/ownership/writing-through-a-shared-reference.md -->
:::

Uma referência `&mut` precisa de um lugar onde escrever: uma variável, um campo ou um elemento. Emprestar o resultado de uma expressão, como uma chamada ou um ternário, é `E3316`. Guarde o valor em uma variável e empreste essa variável.

Uma closure que só executa dentro da função que recebeu a referência, como uma associada a um `const` e chamada ali mesmo, escreve através dela como qualquer outro código. Uma closure que pode viver mais que a função, por ser retornada ou armazenada, não pode capturar uma referência `&mut`, o que é `E3317`:

::: danger error
<!-- @include: ../../.fragments/language/ownership/mutable-reference-captured-by-a-closure.md -->
:::

## Non-Lexical Lifetimes (NLL)

O Tyrus implementa Non-Lexical Lifetimes (NLL). Em vez de manter os empréstimos ativos até a chave de fechamento do bloco léxico (`}`), o borrow checker constrói um Grafo de Fluxo de Controle (CFG) e utiliza análise de liveness retroativa (backward) para liberar empréstimos imediatamente após seu último uso real.

### Empréstimo Mutável Seguido de Mutação

Um empréstimo mutável libera a variável original assim que a referência não é mais lida:

<!-- @include: ../../.fragments/language/ownership/nll-mutable-borrow.md -->

Sem NLL, `r` permaneceria ativo até o final do bloco léxico, rejeitando `x += 1`.

### Empréstimos Dentro de Branches Condicionais

Empréstimos realizados dentro de um bloco `if` expiram quando o branch termina ou cessa de utilizá-los, liberando a variável no escopo externo:

<!-- @include: ../../.fragments/language/ownership/nll-conditional-branches.md -->

### Move Após Empréstimo

Assim que uma referência emprestada não for mais acessada, o valor original pode ser movido ou consumido normalmente:

<!-- @include: ../../.fragments/language/ownership/nll-move-after-borrow.md -->

### Atribuição Através de uma Referência

Uma referência mutável continua apontando para o valor do qual foi criada. Atribuir a ela escreve nesse valor, então um binding para outro alvo é uma nova referência:

<!-- @include: ../../.fragments/language/ownership/nll-reassignment.md -->

### Prevenção de Escape de Referências

O NLL encurta tempos de vida onde é seguro; ele nunca estende o tempo de vida além do valor original. Retornar ou armazenar referências a variáveis locais cujo escopo encerra continua estritamente proibido:

::: danger error
<!-- @include: ../../.fragments/language/ownership/nll-escape-prevention.md -->
:::

::: danger error
<!-- @include: ../../.fragments/language/ownership/nll-escape-prevention-diagnostic.md -->
:::

### Alterando uma coleção emprestada

Uma referência a um elemento e um callback que visita os elementos precisam que a coleção continue como está. Alterá-la enquanto um deles está em uso é recusado com `E0506`:

::: danger error
<!-- @include: ../../.fragments/language/ownership/borrowed-collection.md -->
:::

::: danger error
<!-- @include: ../../.fragments/language/ownership/visited-collection.md -->
:::

Um laço `for...of` pode alterar o próprio array: ele visita os elementos que o array tinha quando o laço começou.

<!-- @include: ../../.fragments/language/ownership/visited-collection-fixed.md -->

Uma referência passada a uma função fica emprestada só até a chamada retornar, a menos que a função retorne uma referência a ela:

<!-- @include: ../../.fragments/language/ownership/loan-ends-with-call.md -->

## Valores Nullable

tyrus não tem `undefined`, e código de usuário não deve usar `null` como inicializador normal. Valores nullable usam `T?`, campos opcionais, parâmetros opcionais, fronteiras externas, narrowing e `??`.

<!-- @include: ../../.fragments/language/ownership/nullable-values.md -->

Forced unwrap (`value!`) é intencionalmente desencorajado e diagnosticado pelo tooling da linguagem; prefira narrowing explícito ou valores fallback.

## Inicialização Adiada

<!-- @include: ../../.fragments/language/ownership/deferred-init.md -->

O compilador roda definite-assignment analysis e rejeita leitura de um binding `let x: T;` antes de todo caminho atribuí-lo. Bindings `const` devem ser inicializados onde são declarados.