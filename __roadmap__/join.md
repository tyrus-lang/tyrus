PLANO DE IMPLEMENTAÇÃO: MÓDULO 'PATH' - FUNÇÃO JOIN

Este documento especifica a inclusão da função 'join' no módulo nativo 'path' do rsts. Ela resolve um dos maiores problemas em scripts de automação: a manipulação correta de caminhos de arquivos entre diferentes Sistemas Operacionais (Windows usa '\' e Linux/macOS usam '/').

---

1. ESPECIFICAÇÃO E ASSINATURA

join(...segments: string[]): string

---

2. COMPORTAMENTO INTERNO NO CORE EM RUST

O Rust possui uma estrutura nativa excelente chamada 'PathBuf' que gerencia separadores de sistema de forma automática. O core em Rust apenas recebe a lista de strings, itera adicionando os pedaços e o próprio tipo do Rust injeta as barras corretas de acordo com a plataforma onde o binário foi compilado.

pub fn join(segments: Vec<String>) -> String {
    let mut path = std::path::PathBuf::new();
    for segment in segments {
        path.push(segment);
    }
    path.to_string_lossy().into_owned()
}

---

3. EXEMPLO DE USO NO CÓDIGO (.RSTS)

Como o rsts gera executáveis nativos cross-platform, o desenvolvedor escreve o código uma única vez. O 'path.join' garante que o caminho final seja válido tanto no Linux Mint quanto no Windows.

import { join } from "path";
import { writeFileSync } from "fs";
import { homedir } from "os";

fn main() {
    const pastaUsuario = homedir(); 
    
    // O join vai construir o caminho usando '/' no Linux ou '\' no Windows de forma invisível
    const caminhoFinal = join(pastaUsuario, "projetos", "rsts", "config.json");
    
    println(Salvando arquivo de configuração em: ${caminhoFinal});
    
    writeFileSync(caminhoFinal, '{"theme": "dark"}');
}
