---
title: Lucide
description: Uso de ícones SVG do Lucide como componentes Tyrus removíveis pelo tree-shaking.
---

# Lucide

O Lucide publica assets SVG estáticos independentes de framework por meio do [`lucide-static`](https://lucide.dev/guide/static/). Consulte o [catálogo de ícones Lucide](https://lucide.dev/icons/) oficial.

## Nomes de ícones no Tyrus

Os nomes dos arquivos do Lucide usam kebab-case em letras minúsculas, enquanto os identificadores de componentes Tyrus usam PascalCase. Coloque em maiúscula a inicial de cada palavra separada por hífen e remova os hífens: `minus` vira `Minus`, e `square-arrow-left-enter` vira `SquareArrowLeftEnter`.

Importe um ícone convertendo o nome do arquivo para PascalCase. O Tyrus resolve nomes PascalCase pelo catálogo fixado de `lucide-static` durante o build, então o módulo acessa o catálogo sem compilar ou incluir toda a coleção no executável do Tyrus. Por exemplo, `SquareArrowLeftEnter` corresponde a `square-arrow-left-enter.svg`. O build falha com uma mensagem acionável se o ícone não existir na versão fixada. Os ícones importados são compilados como SVG inline, e somente as definições importadas são emitidas no bundle principal ou no chunk lazy que as utiliza.

```tyrus
import { Minus, Plus, ScreenShare } from "tyrus:icons/lucide";

const CounterButton = () => (
    <div>
        <button type="button" aria-label="Decrease count"><Minus size="48" /></button>
        <button type="button" aria-label="Increase count"><Plus size="48" /></button>
        <ScreenShare size="24" color="currentColor" strokeWidth={1.5} class="screen-share" ariaLabel="Share screen" />
    </div>
);
```

Os componentes Lucide aceitam as dimensões opcionais `size`, `width` e `height` como strings ou inteiros. `size` tem valor padrão `18` e define as duas dimensões; `width` e `height` explícitos o substituem independentemente. As propriedades opcionais `color` e `strokeWidth` personalizam o traço, cujo padrão é `currentColor` e largura `2`. A propriedade `class` é encaminhada ao elemento SVG. Por padrão, os ícones ficam ocultos para tecnologias assistivas; `ariaLabel` atribui o papel de imagem e um nome acessível, enquanto `ariaHidden` pode substituir explicitamente o padrão quando não há um rótulo. Os ícones são SVG inline e não exigem requisições de rede em tempo de execução.

## Download e cache durante o build

O build fixa `lucide-static` na versão `1.75.0`. Se um SVG importado ainda não estiver no cache, o Tyrus lê por HTTPS o índice de metadados dos arquivos do pacote e baixa somente os SVGs solicitados. Antes de armazenar o asset, verifica o pacote e a versão, o caminho, o tipo MIME, o tamanho e o valor de integridade SHA-256 fornecido por esses metadados HTTPS. O cache é versionado por usuário e, no Unix, tem permissões restritas ao usuário atual. Os assets em cache são verificados novamente em cada build. Se o ícone estiver em cache, o build pode funcionar offline; um ícone ausente exige acesso à rede. Erros temporários de rede são exibidos e tentados novamente a cada cinco segundos até o sucesso ou interrupção. O navegador nunca baixa ícones de uma CDN.

O parser SVG aceita somente XML limitado com namespace SVG explícito, elementos vetoriais conhecidos e listas de atributos permitidos por elemento. Ele rejeita conteúdo ativo, referências externas, estilos, manipuladores de eventos, entidades e geometria não suportada. O Tyrus mantém os avisos de licença aplicáveis do Lucide e do Feather em sua própria distribuição; projetos gerados e bundles da aplicação não recebem arquivos de licença duplicados. Ao atualizar a versão fixada do pacote, revise os nomes do catálogo, o sanitizador com os novos assets, o aviso de licença e os testes focados de build.

## Licença

O Lucide é distribuído sob a licença ISC. Alguns ícones, incluindo `minus` e `plus`, derivam do Feather e também são cobertos pela licença MIT. Consulte a [licença upstream do Lucide](https://github.com/lucide-icons/lucide/blob/main/LICENSE) e preserve os avisos aplicáveis ao redistribuir assets de ícones ou cópias geradas.
