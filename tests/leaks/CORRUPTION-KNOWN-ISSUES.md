# Corruption findings not covered by the leak corpus

`scripts/leak-check` treats corruption (an invalid free, an invalid read/write) as an unconditional failure — including for `known/`, which is otherwise allowed to leak. A corruption case therefore cannot live in `known/` as a `.tyr` file: adding one would break `scripts/validate` outright. This file exists to record a corruption bug found and confirmed real, but not yet root-caused to a specific fix, so it is not lost between sessions.

## Top-level `const` array double-freed by an unrelated `throws` function

**Found**: while chasing the sync long-tail of `hello-tyrus`'s valgrind run, investigating `runValidatorDecoratorExamples` (8 bytes "definitely lost" in the full aggregator). The leak investigation surfaced a much more serious, unrelated bug in the same area.

**Reproduction** (freshly written, uses none of this session's other fixes):

```tyrus
interface SignupInput {
    @minLength(3)
    name: string;
}

const allowedRoles: string[] = ["admin", "user"];

const setup = (): void throws ValidationError => {
    const input: SignupInput = {
        name: "Ada",
    };
    console.log(input.name);
    console.log("assert:", "Ada");
};

const main = (): void => {
    try {
        setup();
    } catch (e: ValidationError) {
        console.log("caught");
    }
};
```

Running this under valgrind:

```
==== Invalid free() / delete / delete[] / realloc()
====    by 0x...: main
====  Address 0x... is 0 bytes inside a block of size 16 free'd
====    by 0x...: setup
====    by 0x...: main
====  Block was alloc'd at
====    by 0x...: main
```

A 16-byte block (`allowedRoles`'s own `["admin", "user"]` array buffer, 2 pointers) is allocated inside `main`'s own compiled body, freed once inside `setup` — a function that never references `allowedRoles` anywhere in its source — and then freed a second time by `main` itself. `abort()`s with `free(): double free detected in tcache 2` when run directly (not just under valgrind).

**What was ruled out** (each confirmed by direct bisection, not guessed):

- The `@minLength(3)` decorator alone, without a top-level `const` array, does not reproduce it.
- A top-level `const` array alone, without any decorated interface, does not reproduce it.
- A decorated interface constructed directly inside `main` (no separate function) does not reproduce it — a *second*, separate `throws` function is required.
- `enum`-typed elements are not required — a plain `string[]` reproduces identically.
- `allowedRoles` never needs to be read or referenced anywhere — merely declared.
- None of this session's fixes (the `ReleasePlan::Box` null-check, the crypto/env/process.argv registrations, the `Type::Str`/`Type::Array` `removed_direct` additions to `emit_async_cleanup_source_expression`, the unbound-closure-discard fix, or the `Optional` `Assign`-reassignment box registration) touch decorator/validator codegen, `throws`-function scope handling, or top-level `const` initialization — this appears to be pre-existing, not a regression from this window.

**Working hypothesis, not yet confirmed**: `main`'s prologue is where top-level `const` initialization is compiled (confirmed — the allocation site is literally `main`, not a runtime helper). If the scope stack (`vars`/`owned_native_vars`) used to track ownership is not fully isolated between the compilation of separate top-level functions — e.g. a `throws` function's own scope-exit/error-path cleanup walks a scope index that, at the point `setup` is compiled, still corresponds to whatever `main`'s own module-level scope pushed for `allowedRoles` — a nested function's cleanup could reach back into an outer function's scope and free something it does not own. This has not been traced to an exact line; it needs dedicated investigation into how scopes are pushed/popped across separate function compilations sharing one `Codegen` instance, particularly around `throws`/exception-handling codegen.

**Why it didn't show up in the full `hello-tyrus` run**: the equivalent real shape (`allowedRoles: Role[]`, actually used by `@in(allowedRoles)` elsewhere in the same file, inside `runValidatorDecoratorExamples` called via `runValidatorBatch`) produced no invalid-free report in that run's valgrind output. The double free is a real, deterministic glibc-detected condition once triggered directly (`abort()`s immediately) — the most likely explanation is that the specific combination of prior heap allocations in the full aggregator changes whether the same code path is actually reached, or whether the freed block happens not to be re-detected as double-freed by tcache in that exact allocation history, not that the bug is absent. Do not treat a clean `hello-tyrus` valgrind run as proof this class of bug is fixed; the isolated repro above is the reliable way to check it.

**Status**: not fixed. Needs a dedicated investigation session into scope-stack isolation across function compilations, especially for `throws` functions. Do not add a `.tyr` file for this to `tests/leaks/known/` — it would fail `scripts/leak-check` (and `scripts/validate`) on the corruption check regardless of directory, since corruption is checked before any byte count.
