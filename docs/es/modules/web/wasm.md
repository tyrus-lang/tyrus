---
title: WebAssembly
description: Compile y ejecute módulos nativos de WebAssembly en Tyrus Web.
---

# WebAssembly

Tyrus Web proporciona compilación y ejecución nativa de módulos binarios de WebAssembly (`.wasm`) sin requerir cadenas de herramientas externas de C o empaquetadores de terceros.

## Descubrimiento Automático de Directorio

Cuando su proyecto contiene una carpeta `src/wasm/`, `tyrus build` detecta automáticamente cada archivo `.tyr` dentro de ella y compila cada uno directamente en un binario WebAssembly independiente:

```text
src/
  wasm/
    math.tyr   -> compiled to public/wasm/math.wasm
    crypto.tyr -> compiled to public/wasm/crypto.wasm
```

Los archivos fuente en `src/wasm/` permanecen limpios y nunca se sobrescriben con artefactos binarios.

## Compilando Módulos WebAssembly

En `src/wasm/math.tyr`:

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

Al compilar su proyecto, el backend LLVM WebAssembly de Tyrus genera código de bytes nativo con funciones exportadas limpias.

## Carga y Ejecución: loadWasm

`loadWasm` obtiene, instancia y conecta las funciones exportadas de WebAssembly en un objeto limpio de JavaScript/Tyrus:

<SignatureBlock label="Firma">loadWasm(url: string): Promise&lt;unknown&gt;</SignatureBlock>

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

`loadWasm` resuelve nombres de módulo simples (como `"math"`) automáticamente a `./public/wasm/math.wasm`.
