DOCUMENTO DE ESPECIFICACAO TECNICA: VALIDATION ATTRIBUTES FOR RSTS (v0.2.0+)

Filosofia de Design

Validação Automática e Inegociável: O desenvolvedor não precisa chamar métodos de parse ou validate manualmente. A simples tentativa de instanciar ou receber um tipo inválido intercepta o fluxo do programa imediatamente.

Avaliação Estática de Metadados: Os atributos (marcados com @) são interpretados exclusivamente em tempo de compilação. O compilador usa essas informações para gerar funções de validação física no LLVM IR, eliminando qualquer tipo de custo ou reflexão pesada em tempo de execução.

Escopo Restrito: Os atributos de validação são aplicados estritamente a propriedades dentro de declarações estruturadas de objetos (interfaces e type aliases de objetos) e no arquivo .env*. Eles são bloqueados e rejeitados para tipos primitivos puros (aqui podemos pensar se a validação faz sentido para objetos com interface ou type mas a verificação pode ser feita na própria interface ou type).

Catalogo Completo de Atributos

2.1 Strings (Texto)
@min(length: i32, error?: string): Define o tamanho mínimo de caracteres permitido.
@max(length: i32, error?: string): Define o tamanho máximo de caracteres permitido.
@length(exact: i32, error?: string): Exige um comprimento exato para a string.
@regex(pattern: string, error?: string): Faz a validação usando uma Expressão Regular nativa.
@startsWith(prefix: string) e @endsWith(suffix: string): Validam os prefixos e sufixos do texto.
@email(error?: string): Validação estrita de formato de e-mail baseada em padrões modernos.
@uuid(version?: i32): Suporte universal a identificadores RFC 9562 (do v1 ao v8).
@url: Validação de endereços web compatível com a especificação WHATWG URL.
@e164: Validação do padrão internacional de números de telefone (ex: +5521999999999).

2.2 Numbers (Numéricos: i32, f64)
@positive e @nonnegative: Exigem valores maiores que zero ou maiores e iguais a zero.
@negative e @nonpositive: Exigem valores menores que zero ou menores e iguais a zero.
@multipleOf(n: i32): Verifica se o número é perfeitamente divisível por n (mapeia direto para a instrução srem ou frem no LLVM IR).

2.3 Localizados (Exclusivos do rsts para o mercado nacional)
@cpf: Validação matemática real dos dígitos verificadores de um CPF brasileiro.
@cnpj: Validação matemática real dos dígitos verificadores de um CNPJ brasileiro, lembrando que a nova regra permite caracteres alfanuméricos.
@cep: Validação estrita do formato de código postal brasileiro (CEP).

2.4 Infraestrutura e Hardware (Exclusivos do rsts para Backend)
@port: Garante que o valor numérico preenche uma porta TCP/UDP válida (entre 1 e 65535).
@macAddress: Validação física de endereços MAC de placas de rede.
@filePath: Verifica se a string respeita as regras de caminhos de arquivos do sistema operacional alvo (regras POSIX/Linux vs Windows).

Gramatica do Parser (Sem Ponto e Virgula)

Para garantir a melhor experiência de desenvolvimento, o tokenizador e o parser do rsts não exigirão o uso de ponto e vírgula para separar ou delimitar os atributos. O compilador utiliza o próprio caractere @ e a abertura e fechamento de delimitadores estruturais como âncoras na máquina de estados.

Arquitetura do Token do Lexer:

enum TokenKind {
AtSign,
Identifier,
OpenParen,
CloseParen,
StringLiteral,
NumberLiteral,
}

Algoritmo de Parsing (Pseudocódigo em Rust):

fn parse_interface_property(&mut self) -> Result<PropertyNode, ParseError> {
let mut attributes = Vec::new();

while self.check(TokenKind::AtSign) {
    self.consume(TokenKind::AtSign)?;
    let name = self.consume_identifier()?;
    
    let mut args = Vec::new();
    if self.match_token(TokenKind::OpenParen) {
        while !self.check(TokenKind::CloseParen) {
            args.push(self.parse_literal_expression()?);
            if self.match_token(TokenKind::Comma) { continue; }
        }
        self.consume(TokenKind::CloseParen)?;
    }
    
    attributes.push(ValidationAttribute { name, args });
}

let prop_name = self.consume_identifier()?;
self.consume(TokenKind::Colon)?;
let prop_type = self.parse_type()?;
self.match_token(TokenKind::Semicolon);

Ok(PropertyNode { name: prop_name, data_type: prop_type, attributes })
}

Pipeline do Codegen (Geracao de Codigo LLVM IR)

Para cada interface declarada que possua um ou mais Validation Attributes, o compilador gerará nos bastidores uma função de validação estática atrelada ao símbolo daquele tipo.

Exemplo de entrada no arquivo .rsts:

interface CriarUsuarioDto {
@min(3, "Nome muito curto")
nome: string;
}

Código gerado na Runtime interna em Rust (Conceito):

#[repr(C)]
pub struct CriarUsuarioDto {
pub nome: RstsString,
}

impl CriarUsuarioDto {
pub fn rsts_validate(&self) -> Result<(), Vec> {
let mut errors = Vec::new();

    if self.nome.len() < 3 {
        errors.push("Nome muito curto".to_string());
    }
    
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}
}

Intercepção no LLVM IR (Instanciação de Objetos Literais):
Quando o compilador encontra a criação de um objeto do tipo CriarUsuarioDto, ele insere uma instrução de desvio condicional (br) logo após a alocação de memória:

; ... Alocação da struct %CriarUsuarioDto ...
call void @rsts_validate_CriarUsuarioDto(%CriarUsuarioDto* %1, %Result* %res)
%is_err = call i1 @rsts_result_is_err(%Result* %res)
br i1 %is_err, label %validation_failed, label %validation_success

validation_failed:
; Executa o Panic da Runtime do rsts interrompendo o fluxo ou devolvendo o erro para a API
call void @rsts_panic_validation(%Result* %res)
unreachable

validation_success:
; Segue o fluxo normal de execução do programa de forma segura na Stack
