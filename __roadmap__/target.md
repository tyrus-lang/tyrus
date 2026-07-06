--------------------------------------------------------------------------------
ALVOS DE COMPILAÇÃO (TARGETS) - CONFIGURAÇÃO NO rsts.json
--------------------------------------------------------------------------------

O comportamento do gerador de código é ditado pela propriedade "target" no manifesto:

* api    -> Servidor de rede contínuo para APIs e serviços de backend.
* web    -> Interface visual de página única (SPA) compilada para HTML/CSS/JavaScript.
* cli    -> Utilitários e ferramentas interativas executadas direto no terminal.
* script -> Scripts executáveis para rotinas locais lineares e automações gerais.
* lib    -> Bibliotecas de código reutilizável estruturadas para o futuro Registry.

COMANDOS DE INICIALIZAÇÃO NA CLI: $ rsts init api $ rsts init web $ rsts init cli $ rsts init script $ rsts init lib
