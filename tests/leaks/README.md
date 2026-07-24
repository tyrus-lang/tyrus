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

### Open

| Case | B/iter | What is missing |
|---|---|---|
| `array-of-static-strings` | 16 | The buffer of `["a", "b"]` is an allocation and its elements are not. `ReleasePlan::Buffer` expresses the release exactly, and claiming it *still* aborted every example in `../hello-tyrus` with a double free — the buffer escapes into a callee that frees it. Blocked on escape analysis. **Phase 4.** |
| `optional-chain` | flat 8 bytes (was 2,408 total in the corpus case, 100 iterations — no longer scales with iterations at all) | Narrowed to a non-scaling residue. Three fixes: the payload inside a `??`'s box is released for the one provable shape (`left?.method() ?? fallback`, directly) by discarding it after cloning; `emit_async_cleanup_source_expression` was taught to recognize a coalesce as an owned expression at all (it silently never freed one before, for any type); and the box's own registered plan changed from a flat `Value` to `Deep`, so a `?.` result bound to a name *without* `??` now recurses into its payload too, via the same glue a plain scope-owned optional already used — closing what used to be the file's largest remaining leak. A separate, previously-unregistered `OptionalFieldAccess` box was also wired up (`Value`, since a struct field's provenance is unprovable). What is left is `emit_optional_box` — the shared helper wrapping a bare value into `T?` — never registering its own box; two attempts at registering it were reverted after each broke a different IR snapshot test the same way the original box-release attempt once did (some of its callers use the result inside a branch a caller later merges into a phi). Flat and non-scaling, a different order of problem from everything else in this file. |
| `refused-owned-return` | 96 | The price of the refusal above, kept visible. A callee that allocates on one path and returns a parameter on the other is refused outright, so what it allocates leaks. Closing it needs per-path analysis. |

### Not yet represented

Shapes that are neither closed nor covered by a case. Each needs a program here
before it can be claimed either way:

- Nested aggregates: an object holding an array of objects holding strings
- `async` functions whose payload is owned, beyond what the async frame already
  releases
- Monomorphised generic functions returning owned values

### A crash found along the way, not a leak

`throw "a".toUpperCase();` — an allocating call thrown directly, never bound to
a name — fails to compile: `error[codegen]: invalid LLVM IR: "Instruction does
not dominate all uses"`. Confirmed pre-existing, not a regression from the work
above: it reproduces identically with the throw-ownership feature's decision
forced to `false`, so the ownership bit is not the cause. Every other case and
example in this corpus and in `../hello-tyrus` throws a bound local instead, so
this exact shape had never been exercised. Left uninvestigated — it wants its
own pass rather than a fix folded into this one — but recorded here so it is
not lost.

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
a callee belongs to the callee, and the scope that built it must not release it
however precisely it can describe the release. That is what blocks
`array-of-static-strings`, and it is the analysis Phase 4 is about.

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
