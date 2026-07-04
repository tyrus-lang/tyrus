PLANO DE IMPLEMENTAÇÃO: LEITURA E ESCRITA DE ARQUIVOS (MÓDULO FS)

Este documento especifica a inclusão das quatro funções fundamentais de manipulação de arquivos no módulo 'fs' do rsts, separando o uso de memória direta do uso de streams lineares.

---

1. ASSINATURAS DAS FUNÇÕES NO RSTS

readFile(path: string): string
writeFile(path: string, content: string): void

readFileStream(path: string): FileReadStream
writeFileStream(path: string): FileWriteStream

---

2. COMPORTAMENTO INTERNO NO CORE EM RUST (ABSTRAÇÃO DIRETA AO SO)

As quatro operações abaixo ignoram o Tokio e utilizam as ferramentas síncronas nativas do Rust, garantindo execução linear ultrarrápida.

A) No readFile(path):
   Mapeia diretamente para 'std::fs::read_to_string(path)'. Retorna a string inteira alocada na memória de uma vez só.

B) No writeFile(path, content):
   Mapeia diretamente para 'std::fs::write(path, content)'. Grava todo o conteúdo de forma atômica no disco.

C) No readFileStream(path):
   Abre o arquivo com 'std::fs::File::open' e o envolve em um 'std::io::BufReader'. O core do rsts expõe isso como um objeto iterável. Cada passo do laço 'for...of' preenche um buffer fixo (ex: 64KB) e entrega como string para o script.

D) No writeFileStream(path):
   Cria o arquivo com 'std::fs::File::create' e o envolve em um 'std::io::BufWriter'. O core expõe um objeto com os métodos '.write(chunk)' e '.close()', descarregando os buffers no disco de forma controlada.

---

3. EXEMPLOS DE USO NO CÓDIGO (.RSTS)

CENÁRIO 1: LEITURA E ESCRITA DIRETA (Arquivos Pequenos e Médios)

import { readFile, writeFile } from "fs";

fn main() {
    const caminhoConfig = "./config.json";
    
    // Lê o arquivo inteiro para a memória
    const conteudo = readFile(caminhoConfig);
    println("Configuração atual lida com sucesso.");

    // Modifica e grava tudo de uma vez só
    const novoConteudo = '{"env": "production", "debug": false}';
    writeFile(caminhoConfig, novoConteudo);
    println("Configuração atualizada!");
}


CENÁRIO 2: LEITURA EM STREAM COM FOR...OF (Arquivos Gigantes / Logs)

import { readFileStream } from "fs";

fn main() {
    const caminhoLog = "./producao_gigante.log";
    let contadorDeErros = 0;

    // O Rust lê em pedaços de 64KB por baixo dos panos, mantendo a memória RAM zerada
    for (const chunk of readFileStream(caminhoLog)) {
        if (chunk.includes("ERROR_DATABASE")) {
            contadorDeErros = contadorDeErros + 1;
        }
    }

    println(Análise concluída. Total de erros de banco encontrados: ${contadorDeErros});
}


CENÁRIO 3: ESCRITA EM STREAM (Geração de Relatórios Pesados)

import { writeFileStream } from "fs";

fn main() {
    const stream = writeFileStream("./exportacao.csv");

    stream.write("id,nome,status\n");
    
    // Simulação de escrita em lote sem estourar a memória
    for (let i = 0; i < 100000; i++) {
        stream.write(${i},Usuario_${i},ativo\n);
    }

    // Fecha o descritor de arquivo e garante que o Rust salvou tudo no disco
    stream.close();
    println("Relatório pesado exportado com sucesso via Streams!");
}
