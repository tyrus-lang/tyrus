---
title: Ownership and Borrowing
description: Move semantics, Copy values, immutable and mutable borrows, lifetimes, nullable values, and deferred initialization.
---

# Ownership and Borrowing

Tyrus uses concise syntax and enforces ownership rules at compile time.

## Move and Copy

Non-Copy values such as `string` move on assignment. The original binding becomes invalid after the move.

::: danger error
<!-- @include: ../.fragments/language/ownership/move-copy.md -->
:::

::: danger error
<!-- @include: ../.fragments/language/ownership/moved-value-diagnostic.md -->
:::

Primitive values such as `i32`, `i64`, `f32`, `f64`, and `boolean` are Copy and remain usable after assignment.

<!-- @include: ../.fragments/language/ownership/copy-primitives.md -->

Function calls pass read-only arguments without consuming ordinary non-Copy caller bindings. Explicit references are available when an API needs to expose borrowing.

### Moving a Field

Reading an element, as in `const first = items[0];`, does not move it out of the array. The binding keeps the value it read: replacing the element, removing it or assigning a new array to `items` afterward does not change `first`. A value assigned to a binding declared outside the current block also stays valid after the block ends.

Binding a non-Copy field, as in `const path = current.pathname;`, moves that field out of `current`. The other fields stay usable, but `current` as a whole does not: passing `&current` or calling a method on it afterward is `E0382`, which points at the use and labels the expression that moved the field. Reading a field in place, as an argument to `print`, in a template string, or as JSX text, does not move it. To keep the whole value usable, borrow the field instead of moving it; the editor offers this as a Quick Fix:

<!-- @include: ../.fragments/language/ownership/moving-a-field.md -->

### Closures Own What They Capture

A closure that can outlive the function that creates it takes ownership of every non-Copy binding it mentions, so the binding is moved when the closure is created. Using it afterward is `E0382` with the mention inside the closure labeled as the capture. Use the binding before the closure is created, or give the closure its own copy:

<!-- @include: ../.fragments/language/ownership/closure-captures.md -->

A closure that every mention only calls stays inside its function, so it borrows instead: it reads and writes the bindings themselves, and they remain usable after it is created. The same goes for the callback of an array method such as `forEach`. A closure captures from every function around it, at any depth.

## Borrowing

<!-- @include: ../.fragments/language/ownership/borrowing.md -->


A borrow may take a part of a value: `&basket.label` borrows the field. The reference reads through `basket`, so `basket` is what stays borrowed, and assigning to it while the reference is live is refused. Borrowing two different fields at once is refused for the same reason, which is stricter than it has to be and never wrong.

<!-- @include: ../.fragments/language/ownership/borrowing-a-field.md -->
You may have many immutable borrows or one mutable borrow, never both at the same time. Temporary borrows end at the end of the statement. A stored borrow ends at the last point its binding is mentioned, not at the closing brace: once nothing reads the reference again, the value it pointed at is free to be assigned, borrowed mutably, or moved, even though the binding is still in scope. A mention inside a loop body or captured by a closure counts, and keeps the borrow alive for as long as that construct can run. A mention inside a `defer` or `errdefer` body keeps it alive to the closing brace, wherever the finalizer is written, because that is where the finalizer runs. References cannot outlive the value they point to.

Inside an `async` function a borrow behaves the same way, with one added rule: it may not still be live at an `await`. Holding one across a suspension is rejected, "borrow `b` of `a` crosses `await`", which is also what makes borrows cheap there, since the state machine keeps the borrowed bytes in its frame and releases none of them.

### Writing Through a Mutable Reference

A `&mut T` parameter or binding points at the value it borrows, so every write through it reaches that value: assigning to it, assigning to one of its fields or elements, calling a mutating method such as `push`, or replacing it whole. No `mut` is needed on the parameter for this, since `mut` only makes a function's own copy writable. A `&mut` binding is passed on as it is, as in `transfer(account, 5)` inside a function that received `account: &mut Account`. Assigning to a `&mut T` binding takes a value of type `T`.

<!-- @include: ../.fragments/language/ownership/writing-through-a-mutable-reference.md -->

A shared reference `&T` only reads: writing through it is `E0384`, even when the parameter is declared `mut`. Declare it as `&mut T` and borrow the value with `&mut` to change it.

::: danger error
<!-- @include: ../.fragments/language/ownership/writing-through-a-shared-reference.md -->
:::

A `&mut` reference needs a place to write back to: a variable, a field or an element. Borrowing the result of an expression, such as a call or a ternary, is `E3316`. Store the value in a variable and borrow that variable.

A closure that only runs inside the function that received the reference, such as one bound to a `const` and called there, writes through it like any other code. A closure that may outlive the function, because it is returned or stored, cannot capture a `&mut` reference, which is `E3317`:

::: danger error
<!-- @include: ../.fragments/language/ownership/mutable-reference-captured-by-a-closure.md -->
:::

## Non-Lexical Lifetimes (NLL)

Tyrus implements Non-Lexical Lifetimes (NLL). Instead of keeping borrows alive until the closing curly brace of their lexical block (`}`), the borrow checker builds a Control Flow Graph (CFG) and uses backward dataflow liveness analysis to release loans immediately after their last actual use.

### Mutable Borrow Followed by Mutation

A mutable borrow releases the original variable as soon as the reference is no longer read:

<!-- @include: ../.fragments/language/ownership/nll-mutable-borrow.md -->

Without NLL, `r` would remain live until the enclosing scope closed, rejecting `x += 1`.

### Borrows Inside Conditional Branches

Loans taken inside an `if` branch expire when that branch finishes or ceases to use them, freeing the outer value:

<!-- @include: ../.fragments/language/ownership/nll-conditional-branches.md -->

### Move After Borrow

Once a borrowed reference is no longer accessed, the owned value can be moved or consumed:

<!-- @include: ../.fragments/language/ownership/nll-move-after-borrow.md -->

### Assigning Through a Reference

A mutable reference keeps pointing at the value it was created from. Assigning to it writes to that value, so a binding for another target is a new reference:

<!-- @include: ../.fragments/language/ownership/nll-reassignment.md -->

### Escape Prevention

NLL only shortens lifetimes to where references are actually needed; it never allows a reference to outlive its owner. Returning or storing a reference to a local variable that leaves scope is strictly rejected:

::: danger error
<!-- @include: ../.fragments/language/ownership/nll-escape-prevention.md -->
:::

::: danger error
<!-- @include: ../.fragments/language/ownership/nll-escape-prevention-diagnostic.md -->
:::

### Changing a Borrowed Collection

A reference to an element, and a callback that visits the elements, both need the collection to stay as it is. Changing it while either is alive is refused with `E0506`:

::: danger error
<!-- @include: ../.fragments/language/ownership/borrowed-collection.md -->
:::

::: danger error
<!-- @include: ../.fragments/language/ownership/visited-collection.md -->
:::

A `for...of` loop may change its own array: it visits the elements the array had when the loop started.

<!-- @include: ../.fragments/language/ownership/visited-collection-fixed.md -->

A reference passed to a function is lent only until the call returns, unless the function returns a reference to it:

<!-- @include: ../.fragments/language/ownership/loan-ends-with-call.md -->

## Nullable Values

tyrus has no `undefined`, and user code should not use `null` as a normal initializer. Nullable values use `T?`, optional fields, optional parameters, external boundaries, narrowing and `??`.

<!-- @include: ../.fragments/language/ownership/nullable-values.md -->

Forced unwrap (`value!`) is intentionally discouraged and diagnosed by language tooling; prefer explicit narrowing or fallback values.

## Deferred Initialization

<!-- @include: ../.fragments/language/ownership/deferred-init.md -->

The compiler runs definite-assignment analysis and rejects reading a `let x: T;` binding before every path assigns it. `const` bindings must be initialized where they are declared.
