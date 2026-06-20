#!/usr/bin/env bash

set -euo pipefail

project_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cargo_home="${CARGO_HOME:-${HOME}/.cargo}"
install_dir="${RSTS_INSTALL_DIR:-${cargo_home}/bin}"
destination="${install_dir}/rsts"

cd "${project_dir}"

echo "==> Executando testes"
cargo test --workspace

echo "==> Compilando em modo release"
cargo build --release

echo "==> Atualizando ${destination}"
mkdir -p "${install_dir}"
cp target/release/rsts "${destination}"

echo "==> rsts atualizado com sucesso"
"${destination}" --version
