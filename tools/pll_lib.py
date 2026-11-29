G = 0.208
import sys, textwrap
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Rectangle
from matplotlib.backends.backend_pdf import PdfPages
import pll_pdf as P
P.COL['W'] = '#FFFFFF'
import pll_final as F
from pll_2d import CASES

def tracked(alg):
    """returns (case_state_normalized_colors, set of fixed (pos,nor) keys)"""
    s0 = P.solved()
    ids = (s0[0].copy(), s0[1].copy(), np.array([str(i) for i in range(54)]))
    def both(a):
        c = P.run(s0, a); i = P.run(ids, a)
        pos, nor, col = c
        yi = np.where((col == 'Y') & np.all(pos == nor, axis=1))[0][0]
        ri = np.where((col == 'R') & np.all(pos == nor, axis=1))[0][0]
        for M in P.MATS:
            if np.array_equal(M @ nor[yi], [0, 1, 0]) and np.array_equal(M @ nor[ri], [0, 0, 1]):
                return (c[0] @ M.T, c[1] @ M.T, c[2]), (i[0] @ M.T, i[1] @ M.T, i[2])
    _, fwd_i = both(alg)
    home_col = {(tuple(p), tuple(n)): c for p, n, c in zip(*s0)}
    home_id = {(tuple(p), tuple(n)): idv for p, n, idv in zip(*ids)}
    id_home = {v: k for k, v in home_id.items()}
    fixed = set()
    cp, cn, cc = [], [], []
    for p, n, idv in zip(*fwd_i):
        final = (tuple(p), tuple(n))
        q = id_home[idv]
        cp.append(np.array(q[0])); cn.append(np.array(q[1])); cc.append(home_col[final])
        if q == final:
            fixed.add(q)
    case_c = (np.array(cp), np.array(cn), np.array(cc))
    return case_c, fixed

def draw(ax, st, fixed):
    pos, nor, col = st
    f = lambda p, n: F.find(pos, nor, col, p, n)
    cells = []
    for x in (-1, 0, 1):
        for z in (-1, 0, 1):
            cells.append((x+1, z+1, f((x, 1, z), (0, 1, 0))))
    side = []
    for x in (-1, 0, 1):
        side.append((x+1, -1-G, (x, 1, -1), (0, 0, -1)))
        side.append((x+1, 3+G, (x, 1, 1), (0, 0, 1)))
    for z in (-1, 0, 1):
        side.append((-1-G, z+1, (-1, 1, z), (-1, 0, 0)))
        side.append((3+G, z+1, (1, 1, z), (1, 0, 0)))
    def box(c, r, color):
        ax.add_patch(Rectangle((c, r), 1, 1, facecolor=color, edgecolor='none', zorder=3))
        ax.add_patch(Rectangle((c, r), 1, 1, facecolor='none', edgecolor='#000000', linewidth=4.5, zorder=4, joinstyle='miter'))
    for c, r, k in cells:
        box(c, r, P.COL[k])
    for c, r, p, n in side:
        k = (p, n)
        box(c, r, '#404040' if k in fixed else P.COL[f(p, n)])
    lw, off = 10, 0.3
    ax.plot([0, 3], [-1-G-off, -1-G-off], color=P.COL['O'], linewidth=lw, solid_capstyle='butt')
    ax.plot([0, 3], [4+G+off, 4+G+off], color=P.COL['R'], linewidth=lw, solid_capstyle='butt')
    ax.plot([-1-G-off, -1-G-off], [0, 3], color=P.COL['B'], linewidth=lw, solid_capstyle='butt')
    ax.plot([4+G+off, 4+G+off], [0, 3], color=P.COL['G'], linewidth=lw, solid_capstyle='butt')
    ax.set_xlim(-2.0, 5.0); ax.set_ylim(5.0, -2.0)
    ax.set_aspect('equal'); ax.axis('off')


import math
from matplotlib.patches import Rectangle as Rect
FC = {'R': 'G', 'L': 'B', 'U': 'Y', 'D': 'W', 'F': 'R', 'B': 'O'}
# neighbours (top, bottom, left, right) seen when looking at the face from outside
NB = {'R': ('U', 'D', 'F', 'B'), 'L': ('U', 'D', 'B', 'F'), 'U': ('B', 'F', 'L', 'R'),
      'D': ('F', 'B', 'L', 'R'), 'F': ('U', 'D', 'L', 'R'), 'B': ('U', 'D', 'R', 'L')}
# (title, face, direction(+1 cw,-1 ccw), double, layers(1/2/'mid'/'all'), label)
LEG = [("R","R",1,False,1,""),("L","L",1,False,1,""),("U","U",1,False,1,""),("D","D",1,False,1,""),
       ("F","F",1,False,1,""),("B","B",1,False,1,""),("R'","R",-1,False,1,""),
       ("Rw","R",1,False,2,"2 camadas"),("Uw","U",1,False,2,"2 camadas"),
       ("x","R",1,False,'all',"cubo inteiro"),
       ("y","U",1,False,'all',"cubo inteiro"),("z","F",1,False,'all',"cubo inteiro")]

def legend_cell(ax, face, d, double, layers):
    col = P.COL[FC[face]]
    alpha = 1.0
    for i in range(3):
        for j in range(3):
            ax.add_patch(Rect((i+0.05, j+0.05), 0.9, 0.9, facecolor=col, edgecolor='#000', linewidth=2, alpha=alpha))
    t, bt, l, r = [P.COL[FC[k]] for k in NB[face]]
    off, w = 0.18, 0.28
    def bars(depth, first=0):
        for k in range(first, depth):
            o = off + k*(w+0.06)
            for (xy, wd, ht, c) in [((0, -o-w), 3, w, t), ((0, 3+o), 3, w, bt),
                                    ((-o-w, 0), w, 3, l), ((3+o, 0), w, 3, r)]:
                ax.add_patch(Rect(xy, wd, ht, facecolor=c, edgecolor='#000', linewidth=1.2))
    if layers == 'mid': bars(2, first=1)            # a central slice: only the bar of the inner layer
    else: bars(2 if layers == 2 else 1)
    cx = cy = 1.5; R = 1.0
    ac = P.COL['B'] if face in ('U', 'D', 'B') else P.COL['Y']
    a0, a1 = -50.0, 250.0           # open circle, gap near top-left; angle grows clockwise (y down)
    def pt(th): return (cx + R*math.cos(math.radians(th)), cy + R*math.sin(math.radians(th)))
    ths = np.linspace(a0, a1, 80)
    xs = [pt(t_)[0] for t_ in ths]; ys = [pt(t_)[1] for t_ in ths]
    ax.plot(xs, ys, color=ac, linewidth=6, solid_capstyle='butt', zorder=6)
    from matplotlib.patches import Polygon as Poly
    def head(th, sgn):
        # triangle at angle th pointing along the direction of travel (sgn=+1: increasing angle)
        tx, ty = -math.sin(math.radians(th))*sgn, math.cos(math.radians(th))*sgn
        nx, ny = math.cos(math.radians(th)), math.sin(math.radians(th))
        px, py = pt(th)
        tip = (px + tx*0.4, py + ty*0.4)
        b1 = (px - tx*0.05 + nx*0.3, py - ty*0.05 + ny*0.3)
        b2 = (px - tx*0.05 - nx*0.3, py - ty*0.05 - ny*0.3)
        ax.add_patch(Poly([tip, b1, b2], closed=True, facecolor=ac, edgecolor=ac, zorder=8))
    if d == 1 or double:
        head(a1, +1)
    if d == -1 or double:
        head(a0, -1)
    ax.set_xlim(-1.3, 4.3); ax.set_ylim(4.3, -1.3)
    ax.set_aspect('equal'); ax.axis('off')

def legend_page(pdf):
    fig, axes = plt.subplots(4, 4, figsize=(8.27, 11.69))
    for ax in axes.ravel(): ax.axis('off')
    for ax, (title, face, d, dbl, layers, label) in zip(axes.ravel(), LEG):
        legend_cell(ax, face, d, dbl, layers)
        ax.set_title(title, fontsize=22, fontweight='bold')
        if label:
            ax.text(0.5, 0.0, label, transform=ax.transAxes, ha='center', va='top', fontsize=16)
    fig.subplots_adjust(left=0.02, right=0.98, top=0.95, bottom=0.03, hspace=0.45, wspace=0.08)
    pdf.savefig(fig); plt.close(fig)

def build(out):
    assert all(P.check(a) for _, a in CASES)
    with PdfPages(out) as pdf:
        for s in range(0, len(CASES), 4):
            fig, axes = plt.subplots(2, 2, figsize=(8.27, 11.69))
            for ax in axes.ravel(): ax.axis('off')
            for ax, (n, a) in zip(axes.ravel(), CASES[s:s+4]):
                st, fixed = tracked(a)
                draw(ax, st, fixed)
                ax.set_title(n, fontsize=24, fontweight='bold')
                ax.text(0.5, 0.0, "\n".join(textwrap.wrap(a, 26)), transform=ax.transAxes,
                        ha='center', va='top', fontsize=16, family='monospace')
            fig.subplots_adjust(left=0.03, right=0.97, top=0.96, bottom=0.03, hspace=0.25, wspace=0.05)
            pdf.savefig(fig); plt.close(fig)
        legend_page(pdf)

