"""Create a source-only archive with an internal SHA-256 manifest."""
import argparse
from hashlib import sha256
from pathlib import Path
import re
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

from project import ROOT

ROOT_FILES = (".gitattributes",".gitignore","Cargo.toml","Cargo.lock","build.rs","README.md","CHANGELOG.md","CITATION.cff")
DIRECTORIES = ("src","tests","scripts","data","certificates","independent",".github/workflows")
DOCS = ("algorithms.md","materials.md","unified-search.md","release.md")
EVIDENCE = ("acceptance.json","acceptance.md","regression.md","dependency-licenses.json")
SUFFIXES = (".rs",".py",".tsv",".json",".yml",".md")


def item_paths(evidence):
    items = [(ROOT/name, name) for name in ROOT_FILES]
    items.extend((p,p.name) for p in ROOT.glob("LICEN[CS]E*") if p.is_file())
    for name in DIRECTORIES:
        items.extend((p,p.relative_to(ROOT).as_posix()) for p in (ROOT/name).rglob("*")
                     if p.is_file() and p.suffix in SUFFIXES and not p.is_symlink())
    items.extend((ROOT/"docs"/name,"docs/"+name) for name in DOCS)
    if evidence:
        items.extend((evidence/name,"release-evidence/v1.0.0/"+name) for name in EVIDENCE)
    return sorted(items, key=lambda item:item[1])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    paths = item_paths(args.evidence)
    missing = [str(p) for p,_ in paths if not p.is_file()]
    if missing:
        parser.error("missing archive inputs: " + ", ".join(missing))
    version = re.search(r'(?m)^version = "([^"]+)"', (ROOT/"Cargo.toml").read_text(encoding="utf-8"))[1]
    prefix = f"arithmetic-dynamics-{version}"
    checksums = []
    with ZipFile(args.archive, "x") as archive:
        def add(name, data):
            info = ZipInfo(f"{prefix}/{name}", date_time=(1980,1,1,0,0,0))
            info.external_attr = 0o100644 << 16
            archive.writestr(info,data,compress_type=ZIP_DEFLATED,compresslevel=9)
        for path,name in paths:
            data = path.read_bytes()
            add(name,data)
            checksums.append(f"{sha256(data).hexdigest()}  {name}\n")
        add("SHA256SUMS","".join(checksums).encode("utf-8"))
    print(f"{sha256(args.archive.read_bytes()).hexdigest()}  {args.archive.name}")


if __name__ == "__main__":
    main()
