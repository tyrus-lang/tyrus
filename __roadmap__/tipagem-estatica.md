--------------------------------------------------------------------------------
MOTOR DE TIPOS UTILITÁRIOS (SISTEMA DE TIPAGEM ESTRUTURAL ESTÁTICO)
--------------------------------------------------------------------------------

Como a linguagem opera puramente através de padrões funcionais, eliminando a 
necessidade de classes e tabelas dinâmicas em tempo de execução, os seguintes tipos 
utilitários são resolvidos pelo checador estático durante o processo de build:

* extends      -> Validação de herança estrutural de campos entre tipos.
* Partial<T>   -> Altera as propriedades de um objeto para torná-las opcionais (?).
* Required<T>  -> Altera as propriedades tornando todos os campos obrigatórios.
* Pick<T, K>   -> Cria um novo tipo filtrando e mantendo apenas as chaves selecionadas.
* Omit<T, K>   -> Cria um novo tipo removendo explicitamente as chaves selecionadas.
* Readonly<T>  -> Trava todas as chaves do objeto no modo de leitura estrita.
* Record<K, T> -> Mapeia dicionários dinâmicos definindo chaves e tipos de valores fixos.
* Exclude<T, U>-> Remove membros específicos de uma união de tipos literais.
* Extract<T, U>-> Mantém apenas a interseção de membros entre uniões de tipos.
* ReturnType<T>-> Captura e isola o tipo do retorno de uma função.
* Parameters<T>-> Captura os tipos dos argumentos de uma função em formato de tupla.
