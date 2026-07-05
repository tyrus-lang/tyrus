# Implementação - rsts dev e Compilação Incremental

## Objetivo

Fornecer uma experiência de desenvolvimento extremamente rápida para projetos rsts, com recompilação incremental, reinício automático da aplicação e cache de compilação.

---

## Comandos

### Desenvolvimento

```bash
rsts dev
```

Executa:

- file watcher;
- compilação incremental;
- reinício automático;
- logs em tempo real.

Opções futuras:

```bash
rsts dev --port 3000
rsts dev --watch src/
rsts dev --no-openapi
rsts dev --clear
```

---

### Build

```bash
rsts build
```

Build normal.

```bash
rsts build --incremental
```

Reutiliza cache de compilação para reduzir o tempo de build.

---

### Limpeza

```bash
rsts clean
```

Remove cache e artefatos de build.

---

## Fluxo

1. Detectar alteração em arquivos `.rsts`.
2. Aplicar debounce para múltiplos saves rápidos.
3. Descobrir módulos afetados.
4. Recompilar somente os módulos necessários.
5. Regenerar OpenAPI apenas quando necessário.
6. Reiniciar a aplicação.
7. Exibir tempo de rebuild.

---

## Cache

Estrutura sugerida:

```text
.rsts-cache/
  ast/
  symbols/
  types/
  llvm-ir/
  objects/
```

Persistir:

- AST;
- tabela de símbolos;
- tipos;
- LLVM IR;
- objetos compilados.

---

## Análise de dependências

Se mudar apenas a implementação interna de um módulo:

- recompilar somente esse módulo.

Se mudar uma interface exportada:

- recompilar dependentes.

Se mudar um schema:

- recompilar controllers e rotas afetadas;
- atualizar OpenAPI.

Se mudar uma rota:

- atualizar somente a documentação e handlers envolvidos.

---

## Reinício automático

Primeira versão:

- graceful shutdown;
- subir novo processo automaticamente.

Fluxo:

```text
Arquivo alterado
        ↓
Rebuild incremental
        ↓
Graceful shutdown
        ↓
Novo processo
```

---

## Graceful shutdown

Antes de finalizar:

- parar de aceitar novas conexões;
- concluir requisições em andamento;
- fechar conexões com banco;
- liberar recursos.

---

## Logs

Exemplo:

```text
rsts dev

✓ watching src/
✓ server running at http://localhost:3000
✓ docs available at http://localhost:3000/docs

change detected:
src/services/user.rsts

✓ checked 1 file
✓ rebuilt 3 modules
✓ restarted in 420ms
```

---

## OpenAPI

Regenerar apenas quando houver alteração em:

- rotas;
- schemas;
- responses;
- Validator Decorations.

---

## Roadmap

### Fase 1

- `rsts dev`
- file watcher
- restart automático

### Fase 2

- cache de compilação
- compilação incremental

### Fase 3

- análise de dependências
- rebuild seletivo

### Fase 4

- regeneração incremental do OpenAPI

### Fase 5

- métricas de build
- estatísticas de cache

---

## Decisões

- `rsts dev` usa compilação incremental por padrão.
- `rsts build --incremental` reutiliza cache.
- `rsts clean` remove cache e build.
- Hot reload em memória pode ficar para uma versão futura; inicialmente usar restart automático com graceful shutdown.
