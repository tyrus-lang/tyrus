PLANO DE IMPLEMENTAÇÃO: MOTOR DE TESTES E COBERTURA (RSTS TEST & COVERAGE)

Este documento estabelece a especificação técnica e arquitetural para o ambiente nativo de testes do rsts, operando com isolamento de processos via Rust e fornecendo relatórios detalhados de cobertura de código.

---

1. ARQUITETURA DE CLI E MAPEAMENTO DE DIRETÓRIOS

O ecossistema de testes responde a três comandos principais na CLI:
- rsts test: Varre e executa os arquivos de teste de forma concorrente.
- rsts coverage: Executa os testes coletando métricas e exibe uma tabela resumida no terminal.
- rsts coverage --html: Executa os testes, gera os relatórios estáticos locais e abre o navegador padrão do Sistema Operacional apontando para o index.html gerado.

Estrutura de Pastas Espelhada Simetricamente:
O rsts adota o espelhamento estrito baseado na raiz do projeto. O mecanismo de File Watcher nativo intercepta a criação de qualquer arquivo na pasta 'src' e gera o boilerplate correspondente de forma automatizada na pasta 'tests'.

Exemplo de mapeamento biunívoco (1:1):
Real: src/utils/math.rsts
Gerado: tests/src/utils/math.test.rsts

---

2. ESPECIFICAÇÃO DE APIS E ASSINATURAS DO RUNNER

Apenas a sintaxe inspirada no Vitest é exposta globalmente, eliminando redundâncias. O utilitário nativo de mocks e controle de tempo é injetado sob o namespace global 'rsts'.

Formato Global Injetado pelo Compilador:
describe(name: string, factory: () => void): void
test(name: string, fn: () => void): void
it(name: string, fn: () => void): void // Alias para test
expect(actual: any): ExpectMatchers

interface ExpectMatchers {
    toBe(expected: any): void;
    toEqual(expected: any): void;
    toBeNull(): void;
    toBeDefined(): void;
    toBeTruthy(): void;
    toBeFalsy(): void;
    toThrowError(expected?: string | Error): void;
}

Namespace Utilitário rsts:
rsts.fn(implementation?: Function): Function
rsts.spyOn(object: any, method: string): SpyInstance
rsts.useFakeTimers(): void
rsts.advanceTimersByTime(ms: number): void
rsts.setSystemTime(date: Date | string | number): void

(Aqui o global acima ficou dúbio, não é para ser uma função global, é para substituir o vi.spyOn para rsts.spyOn mas importar rsts de rsts:test pode ficar estranho, aceito sugestões)

---

3. MOTOR DE COBERTURA DE CÓDIGO (COVERAGE ENGINE)

O motor de cobertura utiliza instrumentação a nível de blocos de execução binária (LLVM Profiling) mapeados de volta ao código-fonte original por tabelas de símbolos.

As quatro métricas obrigatórias processadas são:
- Statements (Declarações): Percentual de expressões executadas.
- Branches (Ramificações): Percentual de caminhos condicionais (if/else) validados.
- Functions (Funções): Percentual de subrotinas declaradas que foram invocadas.
- Lines (Linhas): Percentual de linhas físicas de código que sofreram execução.

Regra de Arquivos Omissos:
Se um arquivo residir na pasta 'src' e não possuir nenhum arquivo de teste correspondente na pasta 'tests/src', o motor de cobertura força o seu cômputo no relatório com exatamente 0% de aproveitamento em todas as métricas, alertando o desenvolvedor sobre lacunas de segurança.

---

4. PADRÃO VISUAL DE ERROS E HEURÍSTICA DE SOLUÇÕES

Quando uma asserção falha, o processo filho do teste intercepta a exceção e repassa os metadados brutos estruturados para o orquestrador principal em Rust. O terminal renderiza o erro expondo o arquivo, linha, coluna, o trecho exato de código afetado e uma sugestão automatizada gerada por análise heurística de tipos.

Exemplo de formato de saída de erro:
❌ FAIL  tests/src/utils/math.test.rsts
● utils/math > should divide two numbers correctly

  • Error Location:
    ↳ tests/src/utils/math.test.rsts:12:28

  • Code Snippet:
    11 |       const result = divide(10, 2);
    12 |       expect(result).toBe(4);
       |                      ^

  • Assertion Error:
    Expected: 4
    Received: 5

  • rsts Hint:
    O valor retornado pela função foi 5, mas o seu teste esperava 4. 
    Verifique se a lógica da operação de divisão dentro de 'src/utils/math.rsts' 
    está invertida ou se o valor esperado no 'expect' foi digitado incorretamente. (Aqui é em inglês)

---

5. EXEMPLOS DE CÓDIGO FONTE E BOILERPLATE GERADO (EM INGLÊS)

CENÁRIO A: ARQUIVO ORIGINAL CRIADO PELO DESENVOLVEDOR
Caminho: src/utils/math.rsts

export function add(a: number, b: number): number {
    return a + b;
}

export function divide(a: number, b: number): number {
    if (b === 0) {
        throw new Error("DivisionByZero");
    }
    return a / b;
}


CENÁRIO B: BOILERPLATE DE TESTE GERADO AUTOMATICAMENTE PELO RSTS
Caminho: tests/src/utils/math.test.rsts

import { describe, test, expect } from "rsts:test";
import * as target from "../../../src/utils/math";

describe("utils/math", () => {
    test("should work correctly", () => {
        // Automatically generated empty scaffold
    });
});


CENÁRIO C: EXEMPLO DE TESTE PREENCHIDO COM ASSERÇÕES E CICLO DE VIDA
Caminho: tests/src/utils/math.test.rsts

import { describe, test, expect, beforeAll, beforeEach } from "test";
import * as target from "../../../src/utils/math";

describe("Math Module Operations", () => {
    beforeAll(() => {
        // Environment setup logic if required
    });

    test("should successfully add two integers", () => {
        const result = target.add(10, 5);

        expect(result).toBe(15);
    });

    test("should return exact quotient during division", () => {
        const result = target.divide(10, 2);

        expect(result).toBe(5);
    });

    test("should crash when dividing by zero denominator", () => {
        expect(() => {
            target.divide(10, 0);
        }).toThrowError("DivisionByZero");
    });
});


CENÁRIO D: EXEMPLO UTILIZANDO O NAMESPACE DE MOCKS (RSTS.*)
Caminho: tests/src/services/notifier.test.rsts

import { describe, test, expect } from "rsts:test";

interface DependencyMock {
    sendEmail: Function;
}

describe("Notification Service Handler", () => {
    test("should capture invocation tracking data via rsts.fn", () => {
        // Instantiates an tracking spy utilizing rsts brand namespace
        const emailSpy = rsts.fn((address: string) => true);
        
        // Invokes mock implementation simulating core operation
        emailSpy("user@domain.com");
        emailSpy("admin@domain.com");

        expect(emailSpy).toHaveBeenCalledTimes(2);
    });
});
