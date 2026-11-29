import re, numpy as np
import pll_pdf as P
import pll_lib as L

def clean(a):
    a = a.replace("’", "'").replace("(", "").replace(")", "").replace("{", "").replace("}", "")
    a = a.replace("2'", "2")
    return " ".join(a.split())

OLL = []
for line in open('fontes/cfopstd_oll.txt'):
    n, a = line.strip().split("|", 1)
    OLL.append((int(n), clean(a)))

def f2l_ok(alg):
    st = P.normalize(P.run(P.solved(), alg))
    pos, nor, col = st
    return all(c == P.FACES[tuple(n)] for p, n, c in zip(pos, nor, col) if p[1] <= 0)

def yellow_set(st):
    pos, nor, col = st
    out = set()
    for p, n, c in zip(pos, nor, col):
        if p[1] == 1 and c == 'Y':
            out.add((tuple(int(v) for v in p), tuple(int(v) for v in n)))
    return out

def canon(ys):
    best = None
    R = P.rot((0, 1, 0), -90)
    cur = ys
    for _ in range(4):
        key = tuple(sorted(cur))
        best = key if best is None or key < best else best
        cur = {(tuple(int(v) for v in (np.array(p) @ R.T)), tuple(int(v) for v in (np.array(n) @ R.T))) for p, n in cur}
    return best

if __name__ == "__main__":
    bad = [n for n, a in OLL if not f2l_ok(a)]
    print("F2L not preserved:", bad)
    classes = {}
    for n, a in OLL:
        case_c, fixed = L.tracked(a)
        k = canon(yellow_set(case_c))
        classes.setdefault(k, []).append(n)
        # top face all yellow after alg? sanity: oriented count
    print("distinct classes:", len(classes))
    print("duplicates:", [v for v in classes.values() if len(v) > 1])
