#!/usr/bin/env python3
"""Carimbos de entrada: só refaz um produto de dist/ quando algo que o afeta mudou.

  uv run tools/stamp.py check NOME CAMINHO...   # exit 0 = nada mudou (pode pular); 1 = refazer
  uv run tools/stamp.py save  NOME CAMINHO...   # grava o carimbo (chamar só depois de gerar com sucesso)
CAMINHO = arquivo ou pasta (recursivo; ignora __pycache__ e target). Carimbos em dist/.stamps/ (somem com dist/).
Env RUBIK_FORCAR=1 faz `check` sempre pedir para refazer.
"""
import hashlib, os, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DIR = os.path.join(ROOT, "dist", ".stamps")
SKIP = {"__pycache__", "target", ".DS_Store"}


def digest(paths, extra=b""):
    h = hashlib.sha256(extra)
    for p in paths:
        p = p if os.path.isabs(p) else os.path.join(ROOT, p)
        files = [p] if os.path.isfile(p) else sorted(
            os.path.join(d, f) for d, ds, fs in os.walk(p) if not ds.__setitem__(slice(None), [x for x in ds if x not in SKIP]) for f in fs if f not in SKIP)
        for f in files:
            h.update(os.path.relpath(f, ROOT).encode()); h.update(open(f, "rb").read())
    return h.hexdigest()


def _file(name): return os.path.join(DIR, name + ".sha")


def unchanged(name, paths, extra=b"", outputs=()):
    if os.environ.get("RUBIK_FORCAR") == "1" or not all(os.path.exists(o) for o in outputs):
        return False
    try:
        return open(_file(name)).read() == digest(paths, extra)
    except FileNotFoundError:
        return False


def save(name, paths, extra=b""):
    os.makedirs(DIR, exist_ok=True)
    open(_file(name), "w").write(digest(paths, extra))


if __name__ == "__main__":
    cmd, name, paths = sys.argv[1], sys.argv[2], sys.argv[3:]
    if cmd == "check": sys.exit(0 if unchanged(name, paths) else 1)
    elif cmd == "save": save(name, paths)
    else: sys.exit("uso: stamp.py check|save NOME CAMINHO...")
