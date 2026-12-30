// 53a2a19cf91c6088 | Meshlet and packed texture coordinates
// Build standalone DXIL with build_gbuffer.py to retain form-0 arithmetic and packing.
// Form 0 only, expected_binds = 44d473c9bc610e08
// v numbers trace rounding and branch joins to the unmasked form-0 program.
#include "gbuffer_words.hlsli"

cbuffer CB0 : register(b0, space0) { uint4 root[5]; }
ByteAddressBuffer descriptors : register(t252, space1);
ByteAddressBuffer strides : register(t255, space1);
ByteAddressBuffer stream3 : register(t3, space1);
ByteAddressBuffer data0 : register(t0, space2);

struct Output {
    float4 pos : SV_Position;
    float4 color0 : COLOR0;
    float4 color1 : COLOR1;
    float4 t0 : TEXCOORD0;
    float3 t1 : TEXCOORD1;
    float4 t4 : TEXCOORD4;
    float3 t3 : TEXCOORD3;
    float t9 : TEXCOORD9;
    float2 t7 : TEXCOORD7;
    float4 t10 : TEXCOORD10;
};

[numthreads(128, 1, 1)]
[outputtopology("triangle")]
void main(uint tid : SV_GroupIndex, uint3 group : SV_GroupID,
          out vertices Output verts[128], out indices uint3 tris[128])
{
    uint4 v5 = root[4];
    uint4 v8 = root[2u + v5.y];
    uint groupIndex = group.x & 0x1ffffffu;
    uint4 v13 = root[3u + v5.y];
    uint v20 = (v8.x >> 5u) << 2u;
    uint4 v24 = descriptors.Load4(v20 + 344u);
    ByteAddressBuffer v32 = ResourceDescriptorHeap[buf(v24.x).slot];
    uint v35 = buf(v24.x).base;
    uint v39 = v32.Load((min((v13.z + 8u), (0x7fffffc0u - v35))) + v35);
    uint v42 = (v8.y >> 5u) << 2u;
    uint v44 = descriptors.Load(v42 + 4u);
    ByteAddressBuffer v52 = ResourceDescriptorHeap[buf(v44).slot];
    uint v57 = v52.Load(20u + (buf(v44).base));
    ByteAddressBuffer v67 = ResourceDescriptorHeap[buf(v24.w).slot];
    uint v70 = buf(v24.w).base;
    uint2 v74 = v67.Load2((min((v57 * 48u), (0x7fffffc0u - v70))) + v70);
    uint4 v83 = root[4u + v5.y];
    uint v109;
    if ((v13.y & 0x10000000u) == 0u) {
        uint v103 = data0.Load((v83.z >> 28u) & 12u);
        v109 = (((v103 & 0x1ffffu) > groupIndex) ? groupIndex : 0u);
    } else {
        Buffer<float4> v94 = ResourceDescriptorHeap[(v13.y & 1023u)];
        float4 v95 = v94[(((v13.y >> 6u) & 0x1ffff0u) + groupIndex)];
        uint v98 = WaveReadLaneFirst(asuint(v95.x));
        v109 = (v98 & 65535u);
    }
    uint v113 = (v83.z >> 28u) & 12u;
    uint2 v114 = data0.Load2(v113);
    uint2 v119 = data0.Load2(((v109 << 4u) | 12u) + v113);
    uint vertexCount = (v119.x & 127u) + 1u;
    uint v127 = ((v114.x << 4u) & 0x1ffff0u) | 12u;
    uint triangleCount = ((v119.x >> 7u) & 127u) + 1u;

    // Emit indices independently of the vertex path. Both counts include the encoded +1.
    SetMeshOutputCounts(vertexCount, triangleCount);
    if (tid < triangleCount) {
        uint v1095 = (((((v119.x << 1u) & 0x10000u) | (v119.y >> 16u)) + tid) << 2u) + v127;
        uint v1097 = data0.Load(v1095 + v113);
        tris[tid] = triangleIndices(v1097, vertexCount);
    }

    if (tid < vertexCount) {
        // Fetch and decode only the vertices in this meshlet.
        uint4 v132 = stream3.Load4(0u);
        float4 v141 = stream3.Load<float4>(96u);
        float4 v147 = stream3.Load<float4>(112u);
        uint v148 = asuint(v141.w);
        uint v157 = (tid << 1u) + ((((((v119.x << 2u) & 0x10000u) | (v119.y & 65535u)) << 1u) + v127) + (v114.y << 2u));
        uint v161 = data0.Load(min(((0x7ffffffcu & v157) + v113), 0x7fffffc0u));
        uint vertexIndex = (1u == ((v157 >> 1u) & 1u)) ? (v161 >> 16u) : (65535u & v161);
        uint2 v174 = stream3.Load2(streamAddress(v132.x, vertexIndex));
        float v185 = mad((float(v174.y >> 16u)), v147.z, v141.z);
        float v187 = mad((float(v174.x >> 8u)), v147.x, v141.x);
        float v188 = mad((float((v174.x & 255u) | ((v174.y << 8u) & 0xffff00u))), v147.y, v141.y);
        float v196, v197, v198;
        if (v148 == 0u) {
            v196 = v187;
            v197 = v188;
            v198 = v185;
        } else {
            bool v190 = v148 == 1u;
            v196 = (v190 ? v187 : v185);
            v197 = (v190 ? v185 : v188);
            v198 = (v190 ? v188 : v187);
        }
        uint v203 = streamAddress(v132.y, vertexIndex);
        float v244, v245, v246, v247;
        if ((v132.y & 15u) != 6u) {
            float4 v238 = stream3.Load<float4>(v203);
            v244 = v238.x;
            v245 = v238.y;
            v246 = v238.z;
            v247 = v238.w;
        } else {
            uint v207 = stream3.Load(v203);
            v244 = (unorm8(v207 & 255u));
            v245 = (unorm8((v207 >> 8u) & 255u));
            v246 = (unorm8((v207 >> 16u) & 255u));
            v247 = (unorm8(v207 >> 24u));
        }
        uint v252 = streamAddress(v132.w, vertexIndex);
        float v298, v299;
        if ((v132.w & 15u) != 2u) {
            uint v260 = stream3.Load(v252);
            float v296 = v147.w * (unpackSigned(asuint(asint(v260 & 0xffff0000u) >> 16u)));
            v298 = (v147.w * (unpackSigned(asuint(asint(v260 << 16u) >> 16))));
            v299 = v296;
        } else {
            float2 v256 = stream3.Load<float2>(v252);
            v298 = v256.x;
            v299 = v256.y;
        }
        uint v300 = stream3.Load(16u);
        uint v307 = streamAddress(v300, vertexIndex);
        uint v354;
        float v355;
        if ((v300 & 15u) != 2u) {
            uint v315 = stream3.Load(v307);
            uint v351 = asuint(v147.w * (unpackSigned(asuint(asint(v315 << 16u) >> 16))));
            float v352 = v147.w * (unpackSigned(asuint(asint(v315 & 0xffff0000u) >> 16u)));
            v354 = v351;
            v355 = v352;
        } else {
            float2 v310 = stream3.Load<float2>(v307);
            v354 = asuint(v310.x);
            v355 = v310.y;
        }
        uint v356 = stream3.Load(56u);
        uint v363 = streamAddress(v356, vertexIndex);
        uint v410;
        float v411;
        if ((v356 & 15u) != 2u) {
            uint v371 = stream3.Load(v363);
            uint v407 = asuint(v147.w * (unpackSigned(asuint(asint(v371 << 16u) >> 16))));
            float v408 = v147.w * (unpackSigned(asuint(asint(v371 & 0xffff0000u) >> 16u)));
            v410 = v407;
            v411 = v408;
        } else {
            float2 v366 = stream3.Load<float2>(v363);
            v410 = asuint(v366.x);
            v411 = v366.y;
        }
        uint v417 = stream3.Load(streamAddress(v132.z, vertexIndex));
        float v555, v556, v557, v558, v559, v560;
        if (0 > asint(v417)) {
            float v488 = mad(0.0019550342f, (float(1023u & v417)), -1.0f);
            float v489 = mad(0.0019550342f, (float((v417 >> 10u) & 1023u)), -1.0f);
            float v490 = mad((float((v417 >> 20u) & 1023u)), 0.0061419215f, -3.1415927f);
            float v494 = 0.15915494f * v490;
            float v496 = (1.0f - abs(v488)) - abs(v489);
            uint v499 = asuint(saturate(-v496));
            uint v500 = v499 ^ 0x80000000u;
            float v504 = (asfloat((0.0f <= v489) ? v500 : v499)) + v489;
            float v508 = (asfloat((0.0f <= v488) ? v500 : v499)) + v488;
            float v511 = rsqrt(mad(v496, v496, (mad(v508, v508, (v504 * v504)))));
            precise float v512 = v511 * v496;
            float v514 = (v496 == 0.0f) ? 0.0f : v512;
            float v516 = (0.0f <= v514) ? 1.0f : -1.0f;
            precise float v519 = v504 * v511;
            float v521 = (v504 == 0.0f) ? 0.0f : v519;
            precise float v522 = 1.0f / mad(v511, v496, v516);
            float v524 = mad(v490, 0.15915494f, (-trunc(v494)));
            precise float v525 = v508 * v511;
            float v527 = (v508 == 0.0f) ? 0.0f : v525;
            float v530 = (v524 - round(v524)) * 6.2831855f;
            float v531 = sin(v530);
            float v532 = v516 * v527;
            precise float v533 = v521 * v522;
            float v535 = (v521 == 0.0f) ? 0.0f : v533;
            precise float v536 = v522 * v527;
            float v539 = cos(v530);
            float v540 = v535 * v527;
            float v549 = mad((mad(((v527 == 0.0f) ? 0.0f : v536), v532, -1.0f)), v539, (-(v540 * v531)));
            v555 = (mad(v532, v539, (-(v521 * v531))));
            v556 = v514;
            v557 = v549;
            v558 = (mad((v516 * v540), v539, (-(mad(v535, v521, -v516) * v531))));
            v559 = v521;
            v560 = v527;
        } else {
            float v428 = mad(0.007843138f, (float(v417 & 255u)), -1.0f);
            float v430 = mad(0.007843138f, (float((v417 >> 8u) & 255u)), -1.0f);
            float v431 = mad(0.015748031f, (float((v417 >> 16u) & 127u)), -1.0f);
            float v434 = mad(0.015748031f, (float((v417 >> 23u) & 127u)), -1.0f);
            float v439 = (1.0f - abs(v428)) - abs(v430);
            float v441 = (1.0f - abs(v431)) - abs(v434);
            uint v444 = asuint(saturate(-v439));
            uint v447 = asuint(saturate(-v441));
            uint v448 = v444 ^ 0x80000000u;
            float v452 = (asfloat((0.0f <= v430) ? v448 : v444)) + v430;
            uint v453 = v447 ^ 0x80000000u;
            float v457 = (asfloat((0.0f <= v434) ? v453 : v447)) + v434;
            float v461 = (asfloat((0.0f <= v428) ? v448 : v444)) + v428;
            float v465 = (asfloat((0.0f <= v431) ? v453 : v447)) + v431;
            float v471 = max((mad(v439, v439, (mad(v461, v461, (v452 * v452))))), 1.1754944e-38f);
            float v472 = rsqrt(v471);
            float v473 = max((mad(v441, v441, (mad(v465, v465, (v457 * v457))))), 1.1754944e-38f);
            float v474 = rsqrt(v473);
            v555 = (v474 * v441);
            v556 = (v472 * v439);
            v557 = (v465 * v474);
            v558 = (v457 * v474);
            v559 = (v452 * v472);
            v560 = (v461 * v472);
        }
        uint v561 = v74.x & 65535u;
        uint v562 = v74.y >> 16u;
        Texture1D<float4> v566 = ResourceDescriptorHeap[textureSlot(v39)];
        uint4 v567 = dimensions(v566);
        uint v569 = v567.x - 1u;
        uint v570 = (v569 >> 2u) & 16383u;
        uint v572 = (v417 >> 30u) & 1u;
        float v574 = mad(v556, v556, (mad(v560, v560, (v559 * v559))));
        uint2 v576 = descriptors.Load2(v42 + 16u);
        ByteAddressBuffer v584 = ResourceDescriptorHeap[buf(v576.x).slot];
        uint v587 = buf(v576.x).base;
        float4 v588 = v584.Load<float4>(v587);
        float4 v594 = v584.Load<float4>(16u + v587);
        float4 v600 = v584.Load<float4>(32u + v587);
        float4 v606 = v584.Load<float4>(48u + v587);
        float4 v612 = v584.Load<float4>(64u + v587);
        float4 v618 = v584.Load<float4>(80u + v587);
        float4 v624 = v584.Load<float4>(96u + v587);
        float4 v630 = v584.Load<float4>(112u + v587);
        uint v637 = descriptors.Load((v8.z >> 5u) << 2u);
        bool v639 = asint(v637) < 0;
        uint v643 = v639 ? (v637 << 4u) : 0u;
        ByteAddressBuffer v646 = ResourceDescriptorHeap[buf(v637).slot];
        float3 v647 = v646.Load<float3>(v643);
        float v654 = mad(v588.z, v588.z, (mad(v588.y, v588.y, (v588.x * v588.x))));
        float v655 = mad(v555, v600.z, (mad(v594.z, v558, (v588.z * v557))));
        uint v658 = descriptors.Load(v20 + 292u);
        ByteAddressBuffer v666 = ResourceDescriptorHeap[buf(v658).slot];
        uint v671 = min(((v561 << 3u) + (buf(v658).base)), 0x7fffffc0u);
        float v672 = v666.Load<float>(v671);
        bool v675 = 0.1f > v574;
        float v679 = v675 ? 0.0f : v560;
        float v680 = v675 ? 0.0f : v559;
        float v681 = v675 ? 1.0f : v556;
        float v693 = mad(v600.y, v681, (mad(v594.y, v680, (v588.y * v679))));
        float v694 = mad(v600.x, v681, (mad(v594.x, v680, (v588.x * v679))));
        float v695 = mad(v600.z, v681, (mad(v594.z, v680, (v588.z * v679))));
        uint v696 = ((v569 & 3u) | (v570 << 2u)) + 1u;
        uint v697 = uint(float(asint(uint((v672 < 0.0f) ? v647.x : v672))));
        uint v700 = v696 & 7u;
        float v702 = mad(v555, v600.y, (mad(v594.y, v558, (v588.y * v557))));
        precise float v703 = v588.x * v198;
        uint v704 = uint(mad(255.0f, v246, 0.5f));
        float v707 = max((mad(v695, v695, (mad(v694, v694, (v693 * v693))))), 1.1754944e-38f);
        float v708 = rsqrt(v707);
        float v714 = mad(v555, v600.x, (mad(v594.x, v558, (v588.x * v557))));
        uint v715 = v696 >> (8u - v700);
        precise float v716 = v588.z * v198;
        precise float v723 = v606.z + (mad(v600.z, v196, mad(v594.z, v197, v716)));
        float4 v725 = v566.Load(int2(((((v697 >= v715) ? (0xffffffffu + v715) : v697) * (256u >> v700)) + v704), 0u));
        precise float v730 = v606.x + (mad(v600.x, v196, mad(v594.x, v197, v703)));
        precise float v731 = v588.y * v198;
        precise float v734 = v606.y + (mad(v600.y, v196, mad(v594.y, v197, v731)));
        precise float v735 = v588.w * v198;
        precise float v738 = v606.w + (mad(v600.w, v196, mad(v594.w, v197, v735)));
        bool v740 = asint(v576.y) < 0;
        uint v744 = v740 ? (v576.y << 4u) : 0u;
        ByteAddressBuffer v747 = ResourceDescriptorHeap[buf(v576.y).slot];
        float4 v749 = v747.Load<float4>(v744 + 352u);
        float4 v755 = v747.Load<float4>(v744 + 368u);
        float4 v761 = v747.Load<float4>(v744 + 384u);
        float4 v767 = v747.Load<float4>(v744 + 400u);
        precise float v772 = v749.x * v730;
        precise float v773 = v749.y * v730;
        precise float v774 = v749.z * v730;
        precise float v775 = v749.w * v730;
        float v784 = mad(v767.x, v738, (mad(v761.x, v723, mad(v755.x, v734, v772))));
        float v785 = mad(v767.y, v738, (mad(v761.y, v723, mad(v755.y, v734, v773))));
        float v786 = mad(v767.z, v738, (mad(v761.z, v723, mad(v755.z, v734, v774))));
        float v787 = mad(v767.w, v738, (mad(v761.w, v723, mad(v755.w, v734, v775))));
        float4 v790 = v747.Load<float4>(v744 + 416u);
        float4 v796 = v747.Load<float4>(v744 + 432u);
        float4 v802 = v747.Load<float4>(v744 + 448u);
        float4 v808 = v747.Load<float4>(v744 + 464u);
        float v815 = v630.x + (mad(v624.x, v196, mad(v618.x, v197, (v612.x * v198))));
        float v819 = v630.y + (mad(v624.y, v196, (mad(v618.y, v197, (v612.y * v198)))));
        float v829 = v630.z + (mad(v624.z, v196, (mad(v618.z, v197, (v612.z * v198)))));
        float v833 = v630.w + (mad(v624.w, v196, (mad(v618.w, v197, (v612.w * v198)))));
        bool identityUV = v647.z < 0.0f;
        float v839 = mad(v808.y, v833, (mad(v802.y, v829, (mad(v796.y, v819, (v790.y * v815))))));
        float v842 = mad(v833, v808.x, (mad(v802.x, v829, (mad(v796.x, v819, (v790.x * v815))))));
        float v843 = mad(v808.z, v833, (mad(v802.z, v829, (mad(v796.z, v819, (v790.z * v815))))));
        float v844 = mad(v808.w, v833, (mad(v802.w, v829, (mad(v796.w, v819, (v790.w * v815))))));
        float v845 = v708 * v694;
        float v846 = v708 * v693;
        float v847 = v708 * v695;

        // Both pairs of texture coordinates use the same two affine rows.
        // Keep the identity rows when no transform was selected.
        float3 rowU = float3(1, 0, 0);
        float3 rowV = float3(0, 1, 0);
        if (!identityUV) {
            Buf table = buf(descriptors.Load(v20 + 192u));
            ByteAddressBuffer rows = ResourceDescriptorHeap[table.slot];
            uint offset = v562 * 96u + uint(v647.z) * 12u;
            rowU = asfloat(readRow(strides, rows, table.slot, table.base, offset));
            rowV = asfloat(readRow(strides, rows, table.slot, table.base, offset + 48u));
        }
        float2 primary = float2(mad(rowU.x, v298, mad(rowU.y, v299, rowU.z)),
                                mad(rowV.x, v298, mad(rowV.y, v299, rowV.z)));
        float2 secondary = float2(asfloat(v354), v355);
        if (v646.Load<float>(v643 + 96u) != 0.0f) {
            secondary = float2(mad(rowU.x, secondary.x, mad(rowU.y, secondary.y, rowU.z)),
                               mad(rowV.x, secondary.x, mad(rowV.y, secondary.y, rowV.z)));
        }

        uint v1022 = f32tof16(v655);
        float v1023 = sqrt(v654);
        uint v1024 = f32tof16(v702);
        uint v1025 = f32tof16(v714);
        uint v1026 = (1u == v572) ? 48128u : 15360u;
        uint v1028 = f32tof16(v845);
        uint v1029 = f32tof16(v846);
        uint v1030 = f32tof16(v847);
        uint v1033 = descriptors.Load(v42 + 12u);
        ByteAddressBuffer v1041 = ResourceDescriptorHeap[buf(v1033).slot];
        float2 v1046 = v1041.Load<float2>(68u + (buf(v1033).base));
        float v1049 = v1046.x * (v842 * 0.5f);
        float v1050 = v1046.y * (-0.5f * v839);

        // Retain full position precision and the original half-rounded attributes.
        verts[tid].pos.x = v784;
        verts[tid].pos.y = v785;
        verts[tid].pos.z = v786;
        verts[tid].pos.w = v787;
        verts[tid].color0.x = v244;
        verts[tid].color0.y = v245;
        verts[tid].color0.z = v246;
        verts[tid].color0.w = v247;
        verts[tid].color1.x = v725.x;
        verts[tid].color1.y = v725.y;
        verts[tid].color1.z = v725.z;
        verts[tid].color1.w = v725.w;
        verts[tid].t0 = float4(primary, secondary);
        verts[tid].t7.x = asfloat(v410);
        verts[tid].t7.y = v411;
        verts[tid].t3.x = v730;
        verts[tid].t3.y = v734;
        verts[tid].t3.z = v723;
        verts[tid].t9.x = v1023;
        verts[tid].t10.x = v1049;
        verts[tid].t10.y = v1050;
        verts[tid].t10.z = v843;
        verts[tid].t10.w = v844;
        verts[tid].t1.x = f16tof32(v1028);
        verts[tid].t1.y = f16tof32(v1029);
        verts[tid].t1.z = f16tof32(v1030);
        verts[tid].t4.x = f16tof32(v1025);
        verts[tid].t4.y = f16tof32(v1024);
        verts[tid].t4.z = f16tof32(v1022);
        verts[tid].t4.w = f16tof32(v1026);
    }
}
