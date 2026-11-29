import sys, textwrap
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Rectangle, FancyArrowPatch
from matplotlib.backends.backend_pdf import PdfPages
import pll_pdf as P
from pll_2d import CASES

COL = P.COL
BLACK = '#000000'

def find(pos, nor, col, p, n):
    m = np.all(pos == np.array(p), axis=1) & np.all(nor == np.array(n), axis=1)
    return col[m][0]

def draw_pll(ax, st):
    pos, nor, col = st
    f = lambda p, n: find(pos, nor, col, p, n)
    up = []
    for x in (-1, 0, 1):
        for z in (-1, 0, 1):
            k = f((x, 1, z), (0, 1, 0))
            up.append((x+1, z+1, BLACK if (x, z) != (0, 0) else k))   # PLL: cores que não importam em preto
    strips = []
    for x in (-1, 0, 1):
        strips.append((x+1, -1, f((x, 1, -1), (0, 0, -1))))
        strips.append((x+1, 3, f((x, 1, 1), (0, 0, 1))))
    for z in (-1, 0, 1):
        strips.append((-1, z+1, f((-1, 1, z), (-1, 0, 0))))
        strips.append((3, z+1, f((1, 1, z), (1, 0, 0))))
    g = 0.08
    for c, r, k in up + strips:
        ax.add_patch(Rectangle((c+g/2, r+g/2), 1-g, 1-g, facecolor=COL.get(k, k) if k in COL else k,
                               edgecolor='#000000', linewidth=2.2))
    lw = 10
    ax.plot([0, 3], [-1, -1], color=COL['O'], linewidth=lw, solid_capstyle='butt')
    ax.plot([0, 3], [4, 4], color=COL['R'], linewidth=lw, solid_capstyle='butt')
    ax.plot([-1, -1], [0, 3], color=COL['B'], linewidth=lw, solid_capstyle='butt')
    ax.plot([4, 4], [0, 3], color=COL['G'], linewidth=lw, solid_capstyle='butt')
    ax.set_xlim(-1.4, 4.4); ax.set_ylim(4.4, -1.4)
    ax.set_aspect('equal'); ax.axis('off')

# ---- full cross net for the legend page ----
FACE_ORIGIN = {'U': (1, 0), 'L': (0, 1), 'F': (1, 1), 'R': (2, 1), 'B': (3, 1), 'D': (1, 2)}

def cell_of(p, n):
    x, y, z = p
    if n == (0, 1, 0):  return 'U', x+1, z+1
    if n == (0, -1, 0): return 'D', x+1, 1-z
    if n == (0, 0, 1):  return 'F', x+1, 1-y
    if n == (0, 0, -1): return 'B', 1-x, 1-y
    if n == (1, 0, 0):  return 'R', 1-z, 1-y
    if n == (-1, 0, 0): return 'L', z+1, 1-y

def draw_net(ax, st, arrow_face=None, arrow_dir=1, double=False):
    pos, nor, col = st
    for p, n, c in zip(pos, nor, col):
        face, cc, rr = cell_of(p, tuple(n))
        fc, fr = FACE_ORIGIN[face]
        ax.add_patch(Rectangle((fc*3+cc+0.05, fr*3+rr+0.05), 0.9, 0.9, facecolor=COL[c],
                               edgecolor='#000000', linewidth=1.2))
    if arrow_face:
        fc, fr = FACE_ORIGIN[arrow_face]
        cx, cy = fc*3+1.5, fr*3+1.5
        a = (cx - 0.95*arrow_dir, cy - 0.15)
        b = (cx + 0.95*arrow_dir, cy - 0.15)
        style = '<|-|>' if double else '-|>'
        ax.add_patch(FancyArrowPatch(a, b, connectionstyle='arc3,rad=-0.9', arrowstyle=style,
                                     mutation_scale=28, linewidth=4, color='#000000', zorder=5))
    ax.set_xlim(-0.2, 12.2); ax.set_ylim(9.2, -0.2)
    ax.set_aspect('equal'); ax.axis('off')

LEGEND = [
 ("R", "R", None), ("L", "L", None), ("U", "U", None), ("D", "D", None),
 ("F", "F", None), ("B", "B", None), ("R'", "R", -1), ("R2", "R", 'double'),
 ("M", "M", None), ("E", "E", None), ("S", "S", None), ("x", "x", None),
 ("y", "y", None), ("z", "z", None), ("r", "r", None), ("u", "u", None),
]
ARROW_FACE = {'R': 'R', 'L': 'L', 'U': 'U', 'D': 'D', 'F': 'F', 'B': 'B', 'M': 'L', 'E': 'D',
              'S': 'F', 'x': 'R', 'y': 'U', 'z': 'F', 'r': 'R', 'u': 'U'}

def legend_state(sym):
    base = sym.rstrip("'2")
    tok = sym.replace("R'", "R'").replace("R2", "R2")
    return P.run(P.solved(), tok)

def build(out):
    assert all(P.check(a) for _, a in CASES)
    with PdfPages(out) as pdf:
        for s in range(0, len(CASES), 4):
            chunk = CASES[s:s+4]
            fig, axes = plt.subplots(2, 2, figsize=(8.27, 11.69))
            for ax in axes.ravel(): ax.axis('off')
            for ax, (n, a) in zip(axes.ravel(), chunk):
                st = P.normalize(P.run(P.solved(), P.inverse(a)))
                draw_pll(ax, st)
                ax.set_title(n, fontsize=24, fontweight='bold')
                ax.text(0.5, 0.0, "\n".join(textwrap.wrap(a.replace("2'", "2"), 26)),
                        transform=ax.transAxes, ha='center', va='top', fontsize=16, family='monospace')
            fig.subplots_adjust(left=0.03, right=0.97, top=0.96, bottom=0.03, hspace=0.25, wspace=0.05)
            pdf.savefig(fig); plt.close(fig)
        # legend page
        fig, axes = plt.subplots(4, 4, figsize=(8.27, 11.69))
        for ax, (label, base, mod) in zip(axes.ravel(), LEGEND):
            if mod is None:
                tok = base
            elif mod == -1:
                tok = base + "'"
            else:
                tok = base + "2"
            st = P.run(P.solved(), tok)
            prime = (mod == -1)
            face = ARROW_FACE[base]
            draw_net(ax, st, arrow_face=face, arrow_dir=(-1 if prime else 1), double=(mod == 'double'))
            ax.set_title(label, fontsize=24, fontweight='bold')
        fig.subplots_adjust(left=0.01, right=0.99, top=0.95, bottom=0.01, hspace=0.3, wspace=0.05)
        pdf.savefig(fig); plt.close(fig)

if __name__ == "__main__":
    build(sys.argv[1]); print("ok")
