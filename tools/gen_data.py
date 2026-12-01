"""Builds data.json from conjuntos.json.

conjuntos.json says, for every set and stage, where the cases come from (file + format), how the moves are grouped
in lines, which picture each case gets, the AUF / rotation adjustments and how the case weights are computed.
This script only knows the formats and the methods by name; which set uses what lives in the JSON.
"""
import json, re, csv, io, contextlib
import numpy as np
import pll_pdf as P
import groups as G
from oll_check import clean

CFG = json.load(open("conjuntos.json"))
CATALOG = json.load(open("regras.json"))
SETS = {k: v for k, v in CFG.items() if isinstance(v, dict) and "etapas" in v}
REF_SET = CFG["casos_referencia"]
QT = {"U": 1, "U2": 2, "U'": 3}

def tokens(a): return clean(a).split()
def unwrap(raw): return re.sub(r"\[([^\]]*)\]", r" \1 ", raw)          # [AUF] notes printed in a source are real moves
def norm_tsv(raw):                                                      # (g)3 -> (g) (g) (g)
    raw = re.sub(r"\(([^()]*)\)(\d)", lambda m: " ".join(["(" + m.group(1) + ")"] * int(m.group(2))), raw)
    return " ".join(raw.split())                                        # R2' stays: the half turn counter-clockwise
def norm_id(x):
    x = str(x).strip()
    return str(int(x)) if x.isdigit() else x.lower()

# ---------- formats: file -> ordered list of (id, [algorithm, alternatives...]) ----------
def read_source(src):
    fmt, path = src["formato"], src["arquivo"]
    if fmt == "linhas":                                                 # one case per line: id|algorithm
        out = []
        for line in open(path, encoding="utf-8"):
            if line.strip():
                i, a = line.rstrip("\n").split("|", 1); out.append((i.strip(), [a]))
        return out
    if fmt == "json-lista":                                             # {id: [algorithm, alternatives...]}
        return [(k, list(v)) for k, v in json.load(open(path, encoding="utf-8")).items()]
    if fmt == "tsv":                                                    # columns case_key, alg (case_key "stage.id" or "stage.slot.id")
        out = []
        with open(path, newline="", encoding="utf-8") as h:
            r = csv.reader(h, delimiter="\t"); next(r)
            for row in r:
                if src.get("filtro") and not row[0].startswith(src["filtro"]): continue
                out.append((row[0].split(".")[-1], [norm_tsv(row[1])]))
        return out
    raise SystemExit("formato desconhecido: " + fmt)

# ---------- grouping of the moves in lines ----------
def merge(groups):
    out = []
    for k, g in groups:
        if k in "({" and out and out[-1][0] == k and out[-1][1] == g: out[-1][2] += 1
        else: out.append([k, list(g), 1])
    return out
def group(raw, mode, refs):
    m = mode["modo"]
    if m == "exato": g = merge(G.parse_doc(unwrap(raw)))                # exactly the source's groups
    elif m == "fonte": g = merge(G.group_for(tokens(unwrap(raw)), [raw]))   # the source's groups, known patterns when it has none
    elif m == "referencia": g = merge(G.group_for(tokens(unwrap(raw)), refs))  # groups of another source for the same case
    else: raise SystemExit("agrupamento desconhecido: " + m)
    lim = mode.get("juntar-soltos-acima-de")
    nlines = lambda gg: sum(1 if k in "({" else -(-len(t) // 5) for k, t, n in gg)
    if lim and nlines(g) > lim:                                         # too many short lines: a lone move joins the group before it
        h = []
        for k, t, n in g:
            if k == "l" and len(t) == 1 and t[0][0] not in "xyz" and h and h[-1][0] == "(" and h[-1][2] == 1 and len(h[-1][1]) <= 4:
                h[-1][1].append(t[0])
            else: h.append([k, list(t), n])
        g = h
    return g

# ---------- AUF / rotation adjustments: "pre:auf[:closing rotation]" per case ----------
def adjust(g, spec, style):
    pre, k, *close = spec.split(":"); k = int(k)
    g = [[a, list(b), c] for a, b, c in g]
    if pre:
        if style == "na-linha" and g[0][0] == "l": g[0][1] = pre.split() + g[0][1]
        else: g.insert(0, ["l", pre.split(), 1])
    if close and close[0]:
        if style == "na-linha" and g[-1][0] == "l": g[-1][1].append(close[0])
        else: g.append(["l", [close[0]], 1])
    if k:
        last = g[-1]
        if last[0] == "l" and last[2] == 1 and last[1][-1] in QT:
            q = (QT[last[1][-1]] + k) % 4; last[1].pop()
            if q: last[1].append({1: "U", 2: "U2", 3: "U'"}[q])
            if not last[1]: g.pop()
        else: g.append(["l", [{1: "U", 2: "U2", 3: "U'"}[k]], 1])
    return g

# ---------- case state and pictures (described in conjuntos.json: "figuras") ----------
# The cube is simulated with pll_pdf's own colours; ESQ maps them to the colour scheme of conjuntos.json ("esquema": face -> colour).
FACE_N = {"U": (0, 1, 0), "D": (0, -1, 0), "F": (0, 0, 1), "B": (0, 0, -1), "R": (1, 0, 0), "L": (-1, 0, 0)}
ESQ = {P.FACES[n]: CFG["esquema"][f] for f, n in FACE_N.items()}
def case_state(raw):
    """every sticker of the case: (location in the case, location after the algorithm, colour), the cube turned so that its U and F
       centres end where they started (an algorithm may end with the whole cube rotated)"""
    alg = clean(unwrap(raw)); s0 = P.solved()
    ids = (s0[0].copy(), s0[1].copy(), np.array([str(i) for i in range(54)]))
    c = P.run(s0, alg); i = P.run(ids, alg)
    pos, nor, col = c
    cu, cf = P.FACES[FACE_N["U"]], P.FACES[FACE_N["F"]]
    yi = np.where((col == cu) & np.all(pos == nor, axis=1))[0][0]; ri = np.where((col == cf) & np.all(pos == nor, axis=1))[0][0]
    M = next(m for m in P.MATS if np.array_equal(m @ nor[yi], FACE_N["U"]) and np.array_equal(m @ nor[ri], FACE_N["F"]))
    tup = lambda v: tuple(int(x) for x in v)
    home_col = {(tup(p), tup(n)): cc for p, n, cc in zip(*s0)}
    id_home = {idv: (tup(p), tup(n)) for p, n, idv in zip(*ids)}
    return [(id_home[idv], (tup(p), tup(n)), ESQ[home_col[(tup(p), tup(n))]]) for p, n, idv in zip(i[0] @ M.T, i[1] @ M.T, i[2])]
def matches(cond, loc, colour, case_locs):
    if cond is None: return True
    if cond == "peca-do-caso": return loc in case_locs
    if "posicoes" in cond: return list(loc[0]) in cond["posicoes"]
    if "y" in cond: return loc[0][1] in cond["y"]
    if "cor" in cond: return colour in cond["cor"]
    raise SystemExit("condição de figura desconhecida: " + json.dumps(cond))
def paint(fig, loc, colour, case_locs):
    for r in fig["cores"]:
        if matches(r.get("se"), loc, colour, case_locs): return colour if r["cor"] == "real" else r["cor"]
    return "g"
NET = (("up", None), ("back", lambda i: ((i - 1, 1, -1), (0, 0, -1))), ("front", lambda i: ((i - 1, 1, 1), (0, 0, 1))),
       ("left", lambda i: ((-1, 1, i - 1), (-1, 0, 0))), ("right", lambda i: ((1, 1, i - 1), (1, 0, 0))))
def picture(fig, raw, name):
    """the case picture: 'perspectiva' = list of [position, normal, colour] (faces of fig['faces']);
       'planificada' = top face 3x3 + first row of the 4 sides, calculated from the algorithm or read from fig['arquivo']"""
    if "arquivo" in fig:
        f = FIGFILES.setdefault(fig["arquivo"], json.load(open(fig["arquivo"]))); P_ = f[name]
        return dict(up=[[fig["face-de-cima"]] * 3 for _ in range(3)], back=P_["top"], front=P_["bottom"], left=P_["left"], right=P_["right"])
    st = case_state(raw)
    case_locs = {q for q, final, _ in st if list(final[0]) in fig.get("pecas-do-caso", [])}
    if "fixas" in fig:                                                  # the algorithm must not move any other sticker of these layers
        moved = [q for q, final, _ in st if final[0][1] in fig["fixas"]["y"] and q != final and q not in case_locs]
        assert not moved, "o algoritmo mexe em peças que deviam ficar fixas"
    if fig["vista"] == "perspectiva":
        faces = [FACE_N[f] for f in fig["faces"]]
        # the bottom face (y = -1) is in the picture too, so the simulator paints the solved layers in their real colours
        return [[list(q[0]), list(q[1]), paint(fig, q, colour, case_locs)] for q, _, colour in st if q[1] in faces or tuple(q[1]) == (0, -1, 0)]
    colours = {q: colour for q, _, colour in st}
    v = lambda p, n: paint(fig, (p, n), colours[(p, n)], case_locs)
    out = {"up": [[v((x, 1, z), (0, 1, 0)) for x in (-1, 0, 1)] for z in (-1, 0, 1)]}
    for k, f in NET[1:]: out[k] = [v(*f(i)) for i in range(3)]
    return out
FIGFILES = {}
def respected(d, keep):
    """'respeitar' of a main group: the stickers of the flat picture the cube must match (any of the conditions; inside one, all of
       "posicoes", "face" and "cor"). Same shape as the picture, "1" = respected"""
    ok = lambda p, n, c: any(("posicoes" not in k or list(p) in k["posicoes"]) and ("face" not in k or n == FACE_N[k["face"]]) and
                             ("cor" not in k or c in k["cor"]) for k in keep)
    m = lambda p, n, c: "1" if ok(p, n, c) else "0"
    out = {"up": [[m((x - 1, 1, z - 1), (0, 1, 0), v) for x, v in enumerate(row)] for z, row in enumerate(d["up"])]}
    for k, f in NET[1:]: out[k] = [m(*f(i), v) for i, v in enumerate(d[k])]
    return out
def stickers(d):                                                        # any picture as a list of (position, normal, code)
    if isinstance(d, list): return [(tuple(p), tuple(n), c) for p, n, c in d]
    out = [((c - 1, 1, r - 1), (0, 1, 0), v) for r, row in enumerate(d["up"]) for c, v in enumerate(row)]
    for k, f in NET[1:]: out += [f(i) + (v,) for i, v in enumerate(d[k])]
    return out
def turn_count(d, face):
    """'giros-distintos': how many different pictures the case shows over the 4 turns of one layer (only its coloured stickers count)"""
    ax = np.array(FACE_N[face]); R = P.rot(FACE_N[face], -90)
    cur = frozenset((p, n, c) for p, n, c in stickers(d) if c not in ("g", "l") and np.dot(p, ax) == 1)
    seen = set()
    for _ in range(4):
        seen.add(cur); cur = frozenset((tuple(int(v) for v in R @ np.array(p)), tuple(int(v) for v in R @ np.array(n)), c) for p, n, c in cur)
    return len(seen)
def case_class(fig, raw, face="U"):                                     # 'alinhar: estado': where the case pieces are, up to turns of one layer
    R = P.rot(FACE_N[face], -90); rl = lambda loc: (tuple(int(v) for v in R @ np.array(loc[0])), tuple(int(v) for v in R @ np.array(loc[1])))
    cur = [(final, q) for q, final, _ in case_state(raw) if list(final[0]) in fig["pecas-do-caso"]]
    best = None
    for _ in range(4):
        key = tuple(sorted(cur)); best = key if best is None or key < best else best
        cur = [(h, rl(l)) for h, l in cur]
    return best

# ---------- one stage of one set ----------
def stage_cfg(sid, st):
    e = SETS[sid]["etapas"][st]
    if "mesmo-que" in e.get("fonte", {}): return stage_cfg(e["fonte"]["mesmo-que"], st), e["fonte"]["mesmo-que"]
    return e, None

def figure_of(e, name=None):                                            # a case's picture: "figura-por-caso" or the stage's "figura";
    f = e.get("figura-por-caso", {}).get(name, e["figura"]) if name else e["figura"]   # the name of one in "figuras", or the description itself
    if isinstance(f, str):
        assert f in CFG.get("figuras", {}), "figura desconhecida: " + f
        return CFG["figuras"][f]
    return f

def build_stage(sid, st, ref_ids, extras):
    e, same = stage_cfg(sid, st)
    if same: return build_stage(same, st, ref_ids, extras)
    src = e["fonte"]
    items = read_source(src)
    refs = {}
    if src.get("agrupamento", {}).get("modo") == "referencia":
        a = src["agrupamento"]; refs = {norm_id(i): v for i, v in read_source({"arquivo": a["arquivo"], "formato": a["formato"]})}
    adj = json.load(open(src["ajustes"]["arquivo"])) if src.get("ajustes") else {}
    if src.get("alinhar") == "estado":                                  # match each case to the reference case with the same pair position
        ref_e = stage_cfg(REF_SET, st)[0]; fg = figure_of(e)
        cls = {case_class(fg, a[0]): norm_id(i) for i, a in read_source(ref_e["fonte"])}
        by_id = {cls[case_class(fg, a[0])]: (i, a) for i, a in items}
        assert len(by_id) == len(items)
        src_seq = [cls[case_class(fg, a[0])] for i, a in items]         # the cases in the order the source shows them (as reference ids)
    else:
        by_id = {norm_id(i): (i, a) for i, a in items}
        src_seq = [norm_id(i) for i, a in items]
    if "ordem" in e: src_seq = [norm_id(i) for i in e["ordem"]["ids"]]   # the source's own order when the file is not in it
    rank = {nid: n for n, nid in enumerate(src_seq)}
    assert len(rank) == len(src_seq) == len(by_id), f"{sid}.{st}: ordem da fonte incompleta"
    principais = {norm_id(i) for i in e.get("principais", [])}
    assert principais <= set(rank), f"{sid}.{st}: principais desconhecidos: {principais - set(rank)}"
    keeps = {}
    tl = {}                                                             # main groups that repeat their cases (they stay in their own group too)
    for k, gr in enumerate(e.get("grupos_principais", [])):
        for i in gr["ids"]:
            assert norm_id(i) in rank, f"{sid}.{st}: grupo {gr['nome']}: caso desconhecido {i}"
            assert norm_id(i) not in tl, f"{sid}.{st}: caso {i} em dois grupos principais"
            tl[norm_id(i)] = (k, gr["nome"])
            if "respeitar" in gr: keeps[norm_id(i)] = gr["respeitar"]
    assert not (tl and principais), f"{sid}.{st}: use principais ou grupos_principais"
    gmap = {}                                                           # Grupos de Algoritmos: the cases that are not main, grouped as the source or the user classifies them
    for k, gr in enumerate(e.get("grupos", [])):
        for i in gr["ids"]:
            assert norm_id(i) in rank, f"{sid}.{st}: grupo {gr['nome']}: caso desconhecido {i}"
            assert norm_id(i) not in gmap, f"{sid}.{st}: caso {i} em dois grupos"
            gmap[norm_id(i)] = (k, gr["nome"])
    ids = ref_ids if ref_ids is not None else [norm_id(i) for i, a in items]
    if src.get("so-os-casos-da-fonte"): ids = [i for i in ids if i in by_id]       # a partial source: only the cases it has (of the reference's list)
    disp = {norm_id(i): i for i, _ in (items if ref_ids is None else read_source(stage_cfg(REF_SET, st)[0]["fonte"]))}
    out = []
    made = {}                                                           # case id -> (algorithm, lines), for the composite cards
    for nid in ids:
        assert nid in by_id, f"{sid}.{st}: falta o caso {nid}"
        _, alts = by_id[nid]; raw = alts[0]; name = disp[nid]
        g = group(raw, src.get("agrupamento", {"modo": "fonte"}), refs.get(nid, []))
        if name in adj: g = adjust(g, adj[name], src["ajustes"].get("estilo", "linhas-proprias"))
        fg = figure_of(e, name); d = picture(fg, raw, name)
        made[nid] = (raw, g)
        case = {"t": e["titulo"].replace("{id}", name), "g": g, "d": d, "o": rank[nid]}      # o: place in the source's own order
        if nid in tl:                                                   # gp, gpn: place and name of the main group that repeats the case
            case["p"] = 1; case["gp"], case["gpn"] = tl[nid]
            if nid in gmap: case["gi"], case["gn"] = gmap[nid]
        elif nid in principais:
            case["p"] = 1                                               # p: a main algorithm of the stage, as the source or the user marks it
            if e.get("nome_principais"): case["gn"] = e["nome_principais"]   # gn: the group's name (main group: only when it is not the default "Principais")
        elif nid in gmap: case["gi"], case["gn"] = gmap[nid]            # gi: the group's place in the stage, gn: its name
        if nid in keeps: case["obs"] = respected(d, keeps[nid])           # obs: what the cube must match (main group of a look that does not finish the stage)
        if fg.get("vista") == "perspectiva" and fg.get("pecas-do-caso"):    # par: every sticker of the case's pieces (the pair), also the ones the picture hides, with the real colours
            case["par"] = [[list(q[0]), list(q[1]), colour] for q, final, colour in case_state(raw) if list(final[0]) in fg["pecas-do-caso"]]
        if fg.get("rules"): case["rules"] = chk(fg["rules"], f"{sid}.{st}.{name} (figura)")        # rules that come with the case's picture (stage mixing picture kinds)
        out.append(case)
    # composite cards of a main group: no algorithm of their own, the group's cases and top turns in sequence ("passos")
    for k, gr in enumerate(e.get("grupos_principais", [])):
        for n, cp in enumerate(gr.get("compostos", [])):
            parts = [made[norm_id(p)] if norm_id(p) in made else (p, [["l", tokens(p), 1]]) for p in cp["passos"]]
            fg = figure_of(e); d = picture(fg, " ".join(unwrap(r) for r, _ in parts), cp["nome"])
            case = {"t": cp["nome"], "g": [list(line) for _, lines in parts for line in lines], "d": d, "o": len(rank) + n, "p": 1, "gp": k, "gpn": gr["nome"]}
            if "respeitar" in gr: case["obs"] = respected(d, gr["respeitar"])
            extras.append(case)
    return out

# ---------- notation (conjuntos.json "notacao") and columns ----------
SUBS = CFG.get("notacao", {}).get("substituir", {})
def inv(m): return m[:-1] if m.endswith("'") else m if m.endswith("2") else m + "'"
def dbl(m): return m.rstrip("'2") + "2"
def write(t):
    """a move as the data shows it: "substituir" {move: replacement}; X' inverts and X2 doubles each move of the replacement, in the
       same order (the moves of a replacement turn about the same axis, so they commute)"""
    base, suf = (t[:-2], "2'") if t.endswith("2'") else (t[:-1], t[-1]) if t[-1:] in ("'", "2") else (t, "")
    if base not in SUBS: return [t]
    seq = SUBS[base].split()
    return seq if not suf else [inv(m) for m in seq] if suf == "'" else [dbl(m) + "'" for m in seq] if suf == "2'" else [dbl(m) for m in seq]
import cols

def chk(rs, where):
    bad = [r for r in rs if r not in CATALOG]; assert not bad, f"regra desconhecida em {where}: {bad}"
    assert len(rs) == len(set(rs)), f"regra repetida em {where}"
    return list(rs)

stages_of = list(SETS[REF_SET]["etapas"])
ref_ids = {st: [norm_id(i) for i, _ in read_source(stage_cfg(REF_SET, st)[0]["fonte"])] for st in stages_of}
assert sum(1 for m in SETS.values() if m["padrao"]) == 1
out = {"rules": chk(CFG.get("rules", []), "raiz")}
for k in ("esquema", "cores", "textos", "implicacoes", "gatilhos"):
    if k in CFG: out[k] = CFG[k]
out["centrais"] = CFG["notacao"]["centrais"]
for sid in sorted(SETS, key=lambda k: SETS[k]["ordem"]):
    m = SETS[sid]; algs = {}
    for st in m["etapas"]:
        extras = []
        cases = build_stage(sid, st, None if sid == REF_SET or st not in ref_ids else ref_ids[st], extras)   # a stage the reference set lacks keeps its own cases
        for c in cases + extras:
            c["g"] = [[k, [u for t in g for u in write(t)], n] for k, g, n in c["g"]]
            c["g"] = [list(r) for r in cols.columnize([(k, g, n) for k, g, n in c["g"]])]
        algs[st] = {"rules": chk(m["etapas"][st].get("rules", []), f"{sid}.{st}"), "objetivo": m["etapas"][st].get("objetivo"), "casos": cases}
        if extras: algs[st]["compostos"] = extras
        gp = stage_cfg(sid, st)[0].get("grupos_principais", []) if "mesmo-que" not in m["etapas"][st].get("fonte", {}) else []
        if any("objetivo" in gr for gr in gp):                          # olhares: the objective of each look (main group), in order; the last one finishes the stage
            assert all("objetivo" in gr for gr in gp[:-1]) and "objetivo" not in gp[-1], f"{sid}.{st}: todo olhar, menos o último, precisa de objetivo"
            algs[st]["olhares"] = [gr.get("objetivo", m["etapas"][st]["objetivo"]) for gr in gp]
    out[sid] = {"nome": m["nome"], "abrev": m.get("abrev", m["nome"]), "ordem": m["ordem"], "padrao": m["padrao"], "parcial": m.get("parcial", False), "origem": m["origem"],
                "rules": chk(m.get("rules", []), sid), "intuitivas": m.get("intuitivas", []), "algs": algs}
# the same case has the same name in every method: a case whose picture is the one of a case of the default method's
# same stage takes that case's title (the picture says it is the same case; a picture that repeats in a stage is left alone)
def pic_key(d): return json.dumps(sorted(json.dumps(x) for x in d)) if isinstance(d, list) else json.dumps(d, sort_keys=True)
CANON = next(k for k, v in out.items() if isinstance(v, dict) and v.get("padrao"))
for sid, m in out.items():
    if sid == CANON or not (isinstance(m, dict) and "algs" in m): continue
    for st, e in m["algs"].items():
        if st not in out[CANON]["algs"]: continue
        def uniq(cs):
            n = {}
            for c in cs: n[pic_key(c["d"])] = n.get(pic_key(c["d"]), 0) + 1
            return n
        mine, canon = uniq(e["casos"]), uniq(out[CANON]["algs"][st]["casos"])
        names = {pic_key(c["d"]): c["t"] for c in out[CANON]["algs"][st]["casos"]}
        for c in e["casos"]:
            k = pic_key(c["d"])
            if mine[k] == 1 and canon.get(k) == 1: c["t"] = names[k]
json.dump(out, open("data.json", "w"), ensure_ascii=False, separators=(",", ":"))
print({k: [v["nome"], {s: len(x["casos"]) for s, x in v["algs"].items()}] for k, v in out.items() if isinstance(v, dict) and "algs" in v})
