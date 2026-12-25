"""Escribe LICENCIAS_DE_TERCEROS.txt con lo que va dentro de AniSub.exe.

Volver a ejecutarlo cuando cambien las dependencias:  python instalador/licencias.py
"""
import json
import re
import subprocess
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
RAYA = "=" * 78

meta = json.loads(subprocess.run(
    ["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc", "--locked"],
    cwd=RAIZ, check=True, capture_output=True, encoding="utf-8").stdout)
paquetes = {p["id"]: p for p in meta["packages"]}
nodos = {n["id"]: n for n in meta["resolve"]["nodes"]}

# Solo lo que acaba en el programa: ni lo de compilar ni lo de las pruebas.
dentro, cola = set(), [p["id"] for p in meta["packages"] if p["name"] == "anisub-app"]
while cola:
    n = cola.pop()
    if n in dentro:
        continue
    dentro.add(n)
    cola += [d["pkg"] for d in nodos[n]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
libs = sorted((paquetes[i] for i in dentro if paquetes[i]["source"]), key=lambda p: (p["name"], p["version"]))


def textos(p):
    carpeta = Path(p["manifest_path"]).parent
    for f in sorted(carpeta.rglob("*")):
        es = re.match(r"(?i)(licen[sc]e|copying|copyright|notice|unlicense|ofl|ufl)", f.name) or re.search(r"(?i)licen[sc]e", f.name)
        # Las letras que trae egui llevan su licencia en un .txt con su nombre.
        es = es or (f.suffix == ".txt" and f.parent.name == "fonts")
        if f.is_file() and es and f.suffix.lower() not in {".rs", ".toml", ".py", ".html"}:
            yield f.relative_to(carpeta).as_posix(), f.read_text(encoding="utf-8", errors="replace").strip()


apache, resto, sin = [], {}, []
for p in libs:
    licencia = p["license"] or "?"
    # Con varias a elegir se toma la Apache 2.0, que es la de AniSub y va aparte en LICENSE.
    if re.search(r"Apache-2\.0", licencia) and " AND " not in licencia:
        apache.append(p)
        avisos = [(n, t) for n, t in textos(p) if n.upper().startswith("NOTICE")]
    else:
        avisos = list(textos(p))
        if not avisos:
            sin.append(p)
    for nombre, texto in avisos:
        resto.setdefault(re.sub(r"\s+", " ", texto), (nombre, texto, []))[2].append(p)

linea = lambda p: f"  {p['name']} {p['version']}  ({p['license']})  {p['repository'] or ''}".rstrip()
o = [
    "Lo que lleva dentro AniSub.exe, además del código de AniSub",
    RAYA,
    "",
    "Estas piezas son de sus autores. Gracias a todos.",
    "",
    "Con la Licencia Apache 2.0 (el texto está en LICENSE):",
    "",
    *map(linea, apache),
    "  La biblioteca estándar de Rust  (MIT OR Apache-2.0)  https://github.com/rust-lang/rust",
    "",
    "La carpeta runtime trae cuatro librerías de Microsoft Visual C++ (msvcp140, vcruntime140,",
    "vcruntime140_1 y vcomp140), que Microsoft permite distribuir con los programas que las usan.",
    "",
]
if sin:
    o += ["No traen el texto de su licencia; es la estándar que se indica:", "", *map(linea, sin), ""]
for nombre, texto, de in resto.values():
    o += [RAYA, *map(linea, de), f"  [{nombre}]", RAYA, "", texto, ""]
(RAIZ / "LICENCIAS_DE_TERCEROS.txt").write_text("\n".join(o), encoding="utf-8", newline="\n")
print(len(libs), "piezas;", len(apache), "Apache 2.0;", len(resto), "textos;", len(sin), "sin texto:", [f"{p['name']} {p['license']}" for p in sin])
