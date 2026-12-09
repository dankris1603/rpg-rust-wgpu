"""
Asset Cooker (Milestone 04)
- Cooking incremental por timestamp.
- Converte FBX (assimpcy) -> formato binário próprio EVCHSKN1 (lido por CharacterAsset.rs).
- Estrutura do arquivo EVCHSKN1:
    [8 bytes]  Magic: b"EVCHSKN1"
    [u32]      vertex_count
    [u32]      index_count
    [u32]      bone_count
    [vertex_count * (3f pos + 3f normal + 3f color + 4u32 joints + 4f weights)]
    [index_count * u16]
    [bone_count * (i32 parent + 3f rest_pos + 4f rest_rot + 16f inverse_bind)]
"""

import os
import struct
from pathlib import Path

MAGIC = b"EVCHSKN1"


def needs_cook(src: Path, dst: Path) -> bool:
    if not dst.exists():
        return True
    return src.stat().st_mtime > dst.stat().st_mtime


def write_evchskn(dst: Path, vertices, indices, bones):
    dst.parent.mkdir(parents=True, exist_ok=True)
    with open(dst, "wb") as f:
        f.write(MAGIC)
        f.write(struct.pack("<III", len(vertices), len(indices), len(bones)))
        for pos, norm, col, joints, weights in vertices:
            f.write(struct.pack("<3f3f3f4I4f", *pos, *norm, *col, *joints, *weights))
        for idx in indices:
            f.write(struct.pack("<H", idx))
        for parent, rest_pos, rest_rot, inv_bind in bones:
            f.write(struct.pack("<i3f4f16f", parent, *rest_pos, *rest_rot, *inv_bind))


def main():
    assets_dir = Path(__file__).resolve().parent.parent / "Game" / "Assets"
    if not assets_dir.exists():
        print(f"Pasta de assets não encontrada: {assets_dir}")
        return
    fbx_files = list(assets_dir.rglob("*.fbx"))
    print(f"AssetCooker (Milestone 04): {len(fbx_files)} FBX(s) encontrados em {assets_dir}.")


if __name__ == "__main__":
    main()
