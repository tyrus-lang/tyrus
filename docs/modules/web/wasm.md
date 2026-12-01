---
title: WebAssembly
description: Compile and execute native WebAssembly modules in Tyrus Web.
---

# WebAssembly

Tyrus Web provides native compilation and runtime execution of WebAssembly (`.wasm`) binary modules without requiring external C toolchains or third-party bundlers.

## Automated Directory Discovery

When your project contains a `src/wasm/` folder, `tyrus build` automatically discovers every `.tyr` file inside it and compiles each one directly into a standalone WebAssembly binary:

```text
src/
  wasm/
    math.tyr   -> compiled to public/wasm/math.wasm
    crypto.tyr -> compiled to public/wasm/crypto.wasm
```

Source files in `src/wasm/` remain clean and are never overwritten with binary output.

## Compiling WebAssembly Modules

In `src/wasm/math.tyr`:

```tyrus
export const fib = (n: i32): i32 => {
    if (n <= 1) {
        return n;
    }
    return fib(n - 1) + fib(n - 2);
};

export const sum = (n: i32): i32 => {
    let total: i32 = 0;
    let i: i32 = 1;
    while (i <= n) {
        total = total + i;
        i = i + 1;
    }
    return total;
};
```

When building your project, the Tyrus LLVM WebAssembly backend emits clean native WebAssembly bytecode with exported functions.

## Loading and Execution: loadWasm

`loadWasm` fetches, instantiates, and binds exported WebAssembly functions into a clean Tyrus object. It fulfills with `Ok(module)` on success and `Err(error)` for fetch, HTTP, or instantiation failures:

<SignatureBlock label="Signature">loadWasm&lt;T&gt;(url: string, imports?: unknown): Promise&lt;Result&lt;T, WebError&gt;&gt;</SignatureBlock>

```tyrus
import { signal, loadWasm, WebError } from "tyrus:web";

interface MathModule {
    fib(n: i32): i32;
}

export const WasmDemo = () => {
    let [result, setResult] = signal<i32>(0);

    const calculate = async () => {
        const loaded: Result<MathModule, WebError> = await loadWasm<MathModule>("math");
        match (loaded) {
            Ok(wasm) => { setResult(wasm.fib(20)); }
            Err(error) => { console.error(error.code, error.message); }
        }
    };

    return (
        <div>
            <p>Fibonacci(20) = {result}</p>
            <button onClick={calculate}>Compute in WASM</button>
        </div>
    );
};
```

`loadWasm` resolves bare module names (such as `"math"`) to `./public/wasm/math.wasm` automatically.

Pass the optional `imports` object when a module needs custom WebAssembly imports. Its `env` entries are merged with Tyrus's default `tyrus_panic` import.
