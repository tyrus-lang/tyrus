PLANO DE IMPLEMENTAÇÃO: FUNÇÃO GLOBAL EXIT (ATUALIZADO)

Este documento especifica a inclusão da função global 'exit' utilizando o sistema de validação nativo do rsts.

---

1. ESPECIFICAÇÃO DO MÉTODO GLOBAL

- exit(@min(0) @max(255) code: u32): Interrompe a execução do programa imediatamente. O compilador garante que o valor esteja no intervalo estrito de 0 a 255 aceito pelos Sistemas Operacionais.

---

2. COMPORTAMENTO INTERNO NO CORE EM RUST

Como o compilador já garante a validação via decoradores, o Rust apenas recebe o valor seguro e executa o encerramento.

No exit(code):
  std::process::exit(code as i32);
  