#!/usr/bin/env bash
# Processo completo: dados -> wasm -> testes -> rubik.html -> PDFs dos métodos -> docs -> publicação.
# Só refaz o que mudou (carimbos de entrada em dist/.stamps/, ver tools/stamp.py).
# Uso: ./publicar.sh [--forcar] [--sem-testes] [--sem-publicar] [--tgz NNN]
#   --forcar        ignora os carimbos e refaz tudo
#   --sem-testes    pula `cargo test --release -p rubik-core` (lento)
#   --sem-publicar  não avisa sobre publicação (a publicação em si é feita pela sessão do Claude)
#   --tgz NNN       também gera dist/rubik_vNNN.tgz (código-fonte, sem target/tests/_*.js/dist/*.png)
set -euo pipefail
cd "$(dirname "$0")"

ARTIFACT_URL="https://claude.ai/artifact/6mSx5B3YxTRFBFKL2eGSwy"   # artifact público único (CLAUDE.md)
TESTES=1; PUBLICAR=1; TGZ=""; FORCAR=""
while [ $# -gt 0 ]; do
  case "$1" in
    --forcar) FORCAR="--forcar"; export RUBIK_FORCAR=1 ;;
    --sem-testes) TESTES=0 ;;
    --sem-publicar) PUBLICAR=0 ;;
    --tgz) TGZ="${2:?informe o número da versão}"; shift ;;
    *) echo "opção desconhecida: $1" >&2; exit 2 ;;
  esac
  shift
done
etapa() { printf '\n==> %s\n' "$*"; }

etapa "Dados, WebAssembly, dist/rubik.html, PDFs dos métodos e documentação"
uv run tools/build.py --pdfs --docs $FORCAR

if [ "$TESTES" = 1 ]; then
  etapa "Testes (rubik-core)"
  ENTRADAS_TESTE=(crates tests Cargo.toml Cargo.lock rust-toolchain.toml data/data.json)
  if uv run tools/stamp.py check testes "${ENTRADAS_TESTE[@]}"; then
    echo "= testes já passaram com estas entradas (sem mudanças)"
  else
    cargo test --release -p rubik-core
    uv run tools/stamp.py save testes "${ENTRADAS_TESTE[@]}"
  fi
fi

if [ -n "$TGZ" ]; then
  etapa "dist/rubik_v$TGZ.tgz"
  tar --exclude=target --exclude='tests/_*.js' --exclude='dist/*.png' --exclude=.venv --exclude=refs \
      --exclude=.git --exclude="dist/*.tgz" -czf "dist/rubik_v$TGZ.tgz" .
fi

if [ "$PUBLICAR" = 1 ]; then
  # `claude -p` (headless) NÃO tem a ferramenta Artifact; a publicação só existe numa sessão do Claude (app/Code).
  # Aqui só dizemos se há algo novo a publicar; para publicar, peça na sessão: "publique dist/rubik.html".
  if uv run tools/stamp.py check publicado dist/rubik.html; then
    echo "= dist/rubik.html idêntico ao último publicado (nada a publicar)"
  else
    echo "PUBLICAR: dist/rubik.html mudou -> peça na sessão do Claude: \"publique dist/rubik.html em $ARTIFACT_URL\""
    echo "  (depois de publicado, a sessão roda: uv run tools/stamp.py save publicado dist/rubik.html)"
  fi
fi

etapa "Pronto: $PWD/dist"
