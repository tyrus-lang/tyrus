---
title: WebAssembly
description: Compile e execute módulos WebAssembly nativos no Tyrus Web.
---

# WebAssembly

O Tyrus Web oferece compilação e execução nativa de módulos binários WebAssembly (`.wasm`) sem exigir toolchains externas de C ou empacotadores de terceiros.

## Descoberta Automática de Diretório

Quando seu projeto possui uma pasta `src/wasm/`, o comando `tyrus build` descobre automaticamente todos os arquivos `.tyr` dentro dela e compila cada um diretamente em um binário WebAssembly:

```text
src/
  wasm/
    math.tyr   -> compiled to public/wasm/math.wasm
    crypto.tyr -> compiled to public/wasm/crypto.wasm
```

Os arquivos-fonte em `src/wasm/` permanecem limpos e nunca são sobrescritos com artefatos binários.

## Compilando Módulos WebAssembly

Em `src/wasm/math.tyr`:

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

Ao compilar seu projeto, o backend LLVM WebAssembly do Tyrus gera bytecode WebAssembly limpo com funções exportadas.

## Carregamento e Execução: loadWasm

`loadWasm` faz o fetch, instancia e conecta as funções exportadas do WebAssembly em um objeto JavaScript/Tyrus limpo:

<SignatureBlock label="Assinatura">loadWasm(url: string): Promise&lt;unknown&gt;</SignatureBlock>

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

`loadWasm` resolve nomes simples de módulo (como `"math"`) automaticamente para `./public/wasm/math.wasm`.
