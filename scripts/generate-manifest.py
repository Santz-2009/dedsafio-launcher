import hashlib
import json
import sys
from pathlib import Path

def main():
    if len(sys.argv) < 3:
        print("Uso: python generate-manifest.py <carpeta_origen> <url_base_release>")
        print("Ejemplo: python generate-manifest.py ./modpack https://github.com/usuario/repo/releases/download/v1.0.0")
        sys.exit(1)

    src_dir = Path(sys.argv[1])
    base_url = sys.argv[2].rstrip("/")
    files = []

    for path in sorted(src_dir.rglob("*")):
        if path.is_file():
            rel = path.relative_to(src_dir).as_posix()
            sha256 = hashlib.sha256(path.read_bytes()).hexdigest()
            files.append({
                "path": rel,
                "url": f"{base_url}/{path.name}",
                "sha256": sha256
            })

    out = Path("mods-manifest.json")
    out.write_text(json.dumps({"files": files}, indent=2), encoding="utf-8")
    print(f"Generado {out} con {len(files)} archivos.")

if __name__ == "__main__":
    main()
