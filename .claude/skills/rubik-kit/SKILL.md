---
name: "rubik-kit"
description: "Regras, decisões e dados do kit de estudo Rubik (conjuntos.json, regras, notação, cores, figuras, PDFs, foto). Use ao alterar dados de algoritmos, regras, figuras, PDF ou o comportamento do app. As partes sobre app_template.html, build_app.py e test*.js são da versão v0 (JS); a v1 é Rust+WebAssembly: ver CLAUDE.md e docs/ARQUITETURA.md."
---

# Rubik — kit de estudo (Mastria)

> **Nota de migração (Claude Code, v1 = Rust + WebAssembly).** Esta skill nasceu na versão v0 (app em JS único). Continuam valendo, sem mudança: o modelo de dados (`conjuntos.json`, `regras.json`, `implicacoes`, figuras, pesos), as regras e seus nomes, notação, cores, esquema, diagramas, PDFs e as decisões de produto. **Mudou na v1:** a lógica do app saiu do JS e está toda no Rust (`crates/rubik-core`, motor único em `src/motor/`); `has()/hasC()` equivalem a `Rules::has` / `StageRules` / `has_c`; os testes são `cargo test --release -p rubik-core` (os `test*.js`, `app_template.html`, `build_app.py` e `applyAlgSet` descritos abaixo são da v0 e não existem mais); o build é `uv run tools/build.py`. A v1 acrescentou regras: `foto-pecas-do-caso-validas`, `simulador-caso-centros-e-pecas-definidos`. Em caso de conflito, **valem `CLAUDE.md` e `docs/ARQUITETURA.md`**.

O usuário (Mastria) fala português; responda sempre em português. Ele usa tudo no celular (iPhone). O kit tem duas entregas:
1. **App**: um arquivo HTML único (`rubik.html`) publicado como Artifact, com uma aba por etapa de algoritmos (CFOP: F2L / OLL / PLL; camadas: Branco L1 / Faixa L2 / Cruz L3 / Quinas L3), listas, simulador 3D, reconhecimento de caso por foto e janela de configurações com os conjuntos de algoritmos.
2. **PDFs**: um guia de estudo por conjunto de algoritmos (5 hoje), gerados por `build_final.py`.

O app e o gerador não dependem do método: tudo o que é de método (etapas, figuras, pesos, esquema de cores, notação, regras de foto) está no `conjuntos.json`. Limites que continuam no código: cubo 3×3, câmera fixa (figura 3D e foto mostram só U, F e R) e as duas vistas de figura (perspectiva e planificada de última camada).

## Como trabalhar
- Publicar sempre o mesmo arquivo (`rubik.html`) no mesmo Artifact (URL fixa). Não colar a URL na resposta. Se a publicação for recusada por "versão não lida", ler a versão ao vivo, comparar linha a linha com a última publicada (a diferença esperada é só o envoltório de publicação) e publicar de novo sem alterar.
- Alterar o app ou o PDF só quando o usuário pedir.
- Sempre que gerar PDF, gerar um por conjunto, iguais em tudo, diferindo só nos algoritmos (e nas figuras que dependem do algoritmo).
- `conjuntos.json` é a configuração única: conjuntos, etapas, fontes dos algoritmos, pesos, figuras, ajustes, esquema de cores, notação, regras, implicações entre regras, cores e textos. `gen_data.py` gera o `data.json`, que o app embute e o PDF lê. Nada disso fica no código.
- O código nunca testa o nome da etapa (`'F2L'`, `'OLL'`, `'Faixa L2'`…) nem uma cor fixa do esquema para decidir comportamento: consulta as regras em vigor (`has(etapa, 'nome-da-regra')` ou `hasC(etapa, caso, 'nome-da-regra')` no app; `"nome" in rules` no PDF) e o `esquema`.
- Requisito novo de validação, reconhecimento ou apresentação: dar um nome próprio (kebab-case, em português), registrar em `regras.json`, implementar atrás de `has(...)` e atribuir no nível certo (global, conjunto, etapa ou figura). Requisitos que se acumulam por fase (cruz → 1ª camada → 2 camadas) usam `implicacoes`, não listas repetidas.
- Texto novo de interface: chave em `textos.app` (ou `textos.pdf`) do `conjuntos.json` e uso via `tx('chave', {vars})`; nunca literal no código.
- Ficam no código, por decisão do usuário: os números dentro das regras (limites da foto, da cor e da validação), a câmera da figura 3D, a velocidade do simulador, o layout do PDF e a geometria/física do cubo.
- Mudança estrutural não pode alterar o comportamento: comparar com a versão anterior (`test64c`, `test82`, `test83`, `test84`, `test85`, `test63b`, `data.json` idêntico, PDFs pixel a pixel). Esses testes comparativos só valem para conjuntos com F2L/OLL/PLL (filtrar os de camadas).
- Respostas curtas: o que mudou, sem recapitular passos.
- Antes de entregar: reconstruir, rodar os testes e olhar a página ou o PDF renderizado quando houver mudança visual. Dizer quais páginas do PDF foram conferidas visualmente e quais não.
- Todo algoritmo novo ou alterado é verificado no simulador antes de entrar: o algoritmo resolve o cubo a partir do estado inicial, a figura bate com o cubo e as regras da etapa valem. `test_sets.js` faz isso para todos os conjuntos, guiado só pelas regras e pela figura. Se um algoritmo do usuário não resolver o caso, relatar; não ajustar por conta própria.
- Antes de ligar a foto a uma etapa, conferir se a figura de cada caso representa um estado que um cubo real fotografado nessa fase pode ter (ex.: cantos ainda virados). Se não representa, não ligar e explicar o motivo.
- No shell, não usar `rm` com caminho relativo depois de `cd` (a checagem de segurança bloqueia o comando inteiro): gravar em pasta nova com caminho absoluto. Patches em Python vão num arquivo `.py` separado, não em heredoc junto com `rm`.
- Ao propor esta skill (`propose_skills`), ler antes o SKILL.md inteiro numa só chamada de Read, sem offset, e propor o arquivo completo.

## conjuntos.json (configuração)

```json
{
  "rules": [ ...regras globais... ],
  "implicacoes": { "regra": ["regras que ela traz junto"] },
  "casos_referencia": "cfopstd",
  "esquema": { "U": "Y", "D": "W", "F": "R", "B": "O", "R": "G", "L": "B" },
  "notacao": { "substituir": { "M": "Rw' R", "E": "Dw D'", "S": "Fw F'", "r": "Rw", "l": "Lw", "u": "Uw", "d": "Dw", "f": "Fw", "b": "Bw" } },
  "figuras": { "<nome>": { ...descrição..., "rules": [...regras que valem para os casos com esta figura...] } },
  "cores": { "Y": "#FFD500", "W": "#FFFFFF", "R": "#D32F2F", "O": "#FF8F1F", "G": "#2E9E4F", "B": "#1565C0", "g": "#404040", "l": "#9a9a9a", "corpo": "#0b0b0d" },
  "textos": { "app": { "chave": "texto com {variavel}", "nomes_cores": {...} }, "pdf": { "notacoes", "duas_camadas", "cubo_inteiro" } },
  "<id do conjunto>": {
    "nome", "ordem", "padrao", "origem": { "<etapa>": {"texto", "url", "nota"} }, "rules": [],
    "etapas": {
      "<etapa>": {
        "rules": [...],
        "fonte": { "arquivo", "formato", "filtro"?, "agrupamento": {...}, "ajustes"?: {"arquivo", "estilo"}, "alinhar"? }
                 | { "mesmo-que": "<outro conjunto>" },
        "titulo": "OLL {id}",
        "figura": "<nome em figuras>" | { ...descrição... },
        "figura-por-caso": { "<id do caso>": "<nome em figuras>" },
        "pesos": { "regra": "giros-distintos", "giro": "U", "den" } | { "tabela": { "nome": w | [w, den] }, "den" }
      }
    }
  }
}
```

- `casos_referencia`: conjunto que define a lista, a ordem, os ids e os títulos dos casos das etapas que ele tem; os outros conjuntos são alinhados a ele (por id, ou por estado com `"alinhar": "estado"`: posição das peças do caso, módulo os 4 giros de U). Etapa que o conjunto de referência não tem (as de camadas) mantém a própria ordem de casos.
- `esquema`: cor de cada face (U, D, F, B, R, L). O app (cubo resolvido, figuras, foto) e o gerador usam só ele; o simulador Python do gerador tem as próprias cores e o gerador as converte para o esquema.
- `notacao.substituir`: como cada movimento aparece nos dados. `X'` inverte e `X2` dobra cada movimento da substituição, na mesma ordem (os movimentos de uma substituição giram no mesmo eixo). M = Rw' R, E = Dw D', S = Fw F' (conferidos no simulador).
- Formatos de fonte (`gen_data.py`): `linhas` (`id|algoritmo` por linha), `json-lista` (`{id: [algoritmo, alternativas...]}`), `tsv` (colunas `case_key`, `alg`; id = última parte da chave; `filtro` = prefixo; `(g)3` vira três grupos; `R2'` é mantido: meia volta no sentido anti-horário, e a execução reversa inverte o sentido: `X2` ↔ `X2'`; para comparar algoritmos e achar gatilhos nomeados `X2'` = `X2`). Ids comparados sem zeros à esquerda e sem maiúsculas.
- Agrupamento: `exato` (exatamente os grupos da fonte; `[AUF]` vira movimento), `fonte` (grupos da fonte; padrões conhecidos se não houver), `referencia` (grupos de outra fonte para o mesmo caso: `arquivo` + `formato`); `juntar-soltos-acima-de: N` (movimento solto entra no grupo anterior quando há mais de N linhas).
- Ajustes: arquivo `{nome do caso: "pré:AUF[:rotação de fechamento]"}`; `estilo` `linhas-proprias` (pré e fechamento em linhas próprias) ou `na-linha` (pré na primeira linha, fechamento na última).
- Figuras (descrição em `figuras.<nome>` ou direto na etapa; `figura-por-caso` troca a figura de casos específicos), calculadas do estado do caso (o algoritmo desfeito a partir do cubo resolvido):
  - `vista`: `perspectiva` (lista de adesivos 3D das `faces`, hoje `["R", "U", "F"]`, mais os adesivos da face de baixo, que o simulador 3D usa e o desenho 2D e a comparação da foto ignoram) ou `planificada` (face de cima 3×3 + primeira fileira das 4 laterais).
  - `pecas-do-caso`: posições finais das peças que o caso resolve (adesivos que terminam ali).
  - `fixas`: `{"y": [...]}` — nenhuma outra peça dessas camadas pode sair do lugar; senão o gerador recusa o algoritmo.
  - `cores`: lista em ordem; vale a primeira que casar. `se`: `"peca-do-caso"`, `{"posicoes": [...]}`, `{"y": [...]}`, `{"cor": [...]}` ou nada (sempre). `cor`: `"real"` (a cor do adesivo) ou um código (`g`, `l`, uma cor).
  - `rules`: regras que valem para os casos que usam a figura (o gerador as copia para o campo `rules` do caso no `data.json`; nomes validados no catálogo). Servem para etapas que misturam figuras de tipos diferentes (ex.: `foto-reconhecer-*` e comparadores por figura).
  - Planificada lida de arquivo: `{"vista": "planificada", "arquivo", "face-de-cima"}` (o arquivo tem de estar nas cores do esquema).
- Pesos: `giros-distintos` (quantas figuras diferentes o caso mostra nos 4 giros da camada `giro`, contando só os adesivos coloridos dessa camada) ou `tabela` (por nome; valor `w` ou `[w, den]`); `den` = denominador.
- Configuração atual (5 conjuntos, ordem 1 a 5; padrão `adelf`):
  - Ids e nomes: `adelf` = CFOP Adel Fonseca, `cfopstd` = CFOP Standard, `jperm` = CFOP J Perm, `camadas` = Camadas J Perm, `marco` = Camadas Marco. Arquivos de fonte e de ajuste levam o id como prefixo.
  - `cfopstd`: F2L `fontes/cfopstd_f2l.txt` (`linhas`, `fonte`); OLL `fontes/cfopstd_oll.txt` (`linhas`, `referencia` = `fontes/adelf_oll.json`); PLL `fontes/cfopstd_pll.txt` (`linhas`, `referencia` = `fontes/adelf_pll.json`, ajustes `ajustes/cfopstd_pll.json` `linhas-proprias`).
  - `adelf`: F2L `mesmo-que: cfopstd`; OLL `fontes/adelf_oll.json` e PLL `fontes/adelf_pll.json` (`json-lista`, `exato`; ajustes PLL `ajustes/adelf_pll.json`).
  - `jperm`: `jperm_dl/cfop_f2l.tsv` (`filtro f2l.fr.`, `alinhar: estado`), `cfop_oll.tsv`, `cfop_pll.tsv` (`fonte`; PLL `juntar-soltos-acima-de 6`, ajustes `ajustes/jperm_pll.json` `na-linha`).
  - `camadas` (método por camadas do tutorial de iniciante do J Perm; 4 abas, 16 casos, fontes `fontes/camadas_l1.txt`, `camadas_l2.txt`, `camadas_cruz.txt`, `camadas_quinas.txt`, formato `linhas`, agrupamento `fonte`): **Branco L1** (5: Direita, Em cima, Frente, Slot direita, Slot frente; `(R U R' U')` repetido 1/3/5/2/4 vezes; figura `canto-da-base`; pesos `giros-distintos` U den 15), **Faixa L2** (2: Direita, Esquerda; figura `aresta-do-meio`; `giros-distintos` U den 10; a Esquerda usa `y … y'` para caber no slot frente-direita, aprovado pelo usuário), **Cruz L3** (5: Ponto, L, Linha, Vizinhas, Opostas; figura `cruz-orientacao`, e `cruz-permutacao` em Vizinhas e Opostas), **Quinas L3** (4: Anti-horário, Horário, Nenhum, Orientar; figura `quinas-permutacao`, `quinas-orientacao` em Orientar). "Orientar" é um único caso com o procedimento inteiro (decisão do usuário: não aumentar os casos).
  - `marco` (Camadas Marco): método **parcial** (`"parcial": true`, ordem 8, só a etapa Faixa L2, fonte `fontes/marco_l2.txt`). Começou como cópia do `camadas`; o que era idêntico (Branco L1, Cruz L3, Quinas L3) foi descartado. Faixa L2 (origem "Marco"): Direita `(U R U R') (U' F' U' F)`, Esquerda `y (U' L' U' L) (U F U F') y'`.
  - Figuras em `figuras`: `par-do-slot` (F2L: perspectiva R/U/F; peças do caso [1,-1,1] e [1,0,1]; fixas y -1 e 0; cores: peça do caso real → slot `l` → outros slots da frente/direita `g` → camadas y -1 e 0 real → resto `g`), `orientação` (OLL: planificada; Y real, resto `g`; escrita `orientacao` no JSON), `pll-do-arquivo` (PLL: `ref/pdf_pll.json`, face de cima Y), `canto-da-base` (camadas, 1ª camada: perspectiva; canto do slot real, slot `l`, cruz branca e centros reais, os outros cantos da base `g`), `aresta-do-meio` (camadas, 2ª camada: aresta do slot real, slot `l`, 1ª camada real), `cruz-orientacao` (Ponto, L, Linha: amarelo das arestas e do centro, cantos `g`; `rules`: `foto-reconhecer-orientacao`, `foto-comparar-so-cor-de-cima`, `foto-cantos-nao-contam`), `cruz-permutacao` (Vizinhas, Opostas: arestas com cores reais, cantos `g`; `rules`: `foto-reconhecer-permutacao`, `foto-cantos-nao-contam`, `foto-comparar-pecas-deduzidas`), `quinas-permutacao`, `quinas-orientacao` (planificadas da última camada, sem `rules` de foto).
  - Títulos `F2L {id}`, `OLL {id}`, `{id}`; pesos `giros-distintos` U 149 (F2L: 4, ou 1 com o par no slot) / `giros-distintos` U 216 (OLL) / tabela PLL 72.
- Conjunto novo = só configuração (testado: um conjunto com F2L/OLL do CFOP J Perm e PLL do CFOP Standard saiu idêntico às partes de origem). Esquema novo também (testado com branco em cima: figuras com as cores trocadas, pesos iguais, `test_sets` e `test_agn` limpos).

## data.json (gerado)

```json
{
  "rules": [...], "implicacoes": {...}, "esquema": {...}, "cores": {...}, "textos": {...},
  "adelf": { "nome": "CFOP Adel Fonseca", "ordem": 1, "padrao": true, "origem", "rules": [],
             "algs": { "F2L": { "rules": [...], "casos": [41] }, "OLL": {...}, "PLL": {...} } },
  "cfopstd": {...}, "jperm": {...}, "camadas": {...}, "marco": {...}
}
```

- O app considera conjunto toda entrada da raiz que tem `algs`. Cada etapa vira uma aba com o nome da etapa, na ordem do JSON (o nome pode ter espaço: "Branco L1"). Cada conjunto tem a sua cópia completa das etapas.
- Regras em vigor numa etapa = raiz `rules` ∪ conjunto `rules` ∪ etapa `rules`, mais o fechamento das `implicacoes` (`ruleClosure` no app). Regras da figura valem só para o caso (`hasC(etapa, caso, regra)` = regra da etapa ou do caso).
- Casos na mesma ordem em todos os conjuntos CFOP (a do conjunto de referência: F2L e OLL pela numeração; PLL alfabética). A posição liga o caso entre conjuntos.
- Cada caso: `{t, g, d, w, den, rules?}`:
  - `t`: título ("F2L 1", "OLL 27", "Aa", "Direita").
  - `g`: linhas do algoritmo; cada linha `[tipo, movimentos, repetições, PRÉ, PÓS]`, tipo `"("` (grupo) ou `"l"` (solto).
  - `d`: figura. Planificada: `{up: 3×3, back, front, left, right: 3}`; perspectiva: lista de `[posição, normal, cor]` (inclui os 9 adesivos da face de baixo, normal [0,-1,0]). Cores Y W R O G B; `g` cinza escuro; `l` cinza claro.
  - `w`/`den`: probabilidade w ÷ den.
  - `rules`: só quando a figura do caso traz regras (hoje os 5 casos da Cruz L3 de `camadas` e `marco`).

## Regras (requisitos nomeados)
Catálogo em `regras.json` (24 nomes, nome → descrição); `gen_data.py` recusa nome fora do catálogo ou repetido. Atribuição atual:

**Globais (raiz `rules`)**
- `lista-ordenada-por-probabilidade`: lista da aba em ordem decrescente de w/den; sem a regra, ordem do `data.json`.
- `foto-pecas-legais`: leitura validada contra as peças reais do cubo (só combinações legais; cores impossíveis viram `?`; lista de cores para trocar só com as possíveis).
- `foto-recusar-mais-de-2-desconhecidas`: mais de 2 adesivos não identificados → pedir outra foto.
- `foto-recorte-amplo`: foto não quadrada recortada em quadrado centrado no cubo, margem de 4%.
- `foto-apresentacao-em-duas-fases`: frames primeiro, fade de 1 s + 0,7 s para os círculos.
- `foto-mostrar-ate-40-casos`: no máximo 40 casos compatíveis (a janela de leitura mostra só 5 por vez, com rolagem).
- `foto-selecionar-caso-unico`: um único caso compatível é selecionado automaticamente.
- `foto-centro-de-cima-obrigatorio`: o centro de cima da foto tem de ser a cor U do esquema; se U for amarelo, ele também é a referência do amarelo da foto. Sem a regra, vale qualquer das 24 orientações: os três centros visíveis dizem qual, e as cores da foto são convertidas para o esquema.
- `implicacoes`: `foto-camadas-de-baixo-resolvidas` → `foto-primeira-camada-montada` e `foto-topo-so-pecas-do-topo`; `foto-primeira-camada-montada` → `foto-cruz-de-baixo-montada`.

**Por etapa (em cada conjunto)**
- F2L: `vista-perspectiva`, `foto-reconhecer-par-do-slot`, `foto-cruz-de-baixo-montada`.
- OLL: `vista-planificada`, `girar-u-na-figura`, `abrir-pela-face-de-cima`, `foto-reconhecer-orientacao`, `foto-comparar-so-cor-de-cima`, `foto-votar-cor-das-laterais`, `foto-camadas-de-baixo-resolvidas`, `foto-topo-so-pecas-do-topo`.
- PLL: `vista-planificada`, `girar-u-na-figura`, `abrir-pela-face-de-cima`, `simulador-revelar-cores-no-fim`, `foto-reconhecer-permutacao`, `foto-votar-cor-das-laterais`, `foto-camadas-de-baixo-resolvidas`, `foto-topo-so-pecas-do-topo`, `foto-topo-todo-na-cor-de-cima`.
- Branco L1 (camadas e marco): `vista-perspectiva`, `foto-reconhecer-par-do-slot`, `foto-cruz-de-baixo-montada`.
- Faixa L2: `vista-perspectiva`, `foto-reconhecer-par-do-slot`, `foto-primeira-camada-montada`.
- Cruz L3 e Quinas L3: `vista-planificada`, `girar-u-na-figura`, `abrir-pela-face-de-cima`, `simulador-revelar-cores-no-fim`, `foto-camadas-de-baixo-resolvidas`. Sem regra `foto-reconhecer-*` na etapa: a Cruz L3 recebe o reconhecimento pelas regras das figuras dos casos (ver acima); a Quinas L3 não tem leitura por foto (a câmera some nessa aba).

**Significado das regras de etapa**
- `vista-perspectiva`: figura 3D com a câmera do simulador (app e PDF). Sem ela, `vista-planificada`: face de cima 3×3 e primeira fileira das 4 laterais.
- `girar-u-na-figura`: ícone de seta e swipe nas faces laterais giram U / U'.
- `abrir-pela-face-de-cima`: só o toque na face de cima abre o simulador; sem a regra, qualquer toque no cartão abre.
- `simulador-revelar-cores-no-fim`: adesivos cinza ganham a cor real ao fim do algoritmo.
- `foto-reconhecer-par-do-slot`: compara só os adesivos coloridos visíveis da figura (a face de baixo não aparece na foto), sem girar a camada de cima.
- `foto-reconhecer-permutacao`: compara as cores laterais da camada de cima nas 16 posições (giro antes e depois); cinza = cor da face.
- `foto-reconhecer-orientacao`: compara a figura nas 4 posições da camada de cima. Cinza não é referência e não entra na comparação (exceção: com `foto-comparar-so-cor-de-cima`, cinza conta como "não é a cor de cima").
- As três regras `foto-reconhecer-*` valem na etapa ou só nos casos cuja figura as traz. Etapa sem nenhuma delas (nem em algum caso) não tem leitura por foto: o botão da câmera some nessa aba (`photoOn`, `updateCamBtn`).
- `foto-comparar-so-cor-de-cima`: conta só se o adesivo tem a cor de cima ou não; sem a regra, compara a cor exata.
- `foto-cantos-nao-contam`: adesivo cinza de peça de canto da camada de cima não conta na comparação (o canto pode estar em qualquer estado); só arestas e centro valem. Também não entra no padrão desenhado na janela de leitura.
- `foto-votar-cor-das-laterais`: as duas fileiras de baixo de cada lateral votam a cor da face.
- Requisitos progressivos do estado do cubo (cumulativos; definem as cores possíveis de cada adesivo, ver "Cores possíveis"):
  - `foto-cruz-de-baixo-montada`: a cruz de baixo está montada; os adesivos laterais das arestas de baixo têm a cor da face; as 4 arestas da cruz não existem em outra posição.
  - `foto-primeira-camada-montada`: toda a fileira de baixo das laterais tem a cor da face, nenhuma peça da 1ª camada fica acima dela, e a cor oposta à de cima (branco) não aparece em nenhum adesivo visível. Implica a cruz.
  - `foto-camadas-de-baixo-resolvidas`: também a fileira do meio das laterais; implica a 1ª camada e `foto-topo-so-pecas-do-topo`.
  - `foto-topo-so-pecas-do-topo`: na camada de cima só cabem peças do topo.
  - `foto-topo-todo-na-cor-de-cima`: a face de cima é toda da cor de cima.

**Fora das regras (motor fixo do app)**: GrabCut e ajuste da guia, classificação de cor (`classify`) e seus limites, orientações reais do cubo (`ORIENTS`: as 24; as duas laterais visíveis têm centros consecutivos R-G, G-O, O-B, B-R da esquerda para a direita, e nunca a cor de cima nem a oposta), coincidência total obrigatória, simulador e seus controles.

## Arquivos e pipeline
- `conjuntos.json` → `gen_data.py` → `data.json`. O gerador só conhece formatos, figuras e pesos pelas descrições do JSON; confere quantidades por etapa iguais às do conjunto de referência (nas etapas que ele tem), um único padrão e nomes de regra válidos (inclusive as `rules` das figuras); copia `esquema`, `cores`, `textos` e `implicacoes` para o `data.json`.
  - Estado do caso: `case_state` (simulador `pll_pdf`, cubo reorientado pelos centros U e F, cores convertidas para o `esquema`); `picture`, `figure_of` (figura do caso: `figura-por-caso` ou `figura` da etapa), `turn_count` (`giros-distintos`), `case_class` (`alinhar: estado`).
  - Fontes: `fontes/cfopstd_f2l.txt`, `fontes/cfopstd_oll.txt`, `fontes/cfopstd_pll.txt`, `fontes/adelf_oll.json`, `fontes/adelf_pll.json`, `jperm_dl/cfop_*.tsv` (cópia do jperm.net), `fontes/camadas_*.txt`, `fontes/marco_*.txt`. Ajustes: `ajustes/cfopstd_pll.json`, `ajustes/adelf_pll.json`, `ajustes/jperm_pll.json`. Figuras PLL: `ref/pdf_pll.json`. `oll_check.py` e `f2l_check.py` (verificações avulsas) leem `fontes/cfopstd_oll.txt` e `fontes/cfopstd_f2l.txt`; `lbl_g.py` / `lbl_check.py` conferem no simulador os casos de camadas.
  - Pós-processamento dos algoritmos: `write` (substituições de `notacao`), `cols.columnize` (x/y/z para PRÉ/PÓS).
  - CFOP J Perm PLL (em `ajustes/jperm_pll.json`): Aa `y'` antes; Ab `y U` antes; Rb `U` antes; Z `U'` antes; E fecha com `x` e AUF `U`; Ja fecha com `x'` e AUF `U2`; F, Gb, Gd, Jb AUF `U'`; Gc, Ua, Ub AUF `U2`. `find_auf_jp.js` só verifica. CFOP Standard PLL (em `ajustes/cfopstd_pll.json`): Gb `y`, Ja `y'` (AUF `U2`), Z `y` antes; Ab fecha com `x'` e AUF `U`.
- `app_template.html` (marcador `/*DATA*/null`, vira a constante `CONJUNTOS`) + `data.json` → `build_app.py` → `rubik.html`. three.js 0.128 e OpenCV.js 4.10 embutidos (OpenCV em gzip+base64 num `<script type="text/plain" id="cvGz">`, descompactado com `DecompressionStream` quando a câmera abre). Nenhum endereço externo: o app funciona offline. O `<title>` ("Rubik") fica no HTML: é o nome do Artifact.
- No app:
  - `SETS` = entradas da raiz com `algs`, em ordem de `ordem`; `SET_DEFAULT` = índice do `padrao`; `RULES_ROOT` = raiz `rules`.
  - `DATA` = etapa → `casos` do conjunto em uso; `RULES` = etapa → Set das regras em vigor (com as implicações); `STAGES` = etapas na ordem do JSON; `has(etapa, regra)`; `hasC(etapa, caso, regra)` (regra da etapa ou do caso).
  - `ESQ` = `data.json.esquema`, `TOP` = `ESQ.U`; `FACES` (cubo resolvido), `OPP`, `colourOf`, `rightOf`, `HOME4` e `ORIENTS` (as 24 orientações como topo / lateral esquerda / lateral direita) saem dele.
  - `COL` = `data.json.cores` (inclui `corpo`, usado nas peças do 3D e da figura em perspectiva).
  - `tx(chave, {vars})` = `textos.app` com `{variável}` preenchida; elementos com `data-tx` / `data-tx-aria` recebem texto / `aria-label` na carga.
  - `applyAlgSet(i)` troca o conjunto: atualiza `DATA` e `RULES`, recria as abas (`buildTabs`) se as etapas mudaram, reconstrói as listas e atualiza o botão da câmera.
  - O HTML não tem abas nem painéis fixos: `buildTabs()` cria `button.tab#tab-<nome>` e `section.pane#pane-<nome>` por etapa. Use `document.getElementById('pane-' + nome)`, nunca seletor CSS montado com o nome (o nome pode ter espaço).
  - `grayOut` (simulador): adesivo fora da figura é cinza; por isso a figura em perspectiva inclui a face de baixo. `f2lSVG` desenha só os adesivos que não são da face de baixo; `recognizeGrid` e `caseKeys` também ignoram a face de baixo (a foto não a vê).
- PDFs: `uv run tools/build_final.py saida.pdf <id>` (`adelf`, `cfopstd`, `jperm`, `camadas`, `marco`; sem argumento: o conjunto com `padrao: true`). `load_set` devolve, por etapa, `(casos, regras em vigor)`; uma seção por etapa na ordem do JSON; figura `vista-perspectiva` → `draw_f2l_codes` (só as faces R, U, F), senão `draw_planificada` (barras das faces pelas cores do `esquema`). Os algoritmos já vêm escritos do `data.json` (o PDF não reescreve a notação). Cores de `data.json.cores` (copiadas para `P.COL`, usado também pela legenda em `pll_lib.py`); textos de `data.json.textos.pdf`. Saídas: `CFOP_Adel_Fonseca_vNN.pdf`, `CFOP_Standard_vNN.pdf`, `CFOP_J_Perm_vNN.pdf`, `Camadas_J_Perm_vNN.pdf`, `Camadas_Marco_vNN.pdf`.
- Página de arquitetura (Artifact privado, `arquitetura_cubo.html`): diagramas em `diag/a1.mmd` (build), `diag/a2.mmd` (app) e `diag/d1.mmd` (deploy), renderizados com `mmdc -c diag/cfg.json -b transparent -I svg-<id>` e embutidos no HTML. Atualizar junto quando mudarem nomes, arquivos ou a estrutura do `data.json`.
- Comparação entre conjuntos: `cmp_sets.py` (classifica cada caso em idêntico / mesmo algoritmo com outra escrita, AUF ou lado / espelhado ou invertido / diferente).
- Testes (Playwright + Chromium com swiftshader; `NODE_PATH=$(npm root -g)`):
  - `test_sets.js [html]`: todos os casos de todos os conjuntos resolvem a figura; o que confere vem das regras e da figura (nunca do nome da etapa), inclusive cruz de baixo, 1ª camada e duas camadas. Controle negativo: um algoritmo alterado em cada etapa é apontado.
  - `test_agn.js [html]`: cada caso nas 24 orientações do esquema, pelo `recognizeGrid`, com e sem `foto-centro-de-cima-obrigatorio`, em todos os conjuntos e etapas com foto (inclusive a Cruz L3 por regra de figura); botão da câmera some numa etapa sem regra de foto. `test_agn_foto.js [html]`: o mesmo com fotos sintéticas (pipeline inteiro, conjunto padrão).
  - `test_foto_regras.js [html]`: fotos sintéticas de todos os conjuntos e etapas com foto, com luz normal, com amarelo lavado (matiz ~70°, saturação ~0,3) e com adesivos das camadas já montadas pintados de branco (nunca podem ser lidos como branco).
  - Contra uma versão anterior (`node testNN.js <html anterior>` compara com o `rubik.html`; o anterior é reconstruído com o template e o `data.json` antigos): `test64c.js` (casos), `test82.js` (abas, listas, simulador, configurações, `goToCase`), `test83.js` (1.071 leituras de foto sintéticas com semente fixa, incluindo brilho branco), `test84.js` (figuras de início do simulador, swipe, ordem das listas, cliques por etapa), `test85.js` (textos visíveis, `aria-label`, mensagens de erro da leitura, cores), `test63b.js <html>` (play/rewind/cursor; comparar a saída das duas versões). Diferença esperada no `test82` quando entra conjunto novo: só a lista de caixas das configurações.
  - `test81`: configurações (caixas na ordem do `data.json`, padrão, troca de conjunto).
  - Testes de cenário dos dados atuais (usam nomes de etapa de propósito): `test54`/`test54b` (PLL volta ao estado inicial), `test63` (play/rewind/cursor), `test65 OLL|PLL` (sem W na camada de cima), `test38`/`test68` (foto e frame), `test57`/`test58` (sombra e brilho), `test12` (foto), `test22`/`test23` (margem da guia e referência de amarelo), `test24` (F2L por foto, 4 esquemas de cores), `resui.js` (janela de leitura: lista, botão azul, ok), `cruzchk.js` (Cruz L3 por foto com os cantos em outro estado).
  - Para rodar um teste com outro conjunto, chamar `applyAlgSet(i)` logo depois do `setContent`.
  - Os testes de foto devem usar estados legais gerados pelo simulador. `test24` ainda sorteia as cores dos adesivos irrelevantes, por isso varia entre 37 e 41 de 41.
  - PDF: comparar páginas rasterizadas (`pdftoppm`) com a versão anterior para provar que só mudou o esperado.

## Conjuntos de algoritmos
- CFOP: F2L 41 casos no slot frente-direita, OLL 57, PLL 21. Camadas: Branco L1 5, Faixa L2 2, Cruz L3 5, Quinas L3 4 (16 casos).
- Conjuntos atuais (ordem das caixas):
  1. **CFOP Adel Fonseca** (`adelf`, padrão): F2L igual ao CFOP Standard; OLL e PLL dos PDFs "O Cubo" (Adel Fonseca).
  2. **CFOP Standard** (`cfopstd`, referência dos casos): F2L próprio (origem "CFOP Standard"); OLL do solvethecube.com; PLL do speedcube.com.au.
  3. **CFOP J Perm** (`jperm`): F2L, OLL e PLL do J Perm (jperm.net).
  4. **Camadas J Perm** (`camadas`): método por camadas do tutorial de iniciante do J Perm.
  5. **Camadas Marco** (`marco`): parcial, só os algoritmos do usuário que diferem do Camadas J Perm (hoje só a Faixa L2).
- Sessão com id de conjunto que não existe mais volta ao padrão.
- Pesos: o total inclui o caso já resolvido, por isso a soma dos 57 OLL é 215 de 216 e a dos 21 PLL é 71 de 72. PLL (de 72): Aa, Ab, F, Ga, Gb, Gc, Gd, Ja, Jb, T, Ua, Ub, V, Y, Ra, Rb = 4; E, Z = 2; H, Na, Nb = 1.
- Repetição idêntica seguida: `(R U R' U') 2x`, com espaço antes do `2x`.

## Notação
- Notação oficial WCA. Duas camadas: Rw, Uw, Lw, Fw, Dw, Bw (nunca r/u/l/f/d/b na saída; o analisador do app aceita as duas formas e também M, E, S).
- Fatias escritas na forma oficial (`notacao.substituir`): M = Rw' R, M' = Rw R', M2 = Rw2 R2; E = Dw D'; S = Fw F'. Nenhum M, E ou S nos dados.
- Na tela e nos PDFs (v1), os dois movimentos que giram só a fatia central aparecem como M, E, S (`notacao.centrais`; M segue L, E segue D, S segue F), só dentro de uma mesma linha mostrada. A opção "Giros centrais em dois movimentos" volta à escrita dos dados. A WCA (Art. 12) não define M, E, S: convenção de https://ruwix.com/the-rubiks-cube/notation/advanced/ e https://meep.cubing.net/wcanotation.html. A legenda dos PDFs tem as figuras de M, E e S.
- Rotações x, y, z só nas colunas PRÉ e PÓS (app e PDF). Sem rotação, a coluna fica vazia. A coluna PRÉ se alarga quando tem mais de uma rotação (ex.: `y' x`), mantendo os movimentos alinhados. O app aceita algoritmo que termina com o cubo rodado (`startState` desconta a rotação final pelos centros U e F do esquema).
- `2` em R2 é repetição; não tem figura própria.

## Cores
- Definidas em `conjuntos.json` → `cores` e usadas no app (listas, simulador) e no PDF: Y #FFD500, W #FFFFFF, R #D32F2F, O #FF8F1F, G #2E9E4F, B #1565C0; `g` #404040 (adesivo que não é referência); `l` #9a9a9a (destino do par no F2L e nas camadas); `corpo` #0b0b0d (corpo das peças).
- Qual cor fica em qual face: `esquema` (hoje amarelo em cima, branco embaixo, vermelho na frente, verde à direita).
- Cinza nunca é referência de cor, em nenhuma etapa. Na foto, adesivo cinza não entra na comparação (só com `foto-comparar-so-cor-de-cima` ele conta como "não é a cor de cima").
- Cores próprias da interface (anel roxo #8A2BE2 e borda amarela dos círculos da leitura, cinza #808080 do `?`, tokens CSS) ficam no código.

## Diagramas
### Vista planificada (OLL, PLL, Cruz L3, Quinas L3)
- Face de cima (9 cublets) no centro. Acima Back, abaixo Front, à esquerda Left, à direita Right; as barras de cor das faces seguem o `esquema` (hoje laranja, vermelho, azul, verde). Face de baixo omitida.
- Nas 4 faixas laterais, só a 1ª fileira (3 cublets). Gap entre a face de cima e cada faixa: `G = 0.208` (`pll_lib.py`). A barra de cor da face fica na borda externa da faixa.
- Todos os cublets com a mesma borda nos 4 lados. Sem linha branca separadora.
- OLL: amarelo onde é amarelo; o resto cinza escuro. Cada conjunto tem a figura do seu próprio algoritmo.
- PLL: os 12 adesivos laterais são coloridos; as figuras seguem as cores do PDF "O Cubo" de PLL e são iguais em todos os conjuntos.

### Vista em perspectiva (F2L, Branco L1, Faixa L2)
- Mesma câmera do simulador (`SIMCAM`: posição (5, 4.2, 6.4), fov 32), no app e no PDF. Topo em cima, frente à esquerda, direita à direita, slot frente-direita na aresta mais próxima. Faces de trás não aparecem.
- Camada de cima, buraco do slot e slots laterais em cinza escuro; camadas de baixo já montadas com cores reais (F2L: duas; Faixa L2: a 1ª; Branco L1: a cruz e os centros); peça do caso com cores reais; destino em cinza claro onde ainda não houver cor do par. A face de baixo (branca) entra nos dados para o simulador 3D mostrá-la branca; no desenho 2D e no PDF ela não aparece.

### Legenda de notação (última página do PDF)
- 15 figuras, nesta ordem: R, L, U, D, F, B, R', Rw, Uw, x, y, z, Lw, Fw, Dw. Não há Bw, M, E, S nem figura para "2".
- Cada figura: só a face que gira, com barras em volta na cor das faces vizinhas (contorno preto fino). Uma barra em cada lado para giro de face e para x/y/z; duas barras para os giros de duas camadas.
- Círculo aberto inscrito na face, com seta no sentido do giro. Seta azul quando a face é U, D ou B (inclui y); amarela nas outras.
- Rótulos `textos.pdf.duas_camadas` (Rw, Uw, Lw, Fw, Dw) e `textos.pdf.cubo_inteiro` (x, y, z); cabeçalho `textos.pdf.notacoes`.

## App
### Abas
- Uma aba por etapa de `algs` do conjunto em uso, com o nome da etapa como título e na ordem do JSON. Na carga, vale o conjunto padrão (ou o escolhido na sessão).
- Trocar de conjunto recria as abas só se as etapas mudarem. A aba atual é mantida se o novo conjunto tiver uma etapa com o mesmo nome; senão, abre a primeira.
- A última aba usada é lembrada (`localStorage` `cubo-tab`) e reaberta na carga, se o conjunto tiver essa etapa.
- Nomes longos ("Branco L1", "Quinas L3") podem quebrar em duas linhas em tela estreita; encurtar só se o usuário pedir.

### Listas
- Cada cartão: título do caso, `textos.app.rotulo_caso` (porcentagem + "· 3D"), figura e algoritmo (grade PRÉ / movimentos / PÓS).
- Ordem, figura, swipe e abertura do simulador seguem as regras. Hoje: OLL, PLL, Cruz L3 e Quinas L3 com seta, swipe e abertura só pela face de cima; etapas em perspectiva sem swipe, abrindo por qualquer toque no cartão. Gestos fora da figura são rolagem da página (só vertical).

### Simulador
- 8 botões quadrados iguais numa grade que ocupa a largura do slider, nesta ordem: play, modo 1 linha (ícone play-pause), rewind, repeat, restart, 0.5x, 1x, 2x.
- Reset da vista: botão separado, no canto da área 3D.
- Contador de passos abaixo do slider, alinhado à direita. Movimento atual destacado em vermelho na legenda.
- Play em modo 1 linha: ao fim da linha, o destaque desce para a próxima.
- Rewind = play reverso com as mesmas regras: por linha ou tudo; no início recomeça do fim; ao fim de uma linha o destaque sobe. Só o efeito visual é invertido; o texto da legenda não muda.
- Restart volta ao início sem dar play.

### Configurações
- Engrenagem logo após o botão da câmera. Janela no mesmo formato das outras, com cancelar (X) e ok (check) no topo.
- Seção "Algoritmos": uma caixa clicável por conjunto do `data.json`, na ordem de `ordem`; uma linha por etapa de `algs`, com o nome da etapa em negrito seguido de `origem.<etapa>.texto`.
- Ok aplica o conjunto escolhido às abas, listas, simulador, reconhecimento e regras (`applyAlgSet`).
- Ao carregar a página, vale o conjunto com `padrao: true`, a menos que outro tenha sido escolhido na mesma sessão (`sessionStorage` `cubo-conjunto`, guardando o id do conjunto).

### Reconhecimento por foto
**Entrada**
- Botão da câmera só nas abas com regra `foto-reconhecer-*` (na etapa ou em algum caso, pela figura). Hoje: F2L, OLL, PLL, Branco L1, Faixa L2 e Cruz L3; não a Quinas L3.
- Quinas L3 fica sem foto de propósito: as figuras mostram os cantos já orientados, e num cubo real nessa fase os cantos costumam estar virados; reconhecer exigiria identificar cada canto pelo conjunto de cores, e a foto só mostra parte deles. É mudança maior, só se o usuário pedir.
- Cruz L3: só as arestas da frente e da direita aparecem na foto; as de trás são deduzidas das peças visíveis e da paridade (`foto-comparar-pecas-deduzidas`), então só o caso certo aparece (Vizinhas ou Opostas).
- Botões "tirar foto" e "selecionar foto" (biblioteca), lado a lado. Sem vídeo da câmera, a nota é `camera_nota_sem_video`; com vídeo, `camera_nota`.
- OpenCV carrega quando a câmera abre. Se a foto chegar antes, a tela mostra `analisando` e a leitura começa quando o OpenCV fica pronto. Não existe ajuste manual da guia.
- A leitura usa os casos e as regras da aba atual no conjunto escolhido.

**Frame**
- Recorte do cubo só por GrabCut (OpenCV), semeado por uma máscara de cor; do contorno sai o hexágono, e o ajuste de câmera (`fitCamera`, `innerVertex`, `solveLS`) alinha os vértices externos.
- Sem GrabCut válido, a foto é recusada (`foto_ruim`).
- Depois do frame: `foto-recusar-mais-de-2-desconhecidas` (`foto_cores`), `foto-recorte-amplo`, `foto-apresentacao-em-duas-fases`.

**Cores** (`classify`)
- Brilho abaixo de 0,15: `?`. Saturação abaixo de 0,42: branco; se o brilho for abaixo de 0,30, `?`.
- Matiz abaixo de 70° ou a partir de 330°: vermelho abaixo de 11,5° (ou a partir de 330°), laranja de 11,5° a 37°, amarelo de 37° a 70°.
- Matiz de 70° a 170°: amarelo-limão ou verde pela razão R/G; o corte é a média entre o R/G do centro de cima da foto e 0,67, limitado a 0,78 (referência do centro só com `foto-centro-de-cima-obrigatorio` e U amarelo; sem ela, 0,78).
- Matiz de 170° a 280°: azul. De 280° a 330°: vermelho.
- Referência do amarelo da foto: o centro de cima (matiz 40° a 130°, saturação a partir de 0,18, brilho a partir de 0,15). Com ela, adesivo pálido (saturação de 0,18 a 0,42, brilho a partir de 0,30) com matiz a até 15° da referência é a cor de cima, não branco; nos custos de cor (`colCosts`) o branco ganha penalidade e o amarelo perde a de saturação nesse caso. Branco ao sol, na sombra quente (matiz 27–37°) e azulado continuam brancos.
- Cada adesivo é lido pela mediana de uma área central e por 9 pontos de prova; adesivo duvidoso vira `?`.

**Cores possíveis (regras progressivas)**
- A etapa e o método já são conhecidos, então, antes de olhar a cor, as regras de estado do cubo (cruz de baixo montada < 1ª camada montada < duas camadas resolvidas, mais `foto-topo-todo-na-cor-de-cima`) dizem quais cores cada adesivo visível pode ter (`refineGrid`):
  - cruz: adesivos laterais das arestas de baixo = cor da face; 1ª camada: toda a fileira de baixo = cor da face, e a cor oposta à de cima sai da lista de todos os adesivos visíveis; duas camadas: também a fileira do meio; PLL: face de cima = cor de cima.
  - Cor possível única = adesivo conhecido (vale mesmo que a foto pareça outra, a menos que a foto contrarie mais de 4 deles: então o cubo não está nessa etapa e as regras não se aplicam). Várias possíveis: vence a de menor custo. Nenhuma provável: `?`.
  - As cores impossíveis recebem custo 9; peças das camadas montadas não entram em slots acima delas (e as 4 arestas da cruz não entram fora da base).
  - Antes do refino, na leitura simples, `banFor` tira a cor oposta à de cima quando há 1ª camada montada e centro de cima obrigatório (`PHOTO_BAN`); um adesivo que seria lido como ela e tem matiz de amarelo vira a cor de cima, senão `?`.
- Depois valem as regras de peças: cada peça uma vez, combinações e orientações de cantos e arestas que existem no cubo, no máximo as peças reais de cada cor, e a compatibilidade com as demais peças visíveis. Mais de 2 `?` pede outra foto.

**Centros**
- Com `foto-centro-de-cima-obrigatorio`: o centro de cima precisa ser a cor U do esquema (`erro_topo_cor`); os laterais não podem ser a cor de cima nem a oposta (`erro_esquerda_cor`, `erro_direita_cor`) e precisam ser vizinhos na ordem real (`erro_laterais_nao_vizinhas`).
- Sem a regra: os três centros só precisam formar uma das 24 orientações (`erro_centros_impossiveis`); `refineGrid` procura a orientação mais barata entre as 24.
- Em ambos os casos as cores da foto são convertidas para o esquema (topo → U, esquerda → F, direita → R) antes da comparação. Mensagens em `erro_*` de `textos.app`, nomes das cores em `nomes_cores`; `erro_nenhum_caso` recebe `{cima}`, `{esq}`, `{dir}`, `{etapa}`.

**Validação e comparação**
- Peças legais, votação das laterais, camadas de baixo, topo e modo de comparação seguem as regras de etapa e de caso (`hasC`).
- Só caso com coincidência total é aceito. Sem nenhum: `erro_nenhum_caso`.
- Vários casos: ordem por mais adesivos coincidentes, depois maior probabilidade; limite e seleção automática pelas regras globais.

**Janela de leitura**
- Círculos sobre os adesivos: letra centralizada, anel roxo com 5x a espessura da borda preta, borda externa amarela; `?` em cinza.
- Qualquer círculo é tocável: abre círculos com as cores possíveis para aquela posição (a cor impossível da etapa não aparece), com a cor identificada primeiro.
- Lista dos casos compatíveis abaixo da foto: no máximo 5 linhas, com rolagem. Cada linha tem o botão azul com o nome do caso à esquerda (40% da largura) e, à direita, a figura do caso como nas listas, reduzida, ocupando o resto da largura. Com 2 ou mais casos, título `verificar_aresta`.
- Botão azul: remove os círculos que houver e desenha só os do padrão do caso (adesivos coloridos da figura que contam na comparação), com o anel roxo/amarelo. Toque na figura: fecha a leitura e abre a simulação do caso (`goToCase`).
- Cancelar (X) no canto superior esquerdo da foto. Ok (check) no canto superior direito só remove os círculos da foto (desativa até outro caso ser escolhido).

### Textos da interface
- Todos em `conjuntos.json` → `textos.app` (títulos, botões, `aria-label`, notas da câmera, mensagens de erro e de resultado, nomes das cores). Títulos das abas e origens nas caixas vêm dos conjuntos. As notas da câmera e as mensagens de centro citam o amarelo: ao trocar o esquema ou tirar `foto-centro-de-cima-obrigatorio`, ajustar esses textos.
- O texto antigo do ajuste manual da guia ("Arraste a guia… toque em Ler foto") foi removido.

## PDFs
- Um PDF por conjunto, sempre gerados juntos (5). Mesmo layout e ordem; mudam só os algoritmos e as figuras que dependem do algoritmo (figuras OLL de cada conjunto). Os de CFOP têm 33 páginas; os de camadas, 7. O PDF não traz o nome do conjunto; o nome do arquivo identifica.
- Seções: uma por etapa (CFOP: F2L, OLL, PLL; camadas: Branco L1, Faixa L2, Cruz L3, Quinas L3) e Notações. Sem capa.
- Cabeçalho de cada página: nome da etapa + faixa de casos (ex.: "OLL   49 - 52"), alinhado à esquerda, 30 pt negrito; número "n/N" à direita na mesma linha (Helvetica normal, 12 pt); linha fina abaixo.
- 4 casos por página (2x2). Título de cada caso centralizado sobre a figura (24 pt negrito).
- Algoritmos alinhados à esquerda, em fonte monoespaçada, em colunas de largura fixa: cada movimento ocupa uma célula, para a letra ficar sobre a da linha de cima. Parênteses sem espaço interno, ex.: `(L R L')`. Fonte entre 7 e 16 pt, o maior que couber. Colunas PRÉ e PÓS com as rotações.

## Referências
- **WCA Regulations, Article 12 — Notation** — https://www.worldcubeassociation.org/regulations — Define a notação oficial: giros de face (R, U, L, F, D, B), duas camadas na forma `Rw`, rotações x/y/z e modificadores `'` e `2`. Base da notação do app e dos PDFs e da escrita de M/E/S como Rw/Dw/Fw + face. A WCA regula notação e competição, não algoritmos.
- **SolveTheCube — Algorithms** — https://solvethecube.com/algorithms — Origem dos 57 OLL do conjunto CFOP Standard.
- **SpeedCube Australia — PLL 3x3 CFOP Algorithms** — https://www.speedcube.com.au/blogs/pll-3x3-cfop-algorithms — Origem dos 21 PLL do conjunto CFOP Standard.
- **"O Cubo" — PDFs de OLL e PLL (Adel Fonseca)** — canal no YouTube indicado nos PDFs: https://www.youtube.com/@ytcubo.oficial (também `bit.ly/yt_ocubo`) — Fornecidos pelo usuário (`O_CUBO_-_OLL.pdf`, `O_Cubo_-_PLL.pdf`); textos transcritos em `fontes/adelf_oll.json` e `fontes/adelf_pll.json`. Origem do OLL e do PLL do conjunto CFOP Adel Fonseca (padrão) e referência do agrupamento do CFOP Standard. O PDF de PLL é a referência das figuras de PLL de todos os conjuntos.
- **J Perm — OLL, PLL e F2L** — https://www.jperm.net/algs/oll, https://www.jperm.net/algs/pll e a folha "Best Algorithms for ALL Advanced F2L Cases" (atualizada em 8/8/2021), ligada em https://www.jperm.net/3x3/cfop/f2l por `bit.ly/bestf2l` — Origem do conjunto CFOP J Perm: 1º algoritmo de cada caso de OLL (57) e PLL (21) e o algoritmo-base de cada um dos 41 casos básicos de F2L. As páginas do jperm.net são montadas por script; os textos foram lidos da cópia publicada em https://github.com/lavantien/blind-trainer (`ref_ground/packs/cfop_*.tsv`, capturada do site em 16/10/2026, proveniência em `PROVENANCE.md`). Cópia local em `jperm_dl/`.
- **J Perm — "Learn How to Solve a Rubik's Cube in 10 Minutes" (método para iniciantes)** — vídeo do J Perm; mesmos algoritmos da lista Beginner Algs do Cube Academy, https://www.cube.academy/beginner-algs, e do guia de iniciante do Ruwix, https://ruwix.com/the-rubiks-cube/how-to-solve-the-rubiks-cube-beginners-method/ — Origem dos algoritmos do conjunto Camadas J Perm (Branco L1, Faixa L2, Cruz L3, Quinas L3), cópia inicial do Camadas Marco.
- **Fotos de exemplo do usuário** — Material fornecido na conversa. Base da calibração das 6 cores (luz e sombra, inclusive amarelo lavado pela luz) e dos testes de frame e de leitura.
- **Pictogrammers — Material Design Icons** — https://pictogrammers.com/library/mdi/ — Ícones do app: play, play-pause, repeat, rewind, restart, cog, close, check, rotate-3d.
- **three.js** — https://threejs.org — Renderização 3D do simulador; embutido no app.
- **OpenCV.js** (pacote `@techstark/opencv-js`) — https://www.npmjs.com/package/@techstark/opencv-js — GrabCut usado no frame da foto; embutido no app. Algoritmo descrito em https://docs.opencv.org/4.x/d8/d83/tutorial_py_grabcut.html