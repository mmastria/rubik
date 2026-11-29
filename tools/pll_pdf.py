import itertools, re, textwrap
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Polygon
from matplotlib.backends.backend_pdf import PdfPages

X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)
FACES = {(0, 1, 0): 'Y', (0, -1, 0): 'W', (0, 0, 1): 'R',
         (0, 0, -1): 'O', (1, 0, 0): 'G', (-1, 0, 0): 'B'}
COL = {'Y': '#FFD500', 'W': '#F2F2F2', 'R': '#D32F2F',
       'O': '#FF8F1F', 'G': '#2E9E4F', 'B': '#1565C0'}
FACE_TURN = {'R': (X, -90), 'L': ((-1, 0, 0), -90), 'U': (Y, -90),
             'D': ((0, -1, 0), -90), 'F': (Z, -90), 'B': ((0, 0, -1), -90)}


def rot(axis, deg):
    a = np.array(axis, float)
    a /= np.linalg.norm(a)
    t = np.radians(deg)
    K = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    R = np.eye(3) + np.sin(t) * K + (1 - np.cos(t)) * K @ K
    return np.round(R).astype(int)


def solved():
    pos, nor, col = [], [], []
    for n, c in FACES.items():
        nv = np.array(n)
        for a in itertools.product([-1, 0, 1], repeat=3):
            p = np.array(a)
            if p @ nv == 1:
                pos.append(p); nor.append(nv); col.append(c)
    return np.array(pos), np.array(nor), np.array(col)


def spec(L):
    if L in FACE_TURN:
        n, d = FACE_TURN[L]
        nv = np.array(n)
        return n, d, (lambda p, nv=nv: p @ nv == 1)
    if L in 'rludfb':
        n, d = FACE_TURN[L.upper()]
        nv = np.array(n)
        return n, d, (lambda p, nv=nv: p @ nv >= 0)
    if L == 'M':
        return X, 90, (lambda p: p[:, 0] == 0)
    if L == 'E':
        return Y, 90, (lambda p: p[:, 1] == 0)
    if L == 'S':
        return Z, -90, (lambda p: p[:, 2] == 0)
    if L == 'x':
        return X, -90, (lambda p: np.ones(len(p), bool))
    if L == 'y':
        return Y, -90, (lambda p: np.ones(len(p), bool))
    if L == 'z':
        return Z, -90, (lambda p: np.ones(len(p), bool))
    raise ValueError(L)


def do(state, tok):
    m = re.fullmatch(r"([RLUDFBrludfbMESxyz])(2|')?", tok)
    if not m:
        raise ValueError(tok)
    L, suf = m.group(1), m.group(2)
    turns = {None: 1, '2': 2, "'": 3}[suf]
    axis, deg, cond = spec(L)
    R = rot(axis, deg)
    pos, nor, col = state
    pos = pos.copy(); nor = nor.copy()
    for _ in range(turns):
        mk = cond(pos)
        pos[mk] = pos[mk] @ R.T
        nor[mk] = nor[mk] @ R.T
    return pos, nor, col


def run(state, alg):
    for tok in alg.split():
        state = do(state, tok)
    return state


def inverse(alg):
    out = []
    for tok in reversed(alg.split()):
        if tok.endswith('2'):
            out.append(tok)
        elif tok.endswith("'"):
            out.append(tok[:-1])
        else:
            out.append(tok + "'")
    return ' '.join(out)


def rotations24():
    gens = [rot(X, -90), rot(Y, -90), rot(Z, -90)]
    I = np.eye(3, dtype=int)
    seen = {tuple(I.ravel())}
    mats = [I]
    frontier = [I]
    while frontier:
        new = []
        for M in frontier:
            for g in gens:
                N = g @ M
                k = tuple(N.ravel())
                if k not in seen:
                    seen.add(k); mats.append(N); new.append(N)
        frontier = new
    return mats


MATS = rotations24()


def normalize(state):
    pos, nor, col = state
    yi = np.where((col == 'Y') & np.all(pos == nor, axis=1))[0][0]
    ri = np.where((col == 'R') & np.all(pos == nor, axis=1))[0][0]
    yn, rn = nor[yi], nor[ri]
    for M in MATS:
        if np.array_equal(M @ yn, np.array(Y)) and np.array_equal(M @ rn, np.array(Z)):
            return pos @ M.T, nor @ M.T, col
    raise RuntimeError("no normalizing rotation")


def draw(ax, state):
    pos, nor, col = state
    s30 = np.cos(np.radians(30)); h30 = np.sin(np.radians(30))
    def proj(p):
        x, y, z = p
        return ((x - z) * s30, (x + z) * h30 + y)
    for p, n, c in zip(pos, nor, col):
        if tuple(n) not in [(1, 0, 0), (0, 1, 0), (0, 0, 1)]:
            continue
        axes = [np.eye(3)[i] for i in range(3) if n[i] == 0]
        center = p + 0.5 * n
        a, b = axes
        g = 0.42
        corners = [center + g * (sa * a + sb * b) for sa, sb in [(-1, -1), (1, -1), (1, 1), (-1, 1)]]
        poly = [proj(q) for q in corners]
        ax.add_patch(Polygon(poly, closed=True, facecolor=COL[c], edgecolor='#111111', linewidth=1.6))
    ax.set_xlim(-1.9, 1.9)
    ax.set_ylim(-2.3, 2.4)
    ax.set_aspect('equal')
    ax.axis('off')


CASES = [
    ("Aa", "x R' U R' D2 R U' R' D2 R2"),
    ("Ab", "x R2 D2 R U R' D2 R U' R"),
    ("E", "x' R U' R' D R U R' D' R U R' D R U' R' D' x"),
    ("F", "R' U' F' R U R' U' R' F R2 U' R' U' R U R' U R"),
    ("Ga", "R2 u R' U R' U' R u' R2 y' R' U R"),
    ("Gb", "R' U' R y R2 u' R U R U' R u R2"),
    ("Gc", "R2 u' R U' R U R' u R2 y R U' R'"),
    ("Gd", "R U R' y' R2 u R' U R U' R u' R2"),
    ("H", "M2 U M2 U2 M2 U M2"),
    ("Ja", "x R2 F R F' R U2 r' U r U2 x'"),
    ("Jb", "R U R' F' R U R' U' R' F R2 U' R'"),
    ("Na", "R U R' U R U R' F' R U R' U' R' F R2 U' R' U"),
    ("Nb", "R' U R' U' R' F' R2 U' R' U R' F R F"),
    ("Ra", "R U' R' U' R U R D R' U' R D' R' U2 R'"),
    ("Rb", "R' U2 R U2 R' F R U R' U' R' F' R2 U'"),
    ("T", "R U R' U' R' F R2 U' R' U' R U R' F'"),
    ("Ua", "M2 U M U2 M' U M2"),
    ("Ub", "M2 U' M U2 M' U' M2"),
    ("V", "R' U R' U' y R' F' R2 U' R' U R' F R F"),
    ("Y", "F R U' R' U' R U R' F' R U R' U' R' F R' F'"),
    ("Z", "M' U M2 U M2 U M' U2 M2"),
]


def check(alg):
    st = normalize(run(solved(), alg))
    pos, nor, col = st
    bottom_ok = all(c == FACES[tuple(n)] for p, n, c in zip(pos, nor, col) if p[1] <= 0)
    top_ok = all(c == 'Y' for p, n, c in zip(pos, nor, col) if tuple(n) == (0, 1, 0))
    return bottom_ok and top_ok


if __name__ == "__main__":
    import sys
    bad = []
    for name, alg in CASES:
        ok = check(alg)
        if not ok:
            bad.append(name)
    print("PLL check failures:", bad)

    out = sys.argv[1]
    per_page = 9
    with PdfPages(out) as pdf:
        for start in range(0, len(CASES), per_page):
            chunk = CASES[start:start + per_page]
            fig, axes = plt.subplots(3, 3, figsize=(8.27, 11.69))
            for ax in axes.ravel():
                ax.axis('off')
            for ax, (name, alg) in zip(axes.ravel(), chunk):
                case_state = normalize(run(solved(), inverse(alg)))
                draw(ax, case_state)
                ax.set_title(name, fontsize=12, fontweight='bold')
                wrapped = "\n".join(textwrap.wrap(alg, 26))
                ax.text(0.5, -0.02, wrapped, transform=ax.transAxes, ha='center', va='top',
                        fontsize=8, family='monospace')
            fig.subplots_adjust(left=0.03, right=0.97, top=0.95, bottom=0.03, hspace=0.35, wspace=0.1)
            pdf.savefig(fig)
            plt.close(fig)
    print("wrote", out)
