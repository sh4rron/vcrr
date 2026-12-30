"""Build the standalone form-0 G-buffer overrides with Windows SDK DXC.

Usage: python build_gbuffer.py --dxc PATH --assembler PATH --out DIRECTORY
The assembler is native/tools/meshes/asm.cpp built with the same SDK.
It assembles, validates and signs the finished shader using DXC's APIs.
"""

import argparse
from pathlib import Path
import re
import subprocess
import tempfile


MESH = ("4ee6e34d8e008c63", "41b1fbed3ee9b8ff", "093c64546c55554e", "53a2a19cf91c6088")
PIXEL = ("a0f0a3c97bd2074d", "b36c288fccc767b0", "818a9a0ec6a53abb",
         "8b901a7fb38c169b", "43e24028d4a1faef", "d4f7cbbbf181e452")


def place_texcoord9(text):
    # DXC fills the first available scalar (4.w), but the packed pair uses
    # 6.w beside TEXCOORD3. Keep the element ID and linear interpolation.
    signature = (r'^(!\d+ = !\{i32 7, !"TEXCOORD", i8 9, i8 0, !(\d+), '
                 r'i8 2, i32 1, i8 1, i32 )4(, i8 3, !\d+\})$')
    hit = re.search(signature, text, re.MULTILINE)
    if not hit or f'!{hit[2]} = !{{i32 9}}\n' not in text:
        raise ValueError("Unexpected TEXCOORD9 signature")
    text = text[:hit.start()] + hit[1] + '6' + hit[3] + text[hit.end():]
    if '!"ps", i32 6,' in text:
        # The PS has 36 input components and 18 output components. The
        # dependency table starts after those two counts, one word per input.
        view = re.search(r'!dx.viewIdState = !\{!(\d+)\}', text)
        if not view:
            raise ValueError("Missing PS ViewID state")
        state = re.search(r'^!' + view[1] + r' = !\{\[38 x i32\] \[(.*)\]\}', text, re.MULTILINE)
        words = state[1].split(', ') if state else []
        old, new = 2 + 4 * 4 + 3, 2 + 6 * 4 + 3
        if len(words) != 38 or words[:2] != ['i32 36', 'i32 18'] or words[new] != 'i32 0':
            raise ValueError("Unexpected PS component dependencies")
        words[old], words[new] = words[new], words[old]
        text = text[:state.start(1)] + ', '.join(words) + text[state.end(1):]
    return text


def build(dxc, assembler, out, key, stage):
    source_stage = "mesh" if stage == "mesh" else "pixel"
    source = Path(__file__).with_name(f"{key}.{source_stage}.hlsl")
    profile = "ms_6_6" if stage == "mesh" else "ps_6_6"
    args = [dxc, "-nologo", "-WX", "-Gis", "-HV", "2021", "-O3",
            "-Qstrip_reflect", "-T", profile, "-E", "main"]
    if stage == "quad-mask-pixel":
        args.append("-DQUAD_MASK=1")
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        obj = Path(tmp) / "compiled.dxil"
        listing = Path(tmp) / "candidate.ll"
        candidate = Path(tmp) / f"{key}.{stage}.dxil"
        subprocess.run([*args, source, "-Fo", obj], check=True)
        text = subprocess.check_output([dxc, "-dumpbin", obj], text=True)

        # -Gis prevents reordering ordinary adds and multiplies, but also
        # marks every explicit mad as two separately rounded operations.
        # Form 0 permits contraction at each explicit FMad. Restore that
        # permission only there. Leave the other precision metadata intact.
        fmad = r'(@dx\.op\.tertiary\.f32\(i32 46, [^)\n]+\)), !dx\.precise !\d+'
        text, count = re.subn(fmad, r'\1', text)
        if not count or count != text.count('@dx.op.tertiary.f32(i32 46,'):
            raise ValueError(f"Unexpected FMad lowering for {key}")
        if key in ("53a2a19cf91c6088", "8b901a7fb38c169b"):
            text = place_texcoord9(text)
        listing.write_bytes(text.encode("utf-8"))
        subprocess.run([assembler, listing, candidate], check=True)
        candidate.replace(out / candidate.name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dxc", default="dxc.exe")
    parser.add_argument("--assembler", required=True)
    parser.add_argument("--out", required=True, type=Path)
    options = parser.parse_args()
    for shader in MESH:
        build(options.dxc, options.assembler, options.out, shader, "mesh")
    for shader in PIXEL:
        for variant in ("pixel", "quad-mask-pixel"):
            build(options.dxc, options.assembler, options.out, shader, variant)
