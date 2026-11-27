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

`loadWasm` obtiene, instancia y conecta las funciones exportadas de WebAssembly en un objeto limpio de Tyrus. La Promise se cumple con `Ok(module)` cuando tiene éxito y con `Err(error)` ante fallos de descarga, HTTP o instanciación:

<SignatureBlock label="Firma">loadWasm&lt;T&gt;(url: string, imports?: unknown): Promise&lt;Result&lt;T, WebError&gt;&gt;</SignatureBlock>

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

`loadWasm` resuelve nombres de módulo simples (como `"math"`) automáticamente a `./public/wasm/math.wasm`.

Pasa el objeto opcional `imports` cuando un módulo necesite imports WebAssembly personalizados. Sus entradas `env` se combinan con el import predeterminado `tyrus_panic` de Tyrus.
