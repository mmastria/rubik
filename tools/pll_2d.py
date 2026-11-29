import textwrap
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Rectangle
from matplotlib.backends.backend_pdf import PdfPages
import pll_pdf as P

CASES = [("Aa","x R' U R' D2 R U' R' D2 R2 x'"),("Ab","x R2 D2 R U R' D2 R U' R"),
 ("E","x' R U' R' D R U R' D' R U R' D R U' R' D' x"),("F","R' U' F' R U R' U' R' F R2 U' R' U' R U R' U R"),
 ("Ga","R2 u R' U R' U' R u' R2 y' R' U R"),("Gb","F' U' F R2 u R' U R U' R u' R2"),
 ("Gc","R2 U' R U' R U R' U R2 D' U R U' R' D U'"),("Gd","R U R' y' R2 u' R U' R' U R' u R2"),
 ("H","M2 U' M2 U2 M2 U' M2"),("Ja","R' U L' U2 R U' R' U2 R L U'"),
 ("Jb","R U R' F' R U R' U' R' F R2 U' R' U'"),("Na","R U R' U R U R' F' R U R' U' R' F R2 U' R' U2 R U' R'"),
 ("Nb","R' U R U' R' F' U' F R U R' F R' F' R U' R"),("Ra","R U' R' U' R U R D R' U' R D' R' U2 R' U'"),
 ("Rb","R' U2 R U2 R' F R U R' U' R' F' R2"),("T","R U R' U' R' F R2 U' R' U' R U R' F'"),
 ("Ua","R U' R U R U R U' R' U' R2"),("Ub","R2 U R U R' U' R' U' R' U R'"),
 ("V","R' U R' U' y R' F' R2 U' R' U R' F R F"),("Y","F R U' R' U' R U R' F' R U R' U' R' F R F'"),
 ("Z","M2 U' M2 U' M' U2 M2 U2 M' U2")]

def find(pos, nor, col, p, n):
    m = np.all(pos == np.array(p), axis=1) & np.all(nor == np.array(n), axis=1)
    return col[m][0]

def draw2d(ax, st):
    pos, nor, col = st
    f = lambda p, n: find(pos, nor, col, p, n)
    cells = []
    for x in (-1, 0, 1):
        for z in (-1, 0, 1):
            cells.append((x+1, z+1, f((x, 1, z), (0, 1, 0))))          # U
    for x in (-1, 0, 1):
        cells.append((x+1, -1, f((x, 1, -1), (0, 0, -1))))             # B strip
        cells.append((x+1, 3, f((x, 1, 1), (0, 0, 1))))                # F strip
    for z in (-1, 0, 1):
        cells.append((-1, z+1, f((-1, 1, z), (-1, 0, 0))))             # L strip
        cells.append((3, z+1, f((1, 1, z), (1, 0, 0))))                # R strip
    for c, r, k in cells:
        ax.add_patch(Rectangle((c+0.04, r+0.04), 0.92, 0.92, facecolor=P.COL[k], edgecolor='#111111', linewidth=1.2))
    lw = 10
    ax.plot([0, 3], [-1, -1], color=P.COL['O'], linewidth=lw, solid_capstyle='butt')   # Back
    ax.plot([0, 3], [4, 4], color=P.COL['R'], linewidth=lw, solid_capstyle='butt')     # Front
    ax.plot([-1, -1], [0, 3], color=P.COL['B'], linewidth=lw, solid_capstyle='butt')   # Left
    ax.plot([4, 4], [0, 3], color=P.COL['G'], linewidth=lw, solid_capstyle='butt')     # Right
    ax.set_xlim(-1.4, 4.4); ax.set_ylim(4.4, -1.4)
    ax.set_aspect('equal'); ax.axis('off')

def build(out):
    with PdfPages(out) as pdf:
        for s in range(0, len(CASES), 4):
            chunk = CASES[s:s+4]
            fig, axes = plt.subplots(2, 2, figsize=(8.27, 11.69))
            for ax in axes.ravel(): ax.axis('off')
            for ax, (n, a) in zip(axes.ravel(), chunk):
                st = P.normalize(P.run(P.solved(), P.inverse(a)))
                draw2d(ax, st)
                ax.set_title(n, fontsize=24, fontweight='bold')
                ax.text(0.5, 0.0, "\n".join(textwrap.wrap(a, 26)), transform=ax.transAxes,
                        ha='center', va='top', fontsize=16, family='monospace')
            fig.subplots_adjust(left=0.03, right=0.97, top=0.96, bottom=0.03, hspace=0.25, wspace=0.05)
            pdf.savefig(fig); plt.close(fig)

if __name__ == "__main__":
    import sys
    assert all(P.check(a) for _, a in CASES)
    build(sys.argv[1]); print("ok")
