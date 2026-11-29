import re

ROT = ("y", "y2", "y'", "x", "x'", "x2", "z", "z'", "z2", "y2'", "x2'", "z2'")
PATTERNS = [
    "F R U R' U' F'", "F U R U' R' F'", "F' L' U' L U F", "f R U R' U' f'", "f' L' U' L U f",
    "R U R' U'", "R' U' R U", "R U' R' U", "R' U R U'", "U R U' R'", "U' R' U R",
    "R' F R F'", "F R' F' R", "L' U' L U", "L U L' U'", "R U2 R' U'", "U R U2 R'",
    "R U R'", "R' U' R", "R U' R'", "R' U R", "L' U' L", "L U L'", "L' U L", "L U' L'",
    "F' U' F", "F U F'", "F' U F", "F U' F'", "R U2 R'", "R' U2 R", "F' U2 F", "F U2 F'",
]
PATTERNS = [p.split() for p in sorted(PATTERNS, key=lambda p: -len(p.split()))]

def norm_tok(t):
    t = t.replace("’", "'")
    return t                                  # X2' is kept: the half turn counter-clockwise (the same cube, the other way round)
def n2(toks):                                  # for comparisons: the two half turns are the same move
    return [t.replace("2'", "2") for t in toks]

def parse_doc(raw):
    """-> list of (kind, [tokens]) ; kind in '(' '{' 'l'. Drops [AUF]."""
    raw = re.sub(r"\[[^\]]*\]", " ", raw)
    raw = raw.replace(")(", ") (")
    out, i = [], 0
    loose = []
    def flush():
        nonlocal loose
        if loose:
            out.append(('l', loose)); loose = []
    for m in re.finditer(r"\(([^)]*)\)|\{([^}]*)\}|(\S+)", raw):
        if m.group(1) is not None:
            flush(); out.append(('(', [norm_tok(t) for t in m.group(1).split()]))
        elif m.group(2) is not None:
            flush(); out.append(('{', [norm_tok(t) for t in m.group(2).split()]))
        else:
            loose.append(norm_tok(m.group(3)))
    flush()
    return out

def flat(groups):
    return [t for _, g in groups for t in g]

def strip_rot_groups(groups):
    """remove leading/trailing rotation tokens from groups"""
    gs = [(k, list(g)) for k, g in groups]
    changed = True
    while gs and changed:
        changed = False
        if gs and gs[0][1] and gs[0][1][0] in ROT:
            gs[0][1].pop(0); changed = True
            if not gs[0][1]: gs.pop(0)
    changed = True
    while gs and changed:
        changed = False
        if gs and gs[-1][1] and gs[-1][1][-1] in ROT:
            gs[-1][1].pop(); changed = True
            if not gs[-1][1]: gs.pop()
    return gs

def autogroup(tokens):
    out, loose, i = [], [], 0
    while i < len(tokens):
        for p in PATTERNS:
            if n2(tokens[i:i+len(p)]) == p:
                if loose: out.append(('l', loose)); loose = []
                out.append(('(', p)); i += len(p); break
        else:
            loose.append(tokens[i]); i += 1
    if loose: out.append(('l', loose))
    return out

def group_for(my_tokens, doc_raws):
    """use doc grouping if a doc alg equals mine (modulo rotations), else autogroup"""
    my = list(my_tokens)
    for raw in doc_raws:
        g = parse_doc(raw)
        if any(k != 'l' for k, _ in g) and n2(flat(g)) == n2(my):
            return g
    my_core = strip_rot_groups([('l', my)])
    my_core_t = flat(my_core)
    lead = []
    j = 0
    while j < len(my) and my[j] in ROT: lead.append(my[j]); j += 1
    trail = []
    k = len(my)
    while k > j and my[k-1] in ROT: trail.insert(0, my[k-1]); k -= 1
    for raw in doc_raws:
        pd = parse_doc(raw)
        if not any(k != 'l' for k, _ in pd):
            continue
        core = strip_rot_groups(pd)
        if n2(flat(core)) == n2(my_core_t):
            res = []
            if lead: res.append(('l', lead))
            res += core
            if trail: res.append(('l', trail))
            return res
    return autogroup(my)

def fmt_cell(tok):
    return tok.ljust(2) + " "          # letter + modifier slot + separator

def fmt_row(toks):
    """cells of fixed width; the last cell has no trailing separator"""
    return "".join(fmt_cell(t) for t in toks[:-1]) + toks[-1].ljust(2)

def to_lines(groups):
    merged = []
    for k, g in groups:
        if k in '({' and merged and merged[-1][0] == k and merged[-1][1] == g:
            merged[-1][2] += 1
        else:
            merged.append([k, list(g), 1])
    lines = []
    for k, g, cnt in merged:
        if k in '({':
            close = ')' if k == '(' else '}'
            mult = f" {cnt}x" if cnt > 1 else ""
            lines.append(k + fmt_row(g).rstrip() + close + mult)
        else:
            for i in range(0, len(g), 5):
                lines.append(" " + fmt_row(g[i:i+5]).rstrip())
    return lines
