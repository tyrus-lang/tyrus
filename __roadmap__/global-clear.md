PLANO DE IMPLEMENTACAO: FUNCAO GLOBAL CLEAR

Este documento especifica a inclusao da funcao global 'clear()' no core do rsts, permitindo limpar o console de forma nativa e cross-platform.

---

1. ESPECIFICACAO DO METODO GLOBAL

- clear(): Limpa toda a tela do terminal ativo e redefine a posicao do cursor para o canto superior esquerdo (coordenadas 0,0).

---

2. COMPORTAMENTO INTERNO NO CORE EM RUST

Para manter a execucao ultra-rapida e sem dependencias pesadas, o core em Rust envia os codigos de escape ANSI padrao da industria diretamente para a stream de saida. 

No clear():
  // \x1B[2J limpa a tela inteira, \x1B[1;1H move o cursor para a linha 1, coluna 1
  print!("\x1B[2J\x1B[1;1H");
  std::io::stdout().flush().unwrap();

---

3. EXEMPLO DE USO NO CODIGO (.RSTS)

fn main() {
    println("Este texto vai sumir em breve...");
    sleep(1500);

    clear(); // A tela limpa instantaneamente aqui

    println("Tela limpa com sucesso!");
}
