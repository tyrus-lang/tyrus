ESPECIFICAÇÃO TÉCNICA: DECORATOR @CIRCUITBREAKER (PADRÃO DE RESILIÊNCIA DE PRODUÇÃO)

Este documento estabelece o design e a viabilidade técnica do modificador '@circuitBreaker' no rsts. A funcionalidade opera como uma máquina de estados estática na memória RAM, gerenciada pelo core em Rust, para interceptar e bloquear chamadas a funções instáveis antes que elas causem exaustão de recursos.

---

1. SINTAXE E INLAY HINTS NO EDITOR (VS CODE)

O decorator aceita dois argumentos: o limite de falhas consecutivas permitidas e o tempo de cooldown (resfriamento) em segundos que o disjuntor permanecerá aberto antes de tentar se recuperar.

O Language Server (LSP) do rsts injeta os Inlay Hints automaticamente:

Exemplo visual no editor:
  @circuitBreaker(failures: 5, cooldown: 30)
  fn callExternalPaymentGateway(): string { ... }

Código real digitado (sem os hints):
  @circuitBreaker(5, 30)
  fn callExternalPaymentGateway(): string { ... }

---

2. MÁQUINA DE ESTADOS E ANÁLISE DE MEMÓRIA (RAM)

O Rust gerencia o estado do disjuntor através de uma estrutura estática global para aquela função, protegida por primitivas atômicas ultra-rápidas para garantir segurança concorrente (thread-safety).



Tabela de alocação de bytes para controle de estado:

| Item | Descrição | Tamanho Genérico |
| :--- | :--- | :--- |
| State | Enum representando o estado atual (0: Closed, 1: Open, 2: Half-Open) | 1 byte (AtomicU8) |
| Failure Count | Contador de falhas consecutivas acumuladas | 1 byte (AtomicU8) |
| Next Attempt | Timestamp Unix indicando quando o cooldown expira | 8 bytes (AtomicU64) |
| return | Em caso de disjuntor aberto, a função lança um erro padrão instantâneo | 0 bytes (Early Return) |

Cálculo de Densidade de Memória:
- Dados de controle: Apenas 10 bytes estáticos na RAM por função decorada.
- Overhead em Runtime: Praticamente zero. Não existem timers ativos rodando em background; a verificação do tempo de cooldown é passiva (baseada em cálculo de timestamp no momento da chamada).

---

3. COMPORTAMENTO INTERNO DO RUNTIME (PASSO A PASSO)

O disjuntor opera alternando rigidamente entre três estados controlados pelo motor em Rust:

A. Estado: FECHADO (Closed - Operação Normal)
1. As chamadas passam direto e executam a função normalmente.
2. Se a função responder com sucesso, o 'Failure Count' é zerado.
3. Se a função estourar um erro, o 'Failure Count' soma +1.
4. Se o 'Failure Count' atingir o limite estipulado (5), o estado muda imediatamente para OPEN e o timestamp 'Next Attempt' é definido como (TempoAtual + 30 segundos).

B. Estado: ABERTO (Open - Bloqueio Total)
1. Sempre que a função é invocada, o Rust intercepta a chamada imediatamente.
2. O runtime compara o TempoAtual com o 'Next Attempt'.
3. Se o cooldown de 30 segundos AINDA NÃO passou: a função original sequer é executada. O rsts corta o fluxo e dispara um erro de sistema instantâneo (Fast Failure), protegendo a CPU e a rede.
4. Se o tempo já passou, o Rust muda o estado silenciosamente para HALF-OPEN e permite que a chamada passe para teste.

C. Estado: MEIO-ABERTO (Half-Open - Teste de Recuperação)
1. O runtime permite que exatamente UMA chamada passe para executar o corpo real da função.
2. Se essa chamada de teste FALHAR: o disjuntor entende que o serviço externo continua quebrado, volta o estado para OPEN imediatamente e renova o cooldown por mais 30 segundos.
3. Se essa chamada de teste FOR BEM-SUCEDIDA: o disjuntor entende que o serviço se recuperou, volta o estado para CLOSED, zera os contadores e o sistema retorna à normalidade total.
