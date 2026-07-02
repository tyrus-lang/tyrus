--------------------------------------------------------------------------------
OPERADOR PIPELINE COMPILADO (`|>`)
--------------------------------------------------------------------------------

* Açúcar sintático resolvido inteiramente durante o build. Permite o encadeamento e 
  a composição funcional de cima para baixo com custo zero de processamento em produção.
* O valor da esquerda é injetado automaticamente como o primeiro argumento da função 
  da direita, eliminando aninhamentos e placeholders visuais poluídos.
  Ex: const resultado = req.body.cpf |> utils.mask.apply("###.###") |> archive.pack;
