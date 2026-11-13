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

`loadWasm` fetches, instantiates, and binds exported WebAssembly functions into a clean JavaScript/Tyrus object:

<SignatureBlock label="Signature">loadWasm(url: string): Promise&lt;unknown&gt;</SignatureBlock>

```tyrus
import { signal, loadWasm } from "tyrus:web";

export const WasmDemo = () => {
    let [result, setResult] = signal<i32>(0);

    const calculate = async () => {
        const wasm: any = await loadWasm("math");
        setResult(wasm.fib(20));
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
