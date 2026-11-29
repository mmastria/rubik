G = 0.208
import sys, textwrap
import numpy as np
import matplotlib.pyplot as plt
from matplotlib.patches import Rectangle
from matplotlib.backends.backend_pdf import PdfPages
import pll_pdf as P
import pll_lib as L
from oll_check import OLL, f2l_ok

BLACK = '#404040'

def draw_oll(ax, st):
    pos, nor, col = st
    f = lambda p, n: L.F.find(pos, nor, col, p, n) if False else None
    def find(p, n):
        m = np.all(pos == np.array(p), axis=1) & np.all(nor == np.array(n), axis=1)
        return col[m][0]
    def color(c): return P.COL['Y'] if c == 'Y' else BLACK
    def box(c, r, fc):
        ax.add_patch(Rectangle((c, r), 1, 1, facecolor=fc, edgecolor='none', zorder=3))
        ax.add_patch(Rectangle((c, r), 1, 1, facecolor='none', edgecolor='#000000', linewidth=4.5, zorder=4, joinstyle='miter'))
    for x in (-1, 0, 1):
        for z in (-1, 0, 1):
            box(x+1, z+1, color(find((x, 1, z), (0, 1, 0))))
    for x in (-1, 0, 1):
        box(x+1, -1-G, color(find((x, 1, -1), (0, 0, -1))))
        box(x+1, 3+G, color(find((x, 1, 1), (0, 0, 1))))
    for z in (-1, 0, 1):
        box(-1-G, z+1, color(find((-1, 1, z), (-1, 0, 0))))
        box(3+G, z+1, color(find((1, 1, z), (1, 0, 0))))
    lw, off = 10, 0.3
    ax.plot([0, 3], [-1-G-off]*2, color=P.COL['O'], linewidth=lw, solid_capstyle='butt')
    ax.plot([0, 3], [4+G+off]*2, color=P.COL['R'], linewidth=lw, solid_capstyle='butt')
    ax.plot([-1-G-off]*2, [0, 3], color=P.COL['B'], linewidth=lw, solid_capstyle='butt')
    ax.plot([4+G+off]*2, [0, 3], color=P.COL['G'], linewidth=lw, solid_capstyle='butt')
    ax.set_xlim(-2.0, 5.0); ax.set_ylim(5.0, -2.0)
    ax.set_aspect('equal'); ax.axis('off')

def divider(pdf, title):
    fig = plt.figure(figsize=(8.27, 11.69))
    fig.text(0.5, 0.5, title, ha='center', va='center', fontsize=72, fontweight='bold')
    pdf.savefig(fig); plt.close(fig)

def case_pages(pdf, items, draw_fn, tracked_fn, label_fn):
    for s in range(0, len(items), 4):
        fig, axes = plt.subplots(2, 2, figsize=(8.27, 11.69))
        for ax in axes.ravel(): ax.axis('off')
        for ax, it in zip(axes.ravel(), items[s:s+4]):
            name, alg = it
            st = tracked_fn(alg)
            draw_fn(ax, st)
            ax.set_title(label_fn(name), fontsize=24, fontweight='bold')
            ax.text(0.5, 0.0, "\n".join(textwrap.wrap(alg, 28)), transform=ax.transAxes,
                    ha='center', va='top', fontsize=16, family='monospace')
        fig.subplots_adjust(left=0.03, right=0.97, top=0.96, bottom=0.03, hspace=0.3, wspace=0.05)
        pdf.savefig(fig); plt.close(fig)

LEG2 = L.LEG + [("Lw", "L", 1, False, 2, "2 camadas"), ("Fw", "F", 1, False, 2, "2 camadas"),
                ("Dw", "D", 1, False, 2, "2 camadas"),
                # central slices: M turns like L, E like D, S like F
                ("M", "L", 1, False, 'mid', "fatia central"), ("E", "D", 1, False, 'mid', "fatia central"), ("S", "F", 1, False, 'mid', "fatia central")]

def legend_page(pdf):
    fig, axes = plt.subplots(5, 4, figsize=(8.27, 11.69))
    for ax in axes.ravel(): ax.axis('off')
    for ax, (title, face, d, dbl, layers, label) in zip(axes.ravel(), LEG2):
        L.legend_cell(ax, face, d, dbl, layers)
        ax.set_title(title, fontsize=22, fontweight='bold')
        if label:
            ax.text(0.5, 0.0, label, transform=ax.transAxes, ha='center', va='top', fontsize=14)
    fig.subplots_adjust(left=0.02, right=0.98, top=0.96, bottom=0.02, hspace=0.5, wspace=0.08)
    pdf.savefig(fig); plt.close(fig)

if __name__ == "__main__":
    out = sys.argv[1]
    assert all(f2l_ok(a) for _, a in OLL)
    assert all(P.check(a) for _, a in L.CASES)
    with PdfPages(out) as pdf:
        divider(pdf, "OLL")
        case_pages(pdf, [(n, a) for n, a in OLL], draw_oll,
                   lambda a: L.tracked(a)[0], lambda n: f"OLL {n}")
        divider(pdf, "PLL")
        case_pages(pdf, L.CASES, L.draw,
                   lambda a: None, lambda n: n) if False else None
        # PLL pages need fixed set too: do manually
        for s in range(0, len(L.CASES), 4):
            fig, axes = plt.subplots(2, 2, figsize=(8.27, 11.69))
            for ax in axes.ravel(): ax.axis('off')
            for ax, (n, a) in zip(axes.ravel(), L.CASES[s:s+4]):
                st, fixed = L.tracked(a)
                L.draw(ax, st, fixed)
                ax.set_title(n, fontsize=24, fontweight='bold')
                ax.text(0.5, 0.0, "\n".join(textwrap.wrap(a, 26)), transform=ax.transAxes,
                        ha='center', va='top', fontsize=16, family='monospace')
            fig.subplots_adjust(left=0.03, right=0.97, top=0.96, bottom=0.03, hspace=0.25, wspace=0.05)
            pdf.savefig(fig); plt.close(fig)
        divider(pdf, "Notações")
        legend_page(pdf)
    print("ok")
