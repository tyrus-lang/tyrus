EXEMPLO DO MODELO ORDER ATUALIZADO
​export interface Order {
@id
id: i32;
​@foreignKey({
model: "User",
name: "fk_orders_user_id",
key: "id",
onDelete: "restrict",
onUpdate: "cascade"
})
userId: i32;
​total: i32;
}
​EXEMPLO DE RELACIONAMENTO N PARA N COM TABELA PIVOT (3 MODELS)
​Model Order (Pedido) export interface Order { @id id: i32; total: i32; } 
​Model Product (Produto) export interface Product { @id id: i32; name: string; price: i32; } 
​Model OrderProduct (Tabela Pivot Intermediaria) export interface OrderProduct { @id id: i32; ​@foreignKey({ model: "Order", name: "fk_order_products_order_id", key: "id", onDelete: "cascade", onUpdate: "cascade" }) orderId: i32; ​@foreignKey({ model: "Product", name: "fk_order_products_product_id", key: "id", onDelete: "restrict", onUpdate: "cascade" }) productId: i32; ​quantity: i32; } 
​PLANO DE IMPLEMENTACAO DO ORM - PARTE 1: ARQUITETURA, CHAVES E RELACOES
​FILOSOFIA E DESIGN HIBRIDO (DATA MAPPER) O ORM/ODM opera com API unificada injetada diretamente nos Models (ex: User.getById). Toda chamada do ORM ou queries SQL brutas ficam isoladas estritamente dentro da pasta repositories/. O service nao consome o ORM diretamente. No Codegen, o compilador traduz funcoes do ORM para metodos nativos do sqlx ou do driver do MongoDB dependendo do rsts.json.
​REGRAS DE CHAVES PRIMARIAS (@id)
​MongoDB: O identificador _id e gerado de forma 100% automatica pelo compilador como tipo ObjectId. O desenvolvedor nao precisa declarar o campo na interface, mas pode consumir usuario._id no codigo normalmente.
​Bancos SQL (MySQL/PostgreSQL): A declaracao do campo com o decorador @id e obrigatoria. O compilador infere o tipo fisico do banco pelo tipo nativo do rsts: 
​id: u32 -> MySQL: INT UNSIGNED AUTO_INCREMENT | Postgres: INT IDENTITY + CHECK (id >= 0)
​id: i32 -> MySQL: INT AUTO_INCREMENT | Postgres: INT IDENTITY
​id: u64 -> MySQL: BIGINT UNSIGNED AUTO_INCREMENT | Postgres: BIGINT IDENTITY + CHECK (id >= 0)
​id: i64 -> MySQL: BIGINT AUTO_INCREMENT | Postgres: BIGINT IDENTITY
​id: string + @uuidv4 / @uuidv7 / @cuid -> MySQL: CHAR/VARCHAR | Postgres: UUID/VARCHAR. O motor em Rust do rsts gera o hash em memoria antes de executar o INSERT.
​CONFIGURACAO DE CHAVES ESTRANGEIRAS (@foreignKey) O decorador @foreignKey e obrigatorio para mapear relacoes em bancos SQL e operacoes de populate no MongoDB. Ele aceita um objeto de configuracao com chaves estritas:
​model: string (Nome do Model alvo)
​name: string (Nome customizado da constraint no banco)
​key: string (Propriedade chave do Model alvo, padrao id)
​onDelete: enum ("cascade" | "restrict" | "set-null")
​onUpdate: enum ("cascade" | "restrict" | "set-null")
​COMPORTAMENTO DE COMPILACAO EM BANCOS SQL
​No MySQL: O compilador gera a constraint basica do ALTER TABLE. O motor InnoDB do MySQL cria o indice de busca automaticamente por tras dos panos.
​No PostgreSQL: O compilador gera a constraint basica do ALTER TABLE e, logo em seguida, injeta de forma automatica um comando CREATE INDEX para a coluna da foreignKey. Isso blinda a performance do banco contra buscas sequenciais lentas (Table Scans) em operacoes de delecao ou joins. Chaves adiadas (deferrable) permanecem desativadas por padrao.

// No MongoDB fica limpo assim:
@foreignKey("User")
userId: string;

Estes campos podem ser opcionais porque o compilador adota padrões inteligentes:
key: Opcional (Padrão: "id").
name: Opcional (O compilador gera automaticamente baseado nas tabelas).
onDelete: Opcional (Padrão seguro: "restrict").
onUpdate: Opcional (Padrão: "cascade").
Apenas o model é estritamente obrigatório.

ESPECIFICAÇÃO TÉCNICA E DOCUMENTAÇÃO: ORM/ODM rsts (FASE 2)
Esta fase define a especificação do motor de consultas, decoradores avançados de atributos, ciclo de vida de dados (timestamps), paginação estruturada e controle transacional unificado para motores SQL (MySQL/PostgreSQL) e NoSQL (MongoDB).
1. DECORADORES DE ATRIBUTOS E MODELAGEM
Campos Opcionais (?)
A indicação de opcionalidade nativa do TypeScript determina a nulabilidade física do campo.
Bancos SQL: Compila para NULL.
MongoDB: Determina um campo opcional omitido ou persistido como null no BSON.
Ciclo de Vida com @timestamps
A aplicação do decorador @timestamps no topo da interface injeta automaticamente as propriedades createdAt e updatedAt com o tipo primitivo datetime (mapeado internamente no Rust para chrono::DateTime<Utc>).
TypeScript
@timestamps
export interface User {
    @id id: i32;
    @unique email: string;
    @default("ativo") status: string;
    age?: i32; // Mapeia para INT NULL ou opcional no BSON
}
Tradução Física dos Timestamps por Motor:
MySQL: DATETIME(3) DEFAULT CURRENT_TIMESTAMP(3) e ON UPDATE CURRENT_TIMESTAMP(3).
PostgreSQL: TIMESTAMPTZ DEFAULT NOW() associado a uma trigger nativa para atualização no UPDATE.
MongoDB: Tipo nativo Date (BSON Date UTC) gerenciado via driver.
2. MOTOR DE CONSULTAS (READ ENGINE)
A assinatura base de leitura segue o padrão estrito de dois argumentos: findMany(where, options). O TypeScript bloqueia chaves de configuração no primeiro argumento e chaves do modelo no segundo.
Filtros Implícitos (AND)
Passar um objeto plano no primeiro parâmetro executa uma operação de conjunção lógica (AND).

TypeScript
const users = await User.findMany(
    { 
        status: "ativo", 
        role: "ADMIN" 
    }, // 1º Parâmetro: Filtro puro (Where)
    { sort: "-createdAt", limit: 10 } // 2º Parâmetro: Opções de controle
);
Filtros Alternativos Implícitos (OR)
Para eliminar a verbosidade de operadores lógicos, passar um Array de Objetos na raiz do primeiro parâmetro instrui o compilador a gerar uma disjunção lógica (OR).
TypeScript
const users = await User.findMany(
    [
        { status: "inativo" },
        { role: "GUEST" }
    ], // Se for Array, o compilador traduz diretamente para OR entre os blocos
    { sort: "name" }
);
Operadores de Comparação e Busca
Filtros complexos utilizam objetos aninhados com operadores prefixados com $.
TypeScript
const users = await User.findMany(
    {
        // Operadores Numéricos / Datas
        age: { $gte: 18, $lte: 65 }, // Maior/Igual e Menor/Igual
        points: { $gt: 100 },         // Maior que
        views: { $lt: 50 },           // Menor que

        // Busca Textual Unificada
        name: { $like: "Lea%" },      // SQL: LIKE 'Lea%' | Mongo: /^Lea/

        // Operadores de Conjunto
        role: { $in: ["ADMIN", "EDITOR"] },

        // Operador de Negação Polimórfico ($not)
        // O compilador analisa o tipo do valor para decidir a saída
        status: { $not: "deletado" },        // Valor primitivo: Traduz para != (ou $ne)
        category: { $not: ["TI", "RH"] }     // Array: Traduz para NOT IN (ou $nin)
    },
    { sort: ["-createdAt", "name"] } // Ordenação múltipla via Array
);
Método Dedicado: .paginate()
Abstrai o cálculo manual de cursor ou offset. Retorna um objeto tipado com metadados e os registros encapsulados.
TypeScript
const resultado = await User.paginate(
    { status: "ativo" },
    { page: 1, limit: 15, sort: "-createdAt" }
);

// Retorno unificado garantido pelo compilador:
// resultado.data -> User[]
// resultado.total -> i32
// resultado.page -> i32
// resultado.limit -> i32
// resultado.totalPages -> i32
3. MOTOR DE MUTAÇÃO (MUTATION ENGINE)
Atualizações Sem Abstrações Excessivas (updateMany)
A assinatura elimina o operador $set. O primeiro parâmetro identifica o escopo (where), e o segundo parâmetro define os dados literais a serem injetados. Múltiplos campos são separados por propriedades normais do objeto.
TypeScript
await User.updateMany(
    { status: "pendente", role: "USER" }, // Condição (Where)
    { status: "ativo", loginCount: 0 }    // Dados de alteração direta
);
Tradução SQL: Genera SET status = 'ativo', loginCount = 0 WHERE ....
Tradução MongoDB: Injeta silenciosamente o operador { $set: { status: "ativo", loginCount: 0 } }.
Incremento Atômico ($inc)
Para operações matemáticas atômicas concorrentes na base de dados, utiliza-se o operador $inc no bloco de mutação.
TypeScript
await Product.updateMany(
    { id: 450 },
    { 
        stock: { $inc: -1 }, // Decrementa 1 unidade do estoque físico
        views: { $inc: 1 }   // Incrementa 1 unidade no contador
    }
);
4. GERENCIAMENTO DE TRANSAÇÕES (ACID)
O controle transacional opera isolado via escopo de função isolando falhas. Se a função de callback lançar qualquer exceção (Panic ou Error), o motor executa o ROLLBACK de forma automática. O contexto de execução tx deve ser repassado opcionalmente nas configurações das operações do ORM.
TypeScript
await db.transaction(async (tx) => {
    // Ambas as operações compartilham a mesma conexão sob transação
    const novoUsuario = await User.create(
        { name: "Leandro", email: "leandro@titenq.com.br" }, 
        { tx }
    );

    await Account.create(
        { userId: novoUsuario.id, balance: 0 }, 
        { tx }
    );
});
Comportamento sob os Motores:
Motores SQL: Inicia com BEGIN TRANSACTION, injeta os comandos usando o ID da conexão dedicada do pool e finaliza com COMMIT ou executa ROLLBACK em caso de erro.
MongoDB: Inicia uma sessão (ClientSession), executa startTransaction() (requer ambiente configurado em Replica Set) e propaga a sessão em cada comando BSON gerado.

ESPECIFICAÇÃO TÉCNICA E DOCUMENTAÇÃO: ORM/ODM rsts (FASE 3)
​Esta fase define a API completa de métodos do ORM/ODM rsts, categorizando as operações plurais e singulares, e padroniza o comportamento de retorno de mutações entre os diferentes motores de banco de dados.
​1. CATÁLOGO COMPLETO DE MÉTODOS (API DO MODEL)
​Para garantir máxima semântica, performance e tipagem estrita, o rsts divide sua API de persistência em operações previsíveis. Métodos singulares retornam o objeto direto ou null, evitando o overhead de manipulação de arrays no código da aplicação.
​Operações de Criação (Create)
​create(data, options) 
​Descrição: Insere um único registro na base de dados.
​Retorno: O objeto recém-criado preenchido com suas chaves primárias e timestamps gerados.
​createMany(data[], options) 
​Descrição: Executa a inserção em lote (bulk insert) de múltiplos registros de forma performática.
​Retorno: Um array contendo todos os objetos criados.
​Operações de Leitura (Read)
​findMany(where, options) 
​Descrição: Busca todos os registros que atendam aos critérios informados.
​Retorno: Um array de objetos (retorna [] se nada for encontrado).
​findOne(where, options) 
​Descrição: Busca o primeiro registro que dê match com os filtros. Instrui o banco a interromper a busca assim que encontrar a primeira ocorrência.
​Retorno: O objeto encontrado ou null.
​findById(id, options) 
​Descrição: Busca direta e otimizada utilizando a chave primária (@id) indexada do modelo.
​Retorno: O objeto correspondente ou null.
​count(where, options) 
​Descrição: Executa uma query de contagem baseada nos filtros aplicados.
​Retorno: Um valor numérico inteiro (i32).
​paginate(where, options) 
​Descrição: Abstrai a paginação trazendo os dados envelopados junto a metadados estruturados.
​Retorno: { data: T[], total: i32, page: i32, limit: i32, totalPages: i32 }.
​Operações de Atualização (Update)
​updateMany(where, data, options) 
​Descrição: Modifica em lote todos os registros que derem match com o filtro do primeiro parâmetro.
​Retorno: Um array contendo todos os objetos modificados em seu estado atualizado.
​updateById(id, data, options) 
​Descrição: Atualiza um único registro localizando-o diretamente por sua chave primária.
​Retorno: O objeto atualizado ou null (caso o ID não exista).
​updateOne(where, data, options) 
​Descrição: Modifica exclusivamente o primeiro registro encontrado que atenda aos critérios do filtro.
​Retorno: O objeto atualizado ou null.
​Operações de Exclusão (Delete)
​deleteMany(where, options) 
​Descrição: Remove em lote todos os registros que atendam ao filtro.
​Retorno: A quantidade de registros removidos (i32).
​deleteById(id, options) 
​Descrição: Remove um único registro localizando-o por sua chave primária.
​Retorno: Um valor booleano (true se foi deletado, false se não foi encontrado).
​deleteOne(where, options) 
​Descrição: Remove exclusivamente o primeiro registro que der match com o filtro informado.
​Retorno: Um valor booleano (true ou false).
​2. COMPORTAMENTO DE RETORNO E A FLAG skipReturn
​Por padrão de DX (Developer Experience), todas as operações singulares de mutação (updateById e updateOne) sempre retornam o objeto em seu estado atualizado.
​Para cenários onde a performance é crítica e a aplicação não necessita ler o dado modificado, introduz-se a flag skipReturn: true dentro do objeto de opções (segundo parâmetro). Quando ativa, a assinatura do método passa a retornar apenas void ou boolean, poupando processamento e tráfego de rede.

// Comportamento Padrão: Retorna o usuário com o nome já alterado
const usuarioAtualizado = await User.updateById(1, { name: "Leandro" });

// Modo de Alta Performance: Ignora a busca do dado alterado, retorna void
await User.updateById(1, { name: "Leandro" }, { skipReturn: true });

3. COMPILAÇÃO E ESTRATÉGIA POR MOTOR DE BANCO DE DADOS
Como o comportamento de retorno de mutações varia drasticamente entre os bancos, o compilador do rsts abstrai e unifica a lógica por debaixo dos panos:
No PostgreSQL
Padrão: O compilador injeta a cláusula RETURNING * ao final do comando UPDATE.
Com skipReturn: true: A cláusula RETURNING é omitida, executando o update seco padrão.
No MongoDB
Padrão: O compilador mapeia a chamada para o método nativo findOneAndUpdate injetando a configuração { returnDocument: "after" } (equivalente ao antigo { new: true }).
Com skipReturn: true: O compilador substitui a chamada por um comando updateOne nativo, que é consideravelmente mais rápido por retornar apenas metadados de confirmação.
No MySQL
O MySQL não possui uma cláusula nativa de retorno para atualizações. Para manter a paridade de comportamento da API, o compilador adota uma estratégia em duas etapas automatizadas:
Padrão: O compilador gera um bloco atômico ou sequencial. Ele executa o UPDATE e, imediatamente em sequência, dispara um SELECT * WHERE id = ... para capturar os novos estados dos campos e devolvê-los ao código.
Com skipReturn: true: O compilador desativa o comportamento em duas etapas e gera estritamente o comando UPDATE isolado, eliminando a necessidade do segundo roundtrip (SELECT) ao banco de dados.

ESPECIFICACAO TECNICA E DOCUMENTACAO: ORM/ODM rsts (FASE 4)
​Este documento define a especificacao dos ganchos de ciclo de vida (hooks) locais do ORM/ODM rsts, utilizando os decoradores @pre e @pos aplicados diretamente nas interfaces dos modelos, eliminando por completo o uso do escopo "this" e garantindo a inferencia automatica de tipos.
​TIPAGEM E ESCOPO DOS EVENTOS
​Os ganchos interceptam as operacoes do banco agrupadas em quatro verbos centrais do tipo RstsEvent. O compilador mapeia internamente todos os metodos da Fase 3 para um desses ganchos:
​"create": Intercepta os metodos create e createMany.
"find": Intercepta os metodos findMany, findOne, findById e paginate.
"update": Intercepta os metodos updateMany, updateById e updateOne.
"delete": Intercepta os metodos deleteMany, deleteById e deleteOne.
​Definicao do tipo no compilador TypeScript:
type RstsEvent = "create" | "find" | "update" | "delete";
​SINTAXE E REGRAS DE PASSAGEM DE FUNCOES
​Os decoradores aceitam obrigatoriamente dois parametros: a string identificadora do evento e a funcao contendo a regra de negocio. A execucao pode ser configurada de duas formas distintas:
​Forma 1 (Inline / Arrow Function): A funcao eh escrita diretamente dentro dos parenteses do decorador. O compilador do rsts infere o tipo do argumento recebido automaticamente com base na interface decorada, dispensando tipagem manual.
​Forma 2 (Externa / Por Referencia): Passa-se estritamente apenas o nome da funcao declarada fora do escopo do modelo. Nao sao permitidos parenteses ou passagem manual de argumentos na declaracao do decorador. O compilador injetara o objeto de dados na funcao em tempo de execucao.
​EXEMPLOS DE IMPLEMENTACAO
​Caso 1: Execucao com Funcao Inline (No Corpo do Decorador)
No exemplo abaixo, o gancho @pre intercepta o evento de criacao para computar a criptografia e o gancho @pos intercepta as buscas para limpar dados faceis de vazar.
​@pre("create", async (user) => {
if (user.password) {
user.password = await hash(user.password);
}
})
@pos("find", async (user) => {
delete user.password;
})
export interface User {
@id id: i32;
name: string;
password?: string;
}
​Caso 2: Execucao com Funcao Externa (Fora do Corpo, por Referencia)
No exemplo abaixo, as funcoes sao isoladas na arquitetura e referenciadas no decorador apenas por seus nomes, sem o uso de parenteses ().
​async function criptografarSenha(user: User) {
if (user.password) {
user.password = await hash(user.password);
}
}
​async function ocultarDadosSensiveis(user: User) {
delete user.password;
}
​@pre("create", criptografarSenha)
@pos("find", ocultarDadosSensiveis)
export interface User {
@id id: i32;
name: string;
password?: string;
}
​COMPORTAMENTO DO COMPILADOR E RETORNOS VAZIOS (SEM NULL)
​Como o rsts nao adota a utilizacao de null, o mecanismo de geracao de codigo do compilador implementa regras de seguranca automaticas para evitar erros em tempo de execucao, garantindo que o desenvolvedor nao tente acessar propriedades de entidades inexistentes.
​Tratamento de Operacoes Singulares (findOne, findById):
Quando uma busca resulta em void (registro nao encontrado), o compilador do rsts intercepta o fluxo e nao executa o hook @pos("find"). O gancho eh ignorado de forma silenciosa, impedindo falhas de quebra de escopo.
​Tratamento de Operacoes Plurais (findMany, paginate):
Quando o banco de dados retorna um array vazio [], o hook @pos("find") roda amarrado ao mapeamento iterativo do array. Como o tamanho do array eh zero, o bloco executa zero vezes de forma segura.
​Fluxo de Mutacao e Manipulacao:
No hook @pre, a funcao recebe como argumento a referencia direta dos dados que estao sendo enviados para gravacao no banco, permitindo mutar propriedades (como gerar slugs ou hashes). No hook @pos, o argumento contem a estrutura resultante trazida pelo driver do banco, ideal para mascaramento, formatacao e sanitizacao de dados antes de serem entregues a camada de controle.
