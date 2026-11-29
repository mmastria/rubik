import sys, io, contextlib
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Rectangle
from matplotlib.backends.backend_pdf import PdfPages
import pll_pdf as P
import pll_lib as L
import groups as G
import cols as C
import build_all as BA

W, H = 8.27, 11.69
# colours and texts come from data.json ("cores", "textos.pdf"); P.COL is the palette used by pll_lib / build_all as well
import json as _json
_D = _json.load(open("data.json"))
CORES = _D["cores"]; ESQ = _D["esquema"]; TXT = _D.get("textos", {}).get("pdf", {})
P.COL.update({k: CORES[k] for k in "YWROGB"})


# ---------- items: what the app's lists show, from the Rust core (rubik_export) ----------
import json, os, subprocess
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXPORT = os.path.join(ROOT, "target", "release", "rubik_export")

def export(method):
    """the method's stages exactly as the app lists them (order, bands, pictures with final colours, laid-out lines)"""
    if not os.path.exists(EXPORT):
        subprocess.run(["cargo", "build", "--release", "-p", "rubik-core", "--bin", "rubik_export"], cwd=ROOT, check=True)
    out = subprocess.run([EXPORT, "data.json", method], capture_output=True, text=True)
    if out.returncode: raise SystemExit(out.stderr.strip())
    return json.loads(out.stdout)

def alg_lines(lay):
    """text lines of a laid-out algorithm: PRE column | moves (with brackets and Nx) | POST column; names apart"""
    items = []
    for r in lay["rows"]:
        mv = [c["tok"] for c in r["moves"]]
        if r.get("inner"):                                                     # a named sequence inside a repeated group keeps its own parentheses
            i0, ln = r["inner"]; mv[i0] = "(" + mv[i0]; mv[i0 + ln - 1] += ")"
        body = (r["open"] + G.fmt_row(mv).rstrip() + r["close"]) if r["open"] else (" " + G.fmt_row(mv).rstrip() if mv else "")
        if r["mul"]: body += f" {r['mul']}x"
        items.append([" ".join(c["tok"] for c in r["pre"]), body, " ".join(c["tok"] for c in r["post"]), r["name"]])
    w = max((len(b) for _, b, _, _ in items), default=0)
    pw = max([2] + [len(p) for p, _, _, _ in items])
    return [(p.ljust(pw) + " " + b.ljust(w) + ((" " + q) if q else "")).rstrip() for p, b, q, _ in items], [nm for *_, nm in items]

def draw_flat(ax, fig):
    """flat top view: cells and the four colour bars as the core gives them (colours already final)"""
    from matplotlib.patches import Rectangle as Rc
    for c in fig["cells"]:
        ax.add_patch(Rc((c["x"], c["y"]), 1, 1, facecolor=c["fill"], edgecolor='none', zorder=3))
        ax.add_patch(Rc((c["x"], c["y"]), 1, 1, facecolor='none', edgecolor='#000000', linewidth=4.5, zorder=4, joinstyle='miter'))
    G_ = L.G; lw, off = 10, 0.3; b = fig["bars"]
    ax.plot([0, 3], [-1 - G_ - off] * 2, color=b["B"], linewidth=lw, solid_capstyle='butt')
    ax.plot([0, 3], [4 + G_ + off] * 2, color=b["F"], linewidth=lw, solid_capstyle='butt')
    ax.plot([-1 - G_ - off] * 2, [0, 3], color=b["L"], linewidth=lw, solid_capstyle='butt')
    ax.plot([4 + G_ + off] * 2, [0, 3], color=b["R"], linewidth=lw, solid_capstyle='butt')
    ax.set_xlim(-2.0, 5.0); ax.set_ylim(5.0, -2.0)
    ax.set_aspect('equal'); ax.axis('off')

def draw_persp(ax, fig):
    """3D view of the stickers the core lists (same camera direction as the simulator)"""
    import math
    from matplotlib.patches import Polygon
    C = np.array([5.0, 4.2, 6.4]); th = math.tan(math.radians(32) / 2)
    f = -C / np.linalg.norm(C); r = np.cross(f, [0, 1, 0]); r /= np.linalg.norm(r); u = np.cross(r, f)
    def proj(v):
        d = np.array(v, float) - C; z = d @ f
        return (d @ r / z / th, d @ u / z / th)
    def face(p, n, off, half):
        nv = np.array(n, float); pv = np.array(p, float)
        axes = [np.eye(3)[i] for i in range(3) if n[i] == 0]
        ctr = pv + off * nv
        return [proj(ctr + half * (su * axes[0] + sw * axes[1])) for su, sw in [(-1, -1), (1, -1), (1, 1), (-1, 1)]]
    items = [s for s in fig["stickers"] if tuple(s["n"]) in ((1, 0, 0), (0, 1, 0), (0, 0, 1))]
    pts = []
    for s in items:
        q = face(s["p"], s["n"], 0.4875, 0.5); pts += q
        ax.add_patch(Polygon(q, closed=True, facecolor=fig["body"], edgecolor=fig["body"], linewidth=0.4, joinstyle='round', zorder=2))
    for s in items:
        ax.add_patch(Polygon(face(s["p"], s["n"], 0.4875, 0.42), closed=True, facecolor=s["fill"], edgecolor='none', zorder=3))
    xs = [q[0] for q in pts]; ys = [q[1] for q in pts]
    side = max(max(xs) - min(xs), max(ys) - min(ys)) * 1.14
    cx, cy = (max(xs) + min(xs)) / 2, (max(ys) + min(ys)) / 2
    ax.set_xlim(cx - side / 2, cx + side / 2); ax.set_ylim(cy - side / 2, cy + side / 2)
    ax.set_aspect('equal'); ax.axis('off')

def stage_items(pane):
    """(title, drawing, lines, band, names) for each case, in the app's order"""
    items, band = [], None
    for it in pane["items"]:
        if "band" in it: band = it["band"]; continue
        lines, names = alg_lines(it["alg"])
        fn = (lambda ax, f=it["fig"]: draw_persp(ax, f)) if it["fig"]["kind"] == "persp" else (lambda ax, f=it["fig"]: draw_flat(ax, f))
        items.append((it["title"], fn, lines, band, names))
    return items

# ---------- pages ----------
def case_pages(pdf, stage, items, method):
    for s in range(0, len(items), 4):
        chunk = items[s:s+4]
        fig = plt.figure(figsize=(W, H))
        fig.text(0.03, 0.99, f"{stage}   {s+1} - {s+len(chunk)}", ha='left', va='top', fontsize=30, fontweight='bold')
        fig.text(0.97, 0.99, method, ha='right', va='top', fontsize=14, fontweight='bold', color='#444')
        fig.add_artist(plt.Line2D([0.03, 0.97], [0.948, 0.948], color='#000', linewidth=1.5))
        for k, (title, drawfn, lines, grp, names) in enumerate(chunk):
            r, c = divmod(k, 2)
            left, cw = 0.03 + c*0.485, 0.455
            top = 0.93 - r*0.465
            fig.text(left + cw/2, top, title, ha='center', va='top', fontsize=24, fontweight='bold')
            if grp: fig.text(left + cw/2, top-0.034, __import__('textwrap').fill(grp, 30), ha='center', va='top', fontsize=11 if len(grp) <= 30 else 8.5, color='#555', style='italic', linespacing=1.1)
            dh = 0.235
            ax = fig.add_axes([left, top-0.052-dh, cw, dh])
            drawfn(ax)
            avail_in = (top - 0.30 - (top - 0.455)) * H * 0.95
            n = max(len(lines), 1)
            wl = max(len(l) for l in lines) if lines else 1
            nmw = max([len(x) for x in names if x] or [0])
            maxlen = wl + (int(nmw * 0.72) + 2 if nmw else 0)          # the names are set smaller, after the longest line
            fs = max(7, min(16, avail_in * 72 / (1.3 * n), cw * W * 0.92 * 72 / (0.602 * maxlen)))
            fig.text(left + 0.03, top-0.30, "\n".join(lines), ha='left', va='top', fontsize=fs,
                     family='monospace', linespacing=1.3, multialignment='left')
            cwf = 0.602 * fs / 72 / W                                    # one monospace character, in figure width
            for li, nm in enumerate(names):                              # 'algs-gatilhos-nomeados': the popular name, small, in yellow, after the line
                if nm: fig.text(left + 0.03 + (wl + 2) * cwf, top - 0.30 - li * 1.3 * fs / 72 / H - 0.12 * fs / 72 / H, nm, ha='left', va='top', fontsize=fs * 0.72, color='#c49500', family='sans-serif')
        pdf.savefig(fig); plt.close(fig)

def notation_page(pdf, method):
    fig, axes = plt.subplots(5, 4, figsize=(W, H))
    for ax in axes.ravel(): ax.axis('off')
    for ax, (title, face, d, dbl, layers, label) in zip(axes.ravel(), BA.LEG2):
        L.legend_cell(ax, face, d, dbl, layers)
        ax.set_title(title, fontsize=22, fontweight='bold')
        label = TXT.get("duas_camadas", label) if layers == 2 else (TXT.get("cubo_inteiro", label) if layers == 'all' else TXT.get("fatia_central", label) if layers == 'mid' else label)
        if label:
            ax.text(0.5, 0.0, label, transform=ax.transAxes, ha='center', va='top', fontsize=14)
    fig.subplots_adjust(left=0.02, right=0.98, top=0.90, bottom=0.02, hspace=0.5, wspace=0.08)
    fig.text(0.03, 0.99, f"{TXT.get('notacoes', 'Notações')}   1 - {len(BA.LEG2)}", ha='left', va='top', fontsize=30, fontweight='bold')
    fig.text(0.97, 0.99, method, ha='right', va='top', fontsize=14, fontweight='bold', color='#444')
    fig.add_artist(plt.Line2D([0.03, 0.97], [0.948, 0.948], color='#000', linewidth=1.5))
    pdf.savefig(fig); plt.close(fig)

if __name__ == "__main__":
    out = sys.argv[1]
    _ids = [k for k, v in _D.items() if isinstance(v, dict) and "algs" in v]
    E = export(sys.argv[2] if len(sys.argv) > 2 else next(k for k in _ids if _D[k].get("padrao")))   # method id (default: the "padrao" set)
    METHOD = E["name"]
    with PdfPages(out) as pdf:
        for pane in E["stages"]: case_pages(pdf, pane["stage"], stage_items(pane), METHOD)   # one section per stage, in the app's order
        notation_page(pdf, METHOD)
    # page number "n/N" at the right end of the header row (regular weight, normal size)
    import io
    from pypdf import PdfReader, PdfWriter
    from reportlab.pdfgen import canvas
    rd = PdfReader(out); wr = PdfWriter(); N = len(rd.pages)
    for i, pg in enumerate(rd.pages, 1):
        w, h = float(pg.mediabox.width), float(pg.mediabox.height)
        buf = io.BytesIO(); c = canvas.Canvas(buf, pagesize=(w, h))
        c.setFont("Helvetica", 12); c.setFillGray(0)
        c.drawRightString(0.97 * w, 0.99 * h - 0.73 * 30 - 7 - 4, f"{i}/{N}")
        c.save(); buf.seek(0)
        pg.merge_page(PdfReader(buf).pages[0]); wr.add_page(pg)
    with open(out, "wb") as f: wr.write(f)
    print("ok")
