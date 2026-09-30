---
title: Migrations
description: Gerar e revisar migrations e aplicar migrations dos backends SQL e seeds nomeados.
---

# Migrations de banco de dados

As migrations do Tyrus são arquivos SQL numerados que o desenvolvedor revisa antes de aplicar. Builds e conexões normais com o banco nunca criam nem aplicam migrations automaticamente. Consulte [Comandos de schema do banco](../../../tooling/cli.md#comandos-de-schema-do-banco) para ver a referência completa da CLI.

## Gerar e revisar

`tyrus db migrate generate <name>` cria uma migration inicial a partir dos Models do projeto quando o banco configurado não existe. Migrations geradas validam cada `@foreignKey` contra os Models do projeto no schema inicial ou contra o catálogo SQLite atual nas alterações incrementais. Migrations iniciais também exigem tipos compatíveis nos campos do Model; migrations incrementais verificam a afinidade de tipo SQLite. Ambas verificam tabela e colunas de destino e unicidade, incluindo chaves compostas e índices únicos, no schema SQLite reproduzido. A validação de identificadores SQLite em snapshots não diferencia maiúsculas de minúsculas, mas o snapshot preserva a grafia informada pelo banco. Para um banco existente, exige um snapshot atual do schema e pode criar tabelas para Models novos, adicionar colunas opcionais ou colunas com valores padrão literais e reconstruir uma tabela quando um Model remove colunas ou altera a chave primária, constraints `@unique` ou chaves estrangeiras de saída. As reconstruções copiam os valores mantidos e restauram índices personalizados, triggers da tabela e views a partir do catálogo SQLite. Antes de salvar o SQL gerado, a CLI o reproduz em uma cópia em memória do schema SQLite e valida as views e os triggers resultantes; views e triggers sem relação com a coluna removida não bloqueiam a remoção, mas dependências que quebrem ou façam referência a um campo removido de trigger exigem uma migration manual. A geração também é recusada quando uma coluna removida é usada por um índice, quando outra tabela referencia a tabela reconstruída ou quando adições simultâneas impedem a preservação segura. A aplicação de uma alteração de chave ou chave estrangeira pode falhar se os registros existentes a violarem; nesse caso, a transação SQLite é revertida. Alterações em definições de colunas existentes exigem uma migration escrita manualmente. O comando grava um arquivo SQL numerado e nunca altera o banco. Nomes como `initial_schema` nos exemplos são ilustrativos; substitua-os por um nome descritivo para sua migration ou seed.

A comparação de migrations de Model segue as regras SQLite que não diferenciam maiúsculas de minúsculas para nomes de tabelas e colunas, incluindo destinos de chaves estrangeiras e mapeamentos físicos de colunas. Dois Models ou campos não podem mapear nomes que diferem apenas pela caixa.

## Fluxo típico

Para um banco SQL existente, altere o Model, compare-o com o banco ativo e o snapshot atual, gere uma migration, revise o arquivo SQL numerado em `db/migrations/`, aplique-a e atualize o snapshot. PostgreSQL e MySQL geram novas tabelas de Model e adições seguras de colunas; mudanças que alterem ou removam definições existentes exigem uma migration escrita manualmente. No exemplo abaixo, `add_profile` é um nome escolhido pelo desenvolvedor. Para um banco novo, gere uma migration inicial a partir dos Models, revise e aplique o arquivo e então execute `tyrus db introspect` para criar o snapshot.

<!-- @include: ../../../.fragments/modules/db/migrations/workflow.md -->

<!-- @include: ../../../.fragments/modules/db/migrations/commands.md -->

Inspecione e edite o SQL gerado antes de aplicá-lo. Mapeamentos de tipos SQLite que possam perder valores são recusados; campos `u8[]` do model são mapeados para colunas SQLite `BLOB` e para o tipo lógico de snapshot `bytes`. Depois que uma migration altera o schema, execute `tyrus db introspect` para atualizar o snapshot local usado pelo compilador e pelo Language Server. Snapshots PostgreSQL e MySQL incluem tabelas base visíveis, colunas, chaves, índices, chaves estrangeiras e triggers; o snapshot armazena um identificador hash do destino sem credenciais de conexão.

## Aplicar e acompanhar migrations

`tyrus db migrate status` lista arquivos aplicados e pendentes sem alterar SQLite, PostgreSQL ou MySQL. `tyrus db migrate apply` aplica migrations PostgreSQL em uma única transação e registra o checksum de cada arquivo em `_tyrus_migrations`; no MySQL, grava um estado de recuperação `started` antes de cada migration, pois DDL pode confirmar implicitamente. Aplicações concorrentes no PostgreSQL usam um lock advisory vinculado à transação e no MySQL usam um lock nomeado. O PostgreSQL reverte um lote com falha. Se uma migration MySQL falhar, inspecione o banco e o arquivo antes de tentar novamente; o registro incompleto bloqueia a reaplicação automática. Arquivos aplicados não podem ser editados nem removidos, e não existe comando automático de downgrade.

## Migrations de Model PostgreSQL e MySQL

Para PostgreSQL e MySQL, `tyrus db migrate generate <name>` cria uma migration inicial a partir dos Models do projeto sem se conectar ao banco. Quando já existem migrations, a geração incremental conecta-se ao servidor configurado, verifica se o schema ativo corresponde ao snapshot e pode criar novas tabelas de Model ou adicionar colunas a Models existentes. As colunas adicionadas devem ser opcionais ou ter um default literal; adicionar chaves ou chaves estrangeiras, remover colunas, alterar tipos ou nulabilidade existentes, mudar defaults de colunas existentes e usar `@timestamps` em um Model existente exigem uma migration manual. Para maior segurança, a geração incremental também recusa colunas existentes com defaults ou metadados de chave estrangeira. O gerador aceita campos de inteiros com sinal, ponto flutuante, texto e arrays de bytes, campos obrigatórios e opcionais, defaults literais aceitos pelo backend, chaves primárias, constraints únicas e relações `@foreignKey` validadas para tabelas novas. Chaves primárias inteiras do PostgreSQL recebem geração de identidade; as do MySQL recebem `AUTO_INCREMENT`, e as tabelas MySQL geradas usam InnoDB. O gerador recusa tipos sem suporte e chaves/defaults de texto ou binários no MySQL. Use `tyrus db migrate create <name>` para criar um arquivo SQL identificado pelo backend e escrever migrations posteriores manualmente. `status`, `apply`, `introspect`, `check` e `diff` do schema ativo também aceitam PostgreSQL e MySQL. A comparação com Models e a geração de migrations destrutivas ou de alteração in-place continuam exclusivas do SQLite.

## Seeds

Seeds SQL nomeados ficam em `db/seeds/` e usam `tyrus db seed create`, `status` e `apply`. Aplique as migrations antes dos seeds. A CLI registra cada seed aplicado e recusa alterações em seu checksum; use um novo arquivo de seed para mudanças posteriores nos dados. Escreva instruções idempotentes porque um lote com falha pode ser executado novamente.
