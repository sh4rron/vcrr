// Layered G-buffer materials. GBUFFER_DIRECT uses the space-2 table,
// GBUFFER_EXTENDED carries the extra interpolants. The default is the
// descriptor-backed table with the compact vertex layout.
// v numbers follow the compact layout where possible. Keep the individual
// multiply-add chains and branch joins in the order of each form-0 program.
#include "gbuffer_words.hlsli"

cbuffer CB0 : register(b0, space0) { uint4 root[5]; }
ByteAddressBuffer descriptors : register(t252, space1);
ByteAddressBuffer strides : register(t255, space1);
ByteAddressBuffer stream3 : register(t3, space1);
ByteAddressBuffer data0 : register(t0, space2);

struct Output {
    float4 pos : SV_Position;
    float4 t0 : TEXCOORD0;
    float4 t1 : TEXCOORD1;
    float4 t2 : TEXCOORD2;
#ifdef GBUFFER_EXTENDED
    float4 t3 : TEXCOORD3;
    float3 t4 : TEXCOORD4;
    float t7 : TEXCOORD7;
    float3 t5 : TEXCOORD5;
    float t8 : TEXCOORD8;
    float3 t6 : TEXCOORD6;
    float t14 : TEXCOORD14;
    float4 t11 : TEXCOORD11;
    float3 t12 : TEXCOORD12;
    float t15 : TEXCOORD15;
    float3 t13 : TEXCOORD13;
    float t16 : TEXCOORD16;
    float4 t17 : TEXCOORD17;
    float4 t18 : TEXCOORD18;
    float3 t19 : TEXCOORD19;
#else
    float3 t4 : TEXCOORD4;
    float4 t3 : TEXCOORD3;
    float4 t5 : TEXCOORD5;
    float2 t7 : TEXCOORD7;
    float4 t8 : TEXCOORD8;
    float3 t9 : TEXCOORD9;
    float3 t11 : TEXCOORD11;
    float3 t13 : TEXCOORD13;
    float4 t14 : TEXCOORD14;
    float4 t15 : TEXCOORD15;
#endif
    nointerpolation uint color0 : COLOR0;
};

[numthreads(128, 1, 1)]
[outputtopology("triangle")]
void main(uint tid : SV_GroupIndex, uint3 group : SV_GroupID,
          out vertices Output verts[128], out indices uint3 tris[128])
{
    uint4 v5 = root[4];
    uint4 v8 = root[2u + v5.y];
#ifdef GBUFFER_EXTENDED
    uint4 v13 = root[3u + v5.y];
    uint v18 = v8.y >> 5u;
    uint v23 = descriptors.Load((v18 << 2u) + 4u);
    uint v34 = buf(v23).base;
    ByteAddressBuffer v31 = ResourceDescriptorHeap[buf(v23).slot];
    uint v36 = v31.Load(20u + v34);
    uint v42 = v8.x >> 5u;
    uint v45 = descriptors.Load((v42 << 2u) + 356u);
    uint v56 = buf(v45).base;
    uint v57 = 0x7fffffc0u - v56;
    uint v10037 = v36 * 48u;
    uint v10038 = (min((v10037 + 28u), v57)) + v56;
    ByteAddressBuffer v10039 = ResourceDescriptorHeap[buf(v45).slot];
    uint v10040 = (min((v10037 | 4u), v57)) + v56;
    uint4 v72 = root[4u + v5.y];
    uint groupIndex = group.x & 0x1ffffffu;
    uint v107;
    if ((v13.y & 0x10000000u) == 0u) {
        uint v89 = descriptors.Load((v18 << 2u) + 12u);
        ByteAddressBuffer v97 = ResourceDescriptorHeap[buf(v89).slot];
        uint v101 = v97.Load(buf(v89).base);
        v107 = (((v101 & 0x1ffffu) > groupIndex) ? groupIndex : 0u);
    } else {
        Buffer<float4> v80 = ResourceDescriptorHeap[(v13.y & 1023u)];
        float4 v81 = v80[(((v13.y >> 6u) & 0x1ffff0u) + groupIndex)];
        uint v84 = WaveReadLaneFirst(asuint(v81.x));
        v107 = (v84 & 65535u);
    }
    uint v110 = v18 << 2u;
    uint v112 = descriptors.Load(v110 + 12u);
    uint v123 = buf(v112).base;
    ByteAddressBuffer v120 = ResourceDescriptorHeap[buf(v112).slot];
    uint2 v124 = v120.Load2(v123);
    uint v127 = (v107 << 4u) | 12u;
    uint v130 = v120.Load(min((v127 + v123), 0x7fffffc0u));
    uint v135 = v120.Load(min(((v127 + 4u) + v123), 0x7fffffc0u));
    uint vertexCount = (v130 & 127u) + 1u;
    uint v142 = ((v124.x << 4u) & 0x1ffff0u) | 12u;
    uint triangleCount = ((v130 >> 7u) & 127u) + 1u;
    uint v10183 = ((v130 << 1u) & 0x10000u) | (v135 >> 16u);

    // Emit indices independently of the vertex path. Both counts include the encoded +1.
    SetMeshOutputCounts(vertexCount, triangleCount);
    if (tid < triangleCount) {
        uint v3191 = descriptors.Load(((v8.y >> 5u) << 2u) + 12u);
        uint v3199 = buf(v3191).base;
        ByteAddressBuffer v3204 = ResourceDescriptorHeap[buf(v3191).slot];
        uint v3206 = v3204.Load((min((((v10183 + tid) << 2u) + v142), (0x7fffffc0u - v3199))) + v3199);
        tris[tid] = triangleIndices(v3206, vertexCount);
    }

    if (tid < vertexCount) {
        // Fetch and decode only the vertices in this meshlet.
        uint4 v147 = stream3.Load4(0u);
        float4 v156 = stream3.Load<float4>(96u);
        float4 v162 = stream3.Load<float4>(112u);
        uint v172 = (tid << 1u) + ((((((v130 << 2u) & 0x10000u) | (v135 & 65535u)) << 1u) + v142) + (v124.y << 2u));
        uint v175 = descriptors.Load(v110 + 12u);
        uint v10041 = (0x7ffffffcu & v172) + (buf(v175).base);
        ByteAddressBuffer v187 = ResourceDescriptorHeap[buf(v175).slot];
        uint v189 = v187.Load(min(v10041, 0x7fffffc0u));
        uint vertexIndex = (1u == ((v172 >> 1u) & 1u)) ? (v189 >> 16u) : (65535u & v189);
        uint2 v202 = stream3.Load2(streamAddress(v147.x, vertexIndex));
        float v214 = mad((float(v202.x >> 8u)), v162.x, v156.x);
        float v215 = mad((float(v202.y >> 16u)), v162.z, v156.z);
        float v216 = mad((float((v202.x & 255u) | ((v202.y << 8u) & 0xffff00u))), v162.y, v156.y);
        uint v10042 = asuint(v214);
        uint v163 = asuint(v156.w);
        uint v224;
        float v225, v226;
        if (v163 == 0u) {
            v224 = v10042;
            v225 = v216;
            v226 = v215;
        } else {
            bool v218 = v163 == 1u;
            v224 = (v218 ? v10042 : asuint(v215));
#else
    uint groupIndex = group.x & 0x1ffffffu;
    uint4 v13 = root[3u + v5.y];
    uint v15 = v13.y & 0x10000000u;
#ifdef GBUFFER_DIRECT
    uint v110 = (v8.y >> 5u) << 2u;
    uint v23 = descriptors.Load(v110 + 4u);
    ByteAddressBuffer v31 = ResourceDescriptorHeap[buf(v23).slot];
    uint v34 = buf(v23).base;
    uint v36 = v31.Load(20u + v34);
    uint v38 = v36 * 48u;
    uint v2780 = (v8.x >> 5u) << 2u;
    uint v45 = descriptors.Load(v2780 + 356u);
    ByteAddressBuffer v53 = ResourceDescriptorHeap[buf(v45).slot];
    uint v56 = buf(v45).base;
    uint v57 = 0x7fffffc0u - v56;
    uint v60 = v53.Load(min((v38 + 28u), v57) + v56);
    uint v64 = v53.Load(min((v38 | 4u), v57) + v56);
    uint4 v72 = root[4u + v5.y];
    uint v107;
    if (v15 == 0u) {
        uint v89 = descriptors.Load(v110 + 12u);
        ByteAddressBuffer v97 = ResourceDescriptorHeap[buf(v89).slot];
        uint v101 = v97.Load(buf(v89).base);
        v107 = (((v101 & 0x1ffffu) > groupIndex) ? groupIndex : 0u);
    } else {
        Buffer<float4> v80 = ResourceDescriptorHeap[(v13.y & 1023u)];
        float4 v81 = v80[(((v13.y >> 6u) & 0x1ffff0u) + groupIndex)];
        uint v84 = WaveReadLaneFirst(asuint(v81.x));
        v107 = (v84 & 65535u);
    }
#else
    uint v18 = v8.y >> 5u;
    uint v23 = descriptors.Load((v18 << 2u) + 4u);
    ByteAddressBuffer v31 = ResourceDescriptorHeap[buf(v23).slot];
    uint v34 = buf(v23).base;
    uint v36 = v31.Load(20u + v34);
    uint v38 = v36 * 48u;
    uint v42 = v8.x >> 5u;
    uint v45 = descriptors.Load((v42 << 2u) + 356u);
    ByteAddressBuffer v53 = ResourceDescriptorHeap[buf(v45).slot];
    uint v56 = buf(v45).base;
    uint v57 = 0x7fffffc0u - v56;
    uint v60 = v53.Load(min((v38 + 28u), v57) + v56);
    uint v64 = v53.Load(min((v38 | 4u), v57) + v56);
    uint4 v72 = root[4u + v5.y];
    uint v107;
    if (v15 == 0u) {
        uint v89 = descriptors.Load((v18 << 2u) + 12u);
        ByteAddressBuffer v97 = ResourceDescriptorHeap[buf(v89).slot];
        uint v101 = v97.Load(buf(v89).base);
        v107 = (((v101 & 0x1ffffu) > groupIndex) ? groupIndex : 0u);
    } else {
        Buffer<float4> v80 = ResourceDescriptorHeap[(v13.y & 1023u)];
        float4 v81 = v80[(((v13.y >> 6u) & 0x1ffff0u) + groupIndex)];
        uint v84 = WaveReadLaneFirst(asuint(v81.x));
        v107 = (v84 & 65535u);
    }
    uint v110 = v18 << 2u;
#endif
    uint v112 = descriptors.Load(v110 + 12u);
    ByteAddressBuffer v120 = ResourceDescriptorHeap[buf(v112).slot];
    uint v123 = buf(v112).base;
    uint2 v124 = v120.Load2(v123);
    uint v127 = (v107 << 4u) | 12u;
    uint v130 = v120.Load(min((v127 + v123), 0x7fffffc0u));
    uint v135 = v120.Load(min(((v127 + 4u) + v123), 0x7fffffc0u));
    uint vertexCount = (v130 & 127u) + 1u;
    uint v142 = ((v124.x << 4u) & 0x1ffff0u) | 12u;
    uint triangleCount = ((v130 >> 7u) & 127u) + 1u;

    // Emit indices independently of the vertex path. Both counts include the encoded +1.
    SetMeshOutputCounts(vertexCount, triangleCount);
    if (tid < triangleCount) {
        uint v3187 = (((((v130 << 1u) & 0x10000u) | (v135 >> 16u)) + tid) << 2u) + v142;
#ifdef GBUFFER_DIRECT
        uint v3206 = v120.Load((min(v3187, (0x7fffffc0u - v123))) + v123);
#else
        uint v3191 = descriptors.Load(((v8.y >> 5u) << 2u) + 12u);
        uint v3199 = buf(v3191).base;
        ByteAddressBuffer v3204 = ResourceDescriptorHeap[buf(v3191).slot];
        uint v3206 = v3204.Load((min(v3187, (0x7fffffc0u - v3199))) + v3199);
#endif
        tris[tid] = triangleIndices(v3206, vertexCount);
    }

    if (tid < vertexCount) {
        // Fetch and decode only the vertices in this meshlet.
        uint4 v147 = stream3.Load4(0u);
        float4 v156 = stream3.Load<float4>(96u);
        float4 v162 = stream3.Load<float4>(112u);
        uint v163 = asuint(v156.w);
        uint v172 = (tid << 1u) + ((((((v130 << 2u) & 0x10000u) | (v135 & 65535u)) << 1u) + v142) + (v124.y << 2u));
#ifdef GBUFFER_DIRECT
        uint v189 = v120.Load(min(((0x7ffffffcu & v172) + v123), 0x7fffffc0u));
#else
        uint v175 = descriptors.Load(v110 + 12u);
        ByteAddressBuffer v187 = ResourceDescriptorHeap[buf(v175).slot];
        uint v188 = min(((0x7ffffffcu & v172) + (buf(v175).base)), 0x7fffffc0u);
        uint v189 = v187.Load(v188);
#endif
        uint vertexIndex = (1u == ((v172 >> 1u) & 1u)) ? (v189 >> 16u) : (65535u & v189);
        uint2 v202 = stream3.Load2(streamAddress(v147.x, vertexIndex));
        float v214 = mad((float(v202.x >> 8u)), v162.x, v156.x);
        float v215 = mad((float(v202.y >> 16u)), v162.z, v156.z);
        float v216 = mad((float((v202.x & 255u) | ((v202.y << 8u) & 0xffff00u))), v162.y, v156.y);
        float v224, v225, v226;
        if (v163 == 0u) {
            v224 = v214;
            v225 = v216;
            v226 = v215;
        } else {
            bool v218 = v163 == 1u;
            v224 = (v218 ? v214 : v215);
#endif
            v225 = (v218 ? v215 : v216);
            v226 = (v218 ? v216 : v214);
        }
        uint v231 = streamAddress(v147.y, vertexIndex);
        float v264, v265, v266;
        if ((v147.y & 15u) != 6u) {
            float3 v259 = stream3.Load<float3>(v231);
            v264 = v259.x;
            v265 = v259.y;
            v266 = v259.z;
        } else {
            uint v235 = stream3.Load(v231);
            v264 = (unorm8(v235 & 255u));
            v265 = (unorm8((v235 >> 8u) & 255u));
            v266 = (unorm8((v235 >> 16u) & 255u));
        }
#ifdef GBUFFER_EXTENDED
        uint2 v267 = stream3.Load2(44u);
        uint v275 = stream3.Load(streamAddress(v267.y, vertexIndex));
        float v287 = unorm8(v275 >> 24u);
        uint v288 = streamAddress(v147.w, vertexIndex);
        float v336, v337;
        if ((v147.w & 15u) != 2u) {
            uint v296 = stream3.Load(v288);
            float v333 = v162.w * (unpackSigned(asuint(asint(v296 & 0xffff0000u) >> 16u)));
            v336 = (v162.w * (unpackSigned(asuint(asint(v296 << 16u) >> 16))));
            v337 = v333;
        } else {
            float2 v292 = stream3.Load<float2>(v288);
            v336 = v292.x;
            v337 = v292.y;
        }
        uint v338 = stream3.Load(16u);
        uint v345 = streamAddress(v338, vertexIndex);
        float v392, v393;
        if ((v338 & 15u) != 2u) {
            uint v352 = stream3.Load(v345);
            float v389 = v162.w * (unpackSigned(asuint(asint(v352 & 0xffff0000u) >> 16u)));
            v392 = (v162.w * (unpackSigned(asuint(asint(v352 << 16u) >> 16))));
            v393 = v389;
        } else {
            float2 v348 = stream3.Load<float2>(v345);
            v392 = v348.x;
            v393 = v348.y;
        }
        uint2 v394 = stream3.Load2(56u);
        uint v401 = streamAddress(v394.x, vertexIndex);
        float v3064, v3065;
        if ((v394.x & 15u) != 2u) {
            uint v410 = stream3.Load(v401);
            float v446 = v162.w * (unpackSigned(asuint(asint(v410 & 0xffff0000u) >> 16u)));
            v3064 = (v162.w * (unpackSigned(asuint(asint(v410 << 16u) >> 16))));
            v3065 = v446;
        } else {
            float2 v405 = stream3.Load<float2>(v401);
            v3064 = v405.x;
            v3065 = v405.y;
#else
#ifndef GBUFFER_DIRECT
        uint2 v267 = stream3.Load2(44u);
        uint v275 = stream3.Load(streamAddress(v267.y, vertexIndex));
        float v287 = unorm8(v275 >> 24u);
#endif
        uint v288 = streamAddress(v147.w, vertexIndex);
        uint v336, v337;
        if ((v147.w & 15u) != 2u) {
            uint v296 = stream3.Load(v288);
            uint v332 = asuint(v162.w * (unpackSigned(asuint(asint(v296 << 16u) >> 16))));
            float v333 = v162.w * (unpackSigned(asuint(asint(v296 & 0xffff0000u) >> 16u)));
            v336 = v332;
            v337 = asuint(v333);
        } else {
            uint2 v292 = stream3.Load2(v288);
            v336 = v292.x;
            v337 = v292.y;
        }
        uint v338 = stream3.Load(16u);
        uint v345 = streamAddress(v338, vertexIndex);
        uint v392, v393;
        if ((v338 & 15u) != 2u) {
            uint v352 = stream3.Load(v345);
            uint v388 = asuint(v162.w * (unpackSigned(asuint(asint(v352 << 16u) >> 16))));
            float v389 = v162.w * (unpackSigned(asuint(asint(v352 & 0xffff0000u) >> 16u)));
            v392 = v388;
            v393 = asuint(v389);
        } else {
            uint2 v348 = stream3.Load2(v345);
            v392 = v348.x;
            v393 = v348.y;
        }
        uint2 v394 = stream3.Load2(56u);
        uint v401 = streamAddress(v394.x, vertexIndex);
        float v449;
        uint v450;
        if ((v394.x & 15u) != 2u) {
            uint v410 = stream3.Load(v401);
            float v446 = v162.w * (unpackSigned(asuint(asint(v410 & 0xffff0000u) >> 16u)));
            v449 = (v162.w * (unpackSigned(asuint(asint(v410 << 16u) >> 16))));
            v450 = asuint(v446);
        } else {
            float2 v405 = stream3.Load<float2>(v401);
            v449 = v405.x;
            v450 = asuint(v405.y);
#endif
        }
        uint v455 = streamAddress(v394.y, vertexIndex);
        float v501, v502;
        if ((v394.y & 15u) != 2u) {
            uint v463 = stream3.Load(v455);
            float v499 = v162.w * (unpackSigned(asuint(asint(v463 & 0xffff0000u) >> 16u)));
            v501 = (v162.w * (unpackSigned(asuint(asint(v463 << 16u) >> 16))));
            v502 = v499;
        } else {
            float2 v459 = stream3.Load<float2>(v455);
            v501 = v459.x;
            v502 = v459.y;
        }
        uint v508 = stream3.Load(streamAddress(v147.z, vertexIndex));
        float v646, v647, v648, v649, v650, v651;
        if (0 > asint(v508)) {
#ifdef GBUFFER_EXTENDED
            float v580 = mad(0.0019550342f, (float((v508 >> 10u) & 1023u)), -1.0f);
            float v579 = mad(0.0019550342f, (float(1023u & v508)), -1.0f);
            float v587 = (1.0f - abs(v579)) - abs(v580);
            uint v590 = asuint(saturate(-v587));
            uint v591 = v590 ^ 0x80000000u;
            float v10043 = (asfloat((0.0f <= v580) ? v591 : v590)) + v580;
            float v595 = (asfloat((0.0f <= v579) ? v591 : v590)) + v579;
            float v10044 = mad((float((v508 >> 20u) & 1023u)), 0.0061419215f, -3.1415927f);
            float v10045 = mad(v10044, 0.15915494f, (-(trunc(0.15915494f * v10044))));
            float v10046 = v10045 - round(v10045);
            float v602 = rsqrt(mad(v587, v587, (mad(v595, v595, (v10043 * v10043)))));
            precise float v10047 = v602 * v587;
            float v605 = (v587 == 0.0f) ? 0.0f : v10047;
            precise float v603 = v10043 * v602;
            float v608 = (v10043 == 0.0f) ? 0.0f : v603;
            precise float v606 = v595 * v602;
            float v618 = (v595 == 0.0f) ? 0.0f : v606;
            float v610 = (0.0f <= v605) ? 1.0f : -1.0f;
            precise float v612 = 1.0f / mad(v602, v587, v610);
            precise float v616 = v608 * v612;
            float v10048 = (v608 == 0.0f) ? 0.0f : v616;
            precise float v627 = v612 * v618;
            float v10049 = mad(v10048, v608, -v610);
            float v630 = v10048 * v618;
            float v624 = v10046 * 6.2831855f;
            float v625 = sin(v624);
            float v626 = v610 * v618;
            float v633 = cos(v624);
            float v640 = mad((mad(((v618 == 0.0f) ? 0.0f : v627), v626, -1.0f)), v633, (-(v630 * v625)));
            v646 = v605;
            v647 = v608;
            v648 = v618;
            v649 = v640;
            v650 = (mad(v626, v633, (-(v608 * v625))));
            v651 = (mad((v610 * v630), v633, (-(v10049 * v625))));
        } else {
            float v521 = mad(0.007843138f, (float((v508 >> 8u) & 255u)), -1.0f);
            float v519 = mad(0.007843138f, (float(v508 & 255u)), -1.0f);
            float v530 = (1.0f - abs(v519)) - abs(v521);
            float v525 = mad(0.015748031f, (float((v508 >> 23u) & 127u)), -1.0f);
            float v522 = mad(0.015748031f, (float((v508 >> 16u) & 127u)), -1.0f);
            float v532 = (1.0f - abs(v522)) - abs(v525);
            uint v535 = asuint(saturate(-v530));
            uint v539 = v535 ^ 0x80000000u;
            float v543 = (asfloat((0.0f <= v521) ? v539 : v535)) + v521;
            uint v538 = asuint(saturate(-v532));
#else
            float v579 = mad(0.0019550342f, (float(1023u & v508)), -1.0f);
            float v580 = mad(0.0019550342f, (float((v508 >> 10u) & 1023u)), -1.0f);
            float v581 = mad((float((v508 >> 20u) & 1023u)), 0.0061419215f, -3.1415927f);
            float v585 = 0.15915494f * v581;
            float v587 = (1.0f - abs(v579)) - abs(v580);
            uint v590 = asuint(saturate(-v587));
            uint v591 = v590 ^ 0x80000000u;
            float v595 = (asfloat((0.0f <= v580) ? v591 : v590)) + v580;
            float v598 = (asfloat((0.0f <= v579) ? v591 : v590)) + v579;
            float v602 = rsqrt(mad(v587, v587, (mad(v598, v598, (v595 * v595)))));
            precise float v603 = v602 * v587;
            float v605 = (v587 == 0.0f) ? 0.0f : v603;
            precise float v606 = v595 * v602;
            float v608 = (v595 == 0.0f) ? 0.0f : v606;
            float v610 = (0.0f <= v605) ? 1.0f : -1.0f;
            precise float v612 = 1.0f / mad(v602, v587, v610);
            float v615 = mad(v581, 0.15915494f, (-trunc(v585)));
            precise float v616 = v598 * v602;
            float v618 = (v598 == 0.0f) ? 0.0f : v616;
            precise float v619 = v608 * v612;
            float v621 = (v608 == 0.0f) ? 0.0f : v619;
            float v624 = (v615 - round(v615)) * 6.2831855f;
            float v625 = sin(v624);
            float v626 = v610 * v618;
            precise float v627 = v612 * v618;
            float v630 = v621 * v618;
            float v633 = cos(v624);
            float v640 = mad((mad(((v618 == 0.0f) ? 0.0f : v627), v626, -1.0f)), v633, (-(v630 * v625)));
            v646 = v605;
            v647 = v608;
            v648 = v618;
            v649 = (mad(v626, v633, (-(v608 * v625))));
            v650 = v640;
            v651 = (mad((v610 * v630), v633, (-(mad(v621, v608, -v610) * v625))));
        } else {
            float v519 = mad(0.007843138f, (float(v508 & 255u)), -1.0f);
            float v521 = mad(0.007843138f, (float((v508 >> 8u) & 255u)), -1.0f);
            float v522 = mad(0.015748031f, (float((v508 >> 16u) & 127u)), -1.0f);
            float v525 = mad(0.015748031f, (float((v508 >> 23u) & 127u)), -1.0f);
            float v530 = (1.0f - abs(v519)) - abs(v521);
            float v532 = (1.0f - abs(v522)) - abs(v525);
            uint v535 = asuint(saturate(-v530));
            uint v538 = asuint(saturate(-v532));
            uint v539 = v535 ^ 0x80000000u;
            float v543 = (asfloat((0.0f <= v521) ? v539 : v535)) + v521;
#endif
            uint v544 = v538 ^ 0x80000000u;
            float v548 = (asfloat((0.0f <= v525) ? v544 : v538)) + v525;
            float v553 = (asfloat((0.0f <= v519) ? v539 : v535)) + v519;
            float v557 = (asfloat((0.0f <= v522) ? v544 : v538)) + v522;
            float v561 = max((mad(v530, v530, (mad(v553, v553, (v543 * v543))))), 1.1754944e-38f);
            float v562 = rsqrt(v561);
            float v564 = max((mad(v532, v532, (mad(v557, v557, (v548 * v548))))), 1.1754944e-38f);
            float v565 = rsqrt(v564);
            v646 = (v562 * v530);
            v647 = (v543 * v562);
            v648 = (v553 * v562);
#ifdef GBUFFER_EXTENDED
            v649 = (v557 * v565);
            v650 = (v565 * v532);
            v651 = (v548 * v565);
        }
        uint v657 = stream3.Load(streamAddress(v267.x, vertexIndex));
        uint v659 = v657 & 1023u;
        float v660 = float(v659);
        precise float v662 = v660 * 9.546065e-07f;
        precise float v661 = v660 * 0.0009765625f;
        precise float v663 = v661 + v662;
        float v665 = (v659 == 1023u) ? 1.0f : v663;
        uint v666 = (v657 >> 10u) & 1023u;
        float v667 = float(v666);
        precise float v669 = v667 * 9.546065e-07f;
        precise float v668 = v667 * 0.0009765625f;
        precise float v670 = v668 + v669;
        float v672 = (v666 == 1023u) ? 1.0f : v670;
        uint v673 = (v657 >> 20u) & 1023u;
        float v674 = float(v673);
        precise float v676 = v674 * 9.546065e-07f;
        precise float v675 = v674 * 0.0009765625f;
        precise float v677 = v675 + v676;
        float v679 = (v673 == 1023u) ? 1.0f : v677;
        uint v680 = v657 >> 30u;
        float v681 = float(v680);
        precise float v683 = v681 * 0.0013020834f;
        precise float v682 = v681 * 0.33203125f;
        precise float v684 = v682 + v683;
        float v686 = (v680 == 3u) ? 1.0f : v684;
        uint v688 = descriptors.Load(v110);
        ByteAddressBuffer v696 = ResourceDescriptorHeap[buf(v688).slot];
        uint v701 = v696.Load(84u + (buf(v688).base));
        uint v706 = (v701 << 4u) & 0xffffff0u;
        uint v704 = v701 & 0x3000000u;
        uint v750;
        if (v704 != 0u) {
            uint v733 = descriptors.Load((v42 << 2u) + 336u);
            uint v746 = min((v706 + (buf(v733).base)), 0x7fffffc0u);
            ByteAddressBuffer v741 = ResourceDescriptorHeap[buf(v733).slot];
            uint v747 = v741.Load(v746);
            v750 = v747;
        } else {
            uint v714 = descriptors.Load((v42 << 2u) + 132u);
            uint v727 = min((v706 + (buf(v714).base)), 0x7fffffc0u);
            ByteAddressBuffer v722 = ResourceDescriptorHeap[buf(v714).slot];
            uint v728 = v722.Load(v727);
            v750 = v728;
        }
        uint v751 = v701 & 0x40000000u;
        bool v756 = ((v701 >> 28u) & 1u) == 1u;
        uint v770, v771;
        if ((v701 & 0x20000000u) == 0u) {
            uint v767, v768;
            if (v756) {
                v767 = 4u;
                v768 = (v751 >> 27u);
            } else {
                v767 = 8u;
                v768 = ((((v701 >> 30u) & 1u) == 1u) ? 12u : 0u);
            }
            v770 = v767;
            v771 = v768;
        } else {
            v770 = 12u;
            v771 = (v751 >> 26u);
        }
        bool v772 = v704 == 0u;
        bool v773 = ((v701 >> 29u) & 1u) == 1u;
        uint v776 = ((v770 * vertexIndex) + v706) + 32u;
        uint v957, v958, v959, v961, v963, v964, v965, v966;
        bool v960;
        if (v773) {
            uint v950, v951, v952;
            if (v772) {
                uint v931 = descriptors.Load((v42 << 2u) + 132u);
                uint v944 = min((v776 + (buf(v931).base)), 0x7fffffc0u);
                ByteAddressBuffer v943 = ResourceDescriptorHeap[buf(v931).slot];
                uint3 v945 = v943.Load3(v944);
                v950 = v945.x;
                v951 = v945.y;
                v952 = v945.z;
            } else {
                uint v910 = descriptors.Load((v42 << 2u) + 336u);
                uint v923 = min((v776 + (buf(v910).base)), 0x7fffffc0u);
                ByteAddressBuffer v922 = ResourceDescriptorHeap[buf(v910).slot];
#else
            v649 = (v565 * v532);
            v650 = (v557 * v565);
            v651 = (v548 * v565);
        }
#ifdef GBUFFER_DIRECT
        uint v10000 = stream3.Load(44u);
        uint v687 = (v508 >> 30u) & 1u;
        uint v10001 = descriptors.Load(v110);
        ByteAddressBuffer v10002 = ResourceDescriptorHeap[buf(v10001).slot];
        uint v10003 = buf(v10001).base;
        uint v701 = v10002.Load(84u + v10003);
        uint v657 = stream3.Load(streamAddress(v10000, vertexIndex));
#else
        uint v657 = stream3.Load(streamAddress(v267.x, vertexIndex));
#endif
        uint v659 = v657 & 1023u;
        float v660 = float(v659);
        precise float v661 = v660 * 0.0009765625f;
        precise float v662 = v660 * 9.546065e-07f;
        precise float v663 = v661 + v662;
        float v665 = (v659 == 1023u) ? 1.0f : v663;
        uint v666 = (v657 >> 10u) & 1023u;
        float v667 = float(v666);
        precise float v668 = v667 * 0.0009765625f;
        precise float v669 = v667 * 9.546065e-07f;
        precise float v670 = v668 + v669;
        float v672 = (v666 == 1023u) ? 1.0f : v670;
        uint v673 = (v657 >> 20u) & 1023u;
        float v674 = float(v673);
        precise float v675 = v674 * 0.0009765625f;
        precise float v676 = v674 * 9.546065e-07f;
        precise float v677 = v675 + v676;
#ifdef GBUFFER_DIRECT
        uint v680 = v657 >> 30u;
        float v681 = float(v680);
        precise float v682 = v681 * 0.33203125f;
        precise float v683 = v681 * 0.0013020834f;
        precise float v684 = v682 + v683;
        uint v704 = v701 & 0x3000000u;
        uint v706 = (v701 << 4u) & 0xffffff0u;
        float v710 = mad(((v680 == 3u) ? 1.0f : v684), 2.0f, -1.0f);
        float v709 = mad(((v673 == 1023u) ? 1.0f : v677), 2.0f, -1.0f);
        float v708 = mad(v672, 2.0f, -1.0f);
        float v707 = mad(v665, 2.0f, -1.0f);
        uint v750;
        if (v704 != 0u) {
            uint v733 = descriptors.Load(v2780 + 336u);
            ByteAddressBuffer v741 = ResourceDescriptorHeap[buf(v733).slot];
            uint v746 = min((v706 + (buf(v733).base)), 0x7fffffc0u);
            uint v747 = v741.Load(v746);
            v750 = v747;
        } else {
            uint v714 = descriptors.Load(v2780 + 132u);
#else
        float v679 = (v673 == 1023u) ? 1.0f : v677;
        uint v680 = v657 >> 30u;
        float v681 = float(v680);
        precise float v682 = v681 * 0.33203125f;
        precise float v683 = v681 * 0.0013020834f;
        precise float v684 = v682 + v683;
        float v686 = (v680 == 3u) ? 1.0f : v684;
        uint v687 = (v508 >> 30u) & 1u;
        uint v688 = descriptors.Load(v110);
        ByteAddressBuffer v696 = ResourceDescriptorHeap[buf(v688).slot];
        uint v701 = v696.Load(84u + (buf(v688).base));
        uint v704 = v701 & 0x3000000u;
        uint v706 = (v701 << 4u) & 0xffffff0u;
        float v707 = mad(v665, 2.0f, -1.0f);
        float v708 = mad(v672, 2.0f, -1.0f);
        float v709 = mad(v679, 2.0f, -1.0f);
        float v710 = mad(v686, 2.0f, -1.0f);
        uint v750;
        if (v704 != 0u) {
            uint v733 = descriptors.Load((v42 << 2u) + 336u);
            ByteAddressBuffer v741 = ResourceDescriptorHeap[buf(v733).slot];
            uint v746 = min((v706 + (buf(v733).base)), 0x7fffffc0u);
            uint v747 = v741.Load(v746);
            v750 = v747;
        } else {
            uint v714 = descriptors.Load((v42 << 2u) + 132u);
#endif
            ByteAddressBuffer v722 = ResourceDescriptorHeap[buf(v714).slot];
            uint v727 = min((v706 + (buf(v714).base)), 0x7fffffc0u);
            uint v728 = v722.Load(v727);
            v750 = v728;
        }
        uint v751 = v701 & 0x40000000u;
        uint v752 = (v701 >> 30u) & 1u;
        uint v754 = (v701 >> 29u) & 1u;
        bool v756 = ((v701 >> 28u) & 1u) == 1u;
        uint v770, v771;
        if ((v701 & 0x20000000u) == 0u) {
            uint v767, v768;
            if (v756) {
                v767 = 4u;
                v768 = (v751 >> 27u);
            } else {
                v767 = 8u;
                v768 = ((v752 == 1u) ? 12u : 0u);
            }
            v770 = v767;
            v771 = v768;
        } else {
            v770 = 12u;
            v771 = (v751 >> 26u);
        }
        bool v772 = v704 == 0u;
        bool v773 = v754 == 1u;
        uint v776 = ((v770 * vertexIndex) + v706) + 32u;
        uint v957, v958, v959, v961, v963, v964, v965, v966;
        bool v960;
        if (v773) {
            uint v950, v951, v952;
            if (v772) {
#ifdef GBUFFER_DIRECT
                uint v931 = descriptors.Load(v2780 + 132u);
                ByteAddressBuffer v943 = ResourceDescriptorHeap[buf(v931).slot];
                uint v944 = min((v776 + (buf(v931).base)), 0x7fffffc0u);
                uint3 v945 = v943.Load3(v944);
                v950 = v945.x;
                v951 = v945.y;
                v952 = v945.z;
            } else {
                uint v910 = descriptors.Load(v2780 + 336u);
#else
                uint v931 = descriptors.Load((v42 << 2u) + 132u);
                ByteAddressBuffer v943 = ResourceDescriptorHeap[buf(v931).slot];
                uint v944 = min((v776 + (buf(v931).base)), 0x7fffffc0u);
                uint3 v945 = v943.Load3(v944);
                v950 = v945.x;
                v951 = v945.y;
                v952 = v945.z;
            } else {
                uint v910 = descriptors.Load((v42 << 2u) + 336u);
#endif
                ByteAddressBuffer v922 = ResourceDescriptorHeap[buf(v910).slot];
                uint v923 = min((v776 + (buf(v910).base)), 0x7fffffc0u);
#endif
                uint3 v924 = v922.Load3(v923);
                v950 = v924.x;
                v951 = v924.y;
                v952 = v924.z;
            }
            v957 = v950;
            v958 = v951;
            v959 = v952;
            v960 = (0xffffffffu == ((v951 & v950) & v952));
            v961 = v960 ? 1u : 0u;
            v963 = v957;
            v964 = v958;
            v965 = v959;
            v966 = v961;
        } else {
            if (v756) {
                uint v882;
                if (v772) {
#ifdef GBUFFER_EXTENDED
                    uint v865 = descriptors.Load((v42 << 2u) + 132u);
                    uint v878 = min((v776 + (buf(v865).base)), 0x7fffffc0u);
                    ByteAddressBuffer v877 = ResourceDescriptorHeap[buf(v865).slot];
                    uint v879 = v877.Load(v878);
                    v882 = v879;
                } else {
                    uint v846 = descriptors.Load((v42 << 2u) + 336u);
                    uint v859 = min((v776 + (buf(v846).base)), 0x7fffffc0u);
                    ByteAddressBuffer v858 = ResourceDescriptorHeap[buf(v846).slot];
                    uint v860 = v858.Load(v859);
                    v882 = v860;
                }
                precise float v892 = 0.0009775171f * (float((v882 >> 20u) & 1023u));
                precise float v894 = v892 + v892;
                precise float v897 = 3.0f * v894;
                precise float v898 = v897 + -3.0f;
                uint v893 = asuint(v898);
                precise float v10050 = 0.0009775171f * (float((v882 >> 10u) & 1023u));
                precise float v895 = v10050 + v10050;
                precise float v900 = 3.0f * v895;
                precise float v901 = v900 + -3.0f;
                precise float v10051 = 0.0009775171f * (float(1023u & v882));
                precise float v896 = v10051 + v10051;
                precise float v903 = 3.0f * v896;
                precise float v904 = v903 + -3.0f;
                v963 = asuint(v904);
                v964 = asuint(v901);
                v965 = v893;
                v966 = ((0xffffffffu == v882) ? 1u : 0u);
            } else {
                uint v820, v821;
                if (v772) {
                    uint v802 = descriptors.Load((v42 << 2u) + 132u);
                    uint v815 = min((v776 + (buf(v802).base)), 0x7fffffc0u);
                    ByteAddressBuffer v814 = ResourceDescriptorHeap[buf(v802).slot];
                    uint2 v816 = v814.Load2(v815);
                    v820 = v816.x;
                    v821 = v816.y;
                } else {
                    uint v782 = descriptors.Load((v42 << 2u) + 336u);
                    uint v795 = min((v776 + (buf(v782).base)), 0x7fffffc0u);
                    ByteAddressBuffer v794 = ResourceDescriptorHeap[buf(v782).slot];
                    uint2 v796 = v794.Load2(v795);
                    v820 = v796.x;
                    v821 = v796.y;
                }
                precise float v833 = 9.155413e-05f * (float(v821 >> 16u));
                precise float v834 = v833 + -3.0f;
                precise float v836 = 3.576279e-07f * (float((v820 & 255u) | ((v821 << 8u) & 0xffff00u)));
                precise float v837 = v836 + -3.0f;
                precise float v839 = 3.576279e-07f * (float(v820 >> 8u));
                precise float v840 = v839 + -3.0f;
                v957 = asuint(v840);
                v958 = asuint(v837);
                v959 = asuint(v834);
                v960 = (0xffffffffu == (v821 & v820));
                v961 = v960 ? 1u : 0u;
                v963 = v957;
                v964 = v958;
                v965 = v959;
                v966 = v961;
            }
        }
        float v10162, v10163, v10164, v10165, v10166, v10167, v10168, v10169;
        float v10170, v10171, v10172, v10173, v10174, v10175, v10176, v10177;
        float v3071, v3072, v3073, v3074, v10178, v10179, v10180, v10181;
        float v3075, v3076, v3077, v3078, v3079, v3080, v3081, v3082;
        float v3084, v3085, v3086, v3087, v3088, v3089, v3090, v3091;
        float v3092, v3093, v3094, v3095, v3096, v3097, v3098, v3099;
        float v3100, v3101, v3102, v3103, v3104, v3105;
        uint v10182, v3083;
        if (0u == v966) {
            uint v974 = (v706 + ((v770 * v750) + 32u)) + (v771 * vertexIndex);
            uint v975 = v974 + 4u;
            float v1133, v1134, v1135;
            if (v773) {
                if (v772) {
                    uint v1113 = descriptors.Load((v42 << 2u) + 132u);
                    uint v1121 = buf(v1113).base;
                    ByteAddressBuffer v1126 = ResourceDescriptorHeap[buf(v1113).slot];
                    float3 v1128 = v1126.Load<float3>((min(v975, (0x7fffffc0u - v1121))) + v1121);
                    v1133 = v1128.x;
                    v1134 = v1128.y;
                    v1135 = v1128.z;
                } else {
                    uint v1091 = descriptors.Load((v42 << 2u) + 336u);
#else
#ifdef GBUFFER_DIRECT
                    uint v865 = descriptors.Load(v2780 + 132u);
                    ByteAddressBuffer v877 = ResourceDescriptorHeap[buf(v865).slot];
                    uint v878 = min((v776 + (buf(v865).base)), 0x7fffffc0u);
                    uint v879 = v877.Load(v878);
                    v882 = v879;
                } else {
                    uint v846 = descriptors.Load(v2780 + 336u);
#else
                    uint v865 = descriptors.Load((v42 << 2u) + 132u);
                    ByteAddressBuffer v877 = ResourceDescriptorHeap[buf(v865).slot];
                    uint v878 = min((v776 + (buf(v865).base)), 0x7fffffc0u);
                    uint v879 = v877.Load(v878);
                    v882 = v879;
                } else {
                    uint v846 = descriptors.Load((v42 << 2u) + 336u);
#endif
                    ByteAddressBuffer v858 = ResourceDescriptorHeap[buf(v846).slot];
                    uint v859 = min((v776 + (buf(v846).base)), 0x7fffffc0u);
                    uint v860 = v858.Load(v859);
                    v882 = v860;
                }
                precise float v890 = 0.0009775171f * (float(1023u & v882));
                precise float v891 = 0.0009775171f * (float((v882 >> 10u) & 1023u));
                precise float v892 = 0.0009775171f * (float((v882 >> 20u) & 1023u));
                uint v893 = (0xffffffffu == v882) ? 1u : 0u;
                precise float v894 = v890 + v890;
                precise float v895 = v891 + v891;
                precise float v896 = v892 + v892;
                precise float v897 = 3.0f * v894;
                precise float v898 = v897 + -3.0f;
                precise float v900 = 3.0f * v895;
                precise float v901 = v900 + -3.0f;
                precise float v903 = 3.0f * v896;
                precise float v904 = v903 + -3.0f;
                v963 = asuint(v898);
                v964 = asuint(v901);
                v965 = asuint(v904);
                v966 = v893;
            } else {
                uint v820, v821;
                if (v772) {
#ifdef GBUFFER_DIRECT
                    uint v802 = descriptors.Load(v2780 + 132u);
                    ByteAddressBuffer v814 = ResourceDescriptorHeap[buf(v802).slot];
                    uint v815 = min((v776 + (buf(v802).base)), 0x7fffffc0u);
                    uint2 v816 = v814.Load2(v815);
                    v820 = v816.x;
                    v821 = v816.y;
                } else {
                    uint v782 = descriptors.Load(v2780 + 336u);
#else
                    uint v802 = descriptors.Load((v42 << 2u) + 132u);
                    ByteAddressBuffer v814 = ResourceDescriptorHeap[buf(v802).slot];
                    uint v815 = min((v776 + (buf(v802).base)), 0x7fffffc0u);
                    uint2 v816 = v814.Load2(v815);
                    v820 = v816.x;
                    v821 = v816.y;
                } else {
                    uint v782 = descriptors.Load((v42 << 2u) + 336u);
#endif
                    ByteAddressBuffer v794 = ResourceDescriptorHeap[buf(v782).slot];
                    uint v795 = min((v776 + (buf(v782).base)), 0x7fffffc0u);
                    uint2 v796 = v794.Load2(v795);
                    v820 = v796.x;
                    v821 = v796.y;
                }
                bool v832 = 0xffffffffu == (v821 & v820);
                precise float v833 = 3.576279e-07f * (float(v820 >> 8u));
                precise float v834 = v833 + -3.0f;
                precise float v836 = 3.576279e-07f * (float((v820 & 255u) | ((v821 << 8u) & 0xffff00u)));
                precise float v837 = v836 + -3.0f;
                precise float v839 = 9.155413e-05f * (float(v821 >> 16u));
                precise float v840 = v839 + -3.0f;
                v957 = asuint(v834);
                v958 = asuint(v837);
                v959 = asuint(v840);
                v960 = v832;
                v961 = v960 ? 1u : 0u;
                v963 = v957;
                v964 = v958;
                v965 = v959;
                v966 = v961;
            }
        }
        float v3071, v3072, v3073, v3074, v3075, v3076, v3077, v3085;
        float v3086, v3087, v3088, v3092, v3093, v3094, v3095;
        uint v3078, v3079, v3080, v3081, v3082, v3083, v3084, v3089;
        uint v3090, v3091, v3096, v3097, v3098, v3099, v3100, v3101;
        uint v3102, v3103, v3104, v3105, v3106, v3107, v3108, v3109;
        uint v3110, v3111, v3112, v3113, v3114, v3115, v3116, v3117;
        uint v3118, v3119, v3120, v3121;
        if (0u == v966) {
            uint v974 = (v706 + ((v770 * v750) + 32u)) + (v771 * vertexIndex);
            uint v975 = v974 + 4u;
            float v1133, v1134, v1135;
            if (v773) {
                if (v772) {
#ifdef GBUFFER_DIRECT
                    uint v1113 = descriptors.Load(v2780 + 132u);
                    uint v1121 = buf(v1113).base;
                    ByteAddressBuffer v1126 = ResourceDescriptorHeap[buf(v1113).slot];
                    float3 v1128 = v1126.Load<float3>((min(v975, (0x7fffffc0u - v1121))) + v1121);
                    v1133 = v1128.x;
                    v1134 = v1128.y;
                    v1135 = v1128.z;
                } else {
                    uint v1091 = descriptors.Load(v2780 + 336u);
#else
                    uint v1113 = descriptors.Load((v42 << 2u) + 132u);
                    uint v1121 = buf(v1113).base;
                    ByteAddressBuffer v1126 = ResourceDescriptorHeap[buf(v1113).slot];
                    float3 v1128 = v1126.Load<float3>((min(v975, (0x7fffffc0u - v1121))) + v1121);
                    v1133 = v1128.x;
                    v1134 = v1128.y;
                    v1135 = v1128.z;
                } else {
                    uint v1091 = descriptors.Load((v42 << 2u) + 336u);
#endif
#endif
                    uint v1099 = buf(v1091).base;
                    ByteAddressBuffer v1104 = ResourceDescriptorHeap[buf(v1091).slot];
                    float3 v1106 = v1104.Load<float3>((min(v975, (0x7fffffc0u - v1099))) + v1099);
                    v1133 = v1106.x;
                    v1134 = v1106.y;
                    v1135 = v1106.z;
                }
            } else {
                if (v756) {
                    uint v1077;
                    if (v772) {
#ifdef GBUFFER_EXTENDED
                        uint v1059 = descriptors.Load((v42 << 2u) + 132u);
                        uint v1067 = buf(v1059).base;
                        ByteAddressBuffer v1072 = ResourceDescriptorHeap[buf(v1059).slot];
                        uint v1074 = v1072.Load((min(v975, (0x7fffffc0u - v1067))) + v1067);
                        v1077 = v1074;
                    } else {
                        uint v1039 = descriptors.Load((v42 << 2u) + 336u);
#elif defined(GBUFFER_DIRECT)
                        uint v1059 = descriptors.Load(v2780 + 132u);
                        uint v1067 = buf(v1059).base;
                        ByteAddressBuffer v1072 = ResourceDescriptorHeap[buf(v1059).slot];
                        uint v1074 = v1072.Load((min(v975, (0x7fffffc0u - v1067))) + v1067);
                        v1077 = v1074;
                    } else {
                        uint v1039 = descriptors.Load(v2780 + 336u);
#else
                        uint v1059 = descriptors.Load((v42 << 2u) + 132u);
                        uint v1067 = buf(v1059).base;
                        ByteAddressBuffer v1072 = ResourceDescriptorHeap[buf(v1059).slot];
                        uint v1074 = v1072.Load((min(v975, (0x7fffffc0u - v1067))) + v1067);
                        v1077 = v1074;
                    } else {
                        uint v1039 = descriptors.Load((v42 << 2u) + 336u);
#endif
                        uint v1047 = buf(v1039).base;
                        ByteAddressBuffer v1052 = ResourceDescriptorHeap[buf(v1039).slot];
                        uint v1054 = v1052.Load((min(v975, (0x7fffffc0u - v1047))) + v1047);
                        v1077 = v1054;
                    }
                    v1133 = (mad(0.0058651026f, (float(1023u & v1077)), -3.0f));
                    v1134 = (mad(0.0058651026f, (float((v1077 >> 10u) & 1023u)), -3.0f));
                    v1135 = (mad(0.0058651026f, (float((v1077 >> 20u) & 1023u)), -3.0f));
                } else {
                    uint v1021, v1022;
                    if (v772) {
#ifdef GBUFFER_EXTENDED
                        uint v1002 = descriptors.Load((v42 << 2u) + 132u);
                        uint v1010 = buf(v1002).base;
                        ByteAddressBuffer v1015 = ResourceDescriptorHeap[buf(v1002).slot];
                        uint2 v1017 = v1015.Load2((min(v975, (0x7fffffc0u - v1010))) + v1010);
                        v1021 = v1017.x;
                        v1022 = v1017.y;
                    } else {
                        uint v981 = descriptors.Load((v42 << 2u) + 336u);
#elif defined(GBUFFER_DIRECT)
                        uint v1002 = descriptors.Load(v2780 + 132u);
                        uint v1010 = buf(v1002).base;
                        ByteAddressBuffer v1015 = ResourceDescriptorHeap[buf(v1002).slot];
                        uint2 v1017 = v1015.Load2((min(v975, (0x7fffffc0u - v1010))) + v1010);
                        v1021 = v1017.x;
                        v1022 = v1017.y;
                    } else {
                        uint v981 = descriptors.Load(v2780 + 336u);
#else
                        uint v1002 = descriptors.Load((v42 << 2u) + 132u);
                        uint v1010 = buf(v1002).base;
                        ByteAddressBuffer v1015 = ResourceDescriptorHeap[buf(v1002).slot];
                        uint2 v1017 = v1015.Load2((min(v975, (0x7fffffc0u - v1010))) + v1010);
                        v1021 = v1017.x;
                        v1022 = v1017.y;
                    } else {
                        uint v981 = descriptors.Load((v42 << 2u) + 336u);
#endif
                        uint v989 = buf(v981).base;
                        ByteAddressBuffer v994 = ResourceDescriptorHeap[buf(v981).slot];
                        uint2 v996 = v994.Load2((min(v975, (0x7fffffc0u - v989))) + v989);
                        v1021 = v996.x;
                        v1022 = v996.y;
                    }
                    float v1034 = mad(3.576279e-07f, (float((v1021 & 255u) | ((v1022 << 8u) & 0xffff00u))), -3.0f);
                    v1133 = (mad(3.576279e-07f, (float(v1021 >> 8u)), -3.0f));
                    v1134 = v1034;
                    v1135 = (mad(9.155413e-05f, (float(v1022 >> 16u)), -3.0f));
                }
            }
            uint v1177;
            if (v772) {
#ifdef GBUFFER_EXTENDED
                uint v1159 = descriptors.Load((v42 << 2u) + 132u);
                uint v1167 = buf(v1159).base;
                ByteAddressBuffer v1172 = ResourceDescriptorHeap[buf(v1159).slot];
                uint v1174 = v1172.Load((min(v974, (0x7fffffc0u - v1167))) + v1167);
                v1177 = v1174;
            } else {
                uint v1139 = descriptors.Load((v42 << 2u) + 336u);
                uint v1147 = buf(v1139).base;
                ByteAddressBuffer v1152 = ResourceDescriptorHeap[buf(v1139).slot];
                uint v1154 = v1152.Load((min(v974, (0x7fffffc0u - v1147))) + v1147);
                v1177 = v1154;
            }
            float v1314, v1315, v1316, v1317, v1318, v1319;
            if (0 > asint(v1177)) {
                float v1248 = mad(0.0019550342f, (float((v1177 >> 10u) & 1023u)), -1.0f);
                float v1247 = mad(0.0019550342f, (float(1023u & v1177)), -1.0f);
                float v1255 = (1.0f - abs(v1247)) - abs(v1248);
                uint v1259 = asuint(saturate(-v1255));
                uint v1262 = v1259 ^ 0x80000000u;
                float v1266 = (asfloat((0.0f <= v1248) ? v1262 : v1259)) + v1248;
                float v1269 = (asfloat((0.0f <= v1247) ? v1262 : v1259)) + v1247;
                float v1273 = rsqrt(mad(v1255, v1255, (mad(v1269, v1269, (v1266 * v1266)))));
                precise float v1274 = v1273 * v1255;
                float v1276 = (v1255 == 0.0f) ? 0.0f : v1274;
                precise float v1277 = v1266 * v1273;
                float v1279 = (v1266 == 0.0f) ? 0.0f : v1277;
                float v10052 = mad((float((v1177 >> 20u) & 1023u)), 0.0061419215f, -3.1415927f);
                float v10053 = mad(v10052, 0.15915494f, (-(trunc(0.15915494f * v10052))));
                precise float v1284 = v1269 * v1273;
                float v1286 = (v1269 == 0.0f) ? 0.0f : v1284;
                float v1289 = (0.0f <= v1276) ? 1.0f : -1.0f;
                precise float v1292 = 1.0f / mad(v1273, v1255, v1289);
                precise float v1293 = v1279 * v1292;
                float v1295 = (v1279 == 0.0f) ? 0.0f : v1293;
                precise float v1296 = v1292 * v1286;
                float v10054 = mad(v1295, v1279, -v1289);
                float v1299 = v1295 * v1286;
                float v10055 = (v10053 - round(v10053)) * 6.2831855f;
                float v1283 = sin(v10055);
                float v1291 = v1289 * v1286;
                float v1288 = cos(v10055);
                float v1308 = mad((mad(((v1286 == 0.0f) ? 0.0f : v1296), v1291, -1.0f)), v1288, (-(v1299 * v1283)));
                v1314 = v1286;
                v1315 = v1308;
                v1316 = v1276;
                v1317 = v1279;
                v1318 = (mad(v1291, v1288, (-(v1279 * v1283))));
                v1319 = (mad((v1289 * v1299), v1288, (-(v10054 * v1283))));
            } else {
                float v1189 = mad(0.007843138f, (float((v1177 >> 8u) & 255u)), -1.0f);
                float v1187 = mad(0.007843138f, (float(v1177 & 255u)), -1.0f);
                float v1198 = (1.0f - abs(v1187)) - abs(v1189);
                float v1193 = mad(0.015748031f, (float((v1177 >> 23u) & 127u)), -1.0f);
                float v1190 = mad(0.015748031f, (float((v1177 >> 16u) & 127u)), -1.0f);
                float v1200 = (1.0f - abs(v1190)) - abs(v1193);
                uint v1203 = asuint(saturate(-v1198));
                uint v1207 = v1203 ^ 0x80000000u;
                float v1211 = (asfloat((0.0f <= v1189) ? v1207 : v1203)) + v1189;
                uint v1206 = asuint(saturate(-v1200));
                uint v1212 = v1206 ^ 0x80000000u;
                float v1216 = (asfloat((0.0f <= v1193) ? v1212 : v1206)) + v1193;
                float v1220 = (asfloat((0.0f <= v1187) ? v1207 : v1203)) + v1187;
                float v1224 = (asfloat((0.0f <= v1190) ? v1212 : v1206)) + v1190;
                float v1230 = max((mad(v1198, v1198, (mad(v1220, v1220, (v1211 * v1211))))), 1.1754944e-38f);
                float v1231 = rsqrt(v1230);
                float v1232 = max((mad(v1200, v1200, (mad(v1224, v1224, (v1216 * v1216))))), 1.1754944e-38f);
                float v1233 = rsqrt(v1232);
                v1314 = (v1220 * v1231);
                v1315 = (v1224 * v1233);
                v1316 = (v1231 * v1198);
                v1317 = (v1211 * v1231);
                v1318 = (v1233 * v1200);
                v1319 = (v1216 * v1233);
            }
            uint v10056 = v10039.Load(v10038);
            uint v1326 = descriptors.Load(v110 + 20u);
            uint v1337 = buf(v1326).base;
            ByteAddressBuffer v1334 = ResourceDescriptorHeap[buf(v1326).slot];
            float3 v1338 = v1334.Load<float3>(v1337);
            float3 v1343 = v1334.Load<float3>(16u + v1337);
            float3 v1348 = v1334.Load<float3>(32u + v1337);
            float3 v1353 = v1334.Load<float3>(48u + v1337);
            float v1357 = asfloat(v963);
            precise float v1359 = v1338.z * v1357;
            float v10057 = mad(v1343.z, v1319, (v1338.z * v1315));
            float v10058 = mad(v1348.z, v1316, (mad(v1343.z, v1317, (v1338.z * v1314))));
            float v10059 = mad(v1348.x, v1318, (mad(v1343.x, v1319, (v1338.x * v1315))));
            float v10060 = mad(v1348.y, v1318, (mad(v1343.y, v1319, (v1338.y * v1315))));
            float v10061 = asfloat(v964);
            precise float v1358 = v1343.z * v10061;
            uint v10062 = descriptors.Load((v42 << 2u) + 4u);
            uint v1400 = buf(v10062).base;
            uint v1321 = (v10056 >> 16u) * 416u;
            ByteAddressBuffer v1397 = ResourceDescriptorHeap[buf(v10062).slot];
            float4 v10063 = v1397.Load<float4>(min((v1321 + v1400), 0x7fffffc0u));
            float v10064 = v1397.Load<float>(min(((v1321 + 76u) + v1400), 0x7fffffc0u));
            float v10065 = mad(v1348.x, v1316, (mad(v1343.x, v1317, (v1338.x * v1314))));
            float v10066 = mad(v1348.y, v1316, (mad(v1343.y, v1317, (v1338.y * v1314))));
            float v10067 = (1u == ((v1177 >> 30u) & 1u)) ? -1.0f : 1.0f;
            float v10068 = (mad(v10059, v10066, (-(v10060 * v10065)))) * v10067;
            float v10069 = asfloat((v10063.w >= 0.0f) ? v224 : 0u);
            float v10070 = v1397.Load<float>(min(((v1321 + 400u) + v1400), 0x7fffffc0u));
            float v10071 = v10069 - (asfloat(asuint(v10063.x) & 0xfffffffeu));
            precise float v10072 = 1.0f / v10064;
            precise float v10073 = v10071 * v10072;
            float v10074 = (v10071 == 0.0f) ? 0.0f : v10073;
            uint v10075 = v1397.Load(min(((v1321 + 364u) + v1400), 0x7fffffc0u));
            float v10076 = -(v10069 - v10063.y);
            precise float v10077 = v10076 * v10072;
            float v10078 = (mad(saturate(v10074), (v10063.w - v10063.z), v10063.z)) * (saturate(((v10076 == 0.0f) ? 0.0f : v10077) + 1.0f));
            bool v10079 = (v10075 & 2u) == 0u;
            uint v10080 = 0x7fffffffu & (asuint(max(v10070, v10078)));
            float v1363 = asfloat(v965);
            float v10081 = v1353.z + (mad(v1348.z, v1363, mad(v1343.z, v10061, v1359)));
            precise float v1374 = v1338.y * v1357;
            float v10082 = v1353.y + (mad(v1348.y, v1363, mad(v1343.y, v10061, v1374)));
            precise float v1367 = v1338.x * v1357;
            float v10083 = v1353.x + (mad(v1348.x, v1363, mad(v1343.x, v10061, v1367)));
            float v10084 = mad(v1348.z, v1318, v10057);
            float v10085 = (mad(v10084, v10065, (-(v10059 * v10058)))) * v10067;
            float v10086 = (mad(v10060, v10058, (-(v10084 * v10066)))) * v10067;
            precise float v10087 = v1343.y * v10061;
            precise float v10088 = v1343.x * v10061;
            precise float v10089 = v1348.z * v1363;
            precise float v1376 = v1348.y * v1363;
            precise float v1369 = v1348.x * v1363;
            float v10091, v10092;
            if (v10079) {
                v10091 = 0.0f;
                v10092 = 0.0f;
            } else {
                float v1460 = v1397.Load<float>(min(((v1321 + 240u) + v1400), 0x7fffffc0u));
                float v1464 = v1397.Load<float>(min(((v1321 + 352u) + v1400), 0x7fffffc0u));
                float v1477 = asfloat(v10080);
                float v1476 = -v1464;
                float v10090 = mad(v1476, v1477, (saturate(v1460 * (saturate(4.571429f * (-0.03125f + v264))))));
                float v1478 = mad(v1476, v1477, (saturate(v1460 * (saturate(1.4545455f * (-0.25f + v264))))));
                v10091 = saturate(v10090);
                v10092 = saturate(v1478);
            }
            float v1494 = v1397.Load<float>(min(((v1321 + 108u) + v1400), 0x7fffffc0u));
            uint v1498 = v1397.Load(min(((v1321 + 16u) + v1400), 0x7fffffc0u));
            precise float v1500 = v1353.x + v1369;
            precise float v1501 = v1353.y + v1376;
            uint v1503 = (v8.y >> 5u) << 2u;
            uint2 v10093 = descriptors.Load2(v1503 + 20u);
            uint v1517 = buf(v10093.x).base;
            ByteAddressBuffer v1514 = ResourceDescriptorHeap[buf(v10093.x).slot];
            float3 v10094 = v1514.Load<float3>(80u + v1517);
            float3 v10095 = v1514.Load<float3>(96u + v1517);
            precise float v10096 = v1353.z + v10089;
            precise float v10097 = v10088 + v1500;
            precise float v1532 = v10087 + v1501;
            float3 v1519 = v1514.Load<float3>(112u + v1517);
            uint v1524 = v31.Load(24u + v34);
            float3 v1527 = v1514.Load<float3>(64u + v1517);
            precise float v1531 = v1367 + v10097;
            precise float v1539 = v1358 + v10096;
            precise float v1540 = v1374 + v1532;
            precise float v1541 = v1359 + v1539;
            bool v10098 = asint(v10093.y) < 0;
            uint v1566 = v10098 ? (v10093.y << 4u) : 0u;
            ByteAddressBuffer v1569 = ResourceDescriptorHeap[buf(v10093.y).slot];
            float4 v10099 = v1569.Load<float4>(v1566 + 352u);
            float4 v1577 = v1569.Load<float4>(v1566 + 368u);
            float4 v1571 = v1569.Load<float4>(v1566 + 384u);
            float4 v1589 = v1569.Load<float4>(v1566 + 400u);
            uint v1598 = descriptors.Load(((v8.x >> 5u) << 2u) + 220u);
            ByteAddressBuffer v1606 = ResourceDescriptorHeap[buf(v1598).slot];
            float2 v1611 = v1606.Load<float2>(1444u + (buf(v1598).base));
            float4 v1619 = v1569.Load<float4>(v1566 + 416u);
            float4 v1624 = v1569.Load<float4>(v1566 + 432u);
            float4 v1629 = v1569.Load<float4>(v1566 + 448u);
            float4 v1634 = v1569.Load<float4>(v1566 + 464u);
            uint4 v1506 = descriptors.Load4(v1503 + 16u);
            ByteAddressBuffer v1653 = ResourceDescriptorHeap[buf(v1506.x).slot];
            float2 v1658 = v1653.Load<float2>(68u + (buf(v1506.x).base));
            bool v10100 = asint(v1506.w) < 0;
            ByteAddressBuffer v10101 = ResourceDescriptorHeap[buf(v1506.w).slot];
            uint v1557 = v10101.Load((v10100 ? (v1506.w << 4u) : 0u) + 28u);
            float v10102 = mad(v10094.x, v1134, mad(v1527.x, v1133, v1519.x));
            float v10103 = float((v1498 >> 8u) & 255u);
            float v1662 = asfloat((0.0f <= (0.003921569f * v10103)) ? v224 : 0u);
            float v1666 = (mad(-0.007843138f, (float((v1498 >> 16u) & 255u)), 1.0f)) + v1662;
            precise float v10104 = v1666 * v10072;
            float v10105 = (v1666 == 0.0f) ? 0.0f : v10104;
            float v10106 = -((mad(-0.007843138f, (float(v1498 >> 24u)), 1.0f)) + v1662);
            precise float v10107 = v10106 * v10072;
            float v10108 = (v10106 == 0.0f) ? 0.0f : v10107;
            precise float v1668 = v1577.x * v1540;
            precise float v1682 = v10099.x * v1531;
            precise float v1683 = v1668 + v1682;
            float v10109 = mad(v10095.x, v1135, v10102);
            float v10110 = float(v1498 & 255u);
            precise float v10111 = v1577.y * v1540;
            precise float v10112 = v10099.y * v1531;
            precise float v1664 = v10111 + v10112;
            precise float v10113 = v1571.x * v1541;
            precise float v10114 = v10113 + v1683;
            float v10115 = saturate(mad(v1611.x, v1494, v1611.y)) * v287;
            precise float v10116 = v1589.x + v10114;
            precise float v10117 = v10099.w * v1531;
            float v1730 = (0.003921569f * abs(mad(saturate(v10105), (v10103 - v10110), v10110))) * (saturate(v10108 + 1.0f));
            precise float v10118 = v1577.z * v1540;
            precise float v10119 = v10099.z * v1531;
            precise float v10120 = v10118 + v10119;
            precise float v10121 = v1577.w * v1540;
            precise float v10122 = v10121 + v10117;
            uint v10123 = (v72.z >> 28u) & 12u;
            uint v10124 = data0.Load((min((v1557 + 3600u), (0x7fffffc0u - v10123))) + v10123);
            float v10125 = mad(v10095.y, v1135, (mad(v10094.y, v1134, mad(v1527.y, v1133, v1519.y))));
            float v10126 = mad(v10095.z, v1135, (mad(v10094.z, v1134, mad(v1527.z, v1133, v1519.z))));
            precise float v1684 = v1571.y * v1541;
            precise float v1685 = v1684 + v1664;
            precise float v1688 = v1571.z * v1541;
            precise float v1690 = v1688 + v10120;
            precise float v1691 = v1571.w * v1541;
            precise float v1699 = v1691 + v10122;
            float v10127 = max(asfloat(v10080), v10115);
            precise float v10128 = v1589.y + v1685;
            float v10129 = v1634.y + (mad(v1629.y, v10126, (mad(v1624.y, v10125, (v1619.y * v10109)))));
            float v10130 = (mad(v1629.x, v10126, (mad(v1624.x, v10125, (v1619.x * v10109))))) + v1634.x;
            float v1487 = v1634.w + (mad(v1629.w, v10126, (mad(v1624.w, v10125, (v1619.w * v10109)))));
            precise float v10131 = v1589.z + v1690;
            float v10132 = v1658.x * (v10130 * 0.5f);
            float v10133 = 63.0f * v265;
            uint v10134 = uint(v10133);
            uint v1744 = min(7u, v10134);
            float v10135 = -0.5f * v10129;
            float v10136 = v1658.y * v10135;
            precise float v1735 = v1589.w + v1699;
            uint v10137, v2748, v10138;
            float v10139, v10140, v2759, v2760, v2749, v2750, v2751, v2752;
            float v2753, v2754, v2755, v2756, v2757, v2758;
            if (((1u << ((v1524 + 1u) & 31u)) & v10124) != 0u) {
                v10137 = asuint(v1571.w);
                v2748 = asuint(v10135);
                v10138 = v10134;
                v10139 = v10133;
                v10140 = v1541;
                v2759 = v1699;
                v2760 = v10109;
#else
#ifdef GBUFFER_DIRECT
                uint v1159 = descriptors.Load(v2780 + 132u);
                uint v1167 = buf(v1159).base;
                ByteAddressBuffer v1172 = ResourceDescriptorHeap[buf(v1159).slot];
                uint v1174 = v1172.Load((min(v974, (0x7fffffc0u - v1167))) + v1167);
                v1177 = v1174;
            } else {
                uint v1139 = descriptors.Load(v2780 + 336u);
                uint v1147 = buf(v1139).base;
                ByteAddressBuffer v1152 = ResourceDescriptorHeap[buf(v1139).slot];
                uint v1154 = v1152.Load((min(v974, (0x7fffffc0u - v1147))) + v1147);
                v1177 = v1154;
            }
            float v1314, v1316, v1317, v1318, v1319;
            uint v10004;
#else
                uint v1159 = descriptors.Load((v42 << 2u) + 132u);
                uint v1167 = buf(v1159).base;
                ByteAddressBuffer v1172 = ResourceDescriptorHeap[buf(v1159).slot];
                uint v1174 = v1172.Load((min(v974, (0x7fffffc0u - v1167))) + v1167);
                v1177 = v1174;
            } else {
                uint v1139 = descriptors.Load((v42 << 2u) + 336u);
                uint v1147 = buf(v1139).base;
                ByteAddressBuffer v1152 = ResourceDescriptorHeap[buf(v1139).slot];
                uint v1154 = v1152.Load((min(v974, (0x7fffffc0u - v1147))) + v1147);
                v1177 = v1154;
            }
            float v1314, v1315, v1316, v1317, v1318, v1319;
#endif
            if (0 > asint(v1177)) {
                float v1247 = mad(0.0019550342f, (float(1023u & v1177)), -1.0f);
                float v1248 = mad(0.0019550342f, (float((v1177 >> 10u) & 1023u)), -1.0f);
                float v1249 = mad((float((v1177 >> 20u) & 1023u)), 0.0061419215f, -3.1415927f);
                float v1255 = (1.0f - abs(v1247)) - abs(v1248);
                uint v1259 = asuint(saturate(-v1255));
                float v1261 = mad(v1249, 0.15915494f, (-(trunc(0.15915494f * v1249))));
                uint v1262 = v1259 ^ 0x80000000u;
                float v1266 = (asfloat((0.0f <= v1248) ? v1262 : v1259)) + v1248;
                float v1269 = (asfloat((0.0f <= v1247) ? v1262 : v1259)) + v1247;
                float v1273 = rsqrt(mad(v1255, v1255, (mad(v1269, v1269, (v1266 * v1266)))));
                precise float v1274 = v1273 * v1255;
                float v1276 = (v1255 == 0.0f) ? 0.0f : v1274;
                precise float v1277 = v1266 * v1273;
                float v1279 = (v1266 == 0.0f) ? 0.0f : v1277;
                float v1282 = (v1261 - round(v1261)) * 6.2831855f;
                float v1283 = sin(v1282);
                precise float v1284 = v1269 * v1273;
                float v1286 = (v1269 == 0.0f) ? 0.0f : v1284;
                float v1288 = cos(v1282);
                float v1289 = (0.0f <= v1276) ? 1.0f : -1.0f;
                float v1291 = v1289 * v1286;
                precise float v1292 = 1.0f / mad(v1273, v1255, v1289);
                precise float v1293 = v1279 * v1292;
                float v1295 = (v1279 == 0.0f) ? 0.0f : v1293;
                precise float v1296 = v1292 * v1286;
                float v1299 = v1295 * v1286;
                float v1308 = mad((mad(((v1286 == 0.0f) ? 0.0f : v1296), v1291, -1.0f)), v1288, (-(v1299 * v1283)));
                float v1310 = mad((v1289 * v1299), v1288, (-(mad(v1295, v1279, -v1289) * v1283)));
                v1314 = v1276;
#ifdef GBUFFER_DIRECT
                v10004 = (asuint(mad(v1291, v1288, (-(v1279 * v1283)))));
#else
                v1315 = (mad(v1291, v1288, (-(v1279 * v1283))));
#endif
                v1316 = v1279;
                v1317 = v1286;
                v1318 = v1308;
                v1319 = v1310;
            } else {
                float v1187 = mad(0.007843138f, (float(v1177 & 255u)), -1.0f);
                float v1189 = mad(0.007843138f, (float((v1177 >> 8u) & 255u)), -1.0f);
                float v1190 = mad(0.015748031f, (float((v1177 >> 16u) & 127u)), -1.0f);
                float v1193 = mad(0.015748031f, (float((v1177 >> 23u) & 127u)), -1.0f);
                float v1198 = (1.0f - abs(v1187)) - abs(v1189);
                float v1200 = (1.0f - abs(v1190)) - abs(v1193);
                uint v1203 = asuint(saturate(-v1198));
                uint v1206 = asuint(saturate(-v1200));
                uint v1207 = v1203 ^ 0x80000000u;
                float v1211 = (asfloat((0.0f <= v1189) ? v1207 : v1203)) + v1189;
                uint v1212 = v1206 ^ 0x80000000u;
                float v1216 = (asfloat((0.0f <= v1193) ? v1212 : v1206)) + v1193;
                float v1220 = (asfloat((0.0f <= v1187) ? v1207 : v1203)) + v1187;
                float v1224 = (asfloat((0.0f <= v1190) ? v1212 : v1206)) + v1190;
                float v1230 = max((mad(v1198, v1198, (mad(v1220, v1220, (v1211 * v1211))))), 1.1754944e-38f);
                float v1231 = rsqrt(v1230);
                float v1232 = max((mad(v1200, v1200, (mad(v1224, v1224, (v1216 * v1216))))), 1.1754944e-38f);
                float v1233 = rsqrt(v1232);
                v1314 = (v1231 * v1198);
#ifdef GBUFFER_DIRECT
                v10004 = (asuint(v1233 * v1200));
#else
                v1315 = (v1233 * v1200);
#endif
                v1316 = (v1211 * v1231);
                v1317 = (v1220 * v1231);
                v1318 = (v1224 * v1233);
                v1319 = (v1216 * v1233);
            }
            uint v1321 = (v60 >> 16u) * 416u;
            uint v1322 = v1321 + 76u;
            uint v1323 = v1321 + 400u;
            uint v1324 = v1321 + 364u;
            uint v1326 = descriptors.Load(v110 + 20u);
            ByteAddressBuffer v1334 = ResourceDescriptorHeap[buf(v1326).slot];
            uint v1337 = buf(v1326).base;
            float3 v1338 = v1334.Load<float3>(v1337);
            float3 v1343 = v1334.Load<float3>(16u + v1337);
            float3 v1348 = v1334.Load<float3>(32u + v1337);
            float3 v1353 = v1334.Load<float3>(48u + v1337);
            float v1357 = asfloat(v963);
            precise float v1358 = v1338.x * v1357;
            precise float v1359 = v1338.y * v1357;
            precise float v1360 = v1338.z * v1357;
            float v1361 = v1338.x * v1317;
            float v1362 = v1338.x * v1318;
            float v1363 = asfloat(v964);
            precise float v1367 = v1343.x * v1363;
            float v1368 = asfloat(v965);
            precise float v1369 = v1348.x * v1368;
            float v1370 = mad(v1348.x, v1368, mad(v1343.x, v1363, v1358));
            float v1371 = mad(v1348.y, v1368, mad(v1343.y, v1363, v1359));
            float v1372 = mad(v1348.z, v1368, mad(v1343.z, v1363, v1360));
            precise float v1373 = v1343.y * v1363;
            precise float v1374 = v1343.z * v1363;
            precise float v1376 = v1348.y * v1368;
            precise float v1377 = v1348.z * v1368;
            float v1381 = mad(v1343.x, v1316, v1361);
            float v1382 = mad(v1343.y, v1316, (v1338.y * v1317));
            float v1383 = mad(v1343.z, v1316, (v1338.z * v1317));
            float v1384 = mad(v1343.x, v1319, v1362);
            float v1385 = mad(v1343.y, v1319, (v1338.y * v1318));
            float v1386 = mad(v1343.z, v1319, (v1338.z * v1318));
#ifdef GBUFFER_DIRECT
            uint v1389 = descriptors.Load(v2780 + 4u);
            ByteAddressBuffer v1397 = ResourceDescriptorHeap[buf(v1389).slot];
            uint v1400 = buf(v1389).base;
            float4 v1403 = v1397.Load<float4>(min((v1321 + v1400), 0x7fffffc0u));
            uint v1405 = asuint(v1403.x);
            float v1411 = v1397.Load<float>(min((v1322 + v1400), 0x7fffffc0u));
            float v1413 = mad(v1348.x, v1314, v1381);
            float v1315 = asfloat(v10004);
            float v1414 = mad(v1348.x, v1315, v1384);
            float v1431 = v1397.Load<float>(min((v1323 + v1400), 0x7fffffc0u));
            uint v1435 = v1397.Load(min((v1324 + v1400), 0x7fffffc0u));
#else
            uint v1389 = descriptors.Load((v42 << 2u) + 4u);
            ByteAddressBuffer v1397 = ResourceDescriptorHeap[buf(v1389).slot];
            uint v1400 = buf(v1389).base;
            float4 v1403 = v1397.Load<float4>(min((v1321 + v1400), 0x7fffffc0u));
            uint v1405 = asuint(v1403.x);
            float v1411 = v1397.Load<float>(min((v1322 + v1400), 0x7fffffc0u));
            float v1413 = mad(v1348.x, v1314, v1381);
            float v1414 = mad(v1348.x, v1315, v1384);
#endif
            float v1415 = mad(v1348.y, v1314, v1382);
            float v1416 = mad(v1348.z, v1314, v1383);
            float v1417 = mad(v1348.y, v1315, v1385);
            float v1418 = mad(v1348.z, v1315, v1386);
            float v1419 = v1353.x + v1370;
            float v1420 = v1353.y + v1371;
            float v1421 = v1353.z + v1372;
            precise float v1423 = 1.0f / v1411;
            float v1425 = (v1403.w >= 0.0f) ? v224 : 0.0f;
            float v1427 = v1425 - (asfloat(v1405 & 0xfffffffeu));
#ifndef GBUFFER_DIRECT
            float v1431 = v1397.Load<float>(min((v1323 + v1400), 0x7fffffc0u));
            uint v1435 = v1397.Load(min((v1324 + v1400), 0x7fffffc0u));
#endif
            precise float v1437 = v1427 * v1423;
            float v1441 = -(v1425 - v1403.y);
            precise float v1442 = v1441 * v1423;
            float v1448 = mad((saturate((v1427 == 0.0f) ? 0.0f : v1437)), (v1403.w - v1403.z), v1403.z);
            float v1450 = max(v1431, (v1448 * (saturate(((v1441 == 0.0f) ? 0.0f : v1442) + 1.0f))));
            uint v1454 = 0x7fffffffu & asuint(v1450);
            uint v1486, v1487;
            if ((v1435 & 2u) == 0u) {
                v1486 = 0u;
                v1487 = 0u;
            } else {
                float v1460 = v1397.Load<float>(min(((v1321 + 240u) + v1400), 0x7fffffc0u));
                float v1464 = v1397.Load<float>(min(((v1321 + 352u) + v1400), 0x7fffffc0u));
                float v1476 = -v1464;
                float v1477 = asfloat(v1454);
                float v1478 = mad(v1476, v1477, (saturate(v1460 * (saturate(1.4545455f * (-0.25f + v264))))));
                float v1481 = mad(v1476, v1477, (saturate(v1460 * (saturate(4.571429f * (-0.03125f + v264))))));
                v1486 = (f32tof16(saturate(v1481)));
                v1487 = (f32tof16(saturate(v1478)));
            }
#ifdef GBUFFER_DIRECT
            uint v1498 = v1397.Load(min(((v1321 + 16u) + v1400), 0x7fffffc0u));
            precise float v1500 = v1353.x + v1369;
            precise float v1501 = v1353.y + v1376;
            precise float v1533 = v1353.z + v1377;
            float3 v1535 = v1334.Load<float3>(80u + v1337);
            float3 v10005 = v1334.Load<float3>(96u + v1337);
            precise float v10006 = v1367 + v1500;
            precise float v1540 = v1373 + v1501;
            precise float v10007 = v1374 + v1533;
            float3 v10008 = v1334.Load<float3>(112u + v1337);
            precise float v1594 = v1359 + v1540;
            precise float v1541 = v1360 + v10007;
            precise float v1539 = v1358 + v10006;
            uint v10009 = uint(63.0f * v265);
            uint4 v10010 = descriptors.Load4(v110 + 16u);
            bool v10011 = asint(v10010.z) < 0;
            uint v1566 = v10011 ? (v10010.z << 4u) : 0u;
            ByteAddressBuffer v1569 = ResourceDescriptorHeap[buf(v10010.z).slot];
            float4 v10012 = v1569.Load<float4>(v1566 + 352u);
            float4 v1577 = v1569.Load<float4>(v1566 + 368u);
            float4 v1583 = v1569.Load<float4>(v1566 + 384u);
            float4 v1589 = v1569.Load<float4>(v1566 + 400u);
            float v1596 = float((v1498 >> 8u) & 255u);
            float v10013 = float((v1498 >> 16u) & 255u);
            float v10014 = float(v1498 >> 24u);
            ByteAddressBuffer v10015 = ResourceDescriptorHeap[buf(v10010.x).slot];
            float2 v1658 = v10015.Load<float2>(68u + (buf(v10010.x).base));
            bool v10016 = asint(v10010.w) < 0;
            ByteAddressBuffer v10017 = ResourceDescriptorHeap[buf(v10010.w).slot];
            uint v1557 = v10017.Load((v10016 ? (v10010.w << 4u) : 0u) + 28u);
            uint v10018 = v31.Load(24u + v34);
            float3 v10019 = v1334.Load<float3>(64u + v1337);
            float v10020 = 0.003921569f * v1596;
            float v10021 = mad(-0.007843138f, v10013, 1.0f);
            float v10022 = mad(-0.007843138f, v10014, 1.0f);
            float4 v1571 = v1569.Load<float4>(v1566 + 416u);
            float4 v1624 = v1569.Load<float4>(v1566 + 432u);
            float4 v1629 = v1569.Load<float4>(v1566 + 448u);
            float4 v1634 = v1569.Load<float4>(v1566 + 464u);
            float v1617 = float(v1498 & 255u);
            uint v1744 = min(7u, v10009);
            float v1643 = v1596 - v1617;
            float v10023 = (0.0f <= v10020) ? v224 : 0.0f;
            precise float v10024 = v10012.x * v1539;
            float v1666 = v10021 + v10023;
            precise float v1664 = v10012.y * v1539;
            uint v1665 = v1557 + 3600u;
            precise float v10025 = v1577.x * v1594;
            precise float v1668 = v10025 + v10024;
            precise float v1670 = v1666 * v1423;
            float v1673 = saturate((v1666 == 0.0f) ? 0.0f : v1670);
            float v1676 = -(v10022 + v10023);
            precise float v1677 = v1676 * v1423;
            float v1681 = saturate(((v1676 == 0.0f) ? 0.0f : v1677) + 1.0f);
            precise float v10026 = v1577.y * v1594;
            precise float v10027 = v10026 + v1664;
            uint v1750 = (v72.z >> 28u) & 12u;
            uint v1751 = 0x7fffffc0u - v1750;
            uint v1712 = data0.Load(min(v1665, v1751) + v1750);
            precise float v1682 = v1583.x * v1541;
            precise float v1683 = v1682 + v1668;
            float v10028 = 0.003921569f * (abs(mad(v1673, v1643, v1617)));
            float v10029 = mad(v10005.x, v1135, mad(v1535.x, v1134, mad(v10019.x, v1133, v10008.x)));
            precise float v1684 = v1583.y * v1541;
            precise float v1685 = v1684 + v10027;
            uint v1639 = v10018 + 1u;
            float v10030 = mad(v10005.y, v1135, (mad(v1535.y, v1134, mad(v10019.y, v1133, v10008.y))));
            float v10031 = mad(v10005.z, v1135, (mad(v1535.z, v1134, mad(v10019.z, v1133, v10008.z))));
            precise float v1688 = v10012.z * v1539;
            precise float v1705 = v10012.w * v1539;
            precise float v1731 = v1589.y + v1685;
            precise float v1698 = v1577.z * v1594;
            precise float v1699 = v1698 + v1688;
            precise float v1717 = v1577.w * v1594;
            precise float v1718 = v1717 + v1705;
            precise float v1719 = v1583.z * v1541;
            precise float v1720 = v1719 + v1699;
            precise float v1725 = v1583.w * v1541;
            precise float v1726 = v1725 + v1718;
            float v1700 = v10028 * v1681;
            float v1734 = v1634.y + (mad(v1629.y, v10031, (mad(v1624.y, v10030, (v1571.y * v10029)))));
            precise float v1701 = v1589.x + v1683;
            float v10032 = (mad(v1629.x, v10031, (mad(v1624.x, v10030, (v1571.x * v10029))))) + v1634.x;
            float v1737 = v1634.w + (mad(v1629.w, v10031, (mad(v1624.w, v10030, (v1571.w * v10029)))));
            precise float v1730 = v1589.z + v1720;
            precise float v1735 = v1589.w + v1726;
            float v1739 = v1658.x * (v10032 * 0.5f);
            float v1743 = v1658.y * (-0.5f * v1734);
#else
            uint v1491 = (v8.x >> 5u) << 2u;
            float v1494 = v1397.Load<float>(min(((v1321 + 108u) + v1400), 0x7fffffc0u));
            uint v1498 = v1397.Load(min(((v1321 + 16u) + v1400), 0x7fffffc0u));
            precise float v1500 = v1353.x + v1369;
            precise float v1501 = v1353.y + v1376;
            uint v1503 = (v8.y >> 5u) << 2u;
            uint4 v1506 = descriptors.Load4((v1503 + 20u) - 4u);
            ByteAddressBuffer v1514 = ResourceDescriptorHeap[buf(v1506.y).slot];
            uint v1517 = buf(v1506.y).base;
            float3 v1519 = v1514.Load<float3>(112u + v1517);
            uint v1524 = v31.Load(24u + v34);
            float3 v1527 = v1514.Load<float3>(64u + v1517);
            precise float v1531 = v1367 + v1500;
            precise float v1532 = v1353.z + v1377;
            precise float v1533 = v1373 + v1501;
            float3 v1535 = v1514.Load<float3>(80u + v1517);
            precise float v1539 = v1358 + v1531;
            precise float v1540 = v1374 + v1532;
            precise float v1541 = v1359 + v1533;
            float3 v1543 = v1514.Load<float3>(96u + v1517);
            bool v1548 = asint(v1506.w) < 0;
            ByteAddressBuffer v1555 = ResourceDescriptorHeap[buf(v1506.w).slot];
            uint v1557 = v1555.Load((v1548 ? (v1506.w << 4u) : 0u) + 28u);
            uint v1560 = descriptors.Load(v1503 + 24u);
            bool v1562 = asint(v1560) < 0;
            uint v1566 = v1562 ? (v1560 << 4u) : 0u;
            ByteAddressBuffer v1569 = ResourceDescriptorHeap[buf(v1560).slot];
            float4 v1571 = v1569.Load<float4>(v1566 + 352u);
            float4 v1577 = v1569.Load<float4>(v1566 + 368u);
            float4 v1583 = v1569.Load<float4>(v1566 + 384u);
            float4 v1589 = v1569.Load<float4>(v1566 + 400u);
            precise float v1594 = v1360 + v1540;
            float v1596 = float((v1498 >> 8u) & 255u);
            uint v1598 = descriptors.Load(v1491 + 220u);
            ByteAddressBuffer v1606 = ResourceDescriptorHeap[buf(v1598).slot];
            float2 v1611 = v1606.Load<float2>(1444u + (buf(v1598).base));
            float v1617 = float(v1498 & 255u);
            float4 v1619 = v1569.Load<float4>(v1566 + 416u);
            float4 v1624 = v1569.Load<float4>(v1566 + 432u);
            float4 v1629 = v1569.Load<float4>(v1566 + 448u);
            float4 v1634 = v1569.Load<float4>(v1566 + 464u);
            uint v1639 = v1524 + 1u;
            float v1642 = float(v1498 >> 24u);
            float v1643 = v1596 - v1617;
            ByteAddressBuffer v1653 = ResourceDescriptorHeap[buf(v1506.x).slot];
            float2 v1658 = v1653.Load<float2>(68u + (buf(v1506.x).base));
            float v1662 = (0.0f <= (0.003921569f * v1596)) ? v224 : 0.0f;
            precise float v1664 = v1571.y * v1539;
            uint v1665 = v1557 + 3600u;
            float v1666 = (mad(-0.007843138f, (float((v1498 >> 16u) & 255u)), 1.0f)) + v1662;
            precise float v1668 = v1571.x * v1539;
            float v1669 = mad(v1543.x, v1135, mad(v1535.x, v1134, mad(v1527.x, v1133, v1519.x)));
            precise float v1670 = v1666 * v1423;
            float v1673 = saturate((v1666 == 0.0f) ? 0.0f : v1670);
            float v1675 = saturate(mad(v1611.x, v1494, v1611.y));
            float v1676 = -(mad(-0.007843138f, v1642, 1.0f) + v1662);
            precise float v1677 = v1676 * v1423;
            float v1681 = saturate(((v1676 == 0.0f) ? 0.0f : v1677) + 1.0f);
            precise float v1682 = v1577.x * v1541;
            precise float v1683 = v1682 + v1668;
            precise float v1684 = v1577.y * v1541;
            precise float v1685 = v1684 + v1664;
            precise float v1688 = v1571.z * v1539;
            precise float v1689 = v1583.x * v1594;
            precise float v1690 = v1689 + v1683;
            precise float v1691 = v1571.w * v1539;
            float v1695 = max(asfloat(v1454), (v1675 * v287));
            float v1697 = v1619.x * v1669;
            precise float v1698 = v1577.z * v1541;
            precise float v1699 = v1698 + v1688;
            float v1700 = (0.003921569f * (abs(mad(v1673, v1643, v1617)))) * v1681;
            precise float v1701 = v1589.x + v1690;
            float v1703 = mad(v1527.z, v1133, v1519.z);
            precise float v1704 = v1577.w * v1541;
            precise float v1705 = v1704 + v1691;
            float v1706 = v1619.w * v1669;
            uint v1708 = (v72.z >> 28u) & 12u;
            uint v1712 = data0.Load((min(v1665, (0x7fffffc0u - v1708))) + v1708);
            float v1714 = mad(v1543.y, v1135, (mad(v1535.y, v1134, mad(v1527.y, v1133, v1519.y))));
            precise float v1717 = v1583.w * v1594;
            precise float v1718 = v1717 + v1705;
            precise float v1719 = v1583.z * v1594;
            precise float v1720 = v1719 + v1699;
            float v1722 = mad(v1543.z, v1135, mad(v1535.z, v1134, v1703));
            precise float v1725 = v1583.y * v1594;
            precise float v1726 = v1725 + v1685;
            precise float v1730 = v1589.z + v1720;
            precise float v1731 = v1589.y + v1726;
            float v1733 = ((mad(v1629.x, v1722, mad(v1624.x, v1714, v1697))) + v1634.x) * 0.5f;
            float v1734 = v1634.y + (mad(v1629.y, v1722, (mad(v1624.y, v1714, (v1619.y * v1669)))));
            precise float v1735 = v1589.w + v1718;
            float v1737 = v1634.w + (mad(v1629.w, v1722, mad(v1624.w, v1714, v1706)));
            float v1739 = v1658.x * v1733;
            float v1743 = v1658.y * (-0.5f * v1734);
            uint v1744 = min(7u, (uint(63.0f * v265)));
#endif
            uint v2748, v2749, v2750, v2759, v2760;
            float v2751, v2752, v2753, v2754, v2755, v2756, v2757, v2758;
            if (((1u << (v1639 & 31u)) & v1712) != 0u) {
                v2748 = asuint(v1571.x);
#endif
                v2749 = v392;
                v2750 = v393;
                v2751 = 0.0f;
                v2752 = 0.0f;
                v2753 = 0.0f;
                v2754 = 0.0f;
                v2755 = 0.0f;
                v2756 = 0.0f;
                v2757 = 0.0f;
                v2758 = 0.0f;
#ifdef GBUFFER_EXTENDED
            } else {
                uint v1750 = (v72.z >> 28u) & 12u;
                uint v1751 = 0x7fffffc0u - v1750;
                uint v1986 = (v1744 << 4u) + v1557;
                float3 v1991 = data0.Load<float3>((min((528u + v1986), v1751)) + v1750);
                float3 v1998 = data0.Load<float3>((min((656u + v1986), v1751)) + v1750);

                // The selected transform is one float3 per 16-byte row, eight rows per field.
                float3 uvRow0 = asfloat(read3(data0, v1750, v1557 + 784u + (v1744 << 4u)));
                float v2131 = mad(v1991.y, v393, mad(v1991.x, v392, v1991.z));
                float v2274 = mad(v1998.y, v393, mad(v1998.x, v392, v1998.z));
                float v2417 = mad(uvRow0.y, v393, mad(uvRow0.x, v392, uvRow0.z));
                float3 uvRow1 = asfloat(read3(data0, v1750, v1557 + 912u + (v1744 << 4u)));
                float3 uvRow2 = asfloat(read3(data0, v1750, v1557 + 1040u + (v1744 << 4u)));
                float v2560 = mad(uvRow1.y, v393, mad(uvRow1.x, v392, uvRow1.z));
                float3 uvRow3 = asfloat(read3(data0, v1750, v1557 + 1168u + (v1744 << 4u)));
                float v2704 = mad(uvRow2.y, v393, mad(uvRow2.x, v392, uvRow2.z));
                float v2724 = mad(uvRow3.y, v393, mad(uvRow3.x, v392, uvRow3.z));
                float3 uvRow4 = asfloat(read3(data0, v1750, v1557 + 1296u + (v1744 << 4u)));
                float v2742 = mad(uvRow4.y, v393, (mad(asfloat(uvRow4.x), v392, uvRow4.z)));
                float3 uvRow5 = asfloat(read3(data0, v1750, v1557 + 1424u + (v1744 << 4u)));
                float v2744 = mad(uvRow5.y, v393, mad(uvRow5.x, v392, uvRow5.z));
                float3 v2735 = data0.Load<float3>((min((1552u + v1986), v1751)) + v1750);
                float3 v2728 = data0.Load<float3>((min((1680u + v1986), v1751)) + v1750);
                float v2740 = mad(v2728.y, v393, mad(v2728.x, v392, v2728.z));
                float v2737 = mad(v2735.y, v393, mad(v2735.x, v392, v2735.z));
                v10137 = 0u;
                v2748 = v1986;
                v10138 = uvRow4.x;
                v10139 = v2735.x;
                v10140 = v2735.y;
                v2759 = v2735.z;
                v2760 = v2728.x;
                v2749 = v2131;
                v2750 = v2274;
                v2751 = v2417;
                v2752 = v2560;
                v2753 = v2704;
                v2754 = v2724;
                v2755 = v2742;
                v2756 = v2744;
                v2757 = v2737;
                v2758 = v2740;
            }
            uint v10141 = v10039.Load(v10040);
            uint v2764 = descriptors.Load((v8.y >> 5u) << 2u);
            ByteAddressBuffer v2772 = ResourceDescriptorHeap[buf(v2764).slot];
            uint v2777 = v2772.Load(72u + (buf(v2764).base));
            uint v2780 = (v8.x >> 5u) << 2u;
            uint v2782 = descriptors.Load(v2780 + 328u);
            uint v2790 = buf(v2782).base;
            uint v10142 = min((((v10141 & 65535u) << 8u) + (v2777 << 2u)), (0x7fffffc0u - v2790));
            ByteAddressBuffer v2796 = ResourceDescriptorHeap[buf(v2782).slot];
            uint v2800 = v2796.Load(v10142 + v2790);
            uint v2873, v2874, v2875, v2890, v2878, v2876;
            float v2877, v2880, v10147, v2882;
            if (asint(v2800) < 0) {
                v2873 = 0u;
                v2874 = v10137;
                v2875 = v8.x;
                v2890 = v2748;
                v2878 = v10138;
                v2877 = v10139;
                v2880 = v10140;
                v10147 = v2759;
                v2882 = v2760;
                v2876 = 0u;
            } else {
                uint v2808 = descriptors.Load(v2780 + 96u);
                uint v2819 = buf(v2808).base;
                uint v2820 = 0x7fffffc0u - v2819;
                uint v2804 = v2800 * 100u;
                uint v2814 = buf(v2808).slot;
                ByteAddressBuffer v2816 = ResourceDescriptorHeap[v2814];
                uint v2823 = v2816.Load((min((v2804 + 8u), v2820)) + v2819);
                uint v2827 = v2816.Load(min(v2804, v2820) + v2819);
                uint3 v9101 = readRow(strides, v2816, v2814, v2819, v2804 + 36u);
                float v10143 = asfloat(v9101.x);
                uint3 v9100 = readRow(strides, v2816, v2814, v2819, v2804 + 20u);
                float v10144 = asfloat(v9100.x);
                float v2852 = asfloat(v9100.y);
                float v10145 = asfloat(v9100.z);
                uint v2862 = v2816.Load((min((v2804 + 80u), v2820)) + v2819);
                uint v2866 = v2816.Load((min((v2804 + 96u), v2820)) + v2819);
                uint v2868 = v2823 | v2827;
                uint v10146 = (v2868 != 0u) ? 0xffffffffu : 0u;
                v2873 = v2868;
                v2874 = v2862;
                v2875 = v2866;
                v2890 = v9101.z;
                v2878 = v9101.y;
                v2877 = v10145;
                v2880 = v10143;
                v10147 = v2852;
                v2882 = v10144;
                v2876 = v10146;
            }
            uint v2908;
            float v2909, v2910, v2911;
            if (0xffffffffu == v2876) {
                bool v2887 = (v2875 & 0xff0000u) != 0u;
                float v2889 = v2887 ? v392 : v336;
                float v2879 = v2887 ? v393 : v337;
                if ((v2874 & 256u) == 0u) {
                    v2908 = v2890;
                    v2909 = v2877;
                    v2910 = v2889;
                    v2911 = v2879;
                } else {
                    float v2905 = mad(asfloat(v2878), v2879, (mad(v2880, v2889, asfloat(v2890))));
                    float v2903 = mad(v10147, v2879, mad(v2889, v2882, v2877));
                    v2908 = asuint(v2905);
                    v2909 = v2903;
                    v2910 = v2903;
                    v2911 = v2905;
                }
            } else {
                v2908 = v2890;
                v2909 = v2877;
                v2910 = 0.0f;
                v2911 = 0.0f;
            }
            uint v2984, v2985, v2986, v2987, v2990;
            float v2988, v2989, v10150, v2991;
            if (asint(v2800) > -1) {
                uint v2920 = descriptors.Load(v2780 + 96u);
                uint v2931 = buf(v2920).base;
                uint v2932 = 0x7fffffc0u - v2931;
                uint v2916 = (v2800 + 1u) * 100u;
                uint v2926 = buf(v2920).slot;
                ByteAddressBuffer v2928 = ResourceDescriptorHeap[v2926];
                uint v2935 = v2928.Load((min((v2916 + 8u), v2932)) + v2931);
                uint v2939 = v2928.Load(min(v2916, v2932) + v2931);
                uint3 v9103 = readRow(strides, v2928, v2926, v2931, v2916 + 36u);
                float v10148 = asfloat(v9103.x);
                uint3 v9102 = readRow(strides, v2928, v2926, v2931, v2916 + 20u);
                float v10149 = asfloat(v9102.x);
                uint v2974 = v2928.Load((min((v2916 + 80u), v2932)) + v2931);
                uint v2978 = v2928.Load((min((v2916 + 96u), v2932)) + v2931);
                v2984 = v2978;
                v2985 = v2974;
                v2986 = v9103.z;
                v2987 = v9103.y;
                v2988 = asfloat(v9102.z);
                v2989 = v10148;
                v10150 = asfloat(v9102.y);
                v2991 = v10149;
                v2990 = (((v2935 | v2939) != 0u) ? 0xffffffffu : 0u);
            } else {
                v2984 = 0u;
                v2985 = v2873;
                v2986 = v2908;
                v2987 = v2878;
                v2988 = v2909;
                v2989 = v2880;
                v10150 = v10147;
                v2991 = v2882;
                v2990 = 0u;
            }
            float v1739, v1743;
            if (0xffffffffu == v2990) {
                bool v2997 = (v2984 & 0xff0000u) != 0u;
                float v2999 = v2997 ? v392 : v336;
                float v3000 = v2997 ? v393 : v337;
                if ((v2985 & 256u) == 0u) {
                    v1739 = v3000;
                    v1743 = v2999;
                } else {
                    v1739 = (mad(asfloat(v2987), v3000, (mad(v2989, v2999, asfloat(v2986)))));
                    v1743 = (mad(v10150, v3000, mad(v2999, v2991, v2988)));
                }
            } else {
                v1739 = 0.0f;
                v1743 = 0.0f;
            }
            float v10151 = mad(v672, 2.0f, -1.0f);
            float v10152 = mad(v665, 2.0f, -1.0f);
            float v10153 = (1u == ((v508 >> 30u) & 1u)) ? -1.0f : 1.0f;
            float v10154 = mad(v679, 2.0f, -1.0f);
            float v708 = mad(v10154, v650, (mad(v10152, v649, (v10151 * v651))));
            float v10155 = mad(v10152, ((mad(v646, v651, (-(v647 * v650)))) * v10153), (v10151 * ((mad(v648, v650, (-(v646 * v649)))) * v10153)));
            float v707 = mad(v10154, ((mad(v647, v649, (-(v648 * v651)))) * v10153), v10155);
            float v3039 = mad(v707, v10068, (v708 * v10084));
            float v10156 = mad(v707, v10085, (v708 * v10060));
            float v10157 = mad(v707, v10086, (v708 * v10059));
            float v10158 = max((mad(v3039, v3039, (mad(v10157, v10157, (v10156 * v10156))))), 1.1754944e-38f);
            float v10159 = rsqrt(v10158);
            float v1737 = v10157 * v10159;
            float v1486 = v3039 * v10159;
            float v10160 = mad(v686, 2.0f, -1.0f);
            float v3059 = (mad(v1486, v10065, (-(v1737 * v10058)))) * v10160;
            float v10161 = v10156 * v10159;
            float v3049 = (mad(v1737, v10066, (-(v10161 * v10065)))) * v10160;
            float v3041 = (mad(v10161, v10058, (-(v1486 * v10066)))) * v10160;
            v10162 = v10059;
            v10163 = v10060;
            v10164 = v10084;
            v10165 = v10091;
            v10166 = v10086;
            v10167 = v10085;
            v10168 = v10068;
            v10169 = v10132;
            v10170 = v10065;
            v10171 = v10066;
            v10172 = v10058;
            v10173 = v10127;
            v10174 = v10083;
            v10175 = v10082;
            v10176 = v10081;
            v10177 = v10092;
            v3071 = v10116;
            v3072 = v10128;
            v3073 = v10131;
            v3074 = v1735;
            v10178 = 1.0f;
            v10179 = v265;
            v10180 = v266;
            v10181 = v1730;
            v10182 = v1744;
            v3075 = v1739;
            v3076 = v1743;
            v3077 = v1737;
            v3078 = v10161;
            v3079 = v1486;
            v3080 = v1487;
            v3081 = v226;
            v3082 = v225;
            v3083 = v224;
            v3084 = v10136;
            v3085 = v336;
            v3086 = v337;
            v3087 = v2749;
            v3088 = v2750;
            v3089 = v2751;
            v3090 = v2752;
            v3091 = v2753;
            v3092 = v2754;
            v3093 = v2755;
            v3094 = v2756;
            v3095 = v2757;
            v3096 = v2758;
            v3097 = v2910;
            v3098 = v2911;
            v3099 = v3041;
            v3100 = v3059;
            v3101 = v3049;
            v3102 = v3064;
            v3103 = v3065;
            v3104 = v501;
            v3105 = v502;
        } else {
            v10162 = 0.0f;
            v10163 = 0.0f;
            v10164 = 0.0f;
            v10165 = 0.0f;
            v10166 = 0.0f;
            v10167 = 0.0f;
            v10168 = 0.0f;
            v10169 = 0.0f;
            v10170 = 0.0f;
            v10171 = 0.0f;
            v10172 = 0.0f;
            v10173 = 0.0f;
            v10174 = 0.0f;
            v10175 = 0.0f;
            v10176 = 0.0f;
            v10177 = 0.0f;
            v3071 = 0.0f;
            v3072 = 0.0f;
            v3073 = -1.0f;
            v3074 = 1.0f;
            v10178 = 0.0f;
            v10179 = 0.0f;
            v10180 = 0.0f;
            v10181 = 0.0f;
            v10182 = 0u;
            v3075 = 0.0f;
            v3076 = 0.0f;
            v3077 = 0.0f;
            v3078 = 0.0f;
            v3079 = 0.0f;
            v3080 = 0.0f;
            v3081 = 0.0f;
            v3082 = 0.0f;
            v3083 = 0u;
            v3084 = 0.0f;
            v3085 = 0.0f;
            v3086 = 0.0f;
            v3087 = 0.0f;
            v3088 = 0.0f;
            v3089 = 0.0f;
            v3090 = 0.0f;
            v3091 = 0.0f;
            v3092 = 0.0f;
            v3093 = 0.0f;
            v3094 = 0.0f;
            v3095 = 0.0f;
            v3096 = 0.0f;
            v3097 = 0.0f;
            v3098 = 0.0f;
            v3099 = 0.0f;
            v3100 = 0.0f;
            v3101 = 0.0f;
            v3102 = 0.0f;
            v3103 = 0.0f;
            v3104 = 0.0f;
            v3105 = 0.0f;
        }

        // Retain full position precision and the original half-rounded attributes.
        verts[tid].pos.x = v3071;
        verts[tid].pos.y = v3072;
        verts[tid].pos.z = v3073;
        verts[tid].pos.w = v3074;
        verts[tid].t0.x = v3085;
        verts[tid].t0.y = v3086;
        verts[tid].t0.z = v3087;
        verts[tid].t0.w = v3088;
        verts[tid].t1.x = v10170;
        verts[tid].t1.y = v10171;
        verts[tid].t1.z = v10172;
        verts[tid].t1.w = v10173;
        verts[tid].t2.x = v3097;
        verts[tid].t2.y = v3098;
        verts[tid].t2.z = v3076;
        verts[tid].t2.w = v3075;
        verts[tid].t3.x = v10178;
        verts[tid].t3.y = v10179;
        verts[tid].t3.z = v10180;
        verts[tid].t3.w = v10181;
        verts[tid].t4.x = v10174;
        verts[tid].t4.y = v10175;
        verts[tid].t4.z = v10176;
        verts[tid].t7.x = v10177;
        verts[tid].t5.x = v10162;
        verts[tid].t5.y = v10163;
        verts[tid].t5.z = v10164;
        verts[tid].t8.x = v10165;
        verts[tid].t11.x = v3089;
        verts[tid].t11.y = v3090;
        verts[tid].t11.z = v3091;
        verts[tid].t11.w = v3092;
        verts[tid].t6.x = v10166;
        verts[tid].t6.y = v10167;
        verts[tid].t6.z = v10168;
        verts[tid].t14.x = v10169;
        verts[tid].t12.x = v3081;
        verts[tid].t12.y = v3082;
        verts[tid].t12.z = asfloat(v3083);
        verts[tid].t15.x = v3084;
        verts[tid].t13.x = v3077;
        verts[tid].t13.y = v3078;
        verts[tid].t13.z = v3079;
        verts[tid].t16.x = v3080;
        verts[tid].t17.x = v3093;
        verts[tid].t17.y = v3094;
        verts[tid].t17.z = v3095;
        verts[tid].t17.w = v3096;
        verts[tid].t18.x = v3102;
        verts[tid].t18.y = v3103;
        verts[tid].t18.z = v3104;
        verts[tid].t18.w = v3105;
        verts[tid].t19.x = v3099;
        verts[tid].t19.y = v3100;
        verts[tid].t19.z = v3101;
        verts[tid].color0.x = v10182;
#else
                v2759 = 0u;
                v2760 = 0u;
            } else {
#ifndef GBUFFER_DIRECT
                uint v1750 = (v72.z >> 28u) & 12u;
                uint v1751 = 0x7fffffc0u - v1750;
#endif
                uint v1986 = (v1744 << 4u) + v1557;
                float3 v1991 = data0.Load<float3>((min((528u + v1986), v1751)) + v1750);
                float3 v1998 = data0.Load<float3>((min((656u + v1986), v1751)) + v1750);
                float v2008 = asfloat(v392);
                float v2011 = asfloat(v393);
                uint v2013 = asuint(mad(v1991.y, v2011, mad(v1991.x, v2008, v1991.z)));
                uint v2016 = asuint(mad(v1998.y, v2011, mad(v1998.x, v2008, v1998.z)));

                // The selected transform is one float3 per 16-byte row, eight rows per field.
                float3 uvRow0 = asfloat(read3(data0, v1750, v1557 + 784u + (v1744 << 4u)));
                float v2131 = mad(uvRow0.y, v2011, mad(uvRow0.x, v2008, uvRow0.z));
                float3 uvRow1 = asfloat(read3(data0, v1750, v1557 + 912u + (v1744 << 4u)));
                float v2274 = mad(uvRow1.y, v2011, mad(uvRow1.x, v2008, uvRow1.z));
                float3 uvRow2 = asfloat(read3(data0, v1750, v1557 + 1040u + (v1744 << 4u)));
                float v2417 = mad(uvRow2.y, v2011, mad(uvRow2.x, v2008, uvRow2.z));
                float3 uvRow3 = asfloat(read3(data0, v1750, v1557 + 1168u + (v1744 << 4u)));
                float v2560 = mad(uvRow3.y, v2011, mad(uvRow3.x, v2008, uvRow3.z));
                float3 uvRow4 = asfloat(read3(data0, v1750, v1557 + 1296u + (v1744 << 4u)));
                float v2576 = data0.Load<float>((min((v1557 + 1424u), v1751)) + v1750);
                uint v2578 = asuint(v2576);
                float v2704 = mad(uvRow4.y, v2011, mad(uvRow4.x, v2008, uvRow4.z));
                float3 uvRow5 = asfloat(read3(data0, v1750, v1557 + 1424u + (v1744 << 4u)));
                float v2724 = mad(uvRow5.y, v2011, mad(uvRow5.x, v2008, uvRow5.z));
                float3 v2728 = data0.Load<float3>((min((1552u + v1986), v1751)) + v1750);
                float3 v2735 = data0.Load<float3>((min((1680u + v1986), v1751)) + v1750);
#ifdef GBUFFER_DIRECT
                uint v2737 = asuint(v2735.y);
#else
                uint v2737 = asuint(v2735.x);
#endif
                uint v2740 = asuint(v2735.z);
                float v2742 = mad(v2728.y, v2011, mad(v2728.x, v2008, v2728.z));
                float v2744 = mad(v2735.y, v2011, mad(v2735.x, v2008, v2735.z));
                v2748 = v2578;
                v2749 = v2013;
                v2750 = v2016;
                v2751 = v2131;
                v2752 = v2274;
                v2753 = v2417;
                v2754 = v2560;
                v2755 = v2704;
                v2756 = v2724;
                v2757 = v2742;
                v2758 = v2744;
                v2759 = v2737;
                v2760 = v2740;
            }
#ifdef GBUFFER_DIRECT
            uint v10033 = v10002.Load(72u + v10003);
            uint v2782 = descriptors.Load(v2780 + 328u);
            uint v2790 = buf(v2782).base;
            ByteAddressBuffer v2796 = ResourceDescriptorHeap[buf(v2782).slot];
            uint v2799 = (min((((v64 & 65535u) << 8u) + (v10033 << 2u)), (0x7fffffc0u - v2790))) + v2790;
            uint v2800 = v2796.Load(v2799);
            uint v2873, v2874, v2875, v2876, v2877, v2878, v2880, v2879;
            uint v2882;
            float v2881;
            if (asint(v2800) < 0) {
                v2873 = 0u;
                v2874 = v1557;
                v2875 = v2748;
                v2876 = 0u;
                v2877 = v2759;
                v2878 = v2760;
                v2880 = 0u;
                v2879 = 0u;
#else
            uint v2761 = v64 & 65535u;
            uint v2764 = descriptors.Load((v8.y >> 5u) << 2u);
            ByteAddressBuffer v2772 = ResourceDescriptorHeap[buf(v2764).slot];
            uint v2777 = v2772.Load(72u + (buf(v2764).base));
            uint v2780 = (v8.x >> 5u) << 2u;
            uint v2782 = descriptors.Load(v2780 + 328u);
            uint v2790 = buf(v2782).base;
            ByteAddressBuffer v2796 = ResourceDescriptorHeap[buf(v2782).slot];
            uint v2799 = (min(((v2761 << 8u) + (v2777 << 2u)), (0x7fffffc0u - v2790))) + v2790;
            uint v2800 = v2796.Load(v2799);
            uint v2873, v2874, v2875, v2876, v2877, v2878, v2879, v2880;
            uint v2882;
            float v2881;
            if (asint(v2800) < 0) {
                v2873 = 0u;
                v2874 = v1557;
                v2875 = v2748;
                v2876 = 0u;
                v2877 = v2759;
                v2878 = v2760;
                v2879 = 0u;
                v2880 = 0u;
#endif
                v2881 = 0.0f;
                v2882 = 0u;
            } else {
                uint v2804 = v2800 * 100u;
                uint v2808 = descriptors.Load(v2780 + 96u);
                uint v2814 = buf(v2808).slot;
                ByteAddressBuffer v2816 = ResourceDescriptorHeap[v2814];
                uint v2819 = buf(v2808).base;
                uint v2820 = 0x7fffffc0u - v2819;
                uint v2823 = v2816.Load(min((v2804 + 8u), v2820) + v2819);
                uint v2827 = v2816.Load(min(v2804, v2820) + v2819);
#ifdef GBUFFER_DIRECT
                uint3 v9101 = readRow(strides, v2816, v2814, v2819, v2804 + 20u);
                uint3 v9100 = readRow(strides, v2816, v2814, v2819, v2804 + 36u);
#else
                uint3 v9101 = readRow(strides, v2816, v2814, v2819, v2804 + 36u);
                uint3 v9100 = readRow(strides, v2816, v2814, v2819, v2804 + 20u);
#endif
                float v2852 = asfloat(v9100.y);
                uint v2862 = v2816.Load((min((v2804 + 80u), v2820)) + v2819);
                uint v2866 = v2816.Load((min((v2804 + 96u), v2820)) + v2819);
                uint v2868 = v2823 | v2827;
                v2873 = v2868;
                v2874 = v2862;
                v2875 = v2866;
                v2876 = ((v2868 != 0u) ? 0xffffffffu : 0u);
                v2877 = v9101.z;
                v2878 = v9101.y;
#ifdef GBUFFER_DIRECT
                v2880 = v9101.x;
                v2879 = v9100.z;
#else
                v2879 = v9100.z;
                v2880 = v9101.x;
#endif
                v2881 = v2852;
                v2882 = v9100.x;
            }
            uint v2908, v2909, v2910, v2911;
            if (0xffffffffu == v2876) {
                bool v2887 = (v2875 & 0xff0000u) != 0u;
                uint v2889 = v2887 ? v392 : v336;
                uint v2890 = v2887 ? v393 : v337;
                if ((v2874 & 256u) == 0u) {
                    v2908 = v2890;
#ifdef GBUFFER_DIRECT
                    v2909 = v2889;
                    v2910 = v2877;
                    v2911 = v2879;
                } else {
                    float v2894 = asfloat(v2889);
                    float v2901 = asfloat(v2890);
                    uint v2905 = asuint(mad(v2881, v2901, (mad(v2894, asfloat(v2882), asfloat(v2879)))));
                    float v2902 = mad(asfloat(v2878), v2901, (mad(asfloat(v2880), v2894, asfloat(v2877))));
                    uint v2903 = asuint(v2902);
                    v2908 = v2905;
                    v2909 = v2903;
                    v2910 = v2903;
                    v2911 = v2905;
                }
            } else {
                v2908 = 0u;
                v2909 = 0u;
                v2910 = v2877;
#else
                    v2909 = v2877;
                    v2910 = v2889;
                    v2911 = v2879;
                } else {
                    float v2894 = asfloat(v2889);
                    float v2901 = asfloat(v2890);
                    float v2902 = mad(asfloat(v2878), v2901, (mad(asfloat(v2880), v2894, asfloat(v2877))));
                    uint v2903 = asuint(v2902);
                    uint v2905 = asuint(mad(v2881, v2901, (mad(v2894, asfloat(v2882), asfloat(v2879)))));
                    v2908 = v2903;
                    v2909 = v2903;
                    v2910 = v2905;
                    v2911 = v2905;
                }
            } else {
                v2908 = 0u;
                v2909 = v2877;
                v2910 = 0u;
#endif
                v2911 = v2879;
            }
            uint v2984, v2985, v2986, v2987, v2988, v2989, v2990, v2991;
            uint v2992;
            if (asint(v2800) > -1) {
                uint v2916 = (v2800 + 1u) * 100u;
                uint v2920 = descriptors.Load(v2780 + 96u);
                uint v2926 = buf(v2920).slot;
                ByteAddressBuffer v2928 = ResourceDescriptorHeap[v2926];
                uint v2931 = buf(v2920).base;
                uint v2932 = 0x7fffffc0u - v2931;
                uint v2935 = v2928.Load(min((v2916 + 8u), v2932) + v2931);
                uint v2939 = v2928.Load(min(v2916, v2932) + v2931);
#ifdef GBUFFER_DIRECT
                uint3 v9103 = readRow(strides, v2928, v2926, v2931, v2916 + 20u);
                uint3 v9102 = readRow(strides, v2928, v2926, v2931, v2916 + 36u);
                uint v2974 = v2928.Load((min((v2916 + 80u), v2932)) + v2931);
                uint v2978 = v2928.Load((min((v2916 + 96u), v2932)) + v2931);
                v2984 = v2978;
                v2985 = v2974;
                v2986 = v9103.z;
                v2987 = v9103.y;
                v2988 = v9103.x;
                v2989 = v9102.z;
                v2990 = (((v2935 | v2939) != 0u) ? 0xffffffffu : 0u);
                v2991 = v9102.y;
                v2992 = v9102.x;
            } else {
                v2984 = 0u;
                v2985 = v2873;
                v2986 = v2910;
                v2987 = v2878;
                v2988 = v2880;
                v2989 = v2911;
#else
                uint3 v9103 = readRow(strides, v2928, v2926, v2931, v2916 + 36u);
                uint3 v9102 = readRow(strides, v2928, v2926, v2931, v2916 + 20u);
                uint v2974 = v2928.Load((min((v2916 + 80u), v2932)) + v2931);
                uint v2978 = v2928.Load((min((v2916 + 96u), v2932)) + v2931);
                v2984 = v2978;
                v2985 = v2974;
                v2986 = v9103.z;
                v2987 = v9103.y;
                v2988 = v9102.z;
                v2989 = v9103.x;
                v2990 = (((v2935 | v2939) != 0u) ? 0xffffffffu : 0u);
                v2991 = v9102.y;
                v2992 = v9102.x;
            } else {
                v2984 = 0u;
                v2985 = v2873;
                v2986 = v2909;
                v2987 = v2878;
                v2988 = v2911;
                v2989 = v2880;
#endif
                v2990 = 0u;
                v2991 = v2882;
                v2992 = 0u;
            }
            uint v3019, v3020;
            if (0xffffffffu == v2990) {
                bool v2997 = (v2984 & 0xff0000u) != 0u;
                uint v2999 = v2997 ? v392 : v336;
                uint v3000 = v2997 ? v393 : v337;
                if ((v2985 & 256u) == 0u) {
                    v3019 = v3000;
                    v3020 = v2999;
                } else {
                    float v3004 = asfloat(v2999);
                    float v3011 = asfloat(v3000);
#ifdef GBUFFER_DIRECT
                    float v3012 = mad(asfloat(v2991), v3011, (mad(v3004, asfloat(v2992), asfloat(v2989))));
                    float v3015 = mad(asfloat(v2987), v3011, (mad(asfloat(v2988), v3004, asfloat(v2986))));
                    v3019 = asuint(v3012);
                    v3020 = asuint(v3015);
                }
            } else {
                v3019 = 0u;
                v3020 = 0u;
            }
            uint v3022 = f32tof16(v266);
            uint v3024 = f32tof16(v1700);
            uint v3027 = f32tof16(asfloat(v1454));
            uint v3028 = f32tof16(v1420);
            uint v10034 = f32tof16(v1421);
            uint v10035 = f32tof16(v265);
            uint v3036 = (1u == v687) ? 48128u : 15360u;
            float v3038 = mad(v647, v650, (-(v648 * v651)));
            float v3039 = mad(v707, v650, (v708 * v651));
            float v3040 = mad(v707, mad(v646, v651, -(v647 * v649)), (v708 * (mad(v648, v649, (-(v646 * v650))))));
            uint v10036 = f32tof16(asfloat(v2909));
            uint v3055 = f32tof16(asfloat(v2908));
            uint v3045 = f32tof16(asfloat(v3020));
            uint v3047 = f32tof16(asfloat(v3019));
            uint v3048 = f32tof16(v1414);
            uint v3043 = f32tof16(v1418);
            uint v3050 = f32tof16(v1413);
            uint v3051 = f32tof16(v1415);
            uint v3052 = f32tof16(v1416);
            uint v3042 = f32tof16(v1419);
#else
                    float v3012 = mad(asfloat(v2987), v3011, (mad(asfloat(v2989), v3004, asfloat(v2986))));
                    float v3015 = mad(asfloat(v2991), v3011, (mad(v3004, asfloat(v2992), asfloat(v2988))));
                    v3019 = asuint(v3012);
                    v3020 = asuint(v3015);
                }
            } else {
                v3019 = 0u;
                v3020 = 0u;
            }
            uint v3022 = f32tof16(v266);
            uint v3024 = f32tof16(v1700);
            uint v3027 = f32tof16(asfloat(v2910));
            uint v3028 = f32tof16(v265);
            uint v3036 = (1u == v687) ? 48128u : 15360u;
            float v3038 = mad(v647, v650, (-(v648 * v651)));
            float v3039 = mad(v707, v650, (v708 * v651));
            float v3040 = mad(v707, (mad(v646, v651, (-(v647 * v649)))), (v708 * (mad(v648, v649, (-(v646 * v650))))));
            uint v3041 = f32tof16(v1419);
            uint v3042 = f32tof16(v1420);
            uint v3043 = f32tof16(v1421);
            uint v3045 = f32tof16(asfloat(v3020));
            uint v3047 = f32tof16(asfloat(v3019));
            uint v3048 = f32tof16(v1414);
            uint v3049 = f32tof16(v1418);
            uint v3050 = f32tof16(v1413);
            uint v3051 = f32tof16(v1415);
            uint v3052 = f32tof16(v1416);
            uint v3053 = f32tof16(v1695);
            uint v3055 = f32tof16(asfloat(v2908));
#endif
            uint v3056 = f32tof16(v1417);
            uint v3057 = f32tof16(v226);
            uint v3058 = f32tof16(v225);
            uint v3059 = f32tof16(v224);
            uint v3061 = f32tof16(mad(v709, v649, v3039));
            uint v3063 = f32tof16(mad(v709, v3038, v3040));
            uint v3064 = f32tof16(v710);
            uint v3065 = f32tof16(v449);
            uint v3067 = f32tof16(asfloat(v450));
            uint v3068 = f32tof16(v501);
            uint v3069 = f32tof16(v502);
            v3071 = v1701;
            v3072 = v1731;
            v3073 = v1730;
            v3074 = v1735;
            v3075 = v1739;
            v3076 = v1743;
            v3077 = v1737;
            v3078 = v1744;
            v3079 = v1486;
            v3080 = v1487;
            v3081 = v336;
            v3082 = v337;
            v3083 = v2749;
            v3084 = v2750;
            v3085 = v2751;
            v3086 = v2752;
            v3087 = v2753;
            v3088 = v2754;
#ifdef GBUFFER_DIRECT
            v3089 = v10034;
            v3090 = v10035;
            v3091 = v3028;
            v3092 = v2755;
            v3093 = v2756;
            v3094 = v2757;
            v3095 = v2758;
            v3096 = v3043;
            v3097 = v3059;
            v3098 = v3042;
            v3099 = v3064;
            v3100 = v3069;
            v3101 = v3068;
            v3102 = v3067;
            v3103 = v3065;
            v3104 = v3048;
            v3105 = v3024;
            v3106 = v3022;
            v3107 = v3063;
            v3108 = v3061;
            v3109 = v3056;
            v3110 = v3058;
            v3111 = v3057;
            v3112 = v3027;
            v3113 = v3052;
            v3114 = v3036;
            v3115 = v3047;
            v3116 = v3045;
            v3117 = v3051;
            v3118 = v3050;
            v3119 = v3055;
            v3120 = v10036;
#else
            v3089 = v3069;
            v3090 = v3068;
            v3091 = v3067;
            v3092 = v2755;
            v3093 = v2756;
            v3094 = v2757;
            v3095 = v2758;
            v3096 = v3043;
            v3097 = v3028;
            v3098 = v3042;
            v3099 = v3041;
            v3100 = v3059;
            v3101 = v3049;
            v3102 = v3064;
            v3103 = v3065;
            v3104 = v3048;
            v3105 = v3024;
            v3106 = v3022;
            v3107 = v3063;
            v3108 = v3061;
            v3109 = v3056;
            v3110 = v3058;
            v3111 = v3057;
            v3112 = v3053;
            v3113 = v3052;
            v3114 = v3036;
            v3115 = v3047;
            v3116 = v3045;
            v3117 = v3051;
            v3118 = v3050;
            v3119 = v3055;
            v3120 = v3027;
#endif
            v3121 = 15360u;
        } else {
            v3071 = 0.0f;
            v3072 = 0.0f;
            v3073 = -1.0f;
            v3074 = 1.0f;
            v3075 = 0.0f;
            v3076 = 0.0f;
            v3077 = 0.0f;
            v3078 = 0u;
            v3079 = 0u;
            v3080 = 0u;
            v3081 = 0u;
            v3082 = 0u;
            v3083 = 0u;
            v3084 = 0u;
            v3085 = 0.0f;
            v3086 = 0.0f;
            v3087 = 0.0f;
            v3088 = 0.0f;
            v3089 = 0u;
            v3090 = 0u;
            v3091 = 0u;
            v3092 = 0.0f;
            v3093 = 0.0f;
            v3094 = 0.0f;
            v3095 = 0.0f;
            v3096 = 0u;
            v3097 = 0u;
            v3098 = 0u;
            v3099 = 0u;
            v3100 = 0u;
            v3101 = 0u;
            v3102 = 0u;
            v3103 = 0u;
            v3104 = 0u;
            v3105 = 0u;
            v3106 = 0u;
            v3107 = 0u;
            v3108 = 0u;
            v3109 = 0u;
            v3110 = 0u;
            v3111 = 0u;
            v3112 = 0u;
            v3113 = 0u;
            v3114 = 0u;
            v3115 = 0u;
            v3116 = 0u;
            v3117 = 0u;
            v3118 = 0u;
            v3119 = 0u;
            v3120 = 0u;
            v3121 = 0u;
        }
        uint v3127 = (v3118 | (v3117 << 16u));
        uint v3134 = (v3104 | (v3109 << 16u));

        // Retain full position precision and the original half-rounded attributes.
        verts[tid].pos.x = v3071;
        verts[tid].pos.y = v3072;
        verts[tid].pos.z = v3073;
        verts[tid].pos.w = v3074;
        verts[tid].t0.x = asfloat(v3081);
        verts[tid].t0.y = asfloat(v3082);
        verts[tid].t0.z = asfloat(v3083);
        verts[tid].t0.w = asfloat(v3084);
        verts[tid].t8.x = v3085;
        verts[tid].t8.y = v3086;
        verts[tid].t8.z = v3087;
        verts[tid].t8.w = v3088;
        verts[tid].t13.x = v3075;
        verts[tid].t13.y = v3076;
        verts[tid].t13.z = v3077;
        verts[tid].t14.x = v3092;
        verts[tid].t14.y = v3093;
        verts[tid].t14.z = v3094;
        verts[tid].t14.w = v3095;
        verts[tid].t1.x = f16tof32(v3127);
        verts[tid].t1.y = (f16tof32(v3127 >> 16u));
        verts[tid].t1.z = f16tof32(v3113);
        verts[tid].t1.w = f16tof32(v3112);
        verts[tid].t2.x = f16tof32(v3120);
        verts[tid].t2.y = f16tof32(v3119);
        verts[tid].t2.z = f16tof32(v3116);
        verts[tid].t2.w = f16tof32(v3115);
#ifdef GBUFFER_DIRECT
        verts[tid].t4.x = f16tof32(v3098);
        verts[tid].t4.y = f16tof32(v3091);
        verts[tid].t4.z = f16tof32(v3089);
        verts[tid].t3.x = f16tof32(v3121);
        verts[tid].t3.y = f16tof32(v3090);
        verts[tid].t3.z = f16tof32(v3106);
        verts[tid].t3.w = f16tof32(v3105);
        verts[tid].t5.x = f16tof32(v3134);
        verts[tid].t5.y = (f16tof32(v3134 >> 16u));
        verts[tid].t5.z = f16tof32(v3096);
        verts[tid].t5.w = f16tof32(v3114);
        verts[tid].t7.x = f16tof32(v3080);
        verts[tid].t7.y = f16tof32(v3079);
        verts[tid].t9.x = f16tof32(v3111);
        verts[tid].t9.y = f16tof32(v3110);
        verts[tid].t9.z = f16tof32(v3097);
        verts[tid].t11.x = f16tof32(v3108);
        verts[tid].t11.y = f16tof32(v3107);
        verts[tid].t11.z = f16tof32(v3099);
        verts[tid].t15.x = f16tof32(v3103);
        verts[tid].t15.y = f16tof32(v3102);
        verts[tid].t15.z = f16tof32(v3101);
        verts[tid].t15.w = f16tof32(v3100);
#else
        verts[tid].t4.x = f16tof32(v3099);
        verts[tid].t4.y = f16tof32(v3098);
        verts[tid].t4.z = f16tof32(v3096);
        verts[tid].t3.x = f16tof32(v3121);
        verts[tid].t3.y = f16tof32(v3097);
        verts[tid].t3.z = f16tof32(v3106);
        verts[tid].t3.w = f16tof32(v3105);
        verts[tid].t5.x = f16tof32(v3134);
        verts[tid].t5.y = (f16tof32(v3134 >> 16u));
        verts[tid].t5.z = f16tof32(v3101);
        verts[tid].t5.w = f16tof32(v3114);
        verts[tid].t7.x = f16tof32(v3080);
        verts[tid].t7.y = f16tof32(v3079);
        verts[tid].t9.x = f16tof32(v3111);
        verts[tid].t9.y = f16tof32(v3110);
        verts[tid].t9.z = f16tof32(v3100);
        verts[tid].t11.x = f16tof32(v3108);
        verts[tid].t11.y = f16tof32(v3107);
        verts[tid].t11.z = f16tof32(v3102);
        verts[tid].t15.x = f16tof32(v3103);
        verts[tid].t15.y = f16tof32(v3091);
        verts[tid].t15.z = f16tof32(v3090);
        verts[tid].t15.w = f16tof32(v3089);
#endif
        verts[tid].color0.x = v3078;
#endif
    }
}
