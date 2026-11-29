#!/usr/bin/env python3
"""Documents of the project, PDF only, newest version only, into dist/docs/ (never committed: dist/ is generated).

  Regras_Implementadas.pdf  <- tools/build_regras_pdf.py (data/regras.json + conjuntos.json + the Rust sources)
  Navegacao.pdf             <- docs/diag/navegacao.mmd    (needs node/npx; runs @mermaid-js/mermaid-cli pinned)
  Arquitetura.pdf           <- docs/ARQUITETURA.md        (needs python 'markdown' and 'playwright' with chromium)
Usage: uv run tools/build_docs.py [regras] [navegacao] [arquitetura]   (sem argumento: todos)
"""
import os, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
P = lambda *a: os.path.join(ROOT, *a)
OUT = P("dist", "docs")

CSS = """
@page { size: A4; margin: 16mm 14mm; }
body { font: 10.5pt/1.45 -apple-system, Helvetica, Arial, sans-serif; color: #111; }
h1 { font-size: 20pt; border-bottom: 2px solid #222; padding-bottom: 4px; } h2 { font-size: 14pt; margin-top: 18pt; } h3 { font-size: 11.5pt; }
code { font: 9pt Menlo, Consolas, monospace; background: #f2f2f2; padding: 0 2px; }
pre { background: #f6f6f6; border: 1px solid #ddd; padding: 6px 8px; font: 8pt/1.25 Menlo, Consolas, monospace; white-space: pre-wrap; page-break-inside: avoid; }
pre code { background: none; padding: 0; }
table { border-collapse: collapse; width: 100%; margin: 8px 0; font-size: 9pt; } th, td { border: 1px solid #bbb; padding: 3px 6px; vertical-align: top; } th { background: #eee; }
"""


def arquitetura():
    import markdown
    from playwright.sync_api import sync_playwright
    html = markdown.markdown(open(P("docs", "ARQUITETURA.md"), encoding="utf-8").read(), extensions=["tables", "fenced_code"])
    page = f'<!doctype html><html lang="pt-BR"><meta charset="utf-8"><title>Arquitetura</title><style>{CSS}</style><body>{html}</body></html>'
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_page(); pg.set_content(page); pg.pdf(path=os.path.join(OUT, "Arquitetura.pdf"), format="A4", print_background=True, margin=dict(top="16mm", bottom="16mm", left="14mm", right="14mm")); b.close()


def regras():
    subprocess.run([sys.executable, P("tools", "build_regras_pdf.py"), os.path.join(OUT, "Regras_Implementadas.pdf")], check=True, cwd=ROOT)


MERMAID = "@mermaid-js/mermaid-cli@11.4.2"


def navegacao():
    subprocess.run(["npx", "--yes", MERMAID, "-c", P("docs", "diag", "cfg.json"), "-b", "white", "-i", P("docs", "diag", "navegacao.mmd"), "-o", os.path.join(OUT, "Navegacao.pdf")], check=True, cwd=ROOT)


DOCS = {"regras": regras, "navegacao": navegacao, "arquitetura": arquitetura}


def main():
    os.makedirs(OUT, exist_ok=True)
    for nome in (sys.argv[1:] or DOCS):
        DOCS[nome]()
    print("dist/docs:", ", ".join(sorted(f for f in os.listdir(OUT) if f.endswith(".pdf"))))


if __name__ == "__main__":
    main()
