# Rubik — kit de estudo do cubo mágico (Rust + WebAssembly)

Projeto de Mastria. Idioma de trabalho: **português**. Respostas curtas; entregar o resultado, não o relato.

Skill do projeto: `.claude/skills/rubik-kit/SKILL.md` (modelo de dados, regras, notação, cores, figuras, PDFs). Partes do app/testes JS nela são da v0; em conflito, vale este arquivo.

## Ambiente (obrigatório)
- **Python: só via `uv`** (nunca `python`/`pip` direto): venv em `.venv`, Python 3.13 (`.python-version`), dependências em `pyproject.toml`. Rodar com `uv run ...`; nova dependência com `uv add <pkg>`. Chromium do Playwright: `uv run playwright install chromium`.
- **Rust: toolchain fixada em `rust-toolchain.toml`** (1.89.0, alvo `wasm32-unknown-unknown`); usar `cargo` normalmente, o rustup instala o que faltar. Dependências com `cargo add`; `Cargo.lock` versionado.
- `refs/` (fora do git): PDFs, vídeos e transcrições de origem externa.

## Arquitetura (ler `docs/ARQUITETURA.md` antes de mexer; visão geral e comandos em `README.md`)
- TEA (`App::update(Msg) -> {vm, effects}`), Ports & Adapters. **Toda a lógica está no Rust**; o JS (`web/shell.*`) só desenha e repassa eventos.
- `crates/rubik-core` (lib + testes; usar `-p rubik-core`), `crates/rubik-wasm` (ponte).
- **`src/motor/` é o motor oficial e único**: só ele conhece regras e peças (`pieces`, `solver`, `method`, `odds`, `reading`). `photo.rs` = só pixels/câmera/custo de cor; `pose.rs`, `grabcut.rs`, `view.rs`, `algtext.rs`, `cube.rs` não citam regras. `tests/motor_guard.rs` falha se isso vazar. **Nunca repetir um mecanismo em dois lugares.**
- Dados: `data/conjuntos.json` (métodos, etapas, casos, regras por etapa) + `data/regras.json` (catálogo de ids) + `data/ajustes/` + `data/fontes/` → `tools/gen_data.py` → `data/data.json`. Só `data.rs` lê esse JSON. **Regra nova = id em `regras.json` + ligada nas etapas em `conjuntos.json` + executada pelo motor; nunca condição fixa no código.**
- O caso define só o que está em `pecas-do-caso` (campo `par`) + centros + as pré-condições da etapa (ex.: cruz montada). Figuras (cinzas, cinza claro `l`) são só desenho: nunca viram cor no simulador. Não inventar cores de células que o caso/regra não definem.

## Fluxo a cada mudança
**Atalho: `./publicar.sh`** (único script na raiz) faz tudo: dados, wasm, testes, `dist/rubik.html`, PDFs dos métodos, docs e aviso do que há para publicar. Só refaz o que mudou (carimbos em `dist/.stamps/`, `tools/stamp.py`): cada PDF de método, cada doc, os testes e a publicação têm suas próprias entradas. Opções: `--forcar` (ignora carimbos), `--sem-testes`, `--sem-publicar`, `--tgz NNN`. Scripts de apoio ficam em `tools/`.
1. `uv run tools/build.py` (regenera dados, compila wasm, gera `dist/rubik.html`).
2. `cargo test --release -p rubik-core` (lento: rodar em segundo plano e acompanhar; não iniciar duas cópias).
3. Mudou UI/foto → verificar no navegador (Playwright; scripts de apoio em `tests/_*.js`, não versionar).
4. Mudou regra/dado/fluxo/arquitetura → `uv run tools/build.py --skip-data --skip-wasm --docs` (regera `dist/docs/`: Regras_Implementadas, Navegacao, Arquitetura em PDF). Fluxo de telas: editar `docs/diag/navegacao.mmd`. Métodos: `uv run tools/build.py --skip-data --skip-wasm --pdfs` (`dist/metodos/`).
   - **Tudo que é gerado vai só em `dist/` (fora do git), só a última versão, sem número no nome; `docs/` guarda apenas fontes.**
5. Publicar (só quando pedido): GitHub Pages `https://mmastria.github.io/rubik/`, branch `gh-pages` só com `index.html` (= `dist/rubik.html`) e `.nojekyll`. O repositório `mmastria/rubik` é público: nada pessoal no commit. Entregar tgz `rubik_vNNN.tgz` (excluir `target`, `tests/_*.js`, `dist/*.png`). Não publicar no claude.ai (o artifact foi excluído).
6. Última versão publicada: **v247**; a em desenvolvimento é a de `web/versao.txt` (mostrada em Configurações; subir ao publicar).

## Preferências de produto
- Mobile primeiro; no desktop só mouse (sem atalhos de teclado). Toasts 2 s. Nenhuma mensagem de UI não pedida.
- "Nenhuma mudança de comportamento" = não alterar comportamento.
- Todo arquivo gerado (exceto o app) fica na pasta do projeto.

## Foto (leitura do cubo)
- Máscara 3D por pose (`pose.rs`, `MIN_SCORE = 9.0`); máscara antiga (v208) disponível pelo checkbox "Mascaramento 208" nas configurações.
- Pixels do canvas do navegador diferem do PIL: fixtures `tests/fixtures/nova*.rgba`, `capt*.rgba` foram geradas no navegador.
- Marcador de dúvida (ex.: "RO"): a lista ao clicar mostra só cores legais pela etapa e pelas peças (opção A, decidida).

## Pendências conhecidas
- Hipótese de etapa única: `photo_col` (foto) e `free_col` (simulador livre) ainda são dois caminhos no motor.
- Detalhar no wireframe: Leitura (4), Simulador de caso (5), Simulador livre (6); decidir remover "cadeia" da aresta Leitura→Simulador livre e a mensagem `ReadingChain`.
- Checkbox "Mascaramento 208" ainda não consta no diagrama de navegação.
