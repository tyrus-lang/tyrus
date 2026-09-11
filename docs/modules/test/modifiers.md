---
title: Modifiers
description: Skip, focus, and plan tests.
---

# Modifiers

<SignatureBlock>test.skip(name: string, callback: () =&gt; void): void</SignatureBlock>

<SignatureBlock>test.only(name: string, callback: () =&gt; void): void</SignatureBlock>

<SignatureBlock>test.todo(name: string): void</SignatureBlock>

<SignatureBlock>describe.skip(name: string, callback: () =&gt; void): void</SignatureBlock>

<SignatureBlock>describe.only(name: string, callback: () =&gt; void): void</SignatureBlock>

`test.skip` lists a test as skipped without running it; its callback still has to compile. `describe.skip` skips every test in the suite, and the suite hooks do not run.

`test.todo(name)` lists a test that has not been written yet. Skipped tests and todos are counted separately in the summary.

`it` accepts the same modifiers, and so does an aliased import such as `import { test as check } from "tyrus:test"`. `test.each`, `test.concurrent` and `test.fails` are not implemented yet and are reported as compile errors.

<!-- @include: ../../.fragments/modules/test/modifiers.md -->

## Focus with `.only`

When any test or suite in a program is focused with `.only`, only focused tests run and the others count as skipped. `.skip` wins over `.only`: focusing never runs a test that was skipped on purpose. `tyrus test --ci` refuses to run a file that contains `.only`, because the run would pass without the rest of the suite.

<!-- @include: ../../.fragments/modules/test/modifiers-only.md -->
