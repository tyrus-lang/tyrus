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

`loadWasm` busca, instancia e conecta as funções exportadas do WebAssembly em um objeto Tyrus limpo. A Promise é cumprida com `Ok(module)` em caso de sucesso e `Err(error)` para falhas de busca, HTTP ou instanciação:

<SignatureBlock label="Assinatura">loadWasm&lt;T&gt;(url: string, imports?: unknown): Promise&lt;Result&lt;T, WebError&gt;&gt;</SignatureBlock>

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

`loadWasm` resolve nomes simples de módulo (como `"math"`) automaticamente para `./public/wasm/math.wasm`.

Passe o objeto opcional `imports` quando um módulo precisar de imports WebAssembly personalizados. As entradas de `env` são mescladas com o import padrão `tyrus_panic` do Tyrus.
