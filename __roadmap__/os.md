PLANO DE IMPLEMENTAÇÃO COMPLETO: MÓDULO 'OS'
Este documento especifica a arquitetura, assinaturas e mapeamento em Rust para a implementação completa do módulo nativo os no compilador do rsts. O módulo expõe informações detalhadas sobre o hardware, sistema operacional, rede e ambiente do usuário.

1. DEPENDÊNCIAS DO CORE EM RUST (Cargo.toml)
Para suportar todas as consultas de hardware e rede sem inflar o binário, o core do compilador utilizará as seguintes crates otimizadas:

Ini, TOML
[dependencies]
sysinfo = "0.30"    # Coleta dados de CPU, memória, uptime e kernel
home = "0.5"        # Localização segura do diretório home do usuário
hostname = "0.4"    # Captura o nome de rede da máquina
if_addrs = "0.10"   # Mapeamento leve de interfaces de rede e IPs
2. ESPECIFICAÇÃO COMPLETA DAS APIS E MAPEAMENTO RUST
Seção A: Identificação do Sistema e Constantes
os.platform(): string
Descrição: Retorna a string identificadora do sistema operacional alvo.

Mapeamento Rust: Retorna diretamente o valor de std::env::consts::OS.

Retornos possíveis: "linux", "windows", "macos".

os.arch(): string
Descrição: Retorna a arquitetura do processador para a qual o binário foi compilado.

Mapeamento Rust: Retorna o valor de std::env::consts::ARCH.

Retornos possíveis: "x64", "arm64", "x86".

os.EOL: string
Descrição: Constante que entrega o caractere de fim de linha (End Of Line) nativo do sistema operacional.

Mapeamento Rust:

Rust
#[cfg(windows)]
pub const EOL: &str = "\r\n";
#[cfg(not(windows))]
pub const EOL: &str = "\n";
Seção B: Hardware e Performance
os.cpus(): CpuInfo[]
Descrição: Retorna uma lista de estruturas contendo os dados de cada núcleo lógico do processador.

Mapeamento Rust: Utiliza sysinfo::System::new_all() e itera sobre sys.cpus().

Estrutura de Retorno em rsts:

TypeScript
struct CpuInfo {
    model: string,
    speed: u32, // Frequência em MHz
}
os.totalmem(): u64
Descrição: Retorna a quantidade total de memória RAM física do sistema em bytes.

Mapeamento Rust: sys.total_memory() da crate sysinfo.

os.freemem(): u64
Descrição: Retorna a quantidade de memória RAM física disponível no sistema em bytes.

Mapeamento Rust: sys.free_memory() da crate sysinfo.

os.uptime(): u64
Descrição: Retorna o tempo total de atividade do sistema operacional em segundos.

Mapeamento Rust: sysinfo::System::uptime().

os.loadavg(): f64[]
Descrição: Retorna um array com 3 elementos representando a média de carga da CPU nos últimos 1, 5 e 15 minutos.

Mapeamento Rust: sysinfo::System::load_average(). No Windows, retorna [0.0, 0.0, 0.0] por limitação do OS.

Seção C: Diretórios e Logs do Sistema
os.homedir(): string
Descrição: Retorna o caminho absoluto para o diretório pessoal do usuário atual.

Mapeamento Rust: home::home_dir() convertido para string. Trata falhas retornando uma string vazia ou erro em tempo de compilação.

os.tmpdir(): string
Descrição: Retorna o caminho da pasta temporária padrão do sistema operacional.

Mapeamento Rust: std::env::temp_dir() convertido para caminho legível.

os.hostname(): string
Descrição: Retorna o nome do computador na rede de forma limpa.

Mapeamento Rust: hostname::get() convertido para String.

os.release(): string
Descrição: Retorna a versão de lançamento ou o build atual do Kernel do sistema.

Mapeamento Rust: sysinfo::System::kernel_version().

os.type(): string
Descrição: Retorna o nome do sistema baseado no padrão POSIX.

Mapeamento Rust: sysinfo::System::name().

Retornos comuns: "Linux", "Windows", "Darwin".

Seção D: Usuários e Redes Complexas
os.userInfo(): UserInfo
Descrição: Retorna informações sobre o perfil do usuário ativo que executou o binário.

Estrutura de Retorno em rsts:

TypeScript
struct UserInfo {
    username: string,
    homedir: string,
    shell: string,
}
Mapeamento Rust: O username e shell são resgatados via variáveis de ambiente (USER/USERNAME e SHELL/COMSPEC). O homedir reutiliza a lógica da crate home.

os.networkInterfaces(): NetworkInterface[]
Descrição: Lista todas as placas de rede ativas, seus endereços IP locais (IPv4 e IPv6) e máscaras.

Estrutura de Retorno em rsts:

TypeScript
struct NetworkInterface {
    name: string,
    address: string,
    netmask: string,
    family: string, // "IPv4" ou "IPv6"
}
Mapeamento Rust: O compilador faz um laço iterando pelos resultados obtidos através da chamada nativa if_addrs::getifaddrs().

3. EXEMPLO DE USO EM UM ARQUIVO .RSTS
TypeScript
import { platform, cpus, totalmem, freemem, EOL, homedir } from "os";

fn main() {
    println(`Iniciando análise no sistema: ${platform()}`);
    println(`Diretório do Usuário: ${homedir()}`);
    
    const memoriaTotalGB = totalmem() / 1024 / 1024 / 1024;
    const memoriaLivreGB = freemem() / 1024 / 1024 / 1024;
    
    println(`Memória: ${memoriaLivreGB}GB livres de ${memoriaTotalGB}GB totais.${EOL}`);

    const listaCpus = cpus();
    println(`Seu processador possui ${listaCpus.length} núcleos lógicos.`);
}
