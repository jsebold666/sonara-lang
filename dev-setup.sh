#!/usr/bin/env bash
# dev-setup.sh — Configura o ambiente de desenvolvimento local do Sonara
# Instala Rust, áudio engine, conversor e compila a partir do código-fonte.
# Uso: ./dev-setup.sh
set -euo pipefail

# ── cores ─────────────────────────────────────────────────────────────────────
RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'
CYAN='\033[0;36m'; BOLD='\033[1m'; NC='\033[0m'

ok()     { echo -e "${GREEN}  ✓${NC} $*"; }
info()   { echo -e "${CYAN}  →${NC} $*"; }
warn()   { echo -e "${YELLOW}  !${NC} $*"; }
die()    { echo -e "${RED}  ✗ ERRO:${NC} $*" >&2; exit 1; }
header() { echo -e "\n${BOLD}${CYAN}$*${NC}"; echo "────────────────────────────────────────"; }

# ── detecta OS ────────────────────────────────────────────────────────────────
OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Darwin)
    DISTRO="macos"
    ;;
  Linux)
    if [ -f /etc/os-release ]; then
      . /etc/os-release
      DISTRO="${ID:-unknown}"
    else
      DISTRO="unknown"
    fi
    ;;
  *)
    die "Sistema operacional não suportado: $OS. Use Linux ou macOS."
    ;;
esac

# ── detecta Rosetta 2 (Mac Apple Silicon rodando em modo x86_64) ──────────────
BREW_CMD="brew"
ROSETTA=0
if [ "$OS" = "Darwin" ]; then
  TRANSLATED="$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)"
  if [ "$TRANSLATED" = "1" ]; then
    ROSETTA=1
    # Homebrew ARM fica em /opt/homebrew — precisa de arch -arm64
    if [ -d "/opt/homebrew" ]; then
      BREW_CMD="arch -arm64 brew"
    fi
  fi
fi

echo ""
echo -e "${BOLD}${CYAN}Sonara — Dev Setup${NC}"
echo "────────────────────────────────────────"
echo -e "  Sistema : ${CYAN}$OS${NC} ($ARCH)"
echo -e "  Distro  : ${CYAN}$DISTRO${NC}"
if [ "$ROSETTA" = "1" ]; then
  echo -e "  Modo    : ${YELLOW}Rosetta 2 (x86_64 em Apple Silicon)${NC}"
  echo -e "  Brew    : ${CYAN}$BREW_CMD${NC}"
fi
echo ""


# ═══════════════════════════════════════════════════════════════════════════════
# PASSO 1 — Rust
# ═══════════════════════════════════════════════════════════════════════════════
header "PASSO 1 — Rust"

if command -v cargo &>/dev/null; then
  RUST_VER="$(cargo --version)"
  ok "Rust já instalado: $RUST_VER"
else
  info "Instalando Rust via rustup..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path
  # Carrega rustup no PATH desta sessão
  source "$HOME/.cargo/env" 2>/dev/null || export PATH="$HOME/.cargo/bin:$PATH"
  ok "Rust instalado: $(cargo --version)"
fi

# Garante que cargo está no PATH para o restante deste script
export PATH="$HOME/.cargo/bin:$PATH"


# ═══════════════════════════════════════════════════════════════════════════════
# PASSO 2 — SuperCollider (audio engine)
# ═══════════════════════════════════════════════════════════════════════════════
header "PASSO 2 — SuperCollider (audio engine)"

# Verifica sclang no PATH E no bundle macOS
SCLANG_APP="/Applications/SuperCollider.app/Contents/MacOS/sclang"
SCLANG_APP2="/Applications/SuperCollider 3.app/Contents/MacOS/sclang"

sclang_found() {
  command -v sclang &>/dev/null || [ -x "$SCLANG_APP" ] || [ -x "$SCLANG_APP2" ]
}

# Se instalado como .app, cria um wrapper script (NÃO symlink).
# Symlink faz sclang não encontrar a SCClassLibrary (busca relativa ao executável).
# O wrapper chama o caminho absoluto, resolvendo o problema.
create_sclang_wrapper() {
  local app_bin=""
  [ -x "$SCLANG_APP" ]  && app_bin="$SCLANG_APP"
  [ -x "$SCLANG_APP2" ] && app_bin="$SCLANG_APP2"
  if [ -n "$app_bin" ]; then
    local wrapper="$HOME/.local/bin/sclang"
    mkdir -p "$HOME/.local/bin"
    # Remove symlink antigo se existir
    rm -f "$wrapper"
    cat > "$wrapper" << WRAPPER_EOF
#!/usr/bin/env bash
exec "$app_bin" "\$@"
WRAPPER_EOF
    chmod +x "$wrapper"
    export PATH="$HOME/.local/bin:$PATH"
    ok "Wrapper criado: $wrapper → $app_bin"
  fi
}

link_sclang_if_needed() {
  # Só cria wrapper se não há sclang no PATH, ou se o existente é um symlink
  # (symlinks causam o erro de SCClassLibrary não encontrada)
  if ! command -v sclang &>/dev/null; then
    create_sclang_wrapper
  elif [ -L "$(command -v sclang)" ]; then
    warn "sclang no PATH é um symlink — recriando como wrapper script..."
    create_sclang_wrapper
  fi
}

if sclang_found; then
  link_sclang_if_needed
  ok "SuperCollider encontrado"
else
  info "Instalando SuperCollider..."
  case "$DISTRO" in
    macos)
      if ! command -v brew &>/dev/null; then
        die "Homebrew não encontrado. Instale em https://brew.sh e rode novamente."
      fi
      $BREW_CMD install supercollider
      link_sclang_if_needed
      ok "SuperCollider instalado"
      ;;
    ubuntu|debian|linuxmint|pop|raspbian)
      sudo apt-get update -qq
      sudo apt-get install -y supercollider-common supercollider-language supercollider-server -qq
      ok "SuperCollider instalado"
      ;;
    fedora|rhel|centos|rocky|almalinux)
      sudo dnf install -y supercollider -q
      ok "SuperCollider instalado"
      ;;
    arch|manjaro|endeavouros)
      sudo pacman -S --noconfirm supercollider
      ok "SuperCollider instalado"
      ;;
    *)
      warn "Distro '$DISTRO' não reconhecida."
      warn "Instale o SuperCollider manualmente: https://supercollider.github.io/downloads"
      warn "Continuando sem SuperCollider (só 'sonara test' funcionará sem ele)"
      ;;
  esac
fi


# ═══════════════════════════════════════════════════════════════════════════════
# PASSO 3 — FFmpeg (conversor WAV → MP3)
# ═══════════════════════════════════════════════════════════════════════════════
header "PASSO 3 — FFmpeg (conversor de áudio)"

if command -v ffmpeg &>/dev/null; then
  ok "FFmpeg já instalado: $(ffmpeg -version 2>&1 | head -1 | cut -d' ' -f1-3)"
else
  info "Instalando FFmpeg..."
  case "$DISTRO" in
    macos)
      $BREW_CMD install ffmpeg
      ok "FFmpeg instalado"
      ;;
    ubuntu|debian|linuxmint|pop|raspbian)
      sudo apt-get install -y ffmpeg -qq
      ok "FFmpeg instalado"
      ;;
    fedora|rhel|centos|rocky|almalinux)
      # Requer RPM Fusion no Fedora/RHEL
      sudo dnf install -y ffmpeg -q 2>/dev/null || {
        warn "ffmpeg não encontrado nos repos padrão."
        warn "No Fedora: sudo dnf install -y https://download1.rpmfusion.org/free/fedora/rpmfusion-free-release-\$(rpm -E %fedora).noarch.rpm"
        warn "Depois: sudo dnf install -y ffmpeg"
      }
      ;;
    arch|manjaro|endeavouros)
      sudo pacman -S --noconfirm ffmpeg
      ok "FFmpeg instalado"
      ;;
    *)
      warn "Instale FFmpeg manualmente: https://ffmpeg.org/download.html"
      ;;
  esac
fi


# ═══════════════════════════════════════════════════════════════════════════════
# PASSO 4 — Build do projeto
# ═══════════════════════════════════════════════════════════════════════════════
header "PASSO 4 — Compilando Sonara"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

# Em Rosetta, garante que compila para aarch64 (binário nativo Apple Silicon)
if [ "$ROSETTA" = "1" ] && command -v arch &>/dev/null; then
  info "Compilando em modo release (arch -arm64)..."
  arch -arm64 cargo build --release 2>&1 | tail -5
else
  info "Compilando em modo release..."
  cargo build --release 2>&1 | tail -5
fi

BINARY="$SCRIPT_DIR/target/release/sonara"
if [ -f "$BINARY" ]; then
  ok "Binário gerado: $BINARY"
else
  die "Build falhou — binário não encontrado em $BINARY"
fi


# ═══════════════════════════════════════════════════════════════════════════════
# PASSO 5 — Testes unitários
# ═══════════════════════════════════════════════════════════════════════════════
header "PASSO 5 — Testes"

info "Rodando cargo test..."
CARGO_TEST_CMD="cargo test"
[ "$ROSETTA" = "1" ] && CARGO_TEST_CMD="arch -arm64 cargo test"
if $CARGO_TEST_CMD 2>&1 | tail -20; then
  ok "Todos os testes passaram"
else
  warn "Alguns testes falharam — veja o output acima"
fi


# ═══════════════════════════════════════════════════════════════════════════════
# PASSO 6 — Symlink / PATH
# ═══════════════════════════════════════════════════════════════════════════════
header "PASSO 6 — Configurando comando 'sonara'"

DEV_BIN_DIR="$SCRIPT_DIR/.dev_bin"
mkdir -p "$DEV_BIN_DIR"

# Cria um wrapper que sempre aponta para o build mais recente
cat > "$DEV_BIN_DIR/sonara" <<'WRAPPER'
#!/usr/bin/env bash
# Wrapper de dev: usa o binário do cargo build --release
SCRIPT="$(readlink -f "${BASH_SOURCE[0]}" 2>/dev/null || realpath "${BASH_SOURCE[0]}")"
ROOT="$(dirname "$SCRIPT")/.."
exec "$ROOT/target/release/sonara" "$@"
WRAPPER
chmod +x "$DEV_BIN_DIR/sonara"

ok "Wrapper criado em $DEV_BIN_DIR/sonara"

# Adiciona ao PATH do shell
add_path_line() {
  local rc="$1"
  local line="export PATH=\"$DEV_BIN_DIR:\$PATH\""
  if [ -f "$rc" ] && grep -qF "$DEV_BIN_DIR" "$rc" 2>/dev/null; then
    ok "$rc — PATH já configurado"
  elif [ -f "$rc" ]; then
    printf '\n# Sonara dev build\n%s\n' "$line" >> "$rc"
    ok "$rc — PATH atualizado"
  fi
}

[ -f "$HOME/.bashrc" ]  && add_path_line "$HOME/.bashrc"
[ -f "$HOME/.zshrc" ]   && add_path_line "$HOME/.zshrc"
[ -f "$HOME/.profile" ] && add_path_line "$HOME/.profile"

# Ativa na sessão atual também
export PATH="$DEV_BIN_DIR:$PATH"


# ═══════════════════════════════════════════════════════════════════════════════
# PASSO 7 — Testa sintaxe de um arquivo de exemplo
# ═══════════════════════════════════════════════════════════════════════════════
header "PASSO 7 — Teste de sintaxe nos exemplos"

run_test() {
  local file="$1"
  local name
  name="$(basename "$file")"
  if "$BINARY" test "$file" &>/dev/null; then
    ok "$name — sintaxe válida"
  else
    warn "$name — erro de sintaxe (veja: $BINARY test $file)"
  fi
}

run_test "$SCRIPT_DIR/examples/jingle_bells/jingle_bells.son"
run_test "$SCRIPT_DIR/examples/moonlight_sonata/moonlight_sonata.son"
run_test "$SCRIPT_DIR/examples/phase1_test/phase1_test.son"
run_test "$SCRIPT_DIR/examples/asa_branca/asa_branca.son"
run_test "$SCRIPT_DIR/examples/nested_tuplet_demo/nested_tuplet_demo.son"
run_test "$SCRIPT_DIR/examples/ode_to_joy/ode_to_joy.son"
run_test "$SCRIPT_DIR/examples/brazil_inspired/brazil_inspired.son"
# ═══════════════════════════════════════════════════════════════════════════════
# RESUMO
# ═══════════════════════════════════════════════════════════════════════════════
echo ""
echo -e "${GREEN}${BOLD}Setup completo!${NC}"
echo ""
echo -e "  ${BOLD}Fluxo de desenvolvimento:${NC}"
echo ""
echo -e "  ${CYAN}# Após editar o código Rust:${NC}"
echo -e "  cargo build --release"
echo ""
echo -e "  ${CYAN}# Rodar os testes unitários:${NC}"
echo -e "  cargo test"
echo ""
echo -e "  ${CYAN}# Validar sintaxe de um .son:${NC}"
echo -e "  sonara test examples/asa_branca/asa_branca.son"
echo ""
echo -e "  ${CYAN}# Compilar para WAV:${NC}"
echo -e "  sonara build examples/asa_branca/asa_branca.son --to=wav"
echo ""
echo -e "  ${CYAN}# Compilar para MP3 (padrão):${NC}"
echo -e "  sonara build examples/asa_branca/asa_branca.son"
echo ""
echo -e "  ${CYAN}# Renderizar e abrir direto:${NC}"
echo -e "  sonara play examples/asa_branca/asa_branca.son"
echo ""
echo -e "  ${CYAN}# Atalho dev (sem instalar — usa cargo run):${NC}"
echo -e "  cargo run -- build examples/asa_branca/asa_branca.son"
echo ""
echo -e "  ${BOLD}Ativar para a sessão atual:${NC}"
echo -e "  ${CYAN}export PATH=\"$DEV_BIN_DIR:\$PATH\"${NC}"
echo ""
