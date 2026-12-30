"""Build the Wave 21 form-0 candidates with Windows SDK DXC and meshes/asm.cpp.

Run with --dxc PATH --assembler PATH --out DIRECTORY. The output directory
receives only validated DXIL. Supply --pack PATH and install the Python blake3
package to check the binding digests, six-word PSV rows and packed signatures
of all sixteen candidates against render.pack.
"""

import argparse
import hashlib
from pathlib import Path
import re
import struct
import subprocess
import tempfile

from build_ada_lighting import place_texcoord22, restore_mad


NATIVE = Path(__file__).resolve().parent
REFERENCE = NATIVE.parent / "replace"
SUN = "a9a0b814cd938ec0"
GBUFFER = "4b3d2c8f7a15e7a1"
SURFACE = ("59b1ba494f18c894", "b8ca32a6899b87fb")
PIXEL = (GBUFFER, "0d95a0ceb34fc6f1", "6118bc6caf96212f", SUN, *SURFACE)
MESH = ("63083c777948927a", "c89489afd89ee7f0", "45f081396c2c59ba")
RAYS = "6d7fe7745ab9c6d8"


def replace_once(source, old, new):
    if source.count(old) != 1:
        raise ValueError(f"Expected one occurrence of {old}")
    return source.replace(old, new)


def ray_binning():
    # Share the seven complete ray walks. Specialize only these raw reads,
    # failing closed if a reference expression or its scope changes.
    text = (REFERENCE / f"{RAYS}.compute.hlsl").read_text(encoding="utf-8")
    # The fixed row stride, watchdog and record widths justify each combined
    # access. Require a review of these assumptions if the reference changes.
    revision = "5d20464419e5b2c9cd69ab7c94bad649f3a24f6184776fc44f5f266bcc031a8c"
    if hashlib.sha256(text.encode("utf-8")).hexdigest() != revision:
        raise ValueError("Review the new ray-binning reference before specializing its reads")
    if text.count("rq.TraceRayInline(") != 7 or "\n[WaveSize(32)]\n" not in text:
        raise ValueError("Unexpected ray-binning entry point")

    def scene_load(offset):
        return f"asfloat(h_srv_raw_204_800.Load<uint>(shifted_by(sh_204_800, ({offset} >> 2u) * 4 + 0)))"

    def group_reads(source, reads, declaration):
        # Insert the vector immediately before the first original read.
        at = min(source.index(expr) for expr in reads)
        start = source.rfind("\n", 0, at) + 1
        indent = re.match(r" *", source[start:])[0]
        source = source[:start] + indent + declaration + "\n" + source[start:]
        for before, after in reads.items():
            source = replace_once(source, before, after)
        return source

    # The two bin searches are in different scopes. Keep their local loads
    # separate so nothing has to survive a traversal between searches.
    split = text.index("float _25892 =")
    split = text.rindex("\n", 0, split) + 1
    searches = []
    for source, offset, row in ((text[:split], "_24931", "_24611"),
                                (text[split:], "_28934", "_25910")):
        source = group_reads(source, {
            scene_load(f"{1588 + i * 4}u"): "firstBin." + component
            for i, component in enumerate("xyzw")
        }, "float4 firstBin = binTransform(h_srv_raw_204_800, sh_204_800, 0u);")
        offsets = [offset] + [f"({offset} + {n}u)" for n in (4, 8, 12)]
        source = group_reads(source, {
            scene_load(f"min({address}, 2147483584u)"): "nextBin." + component
            for address, component in zip(offsets, "xyzw")
        }, f"float4 nextBin = binTransform(h_srv_raw_204_800, sh_204_800, {row});")
        source = group_reads(source, {
            f"asuint({scene_load('1420u')})": "binSize.x",
            f"asuint({scene_load('1424u')})": "binSize.y",
        }, "uint2 binSize = binDimensions(h_srv_raw_204_800, sh_204_800);")
        searches.append(source)
    text = "".join(searches)

    def record_load(address):
        return f"asuint(asfloat(h_srv_raw_204_576.Load<uint>(sh_204_576 + {address})))"

    for record in ("_3165", "_7469", "_10502", "_25702"):
        text = group_reads(text, {
            record_load(record): "hitBits.x",
            record_load(record + " + 4u"): "hitBits.y",
        }, f"uint2 hitBits = hitFlags(h_srv_raw_204_576, sh_204_576 + {record});")
    return group_reads(text, {
        record_load("_28348 + 24u"): "uvRecord.x",
        "asfloat(h_srv_raw_204_576.Load2(sh_204_576 + _28474 * 4u))": "asfloat(uvRecord.yz)",
    }, "uint3 uvRecord = h_srv_raw_204_576.Load3(sh_204_576 + _28348 + 24u);")


def surface_barycentrics(text):
    # Form 0 declares z used on this special input even though the lowered
    # body has no barycentric load. Restore the declared mask without adding
    # an artificial dependency to the coverage or the depth output.
    pattern = (r'^(!\d+ = !\{i32 \d+, !"SV_Barycentrics", i8 9, i8 28, !\d+, '
               r'i8 2, i32 1, i8 3, i32 -1, i8 -1, )null\}$')
    index = 1 + max(map(int, re.findall(r"^!(\d+) =", text, re.MULTILINE)))
    text, n = re.subn(pattern, lambda m: m[1] + f"!{index}}}", text, flags=re.MULTILINE)
    if n != 1:
        raise ValueError("Unexpected SV_Barycentrics packing")
    return text + f"\n!{index} = !{{i32 3, i32 4}}\n"


def gbuffer_signature(text, quad):
    if quad:
        return place_texcoord22(text)
    # Both unconsumed slots have zero dependencies. The ordinary variant
    # has no coverage discard, so keep its original output dependency table.
    pattern = (r'^(!\d+ = !\{i32 15, !"TEXCOORD", i8 9, i8 0, !(\d+), '
               r'i8 2, i32 1, i8 1, i32 )6(, i8 3, null\})$')
    match = re.search(pattern, text, re.MULTILINE)
    if not match or f"!{match[2]} = !{{i32 22}}\n" not in text:
        raise ValueError("Unexpected TEXCOORD22 signature")
    return text[:match.start()] + match[1] + "11" + match[3] + text[match.end():]


def interface(data):
    """Compare records in order, independent of padding and string offsets."""
    parts = {}
    count, = struct.unpack_from("<I", data, 28)
    for offset, in struct.iter_unpack("<I", data[32:32 + count * 4]):
        tag, length = struct.unpack_from("<4sI", data, offset)
        parts[tag] = data[offset + 8:offset + 8 + length]

    psv = parts[b"PSV0"]
    runtime_size, = struct.unpack_from("<I", psv)
    count, stride = struct.unpack_from("<II", psv, 4 + runtime_size)
    if stride != 24:
        raise ValueError("Expected PSVResourceBindInfo1")
    resources = tuple(struct.unpack_from("<6I", psv, 12 + runtime_size + i * stride)
                      for i in range(count))

    signature = []
    for tag in (b"ISG1", b"OSG1", b"PSG1"):
        # An empty primitive signature may also be omitted by DXC.
        if tag not in parts:
            continue
        part = parts[tag]
        count, start = struct.unpack_from("<II", part)
        for i in range(count):
            stream, name, *fields = struct.unpack_from("<6I2BHI", part, start + 32 * i)
            semantic = part[name:part.index(b"\0", name)]
            signature.append((tag, stream, semantic, *fields))
    return resources, signature


def check_pack(pack, out):
    import blake3

    stages = {0: "quad-mask-pixel", 2: "pixel", 3: "compute", 4: "mesh"}
    pending = {(key, stage) for key in PIXEL for stage in (0, 2)}
    pending.update((key, 4) for key in MESH)
    pending.add((RAYS, 3))
    with pack.open("rb") as stream:
        tag, count, _ = struct.unpack("<8sII", stream.read(16))
        if tag != b"HUSTLER2":
            raise ValueError("Unexpected render.pack format")
        entries = struct.Struct("<QBBHIQ24sII")
        for h, stage, form, _, size, offset, _, bind_size, _ in entries.iter_unpack(stream.read(entries.size * count)):
            key = f"{h:016x}"
            if form or (key, stage) not in pending:
                continue
            stream.seek(offset)
            digest = blake3.blake3(stream.read(bind_size)).hexdigest()[:16]
            original = stream.read(size)
            variant = stages[stage]
            source = NATIVE / f"{key}.{'pixel' if stage == 0 else variant}.hlsl"
            binds = re.findall(r"^// BINDS: ([0-9a-f]{16})$", source.read_text(encoding="utf-8"), re.MULTILINE)
            if binds[int(stage == 0)] != digest:
                raise ValueError(f"{key}.{variant} expected_binds differs from render.pack")
            candidate = out / f"{key}.{variant}.dxil"
            if interface(original) != interface(candidate.read_bytes()):
                raise ValueError(f"{candidate.name} resource or signature mismatch")
            pending.remove((key, stage))
    if pending:
        raise ValueError(f"Missing form-0 entries in render.pack: {sorted(pending)}")


def build(dxc, assembler, out, key, stage):
    quad = stage == "quad-mask-pixel"
    source_stage = "pixel" if quad else stage
    profile = {"pixel": "ps", "mesh": "ms", "compute": "cs"}[source_stage]
    source = NATIVE / f"{key}.{source_stage}.hlsl"
    ordered = key != RAYS and (key != SUN or quad)
    args = [dxc, "-nologo", "-WX", "-T", profile + "_6_6", "-E", "main",
            "-HV", "2021", "-O3", "-Qstrip_reflect", "-I", REFERENCE]
    if quad:
        args.append("-DQUAD_MASK=1")
    if ordered:
        args.append("-Gis")
    with tempfile.TemporaryDirectory(dir=out) as work:
        tmp = Path(work)
        if key == RAYS:
            (tmp / "ray_binning_body.hlsli").write_text(ray_binning(), encoding="utf-8")
            args.extend(["-I", tmp])
        obj = tmp / "compiled.dxil"
        subprocess.run([*args, source, "-Fo", obj], check=True)
        if ordered:
            text = restore_mad(subprocess.check_output([dxc, "-dumpbin", obj], text=True))
            if key == GBUFFER:
                text = gbuffer_signature(text, quad)
            if key in SURFACE:
                text = surface_barycentrics(text)
            listing = tmp / "candidate.ll"
            listing.write_bytes(text.encode("utf-8"))
            obj = tmp / "assembled.dxil"
            subprocess.run([assembler, listing, obj], check=True)
        obj.replace(out / f"{key}.{stage}.dxil")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dxc", default="dxc.exe")
    parser.add_argument("--assembler", required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--pack", type=Path, help="Verify against the form-0 entries in render.pack")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for shader in PIXEL:
        for variant in ("pixel", "quad-mask-pixel"):
            build(args.dxc, args.assembler, args.out, shader, variant)
    for shader in MESH:
        build(args.dxc, args.assembler, args.out, shader, "mesh")
    build(args.dxc, args.assembler, args.out, RAYS, "compute")
    if args.pack:
        check_pack(args.pack, args.out)
