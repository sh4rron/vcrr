// 9146291b38ea9ce1, compute. Initialize four-word indirect dispatch records.
// BINDS: 0e5f8ae5df1a1bca
// SWAP_ENV: VCRR_PC_W12_9146291B38EA9CE1
// Build: dxc -T cs_6_6 -E main -HV 2021 -O3 -Gis -Fo 9146291b38ea9ce1.compute.dxil shaders/native/9146291b38ea9ce1.compute.hlsl
cbuffer Roots : register(b0) { uint4 roots[2]; }
RWByteAddressBuffer arguments : register(u0, space2);

[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    // The root offset counts groups. Both the record index and byte product
    // wrap at 32 bits before the raw-view ceiling is applied.
    uint4 dispatch = roots[1];
    uint record = id.x + (dispatch.z << 6);
    uint bias = (dispatch.w >> 28) & 12u;
    uint address = min(record * dispatch.y, 0x7fffffc0u - bias) + bias;
    arguments.Store4(address, uint4(0, 1, 1, 0));
}
