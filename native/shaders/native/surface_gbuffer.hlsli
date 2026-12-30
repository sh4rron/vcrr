// Depth-writing surface pass. EXTENDED_VARYINGS consumes TEXCOORD10/11
// from the matching mesh stage. Preserve the packed-half sample boundaries.
#include "gbuffer_words.hlsli"

cbuffer CB0 : register(b0, space0) { uint4 cb0[5]; };
cbuffer CB128 : register(b128, space1) { uint4 cb128[4096]; };
cbuffer CB129 : register(b129, space1) { uint4 cb129[4096]; };
SamplerState smp0 : register(s0, space0);
SamplerState smp1 : register(s1, space0);
ByteAddressBuffer t1_130 : register(t130, space1);
ByteAddressBuffer t1_128 : register(t128, space1);
ByteAddressBuffer t1_129 : register(t129, space1);
#ifdef EXTENDED_VARYINGS
ByteAddressBuffer t2_1 : register(t1, space2);
ByteAddressBuffer t2_0 : register(t0, space2);
Texture2D<float4> t2_3 : register(t3, space2);
ByteAddressBuffer t2_2 : register(t2, space2);
#else
ByteAddressBuffer t2_0 : register(t0, space2);
ByteAddressBuffer t2_1 : register(t1, space2);
Texture2D<float4> t2_2 : register(t2, space2);
#endif

Texture2D<float4> materialMap(uint word)
{
    return ResourceDescriptorHeap[NonUniformResourceIndex(textureSlot(word))];
}

// The 64-byte surface record has adjacent coverage and displacement
// values. The last word is at most 48 + 12 bytes from the record start.
// A record at or past the cap repeats its first clamped word four times.
uint4 surfaceParams(uint offset, uint shift)
{
    if (offset >= 0x7fffffc0u)
        return t2_0.Load(0x7fffffc0u).xxxx;
    return t2_0.Load4(offset + 36u + shift);
}

struct Input {
    noperspective centroid float4 position : SV_Position;
    float4 t1 : TEXCOORD1;
    float4 color1 : COLOR1;
    float4 t2 : TEXCOORD2;
    float4 t3 : TEXCOORD3;
    float4 t4 : TEXCOORD4;
    float4 t5 : TEXCOORD5;
    float3 t6 : TEXCOORD6;
#ifdef EXTENDED_VARYINGS
    float t10 : TEXCOORD10;
    nointerpolation float4 t7 : TEXCOORD7;
    nointerpolation uint3 t8 : TEXCOORD8;
    nointerpolation float t11 : TEXCOORD11;
#else
    nointerpolation float4 t7 : TEXCOORD7;
    nointerpolation uint3 t8 : TEXCOORD8;
#endif
    nointerpolation float4 t9 : TEXCOORD9;
    float3 bary : SV_Barycentrics;
};

struct Output {
    float4 rt0 : SV_Target0;
    float4 rt1 : SV_Target1;
    float2 rt2 : SV_Target2;
    float depth : SV_DepthLessEqual;
};

Output main(Input input)
{
    Output output = (Output)0;
#ifdef QUAD_MASK
    uint rootOffset = cb0[4].x;
    uint4 masked = cb0[rootOffset + 3u];
    uint mask = masked.w;
    uint bit = (uint(input.position.x) & 1u) | ((uint(input.position.y) & 1u) << 1u);
    clip((mask & (1u << bit)) != 0u ? 1.0f : -1.0f);
    uint viewShifts = cb0[rootOffset + 4u].y;
#else
    uint rootOffset = cb0[3].w;
    uint viewShifts = cb0[rootOffset + 4u].x;
#endif

#ifdef EXTENDED_VARYINGS
    // The material has five dwords. Only the first three are texture indices.
    uint3 textures = read3(t2_1, ((viewShifts >> 26u) & 12u), (asuint(int((5.0f * input.t9.x))) << 2u));
    float v30278 = saturate(input.t3.y) + float((input.t8.x >> 3u));
    float v30279 = saturate(input.t3.x) + float((7u & input.t8.x));
    float v70 = f16tof32(0x3c00u);
    float v74 = f16tof32(0x4200u);
    uint v11 = uint(input.t9.x);
    uint surfaceOffset = v11 << 6u;
    uint surfaceShift = (viewShifts >> 28u) & 12u;
    uint v30280 = textures.x & 0x7ffffffu;
    Texture2D<float4> v30281 = ResourceDescriptorHeap[NonUniformResourceIndex(min(v30280, 606782u))];
    float4 v30282 = v30281.SampleBias(smp0, float2((0.125f * v30279), (0.125f * v30278)), mad((v70 - input.t7.x), v74, v70));
    float v107 = f16tof32(0u);
    uint v138, v139, v30283;
    if (v107 < input.t7.y) {
        float v30284 = v70 - input.t7.y;
        uint v30285 = f32tof16(v30284);
        float v124 = saturate(input.t4.x) + float((7u & input.t8.y));
        float v128 = 0.125f * (saturate(input.t4.y) + float((input.t8.y >> 3u)));
        Texture2D<float4> v30286 = ResourceDescriptorHeap[NonUniformResourceIndex(min(v30280, 606782u))];
        float4 v129 = v30286.SampleBias(smp0, float2((0.125f * v124), v128), mad(v30284, v74, v70));
#else
    uint v11 = uint(input.t9.x);
    uint surfaceOffset = v11 << 6u;
    uint surfaceShift = (viewShifts >> 28u) & 12u;
    uint v29 = t2_0.Load(min(((surfaceOffset + 24u) + surfaceShift), 0x7fffffc0u));
    // The material has five dwords. Only the first three are texture indices.
    uint3 textures = read3(t2_1, ((viewShifts >> 26u) & 12u), (asuint(int((5.0f * input.t9.x))) << 2u));
    float v69 = saturate(input.t3.x) + float((7u & input.t8.x));
    float v70 = f16tof32(0x3c00u);
    float v74 = f16tof32(0x4200u);
    float v76 = 0.125f * (saturate(input.t3.y) + float((input.t8.x >> 3u)));
    Texture2D<float4> v99 = ResourceDescriptorHeap[NonUniformResourceIndex(min((textures.x & 0x7ffffffu), 606782u))];
    float4 v100 = v99.SampleBias(smp0, float2((0.125f * v69), v76), mad((v70 - input.t7.x), v74, v70));
    uint v102 = f32tof16(v100.x);
    uint v106 = (f32tof16(v100.y) << 16u) >> 16u;
    float v107 = f16tof32(0u);
    uint v138, v139;
    if (v107 < input.t7.y) {
        float v124 = saturate(input.t4.x) + float((7u & input.t8.y));
        float v128 = 0.125f * (saturate(input.t4.y) + float((input.t8.y >> 3u)));
        float4 v129 = v99.SampleBias(smp0, float2((0.125f * v124), v128), mad((v70 - input.t7.y), v74, v70));
#endif
        uint v134 = f32tof16(v129.y) << 16u;
        uint v136 = v134 >> 16u;
        v138 = (f32tof16(v129.x) | v134);
        v139 = v136;
#ifdef EXTENDED_VARYINGS
        v30283 = v30285;
    } else {
        v138 = 0u;
        v139 = 0u;
        v30283 = 0u;
    }
    uint v167, v168, v30287;
#else
    } else {
        v138 = 0u;
        v139 = 0u;
    }
    uint v167, v168;
#endif
    if (v107 < input.t7.z) {
        float v153 = saturate(input.t5.x) + float((7u & input.t8.z));
        float v154 = saturate(input.t5.y) + float((input.t8.z >> 3u));
        float v158 = mad((v70 - input.t7.z), v74, v70);
#ifdef EXTENDED_VARYINGS
        uint v30288 = asuint(v158);
        Texture2D<float4> v99 = ResourceDescriptorHeap[NonUniformResourceIndex(min(v30280, 606782u))];
#endif
        float4 v159 = v99.SampleBias(smp0, float2((0.125f * v153), (0.125f * v154)), v158);
        uint v165 = (f32tof16(v159.y) << 16u) >> 16u;
        v167 = f32tof16(v159.x);
        v168 = v165;
#ifdef EXTENDED_VARYINGS
        v30287 = v30288;
    } else {
        v167 = 0u;
        v168 = 0u;
        v30287 = v30283;
    }
    float v30289 = input.t7.y * f16tof32(v139);
    float v30290 = mad(input.t7.x, v30282.y, v30289);
    float v172 = f16tof32(v168);
    float v173 = mad(input.t7.z, v172, v30290);
#else
    } else {
        v167 = 0u;
        v168 = 0u;
    }
    float v172 = f16tof32(v168);
    float v173 = mad(input.t7.z, v172, mad(input.t7.x, v100.y, (input.t7.y * f16tof32(v139))));
#endif
    bool v174 = v107 == v173;
    // Discard removes coverage but retains derivatives for surviving neighbours.
    if (v174) discard;
    float v191 = f16tof32(0x3800u);
#ifdef EXTENDED_VARYINGS
    float v30291 = v191 - f16tof32(f32tof16(v30282.x));
    float v208 = f16tof32(((v139 << 16u) >> 16u)) * (v191 - f16tof32(((v138 << 16u) >> 16u)));
    float v210 = mad(input.t7.x, (f16tof32(((f32tof16(v30282.y) << 16u) >> 16u)) * v30291), (input.t7.y * v208));
#else
    float v200 = float(input.t8.y);
    float v202 = float(input.t8.z);
    uint v203 = uint(float(input.t8.x));
    float v208 = f16tof32(((v139 << 16u) >> 16u)) * (v191 - f16tof32(((v138 << 16u) >> 16u)));
    float v210 = mad(input.t7.x, (f16tof32(v106) * (v191 - f16tof32(v102))), (input.t7.y * v208));
#endif
    float v211 = f16tof32(0x68eu);
    float v214 = 1.0f / (v211 + v173);
    float v216 = (mad(input.t7.z, ((v191 - f16tof32(v167)) * v172), v210)) * (v214 + v214);
    float v217 = f16tof32(0xbc00u);
    float v221 = max(min(v216, v217), min(max(v216, v217), v70));
#ifdef EXTENDED_VARYINGS
    uint v203 = uint(float(input.t8.x));
#endif
    float v236 = 0.125f * (float((7u & v203)) + saturate(mad(v221, (input.t3.z - input.t3.x), input.t3.x)));
    float v237 = 0.125f * (saturate(mad(v221, (input.t3.w - input.t3.y), input.t3.y)) + float((v203 >> 3u)));
    // Each waterfall keeps only the tap from the lane's own descriptor.
    // Sample it directly, including helper lanes, before rounding to half.
    float2 uv = float2(v236, v237);
    uint4 surface = f32tof16(materialMap(textures.x).Sample(smp0, uv));
    uint3 normal = f32tof16(materialMap(textures.y).Sample(smp0, uv).xyz);
    uint4 detail = f32tof16(materialMap(textures.z).Sample(smp0, uv));
    float v364 = f16tof32(0x4000u);
    float v365 = mad(f16tof32(normal.x), v364, v217);
    float v367 = mad(f16tof32(normal.y), v364, v217);
    float v370 = asfloat(t1_130.Load(((viewShifts >> 2u) & 12u)));
    float v373 = mad(f16tof32(normal.z), v364, v217);
#ifdef EXTENDED_VARYINGS
    float v378 = f16tof32(detail.y) + -0.5019608f;
    float v380 = f16tof32(detail.x) + -0.5019608f;
    float v383 = abs(v367) + abs(v365);
    float v394 = f16tof32(surface.z);
    float v395 = mad(v378, 1.4f, v394);
    float v397 = rsqrt(max(mad(v373, v373, mad(v365, v365, (v367 * v367))), 1.1754944e-38f));
    float v413 = mad(v380, 1.765f, v394);
    float v414 = mad(v378, -0.711f, mad(v380, -0.343f, v394));
    uint v30292 = f32tof16(v370);
    uint v421 = (asuint(v380) & 0xffff0000u) | f32tof16((v397 * v365));
    uint v417 = f32tof16((v397 * v367));
    float v415 = v397 * v373;
    float v30293 = f16tof32(v30292) * f16tof32(surface.y);
#else
    float v375 = v367 * v367;
    float v378 = f16tof32(detail.y) + -0.5019608f;
    float v380 = f16tof32(detail.x) + -0.5019608f;
    float v383 = abs(v367) + abs(v365);
    float v384 = mad(v365, v365, v375);
    float v390 = mad(v373, v373, v384);
    float v394 = f16tof32(surface.z);
    float v395 = mad(v378, 1.4f, v394);
    float v397 = rsqrt(max(v390, 1.1754944e-38f));
    float v413 = mad(v380, 1.765f, v394);
    float v414 = mad(v378, -0.711f, mad(v380, -0.343f, v394));
    float v415 = v397 * v373;
    uint v417 = f32tof16((v397 * v367));
    uint v421 = (f32tof16(v373) & 0xffff0000u) | f32tof16((v397 * v365));
    float v422 = f16tof32(f32tof16(v370));
    float v426 = saturate((v422 * f16tof32(surface.y)));
    uint v427 = f32tof16(v426);
#endif
    uint v445, v446, v447;
    if (!(v211 > (v383 + abs(v373)))) {
        v445 = f32tof16(v415);
        v446 = v421;
        v447 = v417;
    } else {
        float4 v431 = asfloat(cb128[(10u + rootOffset)]);
        uint v437 = (v421 & 0xffff0000u) | f32tof16(v431.x);
        uint v440 = (v417 & 0xffff0000u) | f32tof16(v431.y);
        v445 = f32tof16(v431.z);
        v446 = v437;
        v447 = v440;
    }
#ifdef EXTENDED_VARYINGS
    uint v450 = f32tof16(saturate(v414));
    uint v452 = f32tof16(saturate(v395));
    float v426 = saturate(v30293);
    uint v454 = f32tof16(saturate(v413));
    float v457 = v426 * (f16tof32(surface.x) + input.t6.x);
#else
    uint v448 = surface.w;
    uint v450 = f32tof16(saturate(v395));
    uint v452 = f32tof16(saturate(v413));
    uint v454 = f32tof16(saturate(v414));
    float v457 = v426 * (f16tof32(surface.x) + input.t6.x);
    uint v458 = f32tof16(v457);
#endif
    uint v634, v635, v636, v637, v638, v639, v640, v641, v642, v643;
    uint v644;
    if (!(0.0f < input.t7.y)) {
        uint v630 = (f32tof16(v383) & 0xffff0000u) | v450;
#ifdef EXTENDED_VARYINGS
        uint v30294 = 0xbf000000u | v452;
        uint v427 = f32tof16(v426);
        uint v458 = f32tof16(v457);
        v634 = surface.w;
        v635 = detail.w;
        v636 = detail.z;
        v637 = v445;
        v638 = v454;
        v639 = v458;
        v640 = v30294;
        v641 = v427;
        v642 = v446;
        v643 = v630;
        v644 = v447;
    } else {
        uint v465 = uint(float(input.t8.y));
        float v473 = 0.125f * (saturate(mad(v221, (input.t4.z - input.t4.x), input.t4.x)) + float((7u & v465)));
        float v477 = 0.125f * (saturate(mad(v221, (input.t4.w - input.t4.y), input.t4.y)) + float((v465 >> 3u)));
        Texture2D<float4> v30295 = ResourceDescriptorHeap[NonUniformResourceIndex(min(v30280, 606782u))];
        float4 v478 = v30295.Sample(smp0, float2(v473, v477));
#else
        uint v632 = (asuint(v378) & 0xffff0000u) | v454;
        v634 = v448;
        v635 = detail.w;
        v636 = detail.z;
        v637 = v445;
        v638 = v452;
        v639 = v458;
        v640 = v630;
        v641 = v427;
        v642 = v632;
        v643 = v446;
        v644 = v447;
    } else {
        uint v465 = uint(v200);
        float v473 = 0.125f * (saturate(mad(v221, (input.t4.z - input.t4.x), input.t4.x)) + float((7u & v465)));
        float v477 = 0.125f * (saturate(mad(v221, (input.t4.w - input.t4.y), input.t4.y)) + float((v465 >> 3u)));
        float4 v478 = v99.Sample(smp0, float2(v473, v477));
#endif
        Texture2D<float4> v486 = ResourceDescriptorHeap[NonUniformResourceIndex(min((textures.y & 0x7ffffffu), 606782u))];
        float4 v487 = v486.Sample(smp0, float2(v473, v477));
        Texture2D<float4> v494 = ResourceDescriptorHeap[NonUniformResourceIndex(min((textures.z & 0x7ffffffu), 606782u))];
        float4 v495 = v494.Sample(smp0, float2(v473, v477));
        float v500 = mad(v487.x, v364, v217);
        float v501 = mad(v487.y, v364, v217);
        float v502 = mad(v487.z, v364, v217);
        float v507 = v495.x + -0.5019608f;
        float v513 = mad(v507, 1.765f, v478.z);
        float v515 = rsqrt(max(mad(v502, v502, mad(v500, v500, (v501 * v501))), 1.1754944e-38f));
        float v516 = v495.y + -0.5019608f;
        float v518 = mad(v516, 1.4f, v478.z);
        float v519 = mad(v516, -0.711f, mad(v507, -0.343f, v478.z));
#ifdef EXTENDED_VARYINGS
        float v30296 = f16tof32(v30292) * v478.y;
#else
        float v521 = saturate((v422 * v478.y));
#endif
        uint v525 = (asuint(v516) & 0xffff0000u) | f32tof16((v515 * v500));
        uint v527 = f32tof16((v515 * v501));
        float v528 = v515 * v502;
        uint v546, v547, v548;
        if (!(v211 > ((abs(v501) + abs(v500)) + abs(v502)))) {
            v546 = f32tof16(v528);
            v547 = v525;
            v548 = v527;
        } else {
            float4 v532 = asfloat(cb128[(10u + rootOffset)]);
            uint v538 = (v525 & 0xffff0000u) | f32tof16(v532.x);
            uint v541 = (v527 & 0xffff0000u) | f32tof16(v532.y);
            v546 = f32tof16(v532.z);
            v547 = v538;
            v548 = v541;
        }
#ifdef EXTENDED_VARYINGS
        float v521 = saturate(v30296);
        float v561 = input.t7.y * f16tof32(f32tof16(saturate(v518)));
        uint v562 = (f32tof16(saturate(v519)) << 16u) >> 16u;
        float v30297 = input.t7.y * f16tof32(((v548 << 16u) >> 16u));
        float v576 = f16tof32(surface.w) * input.t7.x;
        uint v591 = f32tof16(mad(input.t7.x, f16tof32(((v447 << 16u) >> 16u)), v30297)) << 16u;
        uint v592 = f32tof16(mad(input.t7.x, f16tof32(v446), (input.t7.y * f16tof32(v547)))) | v591;
        float v598 = mad(input.t7.x, f16tof32(((v450 << 16u) >> 16u)), (input.t7.y * f16tof32(v562)));
        uint v600 = f32tof16(v598) << 16u;
        uint v601 = f32tof16(mad(input.t7.x, f16tof32(v452), v561)) | v600;
        uint v604 = f32tof16(mad(input.t7.x, f16tof32(v454), (input.t7.y * f16tof32(f32tof16(saturate(v513))))));
#else
        float v561 = input.t7.y * f16tof32(f32tof16(saturate(v518)));
        uint v562 = (f32tof16(saturate(v519)) << 16u) >> 16u;
        float v576 = f16tof32(v448) * input.t7.x;
        float v588 = f16tof32(((v446 | (v447 << 16u)) >> 16u));
        uint v591 = f32tof16(mad(input.t7.x, v588, (input.t7.y * f16tof32(((v548 << 16u) >> 16u))))) << 16u;
        uint v592 = f32tof16(mad(input.t7.x, f16tof32(v446), (input.t7.y * f16tof32(v547)))) | v591;
        float v598 = mad(input.t7.x, f16tof32(((v454 << 16u) >> 16u)), (input.t7.y * f16tof32(v562)));
        uint v600 = f32tof16(v598) << 16u;
        uint v601 = f32tof16(mad(input.t7.x, f16tof32(v450), v561)) | v600;
        uint v604 = f32tof16(mad(input.t7.x, f16tof32(v452), (input.t7.y * f16tof32(f32tof16(saturate(v513))))));
#endif
        uint v611 = f32tof16((mad(v495.z, input.t7.y, (f16tof32(detail.z) * input.t7.x))));
        uint v613 = f32tof16((mad(v495.w, input.t7.y, (f16tof32(detail.w) * input.t7.x))));
        uint v614 = v600 >> 16u;
        uint v615 = (f32tof16(mad(input.t7.x, v426, (input.t7.y * v521))) << 16u) >> 16u;
        uint v622 = f32tof16((mad(f16tof32(v546), input.t7.y, (f16tof32(v445) * input.t7.x))));
        uint v623 = v591 >> 16u;
        uint v625 = f32tof16(mad(((v478.x + input.t6.y) * input.t7.y), v521, (v457 * input.t7.x)));
        v634 = ((f32tof16(v576) & 0xffff0000u) | f32tof16(mad(v478.w, input.t7.y, v576)));
        v635 = v613;
        v636 = v611;
        v637 = v622;
        v638 = v604;
        v639 = v625;
        v640 = v601;
        v641 = v615;
#ifdef EXTENDED_VARYINGS
        v642 = v592;
        v643 = v614;
#else
        v642 = v614;
        v643 = v592;
#endif
        v644 = v623;
    }
    uint v805, v806, v807, v808, v809, v810, v811, v812, v813, v814;
    uint v815;
    if (!(0.0f < input.t7.z)) {
        v805 = v634;
        v806 = v635;
        v807 = v636;
        v808 = v637;
        v809 = v638;
        v810 = v639;
        v811 = v640;
        v812 = v641;
        v813 = v642;
        v814 = v643;
        v815 = v644;
    } else {
#ifdef EXTENDED_VARYINGS
        uint v651 = uint(float(input.t8.z));
        float v659 = 0.125f * (saturate(mad(v221, (input.t5.z - input.t5.x), input.t5.x)) + float((7u & v651)));
        float v663 = 0.125f * (saturate(mad(v221, (input.t5.w - input.t5.y), input.t5.y)) + float((v651 >> 3u)));
        Texture2D<float4> v30298 = ResourceDescriptorHeap[NonUniformResourceIndex(min(v30280, 606782u))];
        float4 v664 = v30298.Sample(smp0, float2(v659, v663));
#else
        uint v651 = uint(v202);
        float v659 = 0.125f * (saturate(mad(v221, (input.t5.z - input.t5.x), input.t5.x)) + float((7u & v651)));
        float v663 = 0.125f * (saturate(mad(v221, (input.t5.w - input.t5.y), input.t5.y)) + float((v651 >> 3u)));
        float4 v664 = v99.Sample(smp0, float2(v659, v663));
#endif
        Texture2D<float4> v672 = ResourceDescriptorHeap[NonUniformResourceIndex(min((textures.y & 0x7ffffffu), 606782u))];
        float4 v673 = v672.Sample(smp0, float2(v659, v663));
        Texture2D<float4> v680 = ResourceDescriptorHeap[NonUniformResourceIndex(min((textures.z & 0x7ffffffu), 606782u))];
        float4 v681 = v680.Sample(smp0, float2(v659, v663));
        float v686 = mad(v673.x, v364, v217);
        float v687 = mad(v673.y, v364, v217);
        float v688 = mad(v673.z, v364, v217);
#ifdef EXTENDED_VARYINGS
        float v30299 = v687 * v687;
        float v690 = v681.x + -0.5019608f;
        float v699 = v681.y + -0.5019608f;
        float v30300 = mad(v686, v686, v30299);
        float v30301 = f16tof32(v30292) * v664.y;
        float v30302 = mad(v688, v688, v30300);
        float v698 = rsqrt(max(v30302, 1.1754944e-38f));
        float v30303 = mad(v699, 1.4f, v664.z);
        float v696 = mad(v690, 1.765f, v664.z);
        float v707 = mad(v699, -0.711f, mad(v690, -0.343f, v664.z));
        uint v711 = (asuint(v690) & 0xffff0000u) | f32tof16((v698 * v686));
#else
        float v690 = v681.x + -0.5019608f;
        float v692 = saturate((v422 * v664.y));
        float v696 = mad(v690, 1.765f, v664.z);
        float v698 = rsqrt(max(mad(v688, v688, mad(v686, v686, (v687 * v687))), 1.1754944e-38f));
        float v699 = v681.y + -0.5019608f;
        float v704 = mad(v699, 1.4f, v664.z);
        float v707 = mad(v699, -0.711f, mad(v690, -0.343f, v664.z));
        uint v711 = (asuint(v699) & 0xffff0000u) | f32tof16((v698 * v686));
#endif
        uint v713 = f32tof16((v698 * v687));
        float v714 = v698 * v688;
        uint v732, v733, v734;
        if (!(v211 > ((abs(v687) + abs(v686)) + abs(v688)))) {
            v732 = f32tof16(v714);
            v733 = v711;
            v734 = v713;
        } else {
            float4 v718 = asfloat(cb128[(10u + rootOffset)]);
            uint v724 = (v711 & 0xffff0000u) | f32tof16(v718.x);
            uint v727 = (v713 & 0xffff0000u) | f32tof16(v718.y);
            v732 = f32tof16(v718.z);
            v733 = v724;
            v734 = v727;
        }
#ifdef EXTENDED_VARYINGS
        uint v30304 = (((f32tof16(v30299) & 0xffff0000u) | f32tof16(v30300)) & 0xffff0000u) | f32tof16(v30302);
        uint v30305 = f32tof16(saturate(v30303));
        float v692 = saturate(v30301);
        uint v30306 = ((v30304 & 0xffff0000u) | v30305) | (f32tof16(saturate(v707)) << 16u);
        uint v764 = f32tof16(mad(input.t7.z, f16tof32(f32tof16(saturate(v696))), f16tof32(v638)));
        uint v30307 = f32tof16(mad(input.t7.z, f16tof32((v30306 >> 16u)), f16tof32(((v643 << 16u) >> 16u)))) << 16u;
        uint v758 = f32tof16(mad(input.t7.z, f16tof32(v30305), f16tof32(v640))) | v30307;
        uint v788 = (f32tof16(mad(input.t7.z, v692, f16tof32(((v641 << 16u) >> 16u)))) << 16u) >> 16u;
        float v779 = mad(input.t7.z, f16tof32(((v734 << 16u) >> 16u)), f16tof32(((v644 << 16u) >> 16u)));
        uint v781 = f32tof16(v779) << 16u;
        uint v782 = f32tof16(mad(input.t7.z, f16tof32(v733), f16tof32(v642))) | v781;
        uint v30308 = v30307 >> 16u;
#else
        float v754 = f16tof32(((v642 << 16u) >> 16u));
        uint v757 = f32tof16(mad(input.t7.z, f16tof32(((f32tof16(saturate(v707)) << 16u) >> 16u)), v754)) << 16u;
        uint v758 = f32tof16(mad(input.t7.z, f16tof32(f32tof16(saturate(v704))), f16tof32(v640))) | v757;
        uint v764 = f32tof16(mad(input.t7.z, f16tof32(f32tof16(saturate(v696))), f16tof32(v638)));
        uint v770 = v757 >> 16u;
        float v779 = mad(input.t7.z, f16tof32(((v734 << 16u) >> 16u)), f16tof32(((v644 << 16u) >> 16u)));
        uint v781 = f32tof16(v779) << 16u;
        uint v782 = f32tof16(mad(input.t7.z, f16tof32(v733), f16tof32(v643))) | v781;
        uint v788 = (f32tof16(mad(input.t7.z, v692, f16tof32(((v641 << 16u) >> 16u)))) << 16u) >> 16u;
#endif
        uint v791 = f32tof16(mad(v681.z, input.t7.z, f16tof32(v636)));
        uint v794 = f32tof16(mad(v681.w, input.t7.z, f16tof32(v635)));
        uint v798 = f32tof16(mad(f16tof32(v732), input.t7.z, f16tof32(v637)));
        uint v799 = v781 >> 16u;
        uint v802 = f32tof16((mad(((v664.x + input.t6.z) * input.t7.z), v692, f16tof32(v639))));
        v805 = ((v634 & 0xffff0000u) | f32tof16(mad(v664.w, input.t7.z, f16tof32(v634))));
        v806 = v794;
        v807 = v791;
        v808 = v798;
        v809 = v764;
        v810 = v802;
        v811 = v758;
        v812 = v788;
#ifdef EXTENDED_VARYINGS
        v813 = v782;
        v814 = v30308;
#else
        v813 = v770;
        v814 = v782;
#endif
        v815 = v799;
    }
    uint4 params = surfaceParams(surfaceOffset, surfaceShift);
    float v820 = f16tof32(v812);
    float v827 = 0.33333334f * floor(input.position.x);
    float v828 = 0.33333334f * floor(input.position.y);
#ifdef EXTENDED_VARYINGS
    uint v30309 = (params.x & 0xffff0000u) | f32tof16(asfloat(params.x));
#else
    float4 v830 = asfloat(cb129[(2u + rootOffset)]);
    float4 v838 = asfloat(cb129[(3u + rootOffset)]);
    float v842 = saturate((v820 - asfloat(params.x)));
    float v844 = f16tof32(v810) * (1.0f / (v211 + v820));
    uint v845 = f32tof16(v844);
#endif
    float v847 = frac(abs(v827));
    uint v850 = asuint(((v847 >= 1.0f) ? 0.99999994f : v847));
    uint v852 = (viewShifts & 3u) << 2u;
    uint v854 = t1_128.Load((0x5f0u + v852));
#ifdef EXTENDED_VARYINGS
    float v842 = saturate((v820 - asfloat(params.x)));
    float4 v830 = asfloat(cb129[(2u + rootOffset)]);
    float v30310 = f16tof32(v810) * (1.0f / (v211 + v820));
    uint v845 = (v30309 & 0xffff0000u) | f32tof16(v30310);
    float4 v838 = asfloat(cb129[(3u + rootOffset)]);
    uint v859 = v814 << 16u;
#else
    uint v859 = v813 << 16u;
#endif
    float v868 = mad(input.t2.y, 0.15915494f, (-trunc((0.15915494f * input.t2.y))));
    float v870 = frac(abs(v828));
    uint v873 = asuint(((v870 >= 1.0f) ? 0.99999994f : v870));
    float v877 = (v868 - round(v868)) * 6.2831855f;
    float v878 = sin(v877);
    uint v881 = (v828 >= (-v828)) ? v873 : (v873 ^ 0x80000000u);
    float v884 = mad(9.0f, asfloat(v881), (3.0f * asfloat(((v827 >= (-v827)) ? v850 : (v850 ^ 0x80000000u)))));
    uint v887 = f32tof16(v878);
    float v892 = saturate(((input.t2.x - v838.x) * v838.y));
    uint v898 = f32tof16(cos(v877));
    uint v899 = v854 + asuint(int(v884));
#ifdef EXTENDED_VARYINGS
    float v908 = f16tof32(v813);
#else
    float v908 = f16tof32(v814);
#endif
    float v911 = f16tof32(((v815 << 16u) >> 16u));
    float v919 = v911 * f16tof32((((0x8000u ^ ((asuint(v878) & 0xffff0000u) | v887)) << 16u) >> 16u));
    float v921 = f16tof32(v811) * mad((f16tof32(f32tof16(v830.x)) + v217), v892, v70);
    float v924 = f16tof32((v859 >> 16u)) * mad((v830.y + v217), v892, v70);
#ifdef EXTENDED_VARYINGS
    float v928 = mad((v217 + v830.z), v892, v70) * f16tof32(v809);
    float v925 = mad(v908, f16tof32(v887), (v911 * f16tof32(((v898 << 16u) >> 16u))));
    uint v926 = v899 / 9u;
#else
    float v925 = mad(v908, f16tof32(v887), (v911 * f16tof32(((v898 << 16u) >> 16u))));
    uint v926 = v899 / 9u;
    float v928 = mad((v217 + v830.z), v892, v70) * f16tof32(v809);
#endif
    float v930 = mad(v908, f16tof32(v898), v919);
    float v935 = mad(v830.w, v892, f16tof32(v806));
    uint v936 = v899 - ((v926 << 3u) + v926);
    float v944 = (0u != v936) ? (0.1f * float(((0x18476352u >> (28u & ((v936 << 2u) + 28u))) & 15u))) : 0.9f;
    float v946 = mad(asfloat(params.y), (v842 + v842), v107) * (1.0f - input.color1.w);
    bool v948 = ((1.0f - v944) > v946) || v174;
    if (v948) discard;
#ifdef EXTENDED_VARYINGS
    uint v30311 = params.z;
    uint v1051, v1052, v30312, v30313, v1053, v1054, v1055, v1056;
    if (!(0.0f < asfloat(params.z))) {
        uint v30314 = asuint(input.t2.w);
        uint v1048 = f32tof16(v925);
        uint v1049 = f32tof16(v930);
        v1051 = asuint(input.t2.z);
        v1052 = v30311;
        v30312 = v30314;
        v30313 = v11;
#else
    uint v1051, v1052, v1053, v1054, v1055, v1056;
    if (!(0.0f < asfloat(params.z))) {
        uint v1048 = f32tof16(v925);
        uint v1049 = f32tof16(v930);
        v1051 = params.z;
        v1052 = v11;
#endif
        v1053 = v845;
        v1054 = v1048;
        v1055 = v1049;
        v1056 = v808;
    } else {
        float v968 = saturate((v935 * f16tof32(0x4400u)));
#ifdef EXTENDED_VARYINGS
        float4 v969 = t2_3.SampleLevel(smp1, float2(input.t2.z, input.t2.w), 0.0f);
        uint v974 = f32tof16(v969.y) << 16u;
        uint v30315 = v11 << 6u;
        uint v30316 = (viewShifts >> 28u) & 12u;
        float v30317 = asfloat(t2_0.Load((min((v30315 + 52u), (0x7fffffc0u - v30316)) + v30316)));
        uint v987 = 0xffffu & (f32tof16(v969.x) | v974);
        uint v988 = v974 >> 16u;
        uint v1031 = (params.w & 0xffff0000u) | f32tof16(asfloat(params.w));
#else
        float4 v969 = t2_2.SampleLevel(smp1, float2(input.t2.z, input.t2.w), 0.0f);
        uint v974 = f32tof16(v969.y) << 16u;
        float v985 = asfloat(t2_0.Load((min((surfaceOffset + 52u), (0x7fffffc0u - surfaceShift)) + surfaceShift)));
        uint v987 = 0xffffu & (f32tof16(v969.x) | v974);
        uint v988 = v974 >> 16u;
#endif
        uint v989 = QuadReadLaneAt(v987, 2u);
        uint v990 = QuadReadLaneAt(v987, 1u);
        uint v991 = QuadReadLaneAt(v987, 0u);
        uint v992 = QuadReadLaneAt(v988, 1u);
        uint v993 = QuadReadLaneAt(v988, 2u);
        uint v994 = QuadReadLaneAt(v988, 0u);
#ifdef EXTENDED_VARYINGS
        float v1009 = (v969.x * asfloat(params.z)) * v968;
        float v1011 = (v969.y * asfloat(params.z)) * v968;
        uint v1043 = (v845 & 0xffff0000u) | f32tof16(mad((v1009 - v1011), asfloat(params.w), v30310));
        float v996 = f16tof32(v991);
        float v1005 = f16tof32(v994);
        float v30318 = f16tof32(f32tof16((f16tof32(v989) - v996)));
        float v1024 = mad(((f16tof32(f32tof16((f16tof32(v990) - v996)))) + v30318), v30317, v930);
        float v1026 = mad(((f16tof32(v992) - v1005) + (f16tof32(v993) - v1005)), v30317, v925);
        uint v1029 = f32tof16(v1024) | (f32tof16(v1026) << 16u);
        float v1034 = f16tof32(v808);
        float v1037 = rsqrt(mad(v1034, v1034, mad(v1024, v1024, (v1026 * v1026))));
        uint v30319 = (((v30311 & 0xffff0000u) | f32tof16(asfloat(params.z))) & 0xffff0000u) | f32tof16(v1037);
        uint v1039 = f32tof16((v1037 * v1026));
        uint v30320 = f32tof16((v1037 * v1024));
        uint v1045 = f32tof16((v1037 * v1034));
        v1051 = (f32tof16(v1009) | (f32tof16(v1011) << 16u));
        v1052 = v30319;
        v30312 = v1031;
        v30313 = v1029;
        v1053 = v1043;
        v1054 = v1039;
        v1055 = v30320;
        v1056 = v1045;
    }
    uint v1061 = (((v811 & 0xffffu) | v859) & 0xffff0000u) | f32tof16(v928);
    uint v29 = t2_0.Load(min(((surfaceOffset + 24u) + surfaceShift), 0x7fffffc0u));
    uint v1108, v1109, v1110, v1111, v1112, v1113, v30321;
#else
        float v996 = f16tof32(v991);
        float v1005 = f16tof32(v994);
        float v1009 = (v969.x * asfloat(params.z)) * v968;
        float v1011 = (v969.y * asfloat(params.z)) * v968;
        float v1017 = (f16tof32(f32tof16((f16tof32(v990) - v996)))) + (f16tof32(f32tof16((f16tof32(v989) - v996))));
        float v1019 = (f16tof32(v992) - v1005) + (f16tof32(v993) - v1005);
        float v1024 = mad(v1017, v985, v930);
        float v1026 = mad(v1019, v985, v925);
        uint v1029 = f32tof16(v1024) | (f32tof16(v1026) << 16u);
        uint v1031 = f32tof16(mad((v1009 - v1011), asfloat(params.w), v844));
        float v1034 = f16tof32(v808);
        float v1037 = rsqrt(max(mad(v1034, v1034, mad(v1024, v1024, (v1026 * v1026))), 1.1754944e-38f));
        uint v1039 = f32tof16((v1037 * v1026));
        uint v1043 = ((f32tof16(v1017) | (f32tof16(v1019) << 16u)) & 0xffff0000u) | f32tof16((v1037 * v1024));
        uint v1045 = f32tof16((v1037 * v1034));
        v1051 = (f32tof16(v1009) | (f32tof16(v1011) << 16u));
        v1052 = v1029;
        v1053 = v1031;
        v1054 = v1039;
        v1055 = v1043;
        v1056 = v1045;
    }
    uint v1061 = (((v811 & 0xffffu) | v859) & 0xffff0000u) | f32tof16(v928);
    uint v1108, v1109, v1110, v1111, v1112, v1113;
#endif
    if ((0xffffffu < v29) ? v948 : true) {
        uint v1103 = f32tof16(v921);
        uint v1106 = (f32tof16(v924) << 16u) >> 16u;
        v1108 = v29;
        v1109 = v1051;
        v1110 = v1052;
#ifdef EXTENDED_VARYINGS
        v1111 = v30312;
        v1112 = v1103;
        v1113 = v1061;
        v30321 = v1106;
    } else {
        uint v30322 = asuint(input.color1.y);
#else
        v1111 = v1103;
        v1112 = v1061;
        v1113 = v1106;
    } else {
#endif
        float v1066 = mad(v921, 0.2125f, (v924 * 0.7154f));
        float v1068 = mad(v928, 0.0721f, v1066);
        uint v1073 = f32tof16(input.color1.x);
        float v1077 = f16tof32(v805);
        uint v1081 = (v1061 & 0xffff0000u) | f32tof16(mad(mad(v1068, input.color1.z, (-v928)), v1077, v928));
        uint v1086 = (v1073 & 0xffffu) | (f32tof16(input.color1.y) << 16u);
        float v1089 = mad(v1068, f16tof32(v1073), (-v921));
        float v1092 = mad(v1068, input.color1.y, (-v924));
        uint v1095 = f32tof16(v1089) | (f32tof16(v1092) << 16u);
        uint v1097 = f32tof16(mad(v1089, v1077, v921));
        uint v1101 = (f32tof16(mad(v1092, v1077, v924)) << 16u) >> 16u;
        v1108 = ((asuint(v1066) & 0xffff0000u) | f32tof16(v1068));
#ifdef EXTENDED_VARYINGS
        v1109 = v30322;
        v1110 = v1086;
        v1111 = v1095;
        v1112 = v1097;
        v1113 = v1081;
        v30321 = v1101;
    }
    uint v30323 = asuint(input.t9.x);
    float v1114 = f16tof32(v1054);
    float v1116 = f16tof32(v1055);
    float v30324 = f16tof32(v30321);
    float v1126 = f16tof32(v1056);
    float v1129 = 1.0f / ((abs(v1114) + abs(v1116)) + abs(v1126));
    float v30325 = f16tof32(v1112);
    float v1132 = v1129 * v1116;
    float v1133 = v1129 * v1114;
    bool v1134 = (v107 >= v1126) && !v948;
    float v1143 = v1134 ? ((1.0f - abs(v1133)) * ((0.0f <= v1132) ? 1.0f : -1.0f)) : v1132;
    float v1146 = v1134 ? ((1.0f - abs(v1132)) * ((0.0f <= v1133) ? 1.0f : -1.0f)) : v1133;
    uint v30326 = asuint(int(input.t9.x));
    uint v1147 = viewShifts & 12u;
    float2 v1149 = asfloat(t1_129.Load2((8u + v1147)));
    float2 v1159 = asfloat(t1_129.Load2((68u + v1147)));
    float v30327 = asfloat(t1_128.Load((0x52cu + v852)));
    float v1154 = v948 ? asfloat(v30313) : mad(v1143, 0.5f, 0.5f);
    float v1174 = v948 ? asfloat(v1111) : mad(v1146, 0.5f, 0.5f);
    float v1169 = 1.0f / input.t1.w;
    uint v30328 = (viewShifts >> 26u) & 12u;
    uint v30329 = min(((v948 ? v30323 : (4u + ((v30326 << 2u) + v30326))) << 2u), (0x7fffffc0u - v30328));
    uint v30330 = t2_1.Load((v30329 + v30328));
    uint v30331 = (v948 ? v30323 : v30330) * 60u;
    uint v30332 = (viewShifts >> 24u) & 12u;
    uint v30333 = 0x7fffffc0u - v30332;
    float3 v30334 = asfloat(t2_2.Load3((min((v30331 + 20u), v30333) + v30332)));
    float3 v30335 = asfloat(t2_2.Load3((min((v30331 + 32u), v30333) + v30332)));
    float v1183 = v948 ? asfloat(v1053) : f16tof32(v807);
    float v1171 = mad((-v1149.x), (1.0f / mad(f16tof32(v1053), input.t7.w, input.t2.x)), (v1149.y + 1.0f));
    float v30336 = v30334.z - f16tof32(v1113);
    float v30337 = mad(v30335.x, input.t11.x, (v30334.x - v30325));
    float v30338 = mad(v30335.y, input.t11.x, (v30334.y - v30324));
    float v30339 = mad(input.t1.y, v1169, (-input.position.y));
    float v1186 = v948 ? input.position.x : min((v30327 * v1171), input.position.z);
    float v1131 = v948 ? asfloat(v1108) : mad(v30337, input.t10.x, v30325);
    float v1125 = v948 ? asfloat(v1110) : mad(mad(v30335.z, input.t11.x, v30336), input.t10.x, f16tof32(v1113));
    float v1122 = v948 ? asfloat(v1109) : mad(v30338, input.t10.x, v30324);
    float v1188 = v948 ? asfloat(v1113) : mad(v1159.x, 0.5f, mad(input.t1.x, v1169, (-input.position.x)));
    output.depth.x = v1186;
    float v1190 = v948 ? input.t1.w : mad(v1159.y, 0.5f, v30339);
#else
        v1109 = v1095;
        v1110 = v1086;
        v1111 = v1097;
        v1112 = v1081;
        v1113 = v1101;
    }
    float v1114 = f16tof32(v1054);
    float v1116 = f16tof32(v1055);
    float v1122 = v948 ? asfloat(v1109) : f16tof32(v1113);
    float v1125 = v948 ? asfloat(v1112) : f16tof32(v1112);
    float v1126 = f16tof32(v1056);
    float v1129 = 1.0f / ((abs(v1114) + abs(v1116)) + abs(v1126));
    float v1131 = v948 ? asfloat(v1108) : f16tof32(v1111);
    float v1132 = v1129 * v1116;
    float v1133 = v1129 * v1114;
    bool v1134 = v107 >= v1126;
    float v1143 = v1134 ? ((1.0f - abs(v1133)) * ((0.0f <= v1132) ? 1.0f : -1.0f)) : v1132;
    float v1146 = v1134 ? ((1.0f - abs(v1132)) * ((0.0f <= v1133) ? 1.0f : -1.0f)) : v1133;
    uint v1147 = viewShifts & 12u;
    float2 v1149 = asfloat(t1_129.Load2((8u + v1147)));
    float v1154 = v948 ? asfloat(v805) : mad(v1143, 0.5f, 0.5f);
    float v1156 = asfloat(t1_128.Load((0x52cu + v852)));
    float2 v1159 = asfloat(t1_129.Load2((68u + v1147)));
    uint v1162 = v948 ? v1055 : 0u;
    float v1169 = 1.0f / input.t1.w;
    float v1171 = mad((-v1149.x), (1.0f / mad(f16tof32(v1053), input.t7.w, input.t2.x)), (v1149.y + 1.0f));
    float v1174 = v948 ? input.t2.x : mad(v1146, 0.5f, 0.5f);
    float v1183 = v948 ? input.t1.x : f16tof32(v807);
    float v1186 = v948 ? input.t1.y : min((v1156 * v1171), input.position.z);
    float v1188 = v948 ? asfloat(v1110) : mad(v1159.x, 0.5f, mad(input.t1.x, v1169, (-input.position.x)));
    float v1190 = v948 ? input.t1.w : mad(v1159.y, 0.5f, mad(input.t1.y, v1169, (-input.position.y)));
    output.depth.x = v1186;
#endif
    output.rt0.x = v1131;
    output.rt0.y = v1122;
    output.rt0.z = v1125;
    output.rt0.w = v1183;
    output.rt1.x = v1154;
    output.rt1.y = v1174;
    output.rt1.z = v935;
#ifdef EXTENDED_VARYINGS
    output.rt1.w = (v948 ? input.t2.x : 0.0f);
#else
    output.rt1.w = asfloat(v1162);
#endif
    output.rt2.x = v1188;
    output.rt2.y = v1190;
    return output;
}
