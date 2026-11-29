# Rubik — kit de estudo do cubo mágico

App de arquivo único (funciona offline) para estudar métodos de resolução do cubo 3×3: listas de casos por etapa
(F2L, OLL, PLL, camadas, ZZ), simulador 3D de algoritmos, simulador livre com solver e reconhecimento de caso por
foto. Toda a lógica e as regras estão em **Rust** (compilado para WebAssembly); o JavaScript só desenha.

## Gerar e testar
Requisitos: Rust com o alvo `wasm32-unknown-unknown` (`rustup target add wasm32-unknown-unknown`), Python 3 com
`reportlab`, e para os documentos `markdown`, `playwright` (com Chromium) e `mmdc` (Mermaid CLI).
```
uv run tools/build.py                         # data.json + WebAssembly + dist/rubik.html
uv run tools/build.py --skip-data --pdfs      # também dist/metodos/*.pdf (um PDF por método)
uv run tools/build.py --skip-data --skip-wasm --docs   # dist/docs/*.pdf (arquitetura, regras, navegação)
cargo test --release -p rubik-core        # testes do núcleo (~60)
```

## Onde fica cada coisa
- `crates/` — núcleo Rust (`rubik-core`, com o motor em `src/motor/`) e a ponte WebAssembly (`rubik-wasm`).
- `web/` — a casca JavaScript; `libs/` — three.js.
- `data/` — métodos, etapas, casos e regras (`conjuntos.json`, `regras.json`) → `data.json` gerado.
- `docs/` — só as fontes dos documentos (`ARQUITETURA.md`, diagramas `diag/*.mmd`).
- `dist/` — **tudo que é gerado** (app e PDFs), só a última versão; fora do git.
- `v0/` — o app anterior em JavaScript, só para consulta (fora do git).
- `CLAUDE.md` — instruções e decisões para trabalhar neste projeto com o Claude Code.

Arquitetura completa: `docs/ARQUITETURA.md`.
