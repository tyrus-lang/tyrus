---
title: Segurança SQL
description: Vinculação de parâmetros e superfície SQL aceita por tyrus:db.
---

# Segurança SQL

`db.exec`, `db.getOne<T>` e `db.getMany<T>` recebem literais de string SQL e um literal de array separado para os valores. Cada placeholder `?` é vinculado como valor pela API de instruções SQLite; os valores dos parâmetros nunca são concatenados ao texto SQL.

Placeholders não representam nomes de tabela, nomes de coluna, operadores nem fragmentos SQL. Expressões de SQL dinâmico e concatenação são recusadas por essas APIs. Quando a aplicação precisar de poucas formas de consulta, escolha entre alternativas completas de SQL literal no fluxo do programa.

O compilador valida os comandos aceitos com o snapshot local do schema. `db.exec` aceita um único `INSERT`, `UPDATE` ou `DELETE` de uma tabela; `UPDATE` e `DELETE` exigem `WHERE`. Os métodos de leitura aceitam o subconjunto documentado de `SELECT`. Eles não aceitam SQL arbitrário, joins ou expressões calculadas.

Em um `SELECT *` de uma única tabela, a geração de código substitui `*` pelos campos escapados da interface de resultado solicitada, para que o SQLite retorne apenas as colunas necessárias ao decoder. Projeções explícitas podem usar aliases, mas os nomes de saída devem corresponder de forma única e exata aos campos da interface de resultado. Colunas desconhecidas, campos ausentes ou extras, aliases ambíguos, expressões não suportadas e quantidades ou tipos incompatíveis de parâmetros são recusados durante a validação.

Essas restrições e os parâmetros vinculados impedem que valores de consulta alterem a estrutura SQL pelas APIs de `tyrus:db`. Continue validando autorização e regras de negócio no código da aplicação; a validação do schema não decide se quem chamou pode acessar uma linha.

Use [`tyrus db explain-sql`](/pt/tooling/cli#comandos-de-schema-do-banco) com SQL enviado pelo stdin para inspecionar o SQL normalizado e os tipos de parâmetros inferidos. O comando valida pelo snapshot local sem abrir o banco, oculta literais string e numéricos e nunca exibe valores vinculados.
