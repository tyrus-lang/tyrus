# Leak corpus

Every program here is compiled and run under valgrind by `scripts/leak-check`,
which `scripts/validate` calls.

- **`clean/`** — must report `definitely lost: 0 bytes`. A category that has
  been fixed lives here, and any regression fails the run.
- **`known/`** — still leaks. The script requires these to *keep* leaking: when
  one stops, it tells you to move the file to `clean/`, so a fix is never
  merged without locking it in.

`known/` shrinking to empty is the definition of done.

Programs are wrapped in a throwaway project by the script, so a file here is
just the body of `src/main.tyr`. Each one loops 200 times: a leak of a few bytes
per operation is invisible in a single run and fatal in a loop or a long-running
server, so repetition is what makes it measurable.

## Why a leak here matters

The failure mode is not untidiness. Every open category below leaks **per
iteration** — measured at 20 and 200 iterations, all scale exactly 10× — so the
cost grows without bound in a loop or a server. Leaking at process exit would be
harmless; the operating system reclaims it.

## Registry

### Closed

| Case | Was | Cause |
|---|---|---|
| `allocating-string-methods` | 4 B/iter | A method building a fresh string handed the allocation to the caller and nothing recorded the ownership. |
| `allocating-array-methods` | 32 B/iter | Same, for methods returning a new array. |
| `array-bound-to-a-name` | 32 B/iter | A call with an expected type (`const xs: i32[] = …`) is emitted by a different path than one without, and only the second recorded ownership. |
| `split-result` | 24 B/iter | `split` is the one string method returning an array, and the ownership recorded for it described a `string` rather than a `string[]`. |
| `map-and-set` | 96 B/iter | `new Map()` and `new Set()` own a native hash table that nothing released. |
| `string-inside-array` | 8 B/iter | The array literal now claims itself when every element was an owned allocation. |
| `string-inside-object` | 2 B/iter | Same rule through interface fields. |
| `combined-operations` | 12 B/iter | An array literal used as a method receiver (`[1, 2, 3].map(...)`) leaked its buffer: only a literal bound to a name was claimed, and every isolated array case happened to bind first. |
| `early-return-and-copy-values` | — | Guards the shape rather than a past bug: an early return must release what the scope owns without releasing what it hands back, and `Copy` values must never be released. |
| `array-inside-object` | 12 B/iter | An object's array field was consumed as owned and then released by nobody, because the release only ever looked at *string* fields. Closed by `ReleasePlan::Fields`. |
| `object-with-mixed-strings` | 2 B/iter | An object mixing an allocated and a static string could not be claimed while the release freed its strings as a group. Closed by `ReleasePlan::Fields`, which names the fields to free. |
| `break-and-continue` | 3 B/iter | A `break` or a `continue` terminates the block, so the scope cleanup on the fall-through path never ran. It now unwinds *partially* — to the loop body's scope and no further, since the loop's own bindings outlive the jump. |
| `value-escaping-by-return` | 96 B/iter | A `Map` returned from a function was released by nobody: the callee gives it up correctly, and the caller did not take it over. The caller now claims it, but only from a callee that provably allocated what it returns. |
| `closure-captures-owned-value` | 13 B/iter | A closure bound at its literal site stored the *pointer* of an owned capture in its environment, and reading it after the outer scope freed it was a use-after-free — a wrong answer, not a leak. The environment now clones each owned capture, as the async closure path already did, and a generated destructor releases the clone at scope exit. |
| `closure-escapes-by-return` | 8 B/iter | A closure returned from a function and only ever called by its binding. The clone fix made its answer correct; the environment then leaked because the closure value carried no way to reach its destructor. Closed by carrying the destructor in the environment header and releasing the binding at scope exit. |
| `closure-reference-counted` | 56 B/iter | A closure aliased by a second binding, passed to a function, returned as a parameter, or captured by an escaping closure shares one environment among several owners. The environment header carries a reference count: each copy that adds an owner retains, each owner releases at scope exit, and the last release frees it. This replaced an escape analysis that could only own a closure proven never shared, and it is what freed these shapes exactly once rather than leaking or, in an earlier attempt, freeing twice. |
| `closure-async-bound` | 4 B/iter | An async closure has no reference-count header — its lifetime is the async state machine's — so it is released through its own destructor. Guards the split from the synchronous reference-count path, which otherwise wrote a decrement over a capture: an invalid write the whole test suite missed. |
| `async-owned-captures-multiple` | — | Guards independent owned environments for multiple async closures that suspend and coexist in one outer frame. |
| `async-owned-payload-transfer` | — | Guards recursive payload clone/drop through `return await`, direct Promise adoption, consumption, and discard. |
| `async-cancellation-owned-frame` | — | Guards settlement-once cancellation, propagation through `await`, retained owned locals, and final frame destruction. |
| `throw-value-provenance` | 2 B/iter | A `throw` released nothing at all, unlike `return`; it now releases what its scope owns, and additionally the thrown value itself once the handler is done with it — decided at the throw site (a fresh allocation or a local proven to hold one) and carried across as a runtime bit, since one `catch` can be reached by several `throw`s, owned and not. |
| `throw-rethrown-from-catch` | 2 B/iter | Rethrowing a caught value asked the ownership question again, and a catch binding is never registered as owned, so it always answered "not owned" — the runtime bit the original `throw` set was never consulted. Each `string`-typed `catch` now remembers where its bit lives, and a `throw` of exactly that binding loads it instead of recomputing; a chain of rethrows three handlers deep still frees exactly once. |
| `array-literal-passed-to-a-callee` | 0 (was 8) | Existed to guard the double free documented under `array-of-static-strings`, not to track its own leak — the remaining bytes were promise machinery. They disappeared, apparently as a side effect of reference-counting closure environments; confirmed by measurement, not by tracing the exact call site. Kept in `clean/` as the same guard. |
| `array-of-static-strings` | 16 B/iter | The buffer of `["a", "b"]` is an allocation and its elements are not; `ReleasePlan::Buffer` expresses the release exactly. Two earlier attempts at claiming it each aborted every example in `../hello-tyrus`, blamed on the buffer escaping into `Promise.all([...])`, which was thought to free it. Re-examined later: `Promise.all`'s own runtime never frees the caller's buffer — it borrows it and makes its own copy — and reconstructing both original crashes now measures zero leaks and zero invalid frees. Whatever caused the aborts is gone, most plausibly as a side effect of other work this session, the same way `array-literal-passed-to-a-callee` closed on its own. |
| `optional-chain` | 0 (was 2,408 total, 100 iterations) | Four fixes, closing every shape in the file. The payload inside a `??`'s box is released for the one provable shape (`left?.method() ?? fallback`) by discarding it after cloning; `emit_async_cleanup_source_expression` was taught to recognize a coalesce as an owned expression at all (it silently never freed one before, for any type); the box's own registered plan changed from a flat `Value` to `Deep`, so a bound-without-`??` result recurses into its payload too; a previously-unregistered `OptionalFieldAccess` box was wired up (`Value`, a struct field's provenance being unprovable). The last, non-scaling residue — a bare literal boxed by the shared `emit_optional_box` helper, which never registered its own release — closed at the one place proven safe regardless of what branching happens inside that helper: the binding, right after `emit_expr_as` returns a value, since a callee's return always dominates its own call site by construction. Two earlier attempts to register *inside* `emit_optional_box`/`emit_expr_as` each broke a different IR snapshot test the same way the very first box-release attempt in this file did (a numeric-range check and a `&&=`/`||=`/`??=` short-circuit assignment both use the box inside a branch a caller later merges into a phi) and were reverted rather than landed half-validated. |
| `refused-owned-return` | 96 B/iter | A callee that allocates a `Map`/`Set` on one path and returns a parameter on another was refused outright by an all-or-nothing analysis, so what it allocated leaked. Closed with a per-return, per-branch analysis (`return`s classified inline at their lexical point, with the `owned` set cloned per `if`/`else` branch so a same-named allocation in one branch cannot vouch for a differently-provenanced one in a sibling) feeding a thread-local `i1` (`tyrus.return.owned`) the callee writes at each `return` and the caller reads immediately after the call — a load that trivially dominates everything after it. Tracked separately from `ReleasePlan` (`conditionally_owned_vars`, released by runtime bit rather than static plan) so an all-or-nothing owned function is unaffected. Building it found a real double free: reassigning a binding that already held a conditionally-owned value segfaulted, because the existing native-ownership reassignment path only releases a binding's previous value when the *new* value is itself a pending *native*-owned result, never saw a conditionally-owned pending result, and left it to be swept as an abandoned temporary while the binding's own tracking entry still pointed at the reused bit — fixed by giving reassignment its own conditional-ownership path, mirroring the native one exactly. |
| `conditionally-owned-return-not-propagated` | 96 B/iter | `refused-owned-return`'s runtime bit stopped at the first hand-off: a function returning a conditionally-owned call's result unchanged (`const inner = conditional(...); return inner;`) was classified as neither all-owned nor conditionally-owned, since `inner` was bound from a call rather than an allocating expression, so nothing registered its return and the caller treated it as borrowed. Closed with a third `ReturnOwnership::Forwarded` classification (alongside `Owned`/`Borrowed`): a return whose name, or whose expression directly, came from a call already known to be all-owned or conditionally-owned. `allocates` now also recognizes a call to a function in `fn_owned_returns`, which closed the identical gap for a wrapper of an unconditionally-owned function too — a shape this corpus had no case for before, found while scoping this one. At codegen, a `Forwarded` return does not write a fresh constant to the bit: it re-reads the inner call's own bit and stores that onward, so ownership survives any number of chained wrappers. |
| `map-get-optional-box` | 4 B/iter | `tyrus_map_get` always mallocs a fresh box for its result, hit or miss, and nothing claimed it: the general owned-container check at a call site reacts to a `FnCall`, not a `MethodCall`, and `get`'s own type hint is already `Optional`, which is exactly what excludes it from the bare-literal-box path in `VarDecl` — that path exists for the opposite shape (a bare value coerced *into* `T?`) and declines anything already optional-typed, on the assumption something else claims those. Nothing did, for this one. Found chasing an unrelated leak and confirmed to reproduce on its own. Closed by registering the result where `get` is dispatched (`ReleasePlan::Deep` on `Type::Optional`), the same way an allocating array or string method already registers immediately after its own low-level call — not deferred to the binding, since a `get` result is a single straight-line value with nothing in between to worry about dominance over. |
| `map-and-set-buffer-methods` | 12 B/iter (one `keys()` + one `values()`, one-entry `Map<string, i32>`) | `Map.keys()`/`.values()` and `Set.values()` build their result array through `emit_collection_array`, the same allocating path an array method like `.map()` uses — but an array method is claimed at its own call site right after `emit_array_method` returns, gated on `array_method_allocates`, while Map/Set dispatch to `emit_map_method`/`emit_set_method` and returned directly, bypassing that check entirely. Closed with the same registration `map-get-optional-box` added for `get`: `Type::Array(key)` for `keys`, `Type::Array(value)` for `values`, default `ReleasePlan::Deep` — the plan the array-allocating-method path already uses for an identical shape. `entries` shared the same root cause but leaked three buffers, not one, and was split off into its own case rather than folded in here. |
| `map-entries-buffers` | 28 B/iter (one-entry `Map<string, i32>`) | `emit_map_entries` calls `emit_collection_array` twice internally to build its own temporary keys and values arrays, then builds a third, fresh array of `[K, V]` tuples by copying each field *by value* out of those two — three buffers, none of them claimed. The internal `keys`/`values` arrays' buffers close first, freed right after the copy loop and never their elements (each tuple aliases those pointers by value copy, not a fresh clone). The outer tuple array closes by registering it with the default `Deep` plan, which routes through the async drop-glue system (`async_owned_value_supported` / `emit_async_drop_value_in_place`) — neither had a case for `Type::Tuple` before this; both gained one, mirroring the existing `Type::Named`/`Object` field-walking arm exactly (positional rather than named: skip a `Copy` element, `build_struct_gep`, recurse). The existing array-of-non-Copy-element drop path then walks the tuple array with no further change. Confirmed with valgrind reporting zero heap blocks in use at exit, and confirmed a returned entry's key is still valid — not a dangling alias into a buffer freed out from under it — by reading it back after the call. |
| `throw-unbound-allocation` | did not compile | `throw "a".toUpperCase();` — an allocating call thrown directly, never bound to a name — failed with `error[codegen]: invalid LLVM IR: "Instruction does not dominate all uses"`. The call's own pending native-result registration was never transferred or forgotten by `emit_throw`, so it stayed pending past the throw itself — which crosses into `catch` through a real `setjmp`/`longjmp`, not through this SSA value, since the caught value is reloaded from memory. Some later, unrelated cleanup pass discovered the still-pending entry and tried to free it using the stale SSA handle, at a position structurally unreachable from the block that computed it — a dominance violation LLVM's verifier caught before the program ever ran. Closed by forgetting the pending registration in `emit_throw` right after evaluating the thrown expression, the same thing `emit_null_coalesce` already does for a value it is about to handle itself; the thrown value's actual lifetime is owned by the existing throw/catch runtime bit, not the generic pending-result mechanism. |
| `optional-boxed-allocation-double-free` | aborted, `double free or corruption` | `const label: string? = "a".toUpperCase();` — a value that is itself a fresh allocation, coerced into `Optional` — took the *nested-owned* path in `VarDecl`, cloning the box into the binding's slot and releasing the original via `emit_async_cleanup_source_expression`, which frees a `string` by matching the *shape* of the source expression (`async_owned_string_expression` recognizes `"x".toUpperCase()`) rather than by forgetting the pending registration the call itself created. Two SSA registers held the same runtime pointer: the original call result (still pending, since boxing a value that itself separately registers deliberately declines to also register the box) and a reload of that pointer out of the box's payload slot, a different register by construction — `forget_owned_native_result` matches by exact identity, so freeing the reload never removed the original. Something later swept the still-pending entry and freed the same pointer again. Closed by broadening the type-keyed fallback removal that already existed for this exact problem with a user function's owned result (`owned_user_function_call`) to also cover `async_owned_string_expression`. |
| `nested-owned-array-literal` | leaked both buffer and every element | A `string[]` field built from individually-allocating elements (`["a".toUpperCase(), "b".toUpperCase()]`), inside an object literal returned by a plain function, leaked entirely. A `return` of an `async_owned_value_supported` type clones it and releases the *source* via `emit_async_cleanup_source_expression`, whose `Type::Array(Str)` arm recognized only two shapes for a source array's ownership — every element a static `StrLit`, or a single call already known to return an owned array — and this third shape, several individually-allocating elements in one literal, was neither, so nothing freed the source at all (the caller's independent clone was still released correctly). Closed by recognizing the third shape directly: every element individually provable as an allocation via the same per-element check already used elsewhere. Confirmed at two levels of nesting and through rebind, with valgrind reporting zero heap blocks in use at exit at both depths. |
| `generic-monomorphization` | leaked almost every owned shape touched | `identity<T>`, `wrap<T>`, `chooseFirst<T>`, and `firstItem<T>` each get their own per-instantiation codegen, separate from the synchronous return-ownership machinery and the async drop-glue — but it turned out to reuse the *same* underlying predicates those two already had, rather than needing a subsystem of its own. Two independent gaps, both keyed on `fn_signatures` (populated only for concrete, non-generic functions): `owned_user_function_call` — the predicate every "is this expression provably an owned allocation" check is built on — looked up the callee there to find its return type, and a generic call's callee is still the bare generic name, never a key there; and the general call-site registration resolves a call's result type through `expr_type_hint`, which — confirmed empirically — never resolves a generic call's concrete return type either. Both closed by falling back to a new, read-only `generic_call_return_type`: the same substitution `specialize_generic_function` performs, without creating or caching a specialization. A narrower third gap remained — `wrap<string>`'s wrapping array literal (`[value]`, wrapping a bare parameter whose own provenance cannot be proven locally) built its own buffer fresh but matched neither existing array-literal-ownership shape — closed with an unconditional buffer-only fallback for any other array literal, always safe since that buffer is always its own fresh allocation regardless of what its elements turn out to be. The one shape that never leaked: `identity<Map<string, i32>>`, a handle-shaped type passed by pointer rather than cloned. Confirmed with valgrind reporting zero heap blocks in use at exit across all six shapes. |
| `chained-comparison-owned-terms` | — | Guards the shape rather than a past bug, for the new `a < b < c` chained-comparison sugar (`ExprKind::ChainedComparison`): a shared middle term is emitted exactly once in codegen (an ordinary Rust-level SSA value, reused for both comparisons it takes part in) and flows through the existing single-evaluation ownership machinery unchanged, so nothing new needed to be taught about ownership. Covers an owned (`.trim()`-allocated) middle term used as an unbound temporary inside the chain, and the same shape rebound to a name and reassigned afterward, both across 200 loop iterations. Clean on the first attempt, confirming the "evaluate once, reuse the value" design does not need any bespoke release logic of its own. |
| `tuple-owned-return-clone` | aborted, `munmap_chunk(): invalid pointer` | `const par = f();` for `f(): [i32, string]` returning `[42, "erro"]` corrupted the heap on every call, found while implementing wildcard-discard destructuring. A `return` of an `async_owned_value_supported` type clones the value via `emit_async_clone_value_into` before releasing the source — `emit_async_drop_value_in_place` already had a `Type::Tuple` arm (added for `map-entries-buffers`), but the sibling clone function did not, so a tuple fell through to its catch-all plain `store`: the string field's raw pointer — here the literal `"erro"`'s static constant, never allocated — was copied as-is instead of `strdup`'d. The caller then freed that pointer believing it owned a fresh clone: `free()` on a global constant, not a heap chunk. Closed by giving `emit_async_clone_value_into` a `Type::Tuple` arm, mirroring the drop-side one exactly (positional, skip nothing, recurse per element). Not specific to a literal string field or to destructuring: any function returning a tuple with a non-`Copy` element crashed the same way, whether bound as one name, destructured, or indexed. |
| `tuple-destructure-of-a-direct-call` | build failed, `invalid LLVM IR: "Instruction does not dominate all uses!"` | `const [a, b] = f();` — destructuring the direct return of a call whose tuple carries an owned `string` — left the call's own registered ownership (`record_owned_native_result`) untransferred: `ArrayDestructure`'s codegen only ever copied fields out with `build_extract_value` and never claimed, transferred, or discarded the source registration, unlike `VarDecl` or an object literal's field extraction. The entry stayed pending until whatever next called `discard_owned_native_result` — a bare expression statement, most commonly — freed it through a stale LLVM value reference. Within one function and block that was a silent early free nothing happened to read again; across a function boundary — this destructure as the last statement of an imported, exported function, immediately followed by another top-level function's own codegen — the stale reference no longer dominated anything and the LLVM verifier rejected the module outright. Found building the `wildcard-discard` example below (a destructure with names, no `_` involved — not specific to discard). Closed by taking the tuple's registered plan at the destructure site (`take_owned_native_result`, the same primitive an object literal's field extraction already uses) and redistributing it per element: each non-`Copy` binding becomes its own owner, released at its own scope exit, instead of a dangling reference to the whole tuple. |
| `wildcard-discard` | — | Guards the shape rather than a past bug, for `_` in an array/tuple destructure position (`const [a, _] = pair();`): the parser gives it a synthesized, source-unspellable name (`__tyrus_discard_N`) so it declares nothing a later `_` in the same scope could collide with, but the element is still extracted, stored, and released exactly like any other local when the scope exits. Covers discarding the first element, the second, and both at once (`const [_, _] = pair();`) across 200 loop iterations, each discard releasing an owned `string` the fix above made safe to clone in the first place. |
| `template-format-specifiers` | leaked every numeric/`char` interpolation, format specifier or not | `emit_template_literal` spliced every interpolated value into the final buffer with `%s` and returned that buffer without ever registering it as owned, so nothing claimed it at the binding; separately, every value's own one-use rendering buffer (a float, an integer, a `char`, and — building the new `${x:.Nf}`/`${x:0Nd}` format specifiers — a precision-formatted float or a zero-padded integer) was spliced in and never freed either, on top of the buffer that held it. A plain string interpolation and a `boolean` were already correct by construction (the first aliases the interpolated value's own memory, the second renders from a static `"true"`/`"false"` constant), so neither needed a fix. Closed by tracking which of a part's rendered values are fresh allocations and freeing them right after the final `snprintf` copies their bytes in, and by registering the template's own result the same way an allocating string method claims itself immediately after its own low-level call. Confirmed with valgrind reporting zero heap blocks in use at exit for a bound template, an unbound temporary, and a template nested inside another allocating expression's argument. |
| `mutable-string-reassignment-in-loop` | 2 B/iter (`.toUpperCase()`; a template-literal or `+` concatenation reassignment reproduced the identical shape) | Reassigning a plain (synchronous) mutable `string` local from an allocating expression, inside a loop, leaked every value but the last. `prepare_owned_native_assignment` releases whatever a binding *statically* held before an `Assign` overwrites it, by looking up its registered plan at the one point in the AST where that `Assign` compiles — correct for two separate statements in straight-line code, but a loop compiles the same `Assign` exactly once, so the "previous" value it could ever see was whatever the binding held at compile time, never what a *prior runtime iteration of the same statement* produced. Found chasing a leak while building the format-specifier feature above, and confirmed to reproduce with no format specifier, no template literal, and no destructuring involved. Closed by giving a `let`-declared `string` its own runtime ownership bit (`mutable_string_ownership`), mirroring the async `string_ownership`/`replace_async_string_local` mechanism that already solves the identical problem for a mutable string reassigned across suspensions: released and rewritten on every reassignment, so the release decision follows the value actually there at run time rather than the state of compilation — `owned_native_vars`'s static plan is skipped entirely for a binding tracked this way, so a name is never entered into both and never swept twice. A second, independent gap closed in the same pass: `a + b` (string concatenation) never registered its own fresh buffer as owned at all, in a loop or not — claimed at `emit_binop`'s own call site the same way an allocating string method already claims itself. Confirmed with valgrind reporting zero heap blocks in use at exit across reassignment-in-a-loop, `+` concatenation (as a fresh `const` and reassigned), mixed owned/literal sources across `if`/`else` branches, an early `break`, a `let` redeclared fresh inside the loop body, and reassignment from a destructured tuple element. |

### Open

None. Every case this corpus has represented is closed.

### Tested clean, not previously covered

`async` functions whose payload is an owned aggregate (a struct with a
nested owned `string[]` field, not just a plain string) — through a direct
`await`, relayed through an intermediate `async` function, held across a
second `await` point, gathered via `Promise.all`, and discarded without
binding. All clean: valgrind reported `definitely lost: 0 bytes` and
`indirectly lost: 0 bytes`, only the expected one-time Tokio runtime
overhead ("possibly lost" / "still reachable", constant regardless of
iteration count). Not added as a `clean/` case, since nothing here was ever
broken to guard against — recorded so this shape is not mistaken for
untested.

One related, non-leak limitation found along the way: `Promise.all` does
not support a struct payload yet (`error[codegen]: 'Promise.all' payload
'Tag' is not supported by native code generation`) — a missing feature, not
a leak, so it stayed out of `Promise.all([makeUpperAsync(), ...])` above
instead of blocking this battery on it. Tracked in
`../tyrus-roadmaps/async-await.md` (Fase 12) so it is not lost.

## The rule ownership follows today

Ownership carries a **`ReleasePlan`**, recorded where ownership is *taken* —
the only point at which an allocation is still distinguishable from a static
value. `Deep` releases everything the type says is allocable, `Buffer` releases
an array's buffer and leaves its elements alone, and `Fields` names the fields
of an aggregate to release, each under its own plan.

The plan travels with the *binding*, not the type, because scope cleanup looks a
value up by name and reads its declared type — and a type cannot say whether the
parts were allocated. That is the whole reason this exists: `["a", "b"]` and
`[a.toUpperCase(), b.toUpperCase()]` have the same type and opposite releases.

This replaced an all-or-nothing rule where an aggregate was claimed only when
every allocable thing inside it came from an allocation. Anything mixed was left
to leak, deliberately, because the release freed an aggregate's strings as a
group and freeing a static one is corruption rather than a leak. Naming the
fields is what made the mixed case expressible.

What a plan still cannot say is whether a value **escapes**. A buffer handed to
a callee belongs to the callee, and the scope that built it must not release
it, however precisely it can describe the release. `refused-owned-return`
closed one shape of this — a callee whose `return`s are a genuine per-path mix
of owned and borrowed — through a runtime bit read at the call site rather
than a static plan, and `conditionally-owned-return-not-propagated` closed the
next: that bit now survives being handed onward through any number of
wrappers that return a conditionally-owned call's result unchanged, rather
than stopping at the first one.

Freeing twice is worse than leaking. `scripts/leak-check` fails on an invalid
free or invalid access before it looks at any byte count, in `known/` as well as
`clean/`: a case there is allowed to leak and never allowed to corrupt.

Worse still is a program that stops working. Ownership changes sit on the paths
that leave a scope, so they can break control flow rather than memory: releasing
at a `throw` first reused the cleanup a `return` performs, which also unwinds the
catch contexts, and every `catch` within reach of a `throw` silently stopped
catching while every byte count stayed green. Cases therefore print their results
as `value` / `assert: expected` pairs, and a mismatch fails the run before
valgrind is consulted at all.

## Measurement traps

Three ways a leak figure turned out to be an artefact. All three cost real time:

1. **An empty `main`.** A program that allocates nothing reports zero, and
   `tyrus run` and `tyrus test` both pass. Check that the program produced
   output before believing a zero.
2. **The test binary.** `tyrus test` overwrites `target/<project>` with the
   binary that runs only the `@test` functions. Measuring after it reported 16
   bytes where the real program leaked 6,130. **Always run `tyrus build`
   immediately before valgrind.**
3. **The omitted summary.** With nothing outstanding, valgrind prints "no leaks
   are possible" and omits the summary section entirely. A parser looking for
   the `definitely lost` line has to read its absence as zero.

4. **A corpus of isolated cases.** Every one of the fifteen cases here reported
   zero errors for a change that aborted `../hello-tyrus` on startup with a
   double free. Each case exercises its category alone, and none of them passed
   an array literal to a callee. **A green corpus is not a green build**: run
   `../hello-tyrus` before believing a change to ownership is safe.

A fifth, about method rather than tooling: the aggregate figure for
`../hello-tyrus` is a poor metric, because it runs each example once. A
per-iteration leak barely shows there. `src/memory/examples.tyr` exists to
repeat allocating work for exactly that reason, and it is what surfaced
`combined-operations`, which this per-category corpus had missed — and whose
cause turned out to be an array literal used as a method receiver, a shape every
isolated case had accidentally avoided.
