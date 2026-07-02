--------------------------------------------------------------------------------
2. GERADOR UNIVERSAL DE CÓDIGO DE BARRAS (`rsts:utils`)
--------------------------------------------------------------------------------

OBJETIVO:
Expandir o módulo de utilitários centrais com suporte nativo à automação comercial, 
logística e geração de etiquetas de estoque/produtos, eliminando dependências que 
geram layouts instáveis ou exigem renderização via Canvas no front-end.

COMO IMPLEMENTAR USANDO O RUST PRONTO:
1. Adicionar o submódulo `barcode` dentro do ecossistema global do `rsts:utils`.
2. Envelopar a crate `barcoders` do Rust para realizar os cálculos matemáticos 
   de simbologias e codificações de barras em microssegundos na CPU.
3. O Rust suportará nativamente os padrões universais: EAN-13 (varejo/produtos), 
   Code-128 (logística/etiquetas) e ITF (boletos bancários).
4. O motor em Rust calcula os dígitos verificadores automaticamente se omitidos e 
   retorna o código de barras vetorizado em uma String contendo uma tag SVG pura, 
   leve e imune a distorções de renderização gráfica.

EXEMPLO DE USO NO CÓDIGO (main.rsts):
import { barcode } from "rsts:utils";

// 1. Geração de código de barras para produtos do PDV Master (Padrão EAN-13)
// O Rust calcula o último dígito verificador caso o desenvolvedor envie apenas 12 dígitos
const svgProduto = barcode.toSvg("789123456789", { 
    format: "EAN13", 
    height: 60,
    includeText: true // Adiciona a numeração legível logo abaixo das barras
});

// 2. Geração para fins logísticos ou etiquetas internas (Padrão Code-128)
const svgEtiqueta = barcode.toSvg("PROD-NURS-2026", { 
    format: "Code128", 
    height: 40 
});

// O resultado é um SVG de texto puro, ideal para ser enviado direto na resposta da API
res.send(svgProduto);
