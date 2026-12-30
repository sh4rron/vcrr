// Numbers of groups past what D3D12 runs in a row, cut into those of parts (src/render/parts.rs). From VCRR's crates/vcrr-gpu/src/indirect.rs
// (GPL-3.0-or-later).
//
//   dxc -T cs_6_6 -E main -Qstrip_reflect -Fo parts.dxil parts.hlsl
static const uint PART = 65535, MOST = 6;
// No dispatch of the engine's has more groups in all: numbers like that are of memory nothing wrote.
static const uint ALL = 1u << 20;

ByteAddressBuffer given : register(t0);
RWByteAddressBuffer parts : register(u0);
// 1: a group of the card does two of the engine's (parts.rs, PAIRS). An odd one at the end does one too many, of the same tile: such lists have four or
// eight groups for a tile.
uint pairs : register(b0);

[RootSignature("SRV(t0), UAV(u0), RootConstants(num32BitConstants = 1, b0)")]
[numthreads(1, 1, 1)]
void main() {
    uint3 all = given.Load3(0);
    uint3 g = min(all, PART);
    if (g.y <= 1 && g.z <= 1 && all.x <= MOST * PART)
        g.x = all.x;
    if (g.z != 0 && g.x * g.y > ALL / g.z)
        g = 0;
    g.x = (g.x + pairs) >> pairs;
    for (uint i = 0; i < MOST; i++) {
        uint before = i * PART;
        parts.Store3(12 * i, uint3(g.x > before ? min(g.x - before, PART) : 0, g.yz));
    }
}
