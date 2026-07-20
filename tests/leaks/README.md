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

### Open

| Case | B/iter | What is missing |
|---|---|---|
| `value-escaping-by-return` | 96 | Ownership does not travel with a `return`. Releasing in the callee would be wrong — the value escapes — so the caller's scope has to take it over. **Phase 4.** |
| `array-of-static-strings` | 16 | A literal `["a", "b"]` leaks its *buffer*. The elements are not allocations and must not be released, but the buffer holding them is one. The release only knows how to free buffer and elements together, or neither. **Phase 2 follow-up.** |
| `array-inside-object` | 12 | An object is claimed by looking at its *string* fields, so one whose only allocable content is an array is never claimed. Same root as the row below: ownership has to be per field. **Phase 2 follow-up.** |
| `optional-chain` | 8 | A `?.` call allocates twice — the value and the box holding the optional — inside a conditional branch. Ownership is deliberately not recorded there: the scope's release runs after the branches rejoin, and recording it produced LLVM IR where the value did not dominate its release. Register on the merged value instead. **Phase 3.** |
| `object-with-mixed-strings` | 2 | An object whose string fields are part allocated and part static is not claimed at all. The release frees an object's string fields as a group, so claiming it would free the static one. Needs per-field ownership. **Phase 2 follow-up.** |
| `throw-across-scope` | 2 | A `throw` jumps out of the scope, so what was allocated before it is never released — without releasing the thrown value itself. **Phase 4.** |

### Not yet represented

Shapes that are neither closed nor covered by a case. Each needs a program here
before it can be claimed either way:

- `break` and `continue` leaving a loop body that owns values
- A closure that escapes while capturing an owned value
- Nested aggregates: an object holding an array of objects holding strings
- `async` functions whose payload is owned, beyond what the async frame already
  releases
- Monomorphised generic functions returning owned values

## The rule ownership follows today

An aggregate is claimed only when **every** allocable thing inside it came from
an allocation. A literal mixing allocated and static strings is not claimed,
because the release treats an aggregate's strings as a group and freeing a
static one is corruption, not a leak. Leaking the mixed case is the safe side of
that trade, and it is tracked above rather than hidden.

Freeing twice is worse than leaking. Every change here is measured with valgrind
for `Invalid free` as well as for bytes lost, and a category is promoted to
`clean/` only when both are zero.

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

A fourth, about method rather than tooling: the aggregate figure for
`../hello-tyrus` is a poor metric, because it runs each example once. A
per-iteration leak barely shows there. `src/memory/examples.tyr` exists to
repeat allocating work for exactly that reason, and it is what surfaced
`combined-operations`, which this per-category corpus had missed — and whose
cause turned out to be an array literal used as a method receiver, a shape every
isolated case had accidentally avoided.
