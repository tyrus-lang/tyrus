# `throw` of an allocating template inside a branch does not build

Not a leak: a valid program the code generator refuses, found while closing the leaks around `expect(...).rejects` and `expect(...).resolves`. It is here because the cause is the same ownership bookkeeping the rest of this corpus measures, and whoever fixes that will want the case.

## Reproducing

```tyrus
const boom = (text: string): void throws string => {
    if (text.length > 0) {
        throw `x ${text.toUpperCase()}`;
    }
};
```

```
error[codegen]: invalid LLVM IR: "Instruction does not dominate all uses!
  %toUpperCase = call { ptr, i64 } @tyrus_string_to_upper({ ptr, i64 } %text2)
  store { ptr, i64 } %toUpperCase, ptr %native.cleanup.owned, align 8"
```

Every part is load-bearing. The same `throw` outside an `if` builds and runs, as does `throw text.toUpperCase();` inside one: the allocating call has to be *nested* in the thrown expression, and the `throw` has to end a branch.

## Why

`emit_throw` forgets the pending-owned registration of the value it throws, since that value travels to the handler and the throw/catch ownership bit decides its fate. A call nested inside that expression is a separate pending registration, and nothing forgets or releases it. It is swept later, wherever the builder is by then: after a `throw` ends the branch, that is the block following the `if`, which the branch does not dominate.

## What was tried

Sweeping the pending results in `emit_throw` itself, right where `emit_recoverable_runtime_error_cleanups` does before unwinding. It does not help: the offending registration is not the one that sweep reaches, and the same invalid IR comes out. The fix has to find where this temporary is actually recorded, which is a separate piece of work from the ownership defects closed alongside it.

## Scope

No `tyrus:test` path reaches it: the failure messages the matchers throw interpolate bindings, not calls. The two leaks that *were* closed here are covered by `clean/closure-owned-local` and `clean/promise-resolve-owned-payload`.
