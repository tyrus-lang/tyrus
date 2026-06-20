# rsts Language Support

Extensão oficial do Visual Studio Code para a linguagem **rsts**.

## Recursos

- syntax highlight e configuração de edição para `.rsts`;
- diagnósticos de parser, ownership, identificadores desconhecidos e imports;
- hover com o tipo de variáveis, parâmetros e funções;
- go to definition local e entre módulos;
- autocomplete de símbolos locais;
- auto-import de símbolos exportados pelo projeto;
- Quick Fix para identificadores que podem ser importados.

## Desenvolvimento

O executável `rsts` precisa estar atualizado e disponível no `PATH`. Na raiz do
repositório:

```bash
./scripts/rsts
cd editors/vscode
npm install
npm run check
npm run build
```

Abra `editors/vscode` no VS Code e pressione `F5`. Para usar outro executável,
configure `rsts.server.path`.

## Empacotamento

Na raiz do repositório, o processo completo de empacotamento e instalação pode
ser executado com:

```bash
./scripts/code
```

Ou manualmente, dentro de `editors/vscode`:

```bash
npm run package
code --install-extension rsts-language-support-0.2.0.vsix --force
```
