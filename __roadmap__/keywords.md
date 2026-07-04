PLANO DE IMPLEMENTACAO: PALAVRAS RESERVADAS (KEYWORDS) NO LEXER DO RSTS

Este documento detalha a estrategia de tokenizacao do Lexer (analisador lexico) em Rust para blindar a runtime contra o "Shadowing" (mascaramento) de funcoes globais e estruturas de controle fundamentais da linguagem.

---

1. ARQUITETURA DO LEXER EM RUST

No arquivo do lexer (ex: 'lexer.rs'), o fluxo de varredura le os caracteres e agrupa identificadores (strings alfanumericas). Para evitar que o rsts consulte tabelas de escopos dinamicos em tempo de execucao, o Lexer intercepta essas strings na fase inicial e as classifica imediatamente como 'Token::Keyword' em vez de 'Token::Identifier'.

Exemplo conceitual do casamento de padroes (match) no Rust:

pub fn identificar_palavra(texto: &str) -> Token {
    match texto {
        "if" => Token::KwIf,
        "else" => Token::KwElse,
        "sleep" => Token::KwSleep,
        "console" => Token::KwConsole,
        "fetch" => Token::KwFetch,
        // ... rest da lista extensa
        _ => Token::Identifier(texto.to_string()),
    }
}

---

2. LISTA EXTENSA DE KEYWORDS DO RSTS

As palavras abaixo ficam estritamente proibidas para criacao de variaveis, constantes, funcoes ou classes pelo usuario.

Estruturas de Controle e Fluxo:
- if, else, switch, case, default, for, while, do, break, continue, return, throw, try, catch, finally

Declaracoes e Escopo:
- fn, function, const, let, var, class, extends, new, implements, interface, type, namespace, module, enum

Modificadores e Operadores:
- async, await, import, export, from, as, public, private, protected, readonly, static, typeof, instanceof, in, of

Literais e Tipos Primitivos:
- true, false, null, undefined, void, any, unknown, string, number, boolean, bigint, symbol, object

Globais e Ferramentas Protegidas do Core (Evita Shadowing):
- console, fetch, sleep, process, env

---

3. REACAO DO COMPILADOR E ERRO SEMANTICO

Se o Parser encontrar um 'Token::Keyword' em um local onde deveria residir um 'Token::Identifier' (como na definicao de uma variavel), o compilador mata o processo imediatamente e cospe uma mensagem limpa com apontador visual:

SyntaxError: 'sleep' is a reserved keyword in rsts and cannot be used as a variable identifier.
   |
 4 | const sleep = 10;
   |       ^^^^^

---

4. LEMBRETE DE DOCUMENTACAO (CRITICO)

MANDATORIO: Adicionar a secao "Reserved Keywords & Protected Globals" no arquivo 'readme.md' da raiz do projeto. E fundamental documentar de forma clara que 'sleep', 'fetch' e 'console' sao palavras reservadas nativas para que os usuarios nao tentem portar codigos legados de outras runtimes que causem erros de sintaxe no compilador do rsts.
