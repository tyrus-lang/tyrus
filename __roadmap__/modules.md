--------------------------------------------------------------------------------
COMPONENTES E MÓDULOS NATIVOS DA BIBLIOTECA PADRÃO
--------------------------------------------------------------------------------

rsts:http (Gerenciamento Web Completo)
* Servidor: Roteamento de alto desempenho, manipulação de requisições e respostas.
* Cliente (fetch): Módulo integrado para disparar requisições HTTP externas com 
  reaproveitamento automático de conexões de rede de forma invisível.
* Gateway de Cache: Controle de cache de dados em memória configurável por rota.
  Ex: app.get("/produtos", { cacheInRam: "5m" }, (req, res) => { ... })
* Rate Limit: Limitador de taxa de requisições por IP de segurança global 
  (configurado no rsts.json) e customizável por rota individual.

rsts:utils (O Canivete Suíço de Produtividade)
* slug     -> Geração de caminhos de URL amigáveis e limpas.
* mask     -> Aplicação de máscaras visuais em strings (CPFs, Telefones, etc.).
* hash     -> Criação rápida de checagens criptográficas e hashes de texto.
* yaml     -> Parser nativo para leitura e conversão de arquivos .yaml em objetos.
* toml     -> Parser nativo para leitura e conversão de arquivos .toml em objetos.
* currency -> Operações matemáticas financeiras com precisão decimal exata (livre 
              dos erros de ponto flutuante do JavaScript) e formatação de moedas.
* qrcode   -> Geração instantânea de códigos QR vetorizados em formato SVG.
* barcode  -> Geração de códigos de barras (EAN-13, Code-128, ITF) em formato SVG.

rsts:fs (Leitor de Arquivos Estruturados)
* Leitura direta de arquivos tabulares pesados (.xlsx e .csv) convertendo as linhas 
  automaticamente em arrays de objetos estruturados e tipados para a linguagem.

rsts:time (Manipulação Cronológica Imutável)
* Substituição completa da engine de datas por uma API expressiva, à prova de falhas 
  de fusos horários e operações matemáticas de tempo limpas (add, subtract, isAfter).

rsts:id (Gerador de Identificadores Únicos)
* Criação e validação de chaves primárias e tokens universais padrão UUID e CUID.

rsts:archive (Manipulador Universal de Compactação)
* Interface unificada de alto desempenho para empacotamento e extração de grandes 
  lotes de arquivos em múltiplos formatos em disco através dos métodos:
  - archive.pack("./pasta", "./arquivo.zip")
  - archive.unpack("./arquivo.zip", "./destino")

rsts:mail (Cliente de Comunicação SMTP)
* Cliente de disparo de e-mails assíncrono com suporte nativo a criptografia de 
  rede e anexação automatizada de arquivos locais pesados.

rsts:redis (Banco Volátil e Mensageria Distribuída)
* Integração nativa para armazenamento de dados em cache ultrarrápido com TTL e 
  arquitetura de eventos baseada em tópicos distribuídos (PubSub).
