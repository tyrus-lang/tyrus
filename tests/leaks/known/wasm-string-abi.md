# Open: a runtime-built `string` does not cross the wasm32 C ABI

Not a leak, and there is no `.tyr` case: the program never links, so there is nothing to measure. It is recorded here because this directory is where open, reproducible defects live, and because it is the one thing blocking the playground.

Reproduce it with `scripts/wasm --check`.

## Symptom

```
wasm-ld-17: error: function signature mismatch: tyrus_print_str
>>> defined as (i32, i64, i32) -> void in main.o
>>> defined as (i32, i32) -> void in libtyrus_runtime_wasm.a
```

`wasm-ld` is only warning. `--fatal-warnings` (`src/main.rs`) promotes it on purpose: otherwise `wasm-ld` links a stub that traps when called, and the mismatch reaches a user as an unexplained `unreachable` instead of a build error naming the function.

## What fails and what does not

Measured, not assumed:

| program | wasm link |
|---|---|
| `console.log("hello")` | **links** |
| `console.log('hello')` | **links** |
| `console.log(a + "llo")` | **fails** |
| ``console.log(`n=${n.toString()}`)`` | **fails** |

A string *literal* never reaches `tyrus_print_str` — its length is known at compile time and it prints through a different path. Every string built at run time does reach it, which is why concatenation and interpolation fail together while quotes of either kind are irrelevant. The quoting style was a red herring; the dividing line is compile-time versus run-time text.

## Cause

`TyrusString` is `{ ptr, bytes: u32, chars: u32 }`.

| target | size | how the C ABI passes it |
|---|---|---|
| x86-64 | 8 + 4 + 4 = **16 bytes** | two registers — which is exactly why codegen models it as `{ptr, i64}`; see the module documentation in `crates/tyrus-codegen/src/string_repr.rs` |
| wasm32 | 4 + 4 + 4 = **12 bytes** | **indirectly**: the caller spills it and passes the address |

Rust follows the wasm ABI. Codegen does not — it flattens the struct into `(i32, i64)` the way it does natively. The two disagree about how the value travels.

This is a consequence of the representation change. While a `string` was a bare `*const c_char`, one pointer crossed both ABIs identically and the question never came up. The playground worked on `main` for that reason.

## Scope

Counted from the source, not estimated:

- **134** `declare_libc_fn` sites take a `string` as an argument
- **28** more return one

A given program only trips over the entry points it actually calls, so fixing one surfaces the next. The set to fix is all of them.

## Two ways to close it, and the trade-off

**A — pass indirectly on wasm.** `string_abi_type()` becomes a pointer on the wasm target, arguments are spilled to a stack slot and passed by address, returns become `sret` out-parameters. Matches what Rust already does, changes nothing natively. Cost: the calling convention becomes target-conditional at every one of the 162 sites, and codegen currently assumes one convention for the value everywhere.

**B — flatten the boundary explicitly, on both targets.** Change the runtime signatures from `fn f(value: TyrusString)` to `fn f(ptr: *const u8, lengths: u64)` and have codegen pass the two fields it already has (`string_data_ptr` and the packed word). This removes the struct from the calling convention entirely, so no ABI has an opinion about it. Works unchanged on x86-64 — two scalars still travel in two registers, exactly as today — and needs no per-target branching, which also preserves the property that `tyrus-runtime` and `tyrus-runtime-wasm` compile from one shared source.

**B looks better** and is the same order of work. A is a target-conditional calling convention; B is a signature change with no conditionals. B also keeps `shared_symbols_agree_on_their_signature` meaningful, since both runtimes keep identical signatures.

Neither is a patch. Both were left undone deliberately rather than started and abandoned mid-way.

## A gate has to come with the fix

Three guards exist and **none of them catches this**, all for the same reason — they stop before the link:

- `shared_symbols_agree_on_their_signature` compares the two runtimes' *declared* signatures against each other. Both are `TyrusString`; they agree. It cannot see what codegen emits.
- `crates/tyrus-codegen/tests/wasm_target_ir.rs` emits and verifies IR for both targets. The IR is valid; the disagreement is with the staticlib, which the test never links.
- `cargo check --workspace` compiles the crate. Compiling is not linking.

The error only exists once `wasm-ld` joins the two objects. `scripts/wasm --check` does that today and is the seed of the gate; making it a test that CI runs is what stops this class from reaching users again.

## Work order

1. Add a link gate first — a test that runs `wasm-ld` against the real staticlib for a program using a run-time-built string. Without it, 162 sites get changed blind, which is how this reached a user in the first place.
2. Pick A or B. B recommended.
3. Convert the signatures and the call emission together; the gate turns green exactly once both sides agree.
4. Re-run `scripts/wasm --check`, then the playground's own examples.

## Already true, so it does not need redoing

- `crates/tyrus-runtime-wasm` compiles for `wasm32-unknown-unknown` against the new representation. Getting there needed two fixes that are in place: `tyrus-string` declares `malloc`/`free` itself instead of reaching through the `libc` crate, which has no such functions for a target with no libc; and the sandbox gained its own `tyrus_print_str`, writing the recorded byte count into the playground's buffers rather than through a `FILE*` that does not exist there.
- The 51 stub signatures that had drifted are aligned, and the parity test passes.
- `scripts/wasm` builds the staticlib. Nothing built it before, which is why the one the playground linked was weeks old — the first symptom, and the one that hid the real problem underneath.
