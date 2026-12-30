// Something to do for a card that would fall asleep (src/render/cardawake.rs). From VCRR's crates/vcrr-gpu/src/cardawake.rs
// (GPL-3.0-or-later).
//
//   dxc -T cs_6_0 -E main -Qstrip_reflect -Fo awake.dxil awake.hlsl
cbuffer Params : register(b0) { uint rounds; };
RWByteAddressBuffer sums : register(u0);

[RootSignature("RootConstants(num32BitConstants = 1, b0), UAV(u0)")]
[numthreads(64, 1, 1)]
void main(uint3 at : SV_DispatchThreadID) {
    uint x = at.x;
    [loop] for (uint i = 0; i < rounds; i++) x = x * 1664525u + 1013904223u;
    sums.Store(at.x * 4, x);
}
