---
title: Modificadores
description: Ignora, foca e planeja testes.
---

# Modificadores

<SignatureBlock>test.skip(name: string, callback: () =&gt; void): void</SignatureBlock>

<SignatureBlock>test.only(name: string, callback: () =&gt; void): void</SignatureBlock>

<SignatureBlock>test.todo(name: string): void</SignatureBlock>

<SignatureBlock>describe.skip(name: string, callback: () =&gt; void): void</SignatureBlock>

<SignatureBlock>describe.only(name: string, callback: () =&gt; void): void</SignatureBlock>

`test.skip` lista um teste como ignorado sem executá-lo; o seu callback ainda precisa compilar. `describe.skip` ignora todos os testes da suíte, e os hooks da suíte não executam.

`test.todo(name)` lista um teste que ainda não foi escrito. Testes ignorados e todos são contados separadamente no resumo.

`it` aceita os mesmos modificadores, assim como um import com alias, por exemplo `import { test as check } from "tyrus:test"`. `test.each`, `test.concurrent` e `test.fails` ainda não estão implementados e são reportados como erros de compilação.

<!-- @include: ../../../.fragments/modules/test/modifiers.md -->

## Foco com `.only`

Quando algum teste ou suíte de um programa está focado com `.only`, só os testes focados executam e os demais contam como ignorados. `.skip` prevalece sobre `.only`: focar nunca executa um teste que foi ignorado de propósito. `tyrus test --ci` se recusa a executar um arquivo que contém `.only`, porque a execução passaria sem o restante da suíte.

<!-- @include: ../../../.fragments/modules/test/modifiers-only.md -->
