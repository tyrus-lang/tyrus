--------------------------------------------------------------------------------
1. CLIENTE DE ENVIO DE E-MAIL ASSÍNCRONO (`rsts:mail`)
--------------------------------------------------------------------------------

OBJETIVO:
Disponibilizar um cliente SMTP nativo de alta confiabilidade para disparo de 
notificações, alertas e relatórios diretamente pelo núcleo da linguagem. O sistema 
deve isolar a leitura de anexos pesados e a criptografia TLS em threads de background, 
garantindo que o fluxo principal da aplicação permaneça leve e responsivo.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. Envelopar a crate `lettre` (o cliente de transporte SMTP de referência no Rust).
2. O motor em Rust gerencia todo o ciclo de vida da conexão de rede: resolve o 
   Handshake TLS/SSL (via `native-tls` ou `rustls`), monta o envelope MIME multi-part 
   para e-mails complexos e executa o disparo assíncrono integrado ao Tokio.
3. Tratamento de Anexos: O desenvolvedor apenas passa o caminho do arquivo no 
   código rsts. O Rust faz a leitura do arquivo em disco em background, codifica 
   em Base64 e injeta no stream de envio de forma ultra-eficiente.

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { mail } from "rsts:mail";

// Inicializa o transportador SMTP com suporte a TLS/STARTTLS automatizado
const cliente = mail.smtp({
    host: "smtp.sisged.com.br",
    port: 587,
    secure: false,
    auth: { 
        user: "sistema@sisged.com.br", 
        pass: "senha_segura" 
    }
});

// Despacha o e-mail de forma assíncrona sem travar o processamento da API
await cliente.send({
    from: "sistema@sisged.com.br",
    to: "diretoria@hospital.com.br",
    subject: "Fechamento de Plantão Mensal Concluído",
    text: "Segue em anexo a consolidação de todas as atividades do mês de Fevereiro.",
    attachments: ["./dist/relatorio_fevereiro.zip"] // Integração nativa com rsts:archive
});
