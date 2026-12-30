"""Build form-0 Ada lighting, volumetric, vehicle and post-processing overrides.

Run with --dxc PATH --assembler PATH --out DIRECTORY using Windows SDK DXC
and the assembler built from native/tools/meshes/asm.cpp. The assembler
validates and signs the four variants requiring DXIL adjustments.
"""

import argparse
from pathlib import Path
import re
import subprocess
import tempfile


def place_texcoord22(text):
    # Both locations are unused. TEXCOORD22 follows TEXCOORD10 in the
    # masked form, while DXC puts it in the first hole beside TEXCOORD3.
    pattern = (r'^(!\d+ = !\{i32 15, !"TEXCOORD", i8 9, i8 0, !(\d+), '
               r'i8 2, i32 1, i8 1, i32 )6(, i8 3, null\})$')
    hit = re.search(pattern, text, re.MULTILINE)
    if not hit or f'!{hit[2]} = !{{i32 22}}\n' not in text:
        raise ValueError("Unexpected TEXCOORD22 signature")
    view = re.search(r'!dx.viewIdState = !\{!(\d+)\}', text)
    state = view and re.search(r'^!' + view[1] + r' = !\{\[54 x i32\] \[(.*)\]\}', text, re.MULTILINE)
    words = state[1].split(', ') if state else []
    if (len(words) != 54 or words[:2] != ['i32 52', 'i32 24']
            or any(words[2 + row * 4 + 3] != 'i32 0' for row in (6, 11))):
        raise ValueError("Unexpected dependencies on packed inputs")
    # DXC records the arithmetic dependencies of the MRTs. Form 0 also
    # records coverage. SV_Position.xy selects the quad bit that controls
    # every write, including the two-channel velocity target at slot 4.
    if not re.search(r'call void @dx\.op\.discard\(i32 82, i1 %\d+\)', text):
        raise ValueError("Missing conditional quad discard")
    mrt_mask = 0xF3FFFF
    for i in (2, 3):
        if int(words[i].split()[1]) & ~mrt_mask:
            raise ValueError("Unexpected render target components")
        words[i] = f'i32 {mrt_mask}'
    text = text[:state.start(1)] + ', '.join(words) + text[state.end(1):]
    return re.sub(pattern, lambda m: m[1] + '11' + m[3], text, count=1, flags=re.MULTILINE)


COMPUTE = ("6f225b641c5b0708", "776d835da5ffa646", "577248728544d74b",
           "2da4beb386509b77", "488b12f581b37bfc", "11bbed94ee7a3243", "5b6eed17c131f881")
PIXEL = ("48e74d16cbfa45e3", "1cd9bc634417a981", "6318f669e4f17d65", "19acd330dacc8f32")


def restore_mad(text):
    # -Gis protects the ordered products and reciprocals but propagates
    # !dx.precise to the explicit FMads. Form 0 allows each FMad to fuse.
    pattern = r'(@dx\.op\.tertiary\.f32\(i32 46, [^)\n]+\)), !dx\.precise !\d+'
    text, count = re.subn(pattern, r'\1', text)
    if not count or count != text.count('@dx.op.tertiary.f32(i32 46,'):
        raise ValueError("Unexpected FMad lowering")
    return text


def build(dxc, assembler, out, key, stage):
    native = Path(__file__).resolve().parent
    compute = stage == 'compute'
    quad = stage == 'quad-mask-pixel'
    ordered = key == '5b6eed17c131f881' or (quad and key in ('48e74d16cbfa45e3', '1cd9bc634417a981'))
    vehicle = quad and key == '19acd330dacc8f32'
    source = native / (key + ('.compute.hlsl' if compute else '.pixel.hlsl'))
    args = [dxc, '-nologo', '-WX', '-T', 'cs_6_6' if compute else 'ps_6_6',
            '-E', 'main', '-HV', '2021', '-O3', '-Qstrip_reflect', '-I', native.parent / 'replace']
    if quad:
        args.append('-DQUAD_MASK=1')
    if ordered:
        args.append('-Gis')
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        obj = Path(tmp) / 'compiled.dxil'
        subprocess.run([*args, source, '-Fo', obj], check=True)
        if ordered or vehicle:
            text = subprocess.check_output([dxc, '-dumpbin', obj], text=True)
            listing = Path(tmp) / 'candidate.ll'
            listing.write_bytes((restore_mad(text) if ordered else place_texcoord22(text)).encode('utf-8'))
            obj = Path(tmp) / 'assembled.dxil'
            subprocess.run([assembler, listing, obj], check=True)
        obj.replace(out / f'{key}.{stage}.dxil')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--dxc', default='dxc.exe')
    parser.add_argument('--assembler', required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    for shader in COMPUTE:
        build(args.dxc, args.assembler, args.out, shader, 'compute')
    for shader in PIXEL:
        for variant in ('pixel', 'quad-mask-pixel'):
            build(args.dxc, args.assembler, args.out, shader, variant)
