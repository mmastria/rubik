#!/usr/bin/env python3
"""Build of rubik.html (v1): one self-contained, offline page.

  1. data/data.json   <- tools/gen_data.py (methods, stages, cases, rules, texts) run inside data/
  2. rubik_wasm.wasm   <- cargo build --release --target wasm32-unknown-unknown (crates/rubik-core + crates/rubik-wasm)
  3. dist/rubik.html   <- web/shell.html with the wasm, data.json and three.js embedded (gzip + base64)

  4. --pdfs: dist/metodos/<metodologia>.pdf for every method, drawn from what the core lists (tools/build_final.py)
  5. --docs: dist/docs/{Regras_Implementadas,Navegacao,Arquitetura}.pdf (tools/build_docs.py)

Everything generated lives in dist/ (not in git), newest version only, no version number in the file names.

Usage: uv run tools/build.py [--skip-data] [--skip-wasm] [--pdfs] [--docs] [--forcar]
"""
import base64, gzip, json, os, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stamp

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
P = lambda *a: os.path.join(ROOT, *a)
WASM = P("target", "wasm32-unknown-unknown", "release", "rubik_wasm.wasm")


# código que desenha os PDFs dos métodos (entra no carimbo junto com os dados do método)
PDF_CODE = ["build_final.py", "build_all.py", "pll_pdf.py", "pll_lib.py", "pll_2d.py", "groups.py", "cols.py", "oll_check.py"]
PDF_NAMES = {"adelf": "CFOP_Adel_Fonseca", "cfopstd": "CFOP_Standard", "jperm": "CFOP_J_Perm", "camadas": "Camadas_J_Perm", "marco": "Camadas_Marco", "zz": "ZZ"}


def gz(path):
    """gzip + base64 (the page unpacks it with DecompressionStream); mtime 0 keeps the build reproducible"""
    return base64.b64encode(gzip.compress(open(path, "rb").read(), 9, mtime=0)).decode()


def build_label(shell, versao):
    """'v221 · 14/11/2026 12:05': a data/hora só muda quando o conteúdo do app muda (senão o rubik.html mudaria a cada build)"""
    import datetime, hashlib
    memo = P("dist", ".stamps", "html_hora.txt")
    h = hashlib.sha256((shell + versao).encode()).hexdigest()
    try:
        antigo, hora = open(memo, encoding="utf-8").read().split("\t")
        if antigo == h:
            return f"v{versao} · {hora}"
    except (FileNotFoundError, ValueError):
        pass
    hora = datetime.datetime.now().strftime("%d/%m/%Y %H:%M")
    os.makedirs(os.path.dirname(memo), exist_ok=True)
    open(memo, "w", encoding="utf-8").write(f"{h}\t{hora}")
    return f"v{versao} · {hora}"


def run(cmd, cwd, env=None):
    print("+", " ".join(cmd))
    subprocess.run(cmd, cwd=cwd, check=True, env=env)


def wasm_env():
    """the wasm keeps source paths in its panic messages: they must not carry the builder's folders (user name)"""
    home = os.path.expanduser("~")
    maps = [(os.environ.get("CARGO_HOME", os.path.join(home, ".cargo")), "cargo"), (ROOT, "."), (home, "~")]
    flags = " ".join(f"--remap-path-prefix={a}={b}" for a, b in reversed(maps))      # the last matching one wins
    return {**os.environ, "RUSTFLAGS": f"{os.environ.get('RUSTFLAGS', '')} {flags}".strip()}


def main():
    args = set(sys.argv[1:])
    if "--skip-data" not in args:
        run([sys.executable, P("tools", "gen_data.py")], cwd=P("data"))
    if "--skip-wasm" not in args:
        run(["cargo", "build", "--release", "--target", "wasm32-unknown-unknown", "-p", "rubik-wasm"], cwd=ROOT, env=wasm_env())
    shell = open(P("web", "shell.html"), encoding="utf-8").read()
    versao = open(P("web", "versao.txt"), encoding="utf-8").read().strip()
    parts = {
        "/*WASM*/": gz(WASM),
        "/*DATA*/": gz(P("data", "data.json")),
        "/*THREE*/": gz(P("libs", "three-0.128.min.js")),
        "/*SHELL*/": open(P("web", "shell.js"), encoding="utf-8").read(),
    }
    for k, v in parts.items():
        if shell.count(k) != 1:
            sys.exit(f"web/shell.html: placeholder {k} must appear exactly once")
        shell = shell.replace(k, v)
    shell = shell.replace("/*BUILD*/", build_label(shell, versao), 1)
    os.makedirs(P("dist"), exist_ok=True)
    out = P("dist", "rubik.html")
    open(out, "w", encoding="utf-8").write(shell)
    print(f"{out}: {len(shell):,} bytes (wasm {os.path.getsize(WASM):,} bytes)")
    forcar = "--forcar" in args
    if forcar:
        os.environ["RUBIK_FORCAR"] = "1"
    if "--pdfs" in args:
        run(["cargo", "build", "--release", "-p", "rubik-core", "--bin", "rubik_export"], cwd=ROOT)
        ids = subprocess.run([P("target", "release", "rubik_export"), P("data", "data.json")], capture_output=True, text=True, check=True).stdout.split()
        os.makedirs(P("dist", "metodos"), exist_ok=True)
        dados = json.load(open(P("data", "data.json"), encoding="utf-8"))
        comum = {k: v for k, v in dados.items() if k not in PDF_NAMES}   # esquema, cores, textos, regras...
        codigo = [P("tools", f) for f in PDF_CODE]
        for m in ids:
            pdf = P("dist", "metodos", PDF_NAMES.get(m, m) + ".pdf")
            extra = json.dumps([comum, dados.get(m)], sort_keys=True).encode()   # só o método + o que é comum a todos
            if stamp.unchanged("pdf_" + m, codigo, extra, [pdf]):
                print(f"= {os.path.basename(pdf)} (sem mudanças)")
                continue
            run([sys.executable, P("tools", "build_final.py"), pdf, m], cwd=P("data"))
            stamp.save("pdf_" + m, codigo, extra)
    if "--docs" in args:
        out = P("dist", "docs")
        docs = {  # nome: (arquivo gerado, entradas que o afetam)
            "regras": ("Regras_Implementadas.pdf", [P("data", "regras.json"), P("data", "conjuntos.json"), P("crates", "rubik-core", "src"), P("tools", "build_regras_pdf.py")]),
            "navegacao": ("Navegacao.pdf", [P("docs", "diag"), P("tools", "build_docs.py")]),
            "arquitetura": ("Arquitetura.pdf", [P("docs", "ARQUITETURA.md"), P("tools", "build_docs.py")]),
        }
        for nome, (pdf, entradas) in docs.items():
            if stamp.unchanged("doc_" + nome, entradas, outputs=[os.path.join(out, pdf)]):
                print(f"= {pdf} (sem mudanças)")
                continue
            run([sys.executable, P("tools", "build_docs.py"), nome], cwd=ROOT)
            stamp.save("doc_" + nome, entradas)


if __name__ == "__main__":
    main()
