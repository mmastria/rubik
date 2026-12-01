# Arquitetura v1 — núcleo Rust + casca fina

O app v1 faz o mesmo que o v0 (`../v0/cubo.html`), mas **toda regra mora no núcleo Rust**. O JavaScript só
desenha o que o núcleo manda e executa o que só o aparelho sabe fazer (tela, 3D, câmera, arquivo de foto).

## Padrão: Model–Update–View (Elm Architecture) + Ports & Adapters

```
 toque / câmera / fim de animação / timer
            │  Msg (JSON)
            ▼
┌────────────────────── rubik-core (Rust → WebAssembly) ──────────────────────┐
│  update(estado, msg) → efeitos      — o único lugar onde o estado muda      │
│  view_model(estado)  → ViewModel    — tudo o que a tela mostra, já decidido │
│  motor/: regras · peças · solvers · métodos · leitura da foto (único)        │
│  photo/pose: só pixels e câmera · cube: geometria · data: lê o JSON         │
└─────────────────────────────────────────────────────────────────────────────┘
            │  { vm, effects } (JSON)
            ▼
 casca JS: desenha o ViewModel (DOM, SVG, three.js) e executa os efeitos
 (animar, esperar, câmera, guardar preferência); cada resultado volta como Msg
```

- **Sem regra na casca.** A casca não decide nada: não sabe o que é uma etapa, uma cor legal ou um passo da
  solução. Ela converte eventos em `Msg` e devolve resultados de efeitos como `Msg`.
- **Estado só no núcleo**, com uma exceção deliberada: a órbita da câmera 3D (arrastar, inércia, girar 90°,
  restaurar vista) é apresentação pura e fica na casca.
- **Ports**: o núcleo pede ao aparelho por meio de `Efeito`s; a casca é o adaptador.

## Organização

| Pasta | Conteúdo |
|---|---|
| `crates/rubik-core` | o núcleo: domínio + aplicação. Nenhuma dependência de navegador; testado com `cargo test` |
| `crates/rubik-wasm` | a ponte: ABI C mínima sobre JSON (`alloc`, `free`, `init`, `dispatch`, `out_len`) e `image` (pixels da foto) |
| `web/shell.html`, `web/shell.js` | a casca: HTML/CSS (os mesmos do v0), renderização, three.js, câmera |
| `data/` | `conjuntos.json`, `regras.json`, fontes e ajustes → `data.json` (gerado) |
| `tools/` | scripts Python: `gen_data.py` (data.json), `build_final.py` (PDF de cada metodologia, desenhado a partir do que o núcleo lista) e `build_regras_pdf.py` (catálogo de regras com as funções Rust que as leem) |
| `rubik-core/src/bin/rubik_export.rs` | exporta, para uma metodologia, as listas do app (ordem, faixas, figuras com as cores finais, linhas de movimentos já montadas, nomes dos gatilhos); é o que o PDF imprime |
| `libs/` | three.js 0.128 |
| `tools/build.py` | gera `data.json`, compila o WebAssembly e monta `dist/rubik.html` (arquivo único, offline) |
| `tests/` | ponta a ponta (Playwright: `e2e_etapa4/5/6.js`), comparação com o v0 (`compara_v0.js`), fixtures das fotos reais |
| `docs/` | só as FONTES dos documentos: esta arquitetura (`ARQUITETURA.md`) e os diagramas `docs/diag/*.mmd`. Os PDFs (arquitetura, regras, navegação) são gerados em `dist/docs/` |
| `dist/` | tudo que é gerado, só a última versão, sem número no nome, fora do git: `rubik.html`, `dist/metodos/*.pdf` (6 metodologias), `dist/docs/*.pdf` |

### Módulos do núcleo (`rubik-core/src`)

| Módulo | Responsabilidade | Origem no v0 |
|---|---|---|
| `data.rs` | leitura do data.json, regras (`has`, fecho das implicações), textos (`tx`), gatilhos | `SETS`, `RULES`, `ruleClosure`, `tx` |
| `cube.rs` | modelo de adesivos, movimentos, estado inicial do caso, cinza fora do caso, giro da figura | `solvedState`, `applyTok`, `startState`, `grayOut`, `rotD` |
| `algtext.rs` | linhas de movimentos (colunas PRÉ/PÓS, repetição), gatilhos com nome, sequência tocada | `nameTriggers`, `mkAlg` |
| `motor/` | **O motor — único lugar que conhece regras e peças.** Recebe o cubo (posições, cores) + método + etapa e responde tudo: soluções, peças reais, cor certa / provável / impossível de cada célula, casos reconhecidos. O restante só chama. | — |
| `motor/pieces.rs` | peças reais, análise exata (lupa), cores legais, cubies, completar cubo, completer da foto, `col_of` | `ROT24`, `OTAB`, `analyseCube`, `legalColours`, `cubiesOf`, `completeColours` |
| `motor/solver.rs` | duas fases (Kociemba), solve parcial (IDA* com tabelas de pares) | `solverInit`, `solveCubies`, `solvePartial`, `searchPieces` |
| `motor/method.rs` | Algs: etapas e algoritmos do método, cruz, EOLine, blocos ZZ | `solveByMethod`, `macrosOf`, `searchStage`, `crossMoves`, `eolineMoves`, `blockMoves` |
| `grabcut.rs` | GrabCut (misturas gaussianas + corte mínimo), limpeza da máscara, maior pedaço, fecho convexo | `cv.grabCut`, `morphologyEx`, `findContours`, `convexHull` (OpenCV) |
| `motor/reading.rs` | leitura por etapa com X, opções de cor por célula, `set_colour`, reconhecimento do caso, melhor vista, `StageRules` (consultas às regras de foto) | `refineGrid`, `recognizeGrid`, `photoOptions`, `bestView` |
| `photo.rs` | SÓ PIXELS: semente do GrabCut, encaixe da câmera no contorno, amostragem e custo de cor, recorte | `maskFit`, `fitCamera`, `hexFromHull`, `refine7`, `sampleGrid`, `cropAround` |
| `view.rs` | figuras dos casos já com cores finais (planificada e perspectiva), cores do 3D | `crossSVG`/`f2lSVG` (dados), `varCol` |
| `app.rs` | `Estado`, `Msg`, `Efeito`, `update`, `view_model` | todos os handlers de evento do v0 |

### Regra de ouro: o motor é único
Nenhum mecanismo de regra existe fora de `motor/`: `photo`, `pose`, `grabcut`, `view`, `algtext` e `cube` não citam ids de regra nem chamam o motor; `app.rs` não decide regras de foto (usa `StageRules`). Funções pequenas têm uma só definição (`vis`, `opp_of`, `rot_y`, `LETTERS` em `cube.rs`; `col_of` em `motor/pieces.rs`). O teste `tests/motor_guard.rs` falha se isso vazar.

## Cores da foto: evidência, regra e percentual

- **Evidência:** o custo de cor da foto (`photo.rs`) de cada cor candidata de um adesivo. Nada mais é evidência da cor.
- **Regra de etapa:** é peso, não filtro: pesa `RULE_PEN` (unidades de custo, `motor/reading.rs`) contra a foto, e a lista de
  cores do adesivo deixa de ser cortada por ela (só peças legais, análise do cubo e cor proibida pela etapa, como o branco
  no OLL). Para um adesivo que a etapa restringe, compara-se a melhor cor permitida com a melhor proibida
  (`rule_verdict`): a regra decide quando a foto não prefere a proibida por mais que `RULE_PEN − DECIDE_GAP`; a foto que a
  prefere por mais que `RULE_PEN + DECIDE_GAP` é conflito (círculo preto, com as duas cores listadas: a proibida cai e a
  permitida sobe em relação à leitura livre); no meio fica em dúvida. Vale na leitura direta e quando a etapa é descartada por
  outro conflito; o adesivo sem regra continua em dúvida (a etapa descartada não traz evidência sobre ele).
- **Dúvida × decisão:** não há corte em percentual. Uma célula é decidida quando todos os arranjos legais com custo até 0,35
  do melhor concordam; senão, mostra as 2 cores mais prováveis.
- **Percentual** (`motor/odds.rs`), com foto: posterior `P(c) ∝ e^(−1,5·custo) × peso`, sempre das 6 cores, da mais provável
  à menos (a lista mostra as 6; só as selecionáveis mantêm a cor, as demais aparecem em branco com seu percentual). Peso: 1
  se a etapa permite; `e^(−1,5·RULE_PEN)` se a etapa proíbe; `e^(−1,5·3)` se é impossível por peças/cubo, sem somar os dois
  (por isso OLL e PLL dão o mesmo resultado para a mesma foto). A cor já escolhida e a ordem não entram. Sem foto
  (simulador) vale a média ponderada antiga nas cores oferecidas, as outras com 0.
- **Cor escolhida pelo usuário:** a letra é a escolhida; o fundo é a cor se a etapa a permite no adesivo e preto se não.

## Protocolo da ponte

- `init(data.json)` → primeira resposta.
- `image(ptr, w, h)` → entrega os pixels RGBA da foto (640×640); o núcleo os guarda até a próxima foto.
- `dispatch(msg)` → `{ "vm": ViewModel, "effects": [Efeito…] }`.
- O `ViewModel` é dividido em seções com revisão (`lists.rev`, `scene.rev`): a casca só redesenha uma seção
  quando a revisão muda. As listas (centenas de cartões) só voltam na resposta quando mudam.
- A foto passa como `Uint8Array` pela memória do WebAssembly (`image`), não por JSON. O GrabCut roda no núcleo
  (sem OpenCV) numa cópia 240×240 da foto.
- Execução na linha principal (cada `dispatch` é síncrono). Se alguma busca ficar pesada, o núcleo pode ir a um
  Web Worker trocando só o objeto `Core` da casca.

## Estado (resumo)

```
Estado
├─ metodo: índice · rules (por etapa)            ├─ simulador: Option<Sim>
├─ aba: Option<etapa>   (None = simulador livre) │    caso | livre · estados[] · k · tocando · direção
├─ cartoes: por (etapa, caso) → variação de cor, │    linha · fim · velocidade · seta · variação de cor
│           giros de U                           ├─ livre: cubo editável · círculos · adesivo escolhido
├─ config: aberta · escolha provisória           │    algs · embaralhando · solução
├─ camera: modo · etapa · foto · leitura         ├─ toast: texto · id
└─ pendentes: animação em curso, timers (ids)
```

## Mensagens (`Msg`)

| Grupo | Mensagens |
|---|---|
| Início | `Restore { method, tab, speed }` (preferências guardadas) |
| Navegação | `TabTap(etapa)`, `SettingsOpen`, `SettingsPick(i)`, `SettingsOk`, `SettingsCancel`, `Escape` |
| Lista | `CardClick(etapa, caso, teclado)`, `CardGesture(etapa, caso, face, dx, dy)`, `CardColours(etapa, caso)` |
| Simulador | `Play`, `Line`, `Rewind`, `Repeat`, `Restart`, `Speed(x)`, `Seek(k)`, `Edge(direita)`, `SimColours` |
| Simulador livre | `FreeCircles`, `FreeSticker(chave)`, `FreeColour(chave, cor\|nada)`, `FreeFind`, `FreeSolve`, `FreeAlgs`, `FreeScramble(semente)` |
| Foto | `CamOpen` (abre/fecha), `CamLive(ok)`, `PhotoImage(retângulo)`, `ReadingTap(x, y)`, `ReadingColour(cor)`, `ReadingChoose(caso)`, `ReadingOpen(caso, passo?)`, `ReadingToSimulator` |
| Retornos de efeitos | `AnimDone(id)`, `TimerDone(id)` |

## Efeitos

| Efeito | A casca faz |
|---|---|
| `Animate { id, tok, q, arrow, ms }` | anima o movimento no three.js; ao fim manda `AnimDone(id)` |
| `AbortAnim` | interrompe a animação em curso |
| `Timer { id, ms }` | espera e manda `TimerDone(id)` (pausa entre movimentos, toast, fases da leitura, Solve; e um de 30 ms antes de analisar a foto, para "Analisando…" aparecer) |
| `Reveal { ms }` | funde as cores escondidas para as reais no fim do caso |
| `ResetView` | volta a câmera 3D à vista inicial |
| `CameraStart`, `CameraStop` | liga / desliga a câmera (`getUserMedia`); com vídeo, manda `CamLive` |
| `ScrollCard { stage, i }` | rola a lista até o cartão e o destaca |
| `Save { store, key, value }` | guarda preferência (metodologia, aba, velocidade) no navegador |

## ViewModel (resumo)

```
ViewModel
├─ tabs: [{ nome, selecionada }] · camBtn: visível · setBtn: pressionado
├─ lists (rev): por etapa → [ Faixa{texto} | Cartão{ caso, título, figura, linhas, giravel, abreSoNoTopo } ]
│    figura: Planificada{ células[{x,y,cor}], barras{B,F,L,R}, seta } | Perspectiva{ adesivos[{p,n,cor}] }
│    linhas: AlgLayout (colunas, células com id, nome do gatilho)
├─ sheet: None | { título, tipo (caso|livre),
│    scene (rev): adesivos[{p,n,cor,fundeCom?}], seta,
│    controles: { play, linha, rew, velocidade, slider{k,max}, rótulo },
│    texto: [ segmento{ título, dourado, linhas } ], realce: id da célula,
│    livre: { botões, círculos[{chave,cor,letra}], escolha{ chave, opções[{cor, pressionada}] } } }
├─ camera: { título, modo pick|live|align, nota, molduras[] }
├─ reading: { título, recorte, fase, molduras?, marcadores[{chave, ponto, cor, texto}], anéis[], raio,
│    cores?[{c, cor, pressionada}] | casos?[{i, nome, figura}] | botão Simulador? , mensagem }
├─ settings: caixas[{ nome, origens, pressionada }]
└─ toast: texto
```

## Testes

- **Núcleo (`cargo test --release`)**: 32 testes. Modelo do cubo, gatilhos (mesmas contagens do v0 nos 417 casos),
  cada caso resolvido a partir do seu estado inicial, cores legais exatas, dedução, todas as metodologias pelo
  Algs, fluxos inteiros pela `update` (abrir caso → play → fim; simulador livre → 4 arestas → Solve → toque na
  borda; foto real → GrabCut → leitura → cor manual → outra aba → simulador; foto de um caso → abrir o caso).
- **Foto contra o v0**: com o contorno do OpenCV, a leitura das fotos reais é a mesma do v0 em todas as etapas, e os
  399 casos com reconhecimento por foto são reconhecidos. O GrabCut em Rust acha o mesmo contorno que o OpenCV
  (sobreposição de 99,5% a 99,9% nas fotos reais boas); como o contorno pode andar 1 pixel, um adesivo na borda
  pode virar '?' (até 4 por foto nos testes).
- **Fundo da cor de uma face** (`cube_on_pink_mat`, foto 5: cubo sobre um tapete rosa): a máscara vaza para o tapete
  ao lado da face vermelha (a do OpenCV também vazava, e o v0 lia errado). O hexágono do contorno tem os lados opostos
  paralelos e de tamanho parecido; o canto que foge desse padrão e fica longe da parte certa do cubo (semente do
  GrabCut) é recolocado a partir dos lados opostos (`photo.rs: regular_hex`). O verde oliva de uma face na sombra deixou
  de ser lido como amarelo (vermelho/verde decide entre os dois). Resultado: a aba OLL reconhece o caso (OLL 35).
- **Motor sem foto e guarda** (`tests/motor_guard.rs`): o motor deduz células ocultas e recusa cubo impossível sem nenhuma foto; o teste falha se `photo`, `pose`, `grabcut`, `view`, `algtext` ou `cube` citarem regra ou chamarem o motor, se o `app.rs` voltar a ler ids de regra de foto, ou se uma função pequena (`vis`, `opp_of`, `rot_y`, `col_of`, `ban_for`) ganhar segunda definição.
- **Máscara por pose 3D** (`pose.rs`, `MIN_SCORE = 9.0`): ajusta a câmera (7 parâmetros) ao cubo; `photo_new_five_fit` confere 9 fotos (5 + 4) e os 27 marcadores. A máscara anterior (v208, GrabCut + casco) continua como opção "Mascaramento 208" nas configurações.
- **Simulador a partir de um caso** (`app.rs` + `motor::gray_out`): só o que o caso define fica colorido — as peças do par (campo `par`, gerado de `pecas-do-caso`), os 6 centros e o que as pré-condições da etapa definem (`motor::reading::precondition_cells`, a mesma função que preenche as células ocultas da foto); o resto é célula de cor indefinida. A figura do caso (cinzas, `l`) é só desenho.
- **Ponta a ponta (Playwright)**: `tests/e2e_etapa4.js` (listas e simulador de casos), `e2e_etapa5.js` (simulador
  livre), `e2e_etapa6.js` (foto real; 0 diferenças com o v0 na foto 1), sem erros no console.
- **Comparação com o v0** (`tests/compara_v0.js`): tamanho e tempo até a primeira tela.

## Só os algoritmos principais

Configuração (padrão: ligada, guardada no navegador): nas etapas que marcam casos principais (campo `p`), só eles
valem nas listas, na leitura por foto (uma foto de outro caso diz qual é e como vê-lo) e no Algs (`Method::main_only`).
Para o Algs resolver com poucos algoritmos, a busca vai a sequências de até 3 algoritmos e, no F2L com só as inserções
básicas, resolve um slot por vez como o F2L intuitivo (`motor/method.rs: search_f2l_slots`). Os PDFs continuam com todos os casos.

**Um olhar por vez** (regra `solucao-por-olhares`: OLL e PLL do Adel, OCLL e PLL do ZZ). A busca gulosa (`search_stage`)
escolhe o algoritmo que mais avança na hora e mistura os olhares (cantos antes da cruz, depois dois algoritmos de cruz
para consertar). Nessas etapas vale `search_looks`: cada grupo principal é um olhar, na ordem, só com os seus algoritmos,
até cumprir o `objetivo` do grupo em `conjuntos.json` (`eoll` = meios orientados, `cpll` = cantos permutados, em qualquer
giro da camada de cima; no `data.json`, campo `olhares`); o último cumpre o objetivo da etapa. Em cada olhar: menos
algoritmos, depois menos movimentos. No Algs, sem olhares ou com todos os casos em uso, a etapa é um olhar só. O giro final
da camada de cima não usa algoritmo.

**Foto por olhares** (regra `foto-responder-por-olhares`: OLL e PLL do Adel, só com os principais; `app.rs: looks_on`).
Cada algoritmo aparece sob o nome da sua sub-etapa (o grupo principal: "Two Looks - Cruz", "Two Looks - Cantos"...). Etapa
sem a regra (como as do ZZ) nunca responde à foto com algoritmos encadeados: ou um caso em uso, ou nenhum. A figura de cada
olhar tem as cores do cubo naquele momento (`foto-olhares-figura-do-cubo`, `motor/reading.rs: step_view`), e o simulador aberto por ela começa
nessa mesma posição: lista e simulador partem dos mesmos passos (`app.rs: look_steps`) e das cores da
figura (`picture_reading`). O cartão composto
(Ponto) responde pelo seu olhar no lugar dos seus algoritmos (`foto-olhares-usar-compostos`); o Algs não o usa. Testes: `tests/looks.rs`
(todos os casos fora dos principais, nas 4 posições da camada de cima).

**Peças que a foto esconde** (regra `foto-comparar-pecas-deduzidas`, na figura `cruz-permutacao`). Na Cruz L3, as peças
visíveis e a paridade determinam as arestas de trás: elas entram na comparação (Vizinhas ou Opostas, nunca as duas), na
figura e no simulador (`ReadingUi::told`). Teste: `tests/cruz_l3.rs`. No F2L isso não basta: há cubos legais diferentes,
com casos diferentes, que dão exatamente a mesma foto: com a foto toda lida, só aí a leitura lista mais de um caso. O título
da lista é "Verificar Aresta" (`foto-titulo-verificar-aresta`): no F2L os casos diferem sempre na aresta (12 pares por método
CFOP; a quina mostra ao menos 2 adesivos e é sempre identificada).
Teste: `tests/duvida.rs`.

## PDFs das metodologias

O PDF de cada metodologia não repete regra nenhuma: `tools/build_final.py` chama `rubik_export`, que devolve a mesma
lista do app (ordem e faixas pelas regras da etapa, figura com as cores finais, gatilhos com nome, colunas PRÉ/PÓS e
repetições), e só desenha (matplotlib). Para o PDF todos os grupos são abertos (o PDF tem todos os casos). Os seis PDFs saem em `dist/metodos/`. A
página de notações (legenda dos movimentos) continua desenhada pelo Python.

**Giros centrais (M, E, S).** Os dados trazem os dois movimentos (`Rw' R`); `algtext::central_slices` os escreve como a
fatia central em cada linha mostrada (tela, simulador e PDFs), nunca juntando linhas diferentes. Os pares estão em
`conjuntos.json` → `notacao.centrais`. A opção "Giros centrais em dois movimentos" (desligada por padrão) mostra os dados
como estão.

## Build

```
uv run tools/build.py              # data.json + WebAssembly + dist/rubik.html
uv run tools/build.py --skip-data  # só o WebAssembly e a página
cargo test --release          # testes do núcleo
node tests/e2e_etapa6.js      # ponta a ponta (precisa do Playwright)
uv run tools/build.py --skip-data --pdfs # também dist/metodos/<metodologia>.pdf (via rubik_export)
uv run tools/build.py --skip-data --skip-wasm --docs # dist/docs/: Arquitetura, Regras_Implementadas e Navegacao em PDF
uv run tools/build_docs.py         # só os documentos (Regras, Navegação, Arquitetura) em dist/docs/
```
O alvo `wasm32-unknown-unknown` precisa estar instalado (`rustup target add wasm32-unknown-unknown`).
WebAssembly, data.json e three.js vão embutidos em gzip + base64 e são descompactados no navegador
(`DecompressionStream`). O arquivo final tem cerca de 0,8 MB.

## Histórico: v0 × v1

| | v0 | v1 |
|---|---|---|
| Lógica e regras | JavaScript, misturadas à interface | Rust (≈ 5.800 linhas), fora da interface |
| Interface | HTML/CSS | a mesma; `shell.js` ≈ 700 linhas, sem regras |
| Arquivo único | 5,6 MB | ≈ 0,9 MB (sem OpenCV; partes embutidas em gzip) |
| PDFs das metodologias | Python com cópia da lógica (gatilhos, ordem, figuras) | Python só desenha o que o núcleo exporta (`rubik_export`) |
| Leitura de foto | OpenCV (GrabCut) | GrabCut em Rust e, desde a v211, máscara por pose 3D (a antiga fica como opção) |

Diferenças aceitas (próprias de cada plataforma): a ordem de empates em buscas e o último dígito de contas com
ponto flutuante podem escolher outra solução de mesmo tamanho ou outra cor entre duas igualmente prováveis.
