PLANO DE IMPLEMENTAÇÃO CONSOLIDADO: OPERAÇÕES ESTRUTURAIS (MÓDULO FS)

Este documento especifica o comportamento, as assinaturas e o mapeamento em Rust para o quinteto de funções de manipulação estrutural de arquivos e diretórios do rsts.

---

1. ESPECIFICAÇÃO DAS APIS E INTERFACES

cp(src: string, dest: string): void
mv(src: string, dest: string): void
mkdir(path: string): void
rm(path: string, options?: RmOptions): void
readdir(path: string): DirEntry[]

interface RmOptions {
    recursive?: bool;
    force?: bool;
}

type DirEntry = FileEntry | DirectoryEntry | SymlinkEntry;

interface FileEntry {
    name: string;
    type: "file";
}

interface DirectoryEntry {
    name: string;
    type: "directory";
}

interface SymlinkEntry {
    name: string;
    type: "symlink";
    target: string;
}

---

2. COMPORTAMENTO INTERNO NO CORE EM RUST

A) cp(src, dest):
   Se for um arquivo, executa 'std::fs::copy'. Se for um diretório, o core realiza a varredura e cópia recursiva profunda, criando a árvore de diretórios de destino automaticamente.

B) mv(src, dest):
   Mapeia diretamente para 'std::fs::rename'. Move ou renomeia arquivos e pastas de forma instantânea e atômica a nível de Sistema Operacional.

C) mkdir(path):
   Mapeia para 'std::fs::create_dir_all'. Funciona como o 'mkdir -p' por padrão, criando toda a estrutura de pastas mães necessárias sem falhar se elas já existirem.

D) rm(path, options):
   - Sem flags: Tenta usar 'std::fs::remove_file'. Falha com erro de segurança se o caminho for um diretório.
   - Com recursive: true: Usa 'std::fs::remove_dir_all' para apagar diretórios com conteúdo.
   - Com force: true: Intercepta erros do tipo 'ErrorKind::NotFound' do Rust e os ignora silenciosamente.

E) readdir(path):
   Usa 'std::fs::read_dir'. Para cada entrada encontrada, o Rust extrai o tipo de arquivo em uma única chamada. Se o tipo for um link simbólico, o Rust chama 'std::fs::read_link' para preencher a propriedade 'target' antes de mapear para a interface correspondente.

---

3. EXEMPLOS DE USO NO CÓDIGO (.RSTS)

CENÁRIO 1: GERENCIAMENTO DE DIRETÓRIOS (MKDIR, CP, MV)

import { mkdir, cp, mv } from "fs";

fn main() {
    const backupDir = "./backup/v1";
    const sourceFile = "./logs/latest.log";
    const archivedFile = "./logs/archived.log";

    // Creates the deep directory structure safely
    mkdir(backupDir);

    // Copies the file directly utilizing OS-level optimizations
    cp(sourceFile, ${backupDir}/latest_backup.log);

    // Moves and renames the file atomically
    mv(sourceFile, archivedFile);
}


CENÁRIO 2: REMOÇÃO SEGURA COM FLAGS (RM)

import { rm } from "fs";

fn main() {
    // Safe removal: fails if it is a directory to prevent accidents
    rm("./temp_report.csv");

    // Recursive removal: deletes the folder and all its contents
    rm("./cache_directory", { recursive: true });

    // Force removal: does not throw an error if the file does not exist
    rm("./old_pid.txt", { force: true });

    // Full combination: equivalent to rm -rf
    rm("./build_output", { recursive: true, force: true });
}


CENÁRIO 3: LISTAGEM E ASSINATURA DE TIPOS COMPLEMENTARES (READDIR COM MATCH)

import { readdir } from "fs";

fn main() {
    const entries = readdir("./project");

    for (const entry of entries) {
        match (entry.type) {
            "file" => println(File found: ${entry.name}),
            "directory" => println(Directory found: ${entry.name}),
            "symlink" => println(Symlink found: ${entry.name} pointing to ${entry.target}),
        }
    }
}


CENÁRIO 4: LISTAGEM E ASSINATURA DE TIPOS COMPLEMENTARES (READDIR COM IF)

import { readdir } from "fs";

fn main() {
    const entries = readdir("./project");

    for (const entry of entries) {
        if (entry.type === "file") {
          println(Processing file: ${entry.name});
        } else if (entry.type === "directory") {
            println(Skipping directory: ${entry.name});
        } else if (entry.type === "symlink") {
            println(Resolving symlink: ${entry.name} -> ${entry.target});
        }
    }
}
