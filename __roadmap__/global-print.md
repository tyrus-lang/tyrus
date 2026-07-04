PLANO DE IMPLEMENTACAO: METODOS GLOBAIS DE I/O (PRINT, PRINTLN, PRINTCR)

Este documento especifica a inclusao de tres funcoes globais nativas no escopo do rsts, focadas em controle preciso de terminal para scripts e ferramentas de CLI, sem a necessidade de importacao de modulos.

---

1. ESPECIFICACAO DOS METODOS GLOBAIS

- print(text: string): Imprime o texto diretamente no terminal sem adicionar quebra de linha (\n). Elementos subsequentes colam na mesma linha.
- println(text: string): Comportamento identico ao console.log, imprimindo o texto seguido de uma quebra de linha nativa (\n).
- printcr(text: string): Move o cursor para o inicio da linha atual (\r), calcula o tamanho do texto anterior e preenche com espacos (padEnd automatico) para limpar rastros antigos antes de imprimir o novo texto.

---

2. COMPORTAMENTO INTERNO NO CORE EM RUST

O interpretador mapeia as funcoes globais diretamente para macros de I/O do Rust, gerenciando o buffer do terminal de forma eficiente.

Para manter o 'printcr' seguro com auto-padding, o core em Rust mantem uma variavel de estado interna controlando o tamanho do maior texto impresso naquela linha ('last_printed_len').

- No print():
  print!("{}", text);
  std::io::stdout().flush().unwrap();

- No println():
  println!("{}", text);

- No printcr():
  1. O Rust calcula o tamanho da nova string (new_len).
  2. Se 'new_len' for menor que 'last_printed_len', o Rust calcula a diferenca (delta = last_printed_len - new_len).
  3. O Rust gera uma string de espacos em branco equivalente ao delta.
  4. Executa: print!("\r{}{}", new_text, spaces);
  5. Atualiza 'last_printed_len = new_len' (ou zera caso haja uma quebra de linha subsequente).
  6. std::io::stdout().flush().unwrap();

---

3. EXEMPLOS DE USO NO CODIGO (.RSTS)

Exemplo 1: Uso combinado de print e println
fn main() {
    print("Conectando ao banco");
    sleep(300);
    print(".");
    sleep(300);
    print(".");
    sleep(300);
    println(" [OK]"); // Output na mesma linha: Conectando ao banco.. [OK] (e pula linha)
}

Exemplo 2: Efeito de sobreposicao automatica com printcr
fn main() {
    // Texto longo inicial
    printcr("Status: Processando arquivos grandes do sistema...");
    sleep(1000);

    // Texto curto subsequente (O printcr apaga o restante do texto anterior automaticamente)
    printcr("Status: Limpando cache");
    sleep(1000);

    // Conclusao
    printcr("Status: Concluido!");
    println(""); // Libera a linha do terminal
}

