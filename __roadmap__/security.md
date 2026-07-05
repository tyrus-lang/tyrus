1. Geração de Código LLVM (o mais crítico)

Metadados de depuração e provenance (!dbg, !tbaa)
Se a sua linguagem compila para LLVM IR, você precisa gerar metadados corretos de !dbg (debug location). Sem eles, ou com eles incorretos, o LLVM pode fazer otimizações que quebram a semântica (ex: variáveis "desaparecem", ou o otimizador assume caminhos de execução impossíveis).
TBAA (Type-Based Alias Analysis) mal configurado faz o LLVM assumir que ponteiros de tipos diferentes nunca se aliasam. Se sua linguagem permite reinterpretação de memória (uniões, casts), isso gera undefined behavior silencioso.
getelementptr (GEP) e bounds
O GEP do LLVM não faz verificação de limites. Se sua linguagem não for memory-safe (ou tiver unsafe similar ao Rust), você precisa emitir checks explícitos antes de cada GEP. LLVM confia que os índices estão corretos.
alloca e mem2reg
Alocações na stack com alloca são baratas, mas se você promover tudo para SSA via mem2reg, precisa garantir que não haja uso de ponteiros para variáveis que saíram de escopo. Isso é análogo a dangling references.
Intrinsics de overflow
Use sadd.with.overflow, umul.with.overflow, etc., para aritmética segura. Se sua linguagem quer wrapping explícito vs. trapping, emita os intrinsics corretos.

2. Frontend e Parser (Rust side)

Panics do Rust no parser/compilador
Use Result extensivamente. Um unwrap() ou expect() inesperado em um caminho de código raro pode crashar o compilador. Isso não é só um bug — em cenários de compilação remota ou CI, um crash pode ser vetor de negação de serviço.
Path traversal em include / import
Se sua linguagem tem um sistema de módulos que lê arquivos baseado em caminhos do usuário (ex: include "..."), sanitize absolutamente os paths. Um ../../etc/passwd não pode ser lido.
Recursão no parser
Parsers recursivos descendentes sem proteção contra deep nesting podem estourar a stack. Use um limite de profundidade configurável ou um parser iterativo.

3. Sistema de Tipos e Semântica

Integer overflow
Defina claramente: wrapping, saturating, ou trapping? Rust usa wrapping em debug e release, mas em linguagens novas você pode querer trapping por default (mais seguro, mas mais lento). Documente e implemente consistentemente.
Nullable pointers / option types
Se sua linguagem permite ponteiros nulos, você precisa de checks em cada dereferência. Se não permite (como Rust), garanta que o sistema de tipos realmente impeça isso. LLVM não vai te ajudar aqui — ele aceita store null, ptr sem reclamar.
Uninitialized memory
LLVM assume que toda memória é inicializada antes do uso. Se sua linguagem permite variáveis não inicializadas, você precisa emitir poison ou undef e lidar com isso. LLVM otimiza agressivamente baseado na suposição de que undef só aparece em caminhos não executados.

4. Interface com C / FFI

ABI mismatch
LLVM segue a ABI da plataforma, mas se você chama funções C, precisa garantir que a convenção de chamada (calling convention), alinhamento e layout de structs são idênticos. Um campo bool em C pode ser 1 byte, mas LLVM pode usar i1 (1 bit).
Ponteiros dangling via FFI
Se sua linguagem tem um garbage collector ou borrow checker, objetos passados para C não podem ser movidos ou coletados enquanto C ainda tem referência.

5. Otimizações LLVM que podem quebrar sua semântica

OtimizaçãoRisco-O2 / -O3Assume que não há undefined behavior. Um pequeno erro na geração de IR vira comportamento imprevisível.memcpy de tipos paddingLLVM pode otimizar cópias de structs com padding, mas se você depende de zero-initialization de padding (ex: para hash), isso quebra.instcombinePode transformar (a + b) < a em a > INT_MAX - b e assumir que não há overflow signed.globaloptPode transformar variáveis globais em constantes se achar que nunca mudam, mesmo que FFI as modifique.

6. Cuidados específicos de Rust na implementação

unsafe no compilador
Evite unsafe no seu código Rust, mesmo para manipular Vec<u8> de bytes do LLVM IR. Se precisar usar unsafe, envolva em uma API segura mínima e audite cada uso.
Gerenciamento de memória do LLVM C++ API
A crate llvm-sys expõe a API C do LLVM. Muitas operações retornam ponteiros raw que precisam ser gerenciados. Você pode vazar memória (não é falha de segurança direta, mas pode causar DoS em compilações grandes) ou usar-after-free se a ordem de destruição estiver errada.
Checklist rápido de segurança
 Overflow aritmético: trapping por default, wrapping explícito
 Toda alocação tem bounds check antes do GEP
 Metadados !dbg e !tbaa gerados corretamente
 Caminhos de include sanitizados contra path traversal
 Limite de profundidade no parser
 Sem unwrap() em produção — use Result + erros descritivos
 FFI: calling conventions, alinhamento, e pinning de objetos
 Testar com -O2 e -O3 + sanitizers (ASan, UBSan, MSan)
 Documentar qual UB a linguagem permite (se houver) e qual é proibida
Se você tiver uma área específica em mente (ex: gerenciamento de memória, sistema de tipos, ou integração com LLVM), posso aprofundar. Qual é o foco principal da sua linguagem?
Criar scripts, cli, API, no futuro talvez web.
ótimo, uma linguagem com foco em scripts, CLI, API e possivelmente web — isso coloca a segurança em uma posição ainda mais central, porque esses domínios lidam com entrada de usuário, dados de rede e execução concorrente. Vou adaptar os cuidados para esse perfil específico.

7. Tratamento de Entrada (o maior vetor de ataque)

Parsing de argumentos de CLI
Sua linguagem provavelmente terá uma biblioteca padrão para argumentos. Se você mesmo implementar o parser, cuidado com:
Argumentos extremamente longos — sem limite de tamanho, um --flag com 10 MB de caracteres pode causar DoS no parser (explosão de memória ou CPU com backtracking).
Injeção via argumentos — se o usuário passa --exec='rm -rf /' e sua linguagem avalia strings como código, isso é RCE. Nunca use eval() ou similar em argumentos a menos que explicitamente documentado como recurso.
Parsing de HTTP/JSON (para APIs/web)
Se sua linguagem for usada para escrever servidores HTTP, o parser de requisições HTTP é extremamente crítico. Um parser mal escrito pode ter:
HTTP Request Smuggling (Content-Length vs Transfer-Encoding mal interpretados)
CRLF injection em headers (se você não sanitiza \r\n no valor de headers)
Path traversal em rotas (/../../etc/passwd)
Para JSON, use uma biblioteca testada (ex: serde_json via Rust FFI) em vez de escrever do zero. Parsers JSON caseiros são a fonte mais comum de CVEs em linguagens novas.
Encoding e Unicode
Entrada de usuário pode vir em UTF-8, mas também UTF-16, Latin-1, ou bytes brutos. Se sua linguagem normaliza para UTF-8 internamente:
Cuidado com buffer overflow se a expansão de UTF-8 para UTF-8 (ex: overlong sequences) for mal calculada.
Normalização Unicode (NFC vs NFD) pode causar problemas de segurança em comparação de strings (ex: autenticação baseada em nome de usuário).

8. Execução de Scripts e eval()

Se sua linguagem permite execução dinâmica de código (como JavaScript, Lua, Python), isso é uma fonte imensa de riscos:
Escopo e isolamento
Um eval("os.execute('rm -rf /')") não pode ser permitido a menos que explicitamente habilitado. Sua linguagem precisa de:
Modo restrito (sandbox) por default — sem acesso a sistema de arquivos, rede, ou processos.
Permissões granulares — o script pode ler arquivos mas não escrever? Pode fazer requisições HTTP mas não executar comandos?
Timeouts — loops infinitos em scripts não podem travar o runtime.
Captura de exceções e vazamento de informação
Se um eval() lança um erro, a mensagem de erro não pode vazar caminhos de arquivo do servidor, endereços de memória, ou stack traces internas.

9. Concorrência e Paralelismo (CLI/API/Web)

Data races em closures/callbacks
Se sua linguagem tem closures que capturam variáveis do escopo externo e rodam em threads diferentes, você precisa decidir:
Borrow checker (como Rust) — seguro, mas complexo de implementar.
GC com write barrier (como Go) — mais fácil, mas com pausas.
Cópia por default (como JavaScript) — seguro para primitivos, mas não para objetos grandes.
Sem um mecanismo, data races produzem undefined behavior (LLVM assume single-threaded por default em muitos passes).
State compartilhado em servidores web
Se sua linguagem tem variáveis globais mutáveis, dois requests concorrentes podem corromper o estado. Considere:
Apenas imutáveis por default — mutabilidade deve ser explícita e protegida.
Canais ou actors — como Go channels ou Erlang actors, mais seguros que locks.

10. Garbage Collection (se você for implementar)

Para scripts e APIs, GC é quase obrigatório (a menos que você tenha borrow checker como Rust). Cuidados:
Use-after-free via FFI
Se uma função C recebe um ponteiro para um objeto gerenciado pelo GC, e o GC coleta o objeto antes de C terminar de usá-lo, você tem use-after-free. Solução: pinning (como GcBox em alguns runtimes) ou referências contadas.
Race conditions no GC
Se o GC roda em paralelo com o mutator (seu código), você precisa de barriers de leitura/escrita. Sem elas, o GC pode perder referências e coletar objetos vivos.
Pausas longas
Para APIs e web, pausas de GC > 100 ms causam timeouts e má experiência. Considere GC incremental ou concorrente.

11. Memória e Stack (específico para CLI/scripts)

Stack overflow em recursão
Scripts tendem a usar recursão (ex: processamento de diretórios). Sem proteção, uma recursão profunda estoura a stack do Rust/LLVM (~2 MB default). Soluções:
Trampolining para tail calls.
Stack size configurável por thread.
Limite de profundidade com erro amigável.
Vazamento de memória em loops longos
Scripts que rodam por dias (servidores, daemons CLI) não podem vazar memória. Se sua linguagem tem GC, ele precisa coletar ciclos. Se não tem, a biblioteca padrão precisa evitar referências circulares.

12. Integração com o Sistema (CLI)

Execução de comandos externos
Sua linguagem provavelmente terá algo como os.execute() ou subprocess.run(). Riscos:
Command injection — os.execute("ls " + user_input) onde user_input é ; rm -rf /. Nunca use shell (/bin/sh -c) por padrão; use execvp com array de argumentos.
Argumentos com caracteres especiais — mesmo com execvp, se o argumento for --verbose e a flag for interpretada pelo binário chamado, pode ser injeção indireta.
Variáveis de ambiente
Scripts herdam o ambiente do processo pai. Se sua linguagem expõe getenv(), cuidado com:
PATH injection — se o script chama os.execute("tool") sem caminho absoluto, um PATH malicioso pode substituir o binário.
LD_PRELOAD — se sua linguagem carrega bibliotecas C dinamicamente, LD_PRELOAD pode injetar código.

13. Compilação e Distribuição

Ofuscação de binários
Não confie em ofuscação para segurança. Se sua linguagem compila para binário nativo (via LLVM), o código pode ser decompilado. Informações sensíveis (chaves de API, senhas hardcoded) estarão visíveis.
Dependências do runtime
Se sua linguagem precisa de uma biblioteca compartilhada (libfoo.so), usuários podem substituí-la por uma versão maliciosa. Considere:
Binários estáticos (linkar tudo junto).
Verificação de hash das bibliotecas carregadas.

14. Recomendações práticas para sua linguagem

ÁreaAção prioritáriaParserLimite de tamanho de entrada e profundidade. Teste com fuzzing (AFL, libFuzzer)HTTPUse uma crate Rust já testada (hyper, actix-web) via FFI em vez de implementar do zeroeval()Modo sandbox com permissões explícitas e timeout obrigatórioConcorrênciaCópias por default + canais para comunicação entre threadsGCIncremental ou concorrente, com pinning para FFIComandos externosexecvp com array, nunca shell stringTestesRode LLVM sanitizers (ASan, UBSan, TSan) em toda a suíte de testesFuzzingFuzz o parser, o compilador, e o runtime com entradas malformadas
Para scripts, CLI e API, o foco principal é: entrada de usuário nunca é confiável, e erros no parser/runtime são vetores de ataque. Se você me disser qual parte está implementando agora (parser, runtime, FFI, etc.), posso dar recomendações mais específicas.
