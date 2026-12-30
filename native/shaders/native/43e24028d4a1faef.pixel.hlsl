// 43e24028d4a1faef | Array detail normals and five G-buffer targets
// Build standalone DXIL with build_gbuffer.py to retain form-0 arithmetic and packing.
#ifndef QUAD_MASK
// BINDS: c2347e4f4c08147b
#else
// BINDS: f77064aa9599e34d
#endif
// v numbers trace rounding and branch joins to the unmasked form-0 program.
#include "gbuffer_words.hlsli"

cbuffer CB0 : register(b0, space0) { uint4 root[5]; }
cbuffer CB128 : register(b128, space1) { float4 cb128[4096]; }
cbuffer CB129 : register(b129, space1) { float4 cb129[4096]; }
SamplerComparisonState samp0 : register(s0, space0);
SamplerState samp1 : register(s1, space0);
ByteAddressBuffer stream130 : register(t130, space1);
ByteAddressBuffer stream128 : register(t128, space1);
ByteAddressBuffer stream129 : register(t129, space1);
ByteAddressBuffer stream131 : register(t131, space1);
ByteAddressBuffer data0 : register(t0, space2);
Texture2D<float4> data4 : register(t4, space2);
Texture2D<float4> data3 : register(t3, space2);
Texture2DArray<float4> data2 : register(t2, space2);
Texture2D<float4> data1 : register(t1, space2);

struct Input {
    float4 pos : SV_Position;
    float4 color1 : COLOR1;
    float2 t0 : TEXCOORD0;
    float t9 : TEXCOORD9;
    float3 t1 : TEXCOORD1;
    float4 t4 : TEXCOORD4;
    float3 t3 : TEXCOORD3;
    float4 t10 : TEXCOORD10;
};

struct Output {
    float4 rt0 : SV_Target0;
    float4 rt1 : SV_Target1;
    float4 rt2 : SV_Target2;
    float4 rt3 : SV_Target3;
    float2 rt4 : SV_Target4;
};

Output main(Input input)
{
    Output output;
#ifdef QUAD_MASK
    uint zero = root[4].z;
    uint2 pixel = uint2(input.pos.xy);
    uint lane = (pixel.x & 1) | ((pixel.y & 1) << 1);
    if (((root[4 + zero].y >> lane) & 1u) == 0u) discard;
    uint rawShifts = root[4 + zero].w;
#else
    uint zero = root[4].y;
    uint rawShifts = root[4 + zero].z;
#endif
    uint4 v10 = root[3u + zero];
    uint v15 = (rawShifts >> 28u) & 12u;
    uint v16 = 0x7fffffc0u - v15;
    uint2 material45 = read2(data0, v15, v10.z + 16u);
    uint2 material01 = read2(data0, v15, v10.z);
    uint v40 = (rawShifts >> 2u) & 12u;
    float3 v44 = stream130.Load<float3>(40u + v40);
    float4 v49 = stream130.Load<float4>(68u + v40);
    float3 v55 = stream130.Load<float3>(16u + v40);
    float3 v60 = stream130.Load<float3>(28u + v40);
    uint v64 = rawShifts & 3u;
    float2 v69 = stream128.Load<float2>(532u + (v64 << 2u));
    float v75 = mad((-(input.pos.y + input.pos.y)), v49.w, 1.0f);
    float v78 = mad((input.pos.x + input.pos.x), v49.z, -1.0f);
    float v82 = mad(v55.x, v78, mad(v75, v55.y, v55.z));
    float v83 = mad(v60.x, v78, mad(v75, v60.y, v60.z));
    float v84 = mad(v44.x, v78, mad(v75, v44.y, v44.z));
    float v93 = (mad(input.t1.y, input.t4.x, (-(input.t1.x * input.t4.y)))) * input.t4.w;
    float4 v97 = cb129[12u + zero];
    float v100 = input.t3.z - v97.z;
    float v106 = input.t3.y - v97.y;
    float v109 = input.t3.x - v97.x;
    float v115 = (mad(input.t1.x, input.t4.z, (-(input.t1.z * input.t4.x)))) * input.t4.w;
    float v119 = (mad(input.t1.z, input.t4.y, (-(input.t1.y * input.t4.z)))) * input.t4.w;
    float v209;
    if ((asuint(v69.x) & 1u) == 0u) {
        uint v187 = v64 << 2u;
        float3 v189 = stream128.Load<float3>(160u + v187);
        float3 v194 = stream128.Load<float3>(148u + v187);
        float v206 = data4.SampleCmpLevelZero(samp0, float2(mad(v194.x, v109, v189.x), mad(v194.y, v106, v189.y)), (saturate(mad(v194.z, v100, v189.z))));
        v209 = v206;
    } else {
        uint v123 = v64 << 2u;
        float3 v125 = stream128.Load<float3>(172u + v123);
        float3 v130 = stream128.Load<float3>(184u + v123);
        uint2 v135 = stream128.Load2(468u + v123);
        uint v139 = stream128.Load(504u + v123);
        float v143 = mad(v125.z, v100, v130.z);
        float4 v148 = data3.Sample(samp1, float2(mad(v125.x, v109, v130.x), mad(v125.y, v106, v130.y)));
        float v151 = f16tof32(v135.y >> 16u);
        precise float v153 = f16tof32(v135.y) - v151;
        precise float v154 = 1.0f / v153;
        uint v156 = asuint(v154);
        uint v158 = isinf(v154) ? (0x7fffffffu & v156) : v156;
        float v159 = f16tof32(v139);
        precise float v161 = f16tof32(v135.x) - v159;
        precise float v162 = 1.0f / v161;
        uint v164 = asuint(v162);
        float v169 = (saturate(v143) - v148.x) - v151;
        float v177 = -1.442695f * (saturate((v169 == 0.0f) ? 0.0f : (asfloat(v158) * v169)));
        precise float v180 = (exp2(v177 * (f16tof32(v135.x >> 16u)))) - v159;
        v209 = (saturate((v180 == 0.0f) ? 0.0f : (asfloat(isinf(v162) ? (0x7fffffffu & v164) : v164) * v180)));
    }
    Texture2D<float4> v213 = ResourceDescriptorHeap[textureSlot(material01.y)];
    SamplerState v215 = SamplerDescriptorHeap[67u];
    float4 v216 = v213.Sample(v215, float2(input.t0.x, input.t0.y));
    Texture2D<float4> v224 = ResourceDescriptorHeap[textureSlot(material45.x)];
    float4 v225 = v224.Sample(v215, float2(input.t0.x, input.t0.y));
    Texture2D<float4> v231 = ResourceDescriptorHeap[textureSlot(material01.x)];
    SamplerState v233 = SamplerDescriptorHeap[82u];
    float4 v234 = v231.Sample(v233, float2(input.t0.x, input.t0.y));
    float v240 = mad(input.t4.z, input.t4.z, (mad(input.t4.x, input.t4.x, (input.t4.y * input.t4.y))));
    float v242 = rsqrt(max(v240, 1.1754944e-38f));
    float v243 = v242 * input.t4.z;
    float v247 = max((mad(v93, v93, (mad(v119, v119, (v115 * v115))))), 1.1754944e-38f);
    float v248 = rsqrt(v247);
    float v249 = v248 * v115;
    float v250 = 1.0f - v216.w;
    float4 v255 = cb128[9u + zero];
    float v257 = mad(-v250, v255.z, 1.0f);
    float4 v259 = cb128[2u + zero];
    float v263 = v259.z + (saturate(v250 - v255.z));
    uint4 v265 = asuint(cb128[12u + zero]);
    float v268 = v255.z * v250;
    float v269 = v248 * v93;
    float v270 = v248 * v119;
    float v271 = v242 * input.t4.y;
    float v272 = v242 * input.t4.x;
    float v274 = mad(input.t1.x, input.t1.x, (input.t1.y * input.t1.y));
    float v293, v294;
    if (v265.w == 0u) {
        v293 = input.t0.y;
        v294 = input.t0.x;
    } else {
        float v276 = asfloat(v265.w);
        float v280 = mad(0.0027777776f, v276, (-(trunc(0.0027777776f * v276))));
        float v283 = (v280 - round(v280)) * 6.2831855f;
        float v284 = sin(v283);
        float v286 = cos(v283);
        v293 = (mad(v286, input.t0.y, (v284 * input.t0.x)));
        v294 = (mad(v286, input.t0.x, (-(v284 * input.t0.y))));
    }
    float4 v296 = cb128[11u + zero];
    SamplerState detailSampler = SamplerDescriptorHeap[75u];
    SamplerState noiseSampler = SamplerDescriptorHeap[66u];
    float v453, v454, v455;
    if ((24.0f == v296.w) && (24.0f == v296.z)) {
        v453 = 0.0f;
        v454 = 0.0f;
        v455 = 0.5f;
    } else {
        float v309 = asfloat(v265.x);
        float v313 = v296.z * input.t9.x;
        float v314 = v296.w * input.t9.x;
        float v318 = mad(((v309 < 0.0f) ? 0.0f : 1.0f), (v309 - v216.x), v216.x);
        uint v339;
        if (asfloat(v265.y) >= 0.0f) {
            v339 = v265.y;
        } else {
            uint v322 = (uint(16.0f * v216.y)) << 1u;
            uint4 v324 = asuint(cb128[15u + zero]);
            uint v334 = ((((v324.y >> v322) & 3u) << 2u) | ((v324.x >> v322) & 3u)) | (((v324.z >> v322) & 3u) << 4u);
            v339 = (asuint(float(v334)));
        }
        uint v343 = data0.Load((min((v10.z + 12u), v16)) + v15);

        // Offset the two array taps without differentiating the jitter.
        float detailU = v313 * v294;
        float detailV = v314 * v293;
        Texture2DArray<float4> detailMap = ResourceDescriptorHeap[textureSlot(v343)];
        float slice = round(trunc(asfloat(v339)));
        float3 detail = arrayDetail(detailMap, detailSampler, data2, noiseSampler,
                                    float2(detailU, detailV), slice, asfloat(v265.z));
        float v443 = mad((mad((v318 * (v296.y * mad(detail.y, 2.0f, -1.0f))), 0.5f, 0.5f)), -2.0f, 1.0f);
        float v448 = mad((mad((v318 * (v296.y * mad(detail.x, 2.0f, -1.0f))), 0.5f, 0.5f)), -2.0f, 1.0f);
        v453 = v443;
        v454 = v448;
        v455 = (mad((-0.5f + detail.z), v318, 0.5f));
    }
    Texture2D<float4> v459 = ResourceDescriptorHeap[textureSlot(material45.y)];
    float4 v460 = v459.Sample(detailSampler, float2(input.t0.x, input.t0.y));
    float4 v464 = cb128[6u + zero];
    bool v468 = (v464.w < 1.0f) || (v464.w > 1.0f);
    float v471 = v216.z + v216.z;
    float v475 = mad((mad((1.0f - v216.z), -2.0f, -0.0f)), (1.0f - v455), mad(-v471, v455, 1.0f));
    float4 v479 = cb128[13u + zero];
    float v487 = mad((mad(saturate(v455), 2.0f, -1.0f)), v479.x, 1.0f);
    float v492 = mad((0.5f * (saturate(mad(v455, 2.0f, -1.0f)))), v479.z, (mad(v479.y, (saturate(mad(v455, -2.0f, 1.0f))), v225.y)));
    float4 v497 = cb128[14u + zero];
    float v499 = v497.w * (mad(v475, ((0.5f > v216.z) ? 0.0f : 1.0f), mad(v471, v455, -v216.z)));
    float v502 = saturate(v257 + v257);
    float v507 = mad(v255.w, (mad((v502 * v502), mad(v502, -2.0f, 3.0f), -v257)), v257);
    float v510 = saturate((0.5f - v268) * 2.0f);
    float v514 = v255.w * ((v510 * v510) * mad(v510, -2.0f, 3.0f));
    float v516 = mad(v460.y, 2.0f, -1.0f);
    float v518 = mad(v460.x, 2.0f, -1.0f);
    float v520 = (mad(v518, v454, mad(v516, v453, 2.0f))) * 0.5f;
    float v521 = mad(v520, v516, -v453);
    float v523 = mad(v520, v518, -v454);
    float v529 = sqrt(max(0.0001f, (mad(-v523, v523, mad(-v521, v521, 1.0f)))));
    float v532 = rsqrt(max(mad(input.t1.z, input.t1.z, v274), 1.1754944e-38f));
    float v536 = v468 ? (v464.w * v521) : v521;
    float v545 = v468 ? (v464.w * v523) : v523;
    float v546 = mad(v271, v545, (mad(v249, v536, ((v532 * input.t1.y) * v529))));
    float v547 = mad(v272, v545, (mad(v270, v536, ((v532 * input.t1.x) * v529))));
    float v548 = mad(v243, v545, (mad(v269, v536, ((v532 * input.t1.z) * v529))));
    float v549 = v487 * v234.z;
    float v553 = max((mad(v548, v548, (mad(v547, v547, (v546 * v546))))), 1.1754944e-38f);
    float v554 = rsqrt(v553);
    float v555 = v548 * v554;
    float v556 = v546 * v554;
    float v557 = v547 * v554;
    float v558 = v487 * v234.y;
    float v559 = v487 * v234.x;
    float4 v561 = cb128[10u + zero];
    float v573;
    if (0.04045f < v561.x) {
        precise float v570 = 2.4f * (log2(0.94786733f * (0.055f + v561.x)));
        v573 = exp2(v570);
    } else {
        v573 = (0.07739938f * v561.x);
    }
    float v585;
    if (0.04045f < v561.y) {
        precise float v582 = 2.4f * (log2(0.94786733f * (0.055f + v561.y)));
        v585 = exp2(v582);
    } else {
        v585 = (0.07739938f * v561.y);
    }
    float v597;
    if (0.04045f < v561.z) {
        precise float v594 = 2.4f * (log2(0.94786733f * (0.055f + v561.z)));
        v597 = exp2(v594);
    } else {
        v597 = (0.07739938f * v561.z);
    }
    uint v598 = rawShifts & 12u;
    float4 v602 = stream129.Load<float4>(312u + v598);
    uint v608 = (rawShifts & 3u) << 2u;
    float v610 = stream128.Load<float>(232u + v608);
    float v613 = v83 * input.pos.w;
    float v615 = mad(v69.y, (v613 - v97.y), 0.5f);
    uint v617 = stream128.Load(504u + v608);
    uint v620 = stream128.Load(548u + v608);
    uint v623 = (rawShifts >> 4u) & 12u;
    float4 v626 = stream131.Load<float4>(v623);
    float v629 = v82 * input.pos.w;
    float4 v634 = data1.SampleLevel(noiseSampler, float2((mad(v69.y, (v629 - v97.x), 0.5f)), v615), 0.0f);
    float v636 = input.pos.w - v602.x;
    float v637 = saturate(v492);
    float4 v640 = cb128[1u + zero];
    float v643 = mad((v640.w + 1.0f), v637, -v637);
    float v647 = v84 * input.pos.w;
    float v650 = -(rsqrt(mad(v647, v647, (mad(v629, v629, (v613 * v613))))));
    precise float v651 = v613 * v650;
    float v652 = (v613 == 0.0f) ? 0.0f : v651;
    precise float v654 = v629 * v650;
    float v655 = (v629 == 0.0f) ? 0.0f : v654;
    precise float v659 = v647 * v650;
    float v660 = (v647 == 0.0f) ? 0.0f : v659;
    float v661 = f16tof32(v620);
    float v667 = max(min(v634.x, v661), (min(max(v634.x, v661), (f16tof32(v620 >> 16u)))));
    float4 v674 = cb128[0u + zero];
    float v676 = v674.w * ((-0.49411765f + v216.z) + v499);
    float v679 = 0.50392157f - (f16tof32(v617 >> 16u));
    float v680 = ((v667 * v209) * (saturate(1.5384616f * (input.t1.z - v610)))) * v679;
    float v683 = mad(v507, (-1.0f + input.color1.z), 1.0f);
    float v686 = mad(v507, (-1.0f + input.color1.x), 1.0f);
    precise float v687 = v573 - v686;
    float v688 = mad(v687, v514, v686);
    uint v691 = asuint(v626.w);
    float v694 = 0.003921569f * (float(v691 & 255u));
    bool v697 = ((v691 >> 11u) & 1u) == 1u;
    float v699 = max(((v626.x <= 0.0f) ? v680 : 0.0f), (v697 ? 0.0f : (v694 * v679)));
    float v702 = mad(v507, (-1.0f + input.color1.y), 1.0f);
    precise float v703 = v585 - v702;
    float v704 = mad(v703, v514, v702);
    precise float v705 = v597 - v683;
    float v706 = mad(v705, v514, v683);
    float v709 = max(v640.y, (v697 ? v694 : 0.0f));
    float v713 = 1.0f - (mad(v555, v660, (mad(v557, v655, mad(v556, v652, -0.0f)))));
    float v714 = saturate(v713);
    float v715 = v714 * v714;
    float v716 = v715 * v715;
    float v719 = v559 * v688;
    precise float v720 = v602.y - v602.x;
    precise float v721 = 1.0f / v720;
    uint v723 = asuint(v721);
    float v726 = v549 * v706;
    float v730 = mad((-(saturate(mad(-10.0f, v699, 1.0f)))), v709, v699);
    float v731 = v558 * v704;
    float v732 = ((v716 * v716) * v715) * v643;
    float v736 = (v636 == 0.0f) ? 0.0f : ((asfloat(isinf(v721) ? (0x7fffffffu & v723) : v723)) * v636);
    float v739 = 1.0f - (sqrt(abs(v602.z)));
    float v745;
    if (v602.z > 0.0f) {
        precise float v743 = 1.0f / v739;
        v745 = v743;
    } else {
        v745 = v739;
    }
    uint v749 = (0.5f < v216.w) ? uint(v259.x) : 0u;
    float v750 = saturate(v736);
    precise float v752 = (v602.w - v750) * v745;
    float v753 = v602.w * v750;
    precise float v756 = 1.0f / (v752 + v750);
    precise float v757 = v753 * v756;
    precise float v764 = 1.0f / ((1.000001f - v750) - v752);
    float v767 = (v602.w > v750) ? ((v753 == 0.0f) ? 0.0f : v757) : (mad(((1.0f - v602.w) * (-1.0f + v750)), v764, 1.0f));
    float2 v769 = stream129.Load<float2>(v598 + 304u);
    uint v772 = stream129.Load(1520u + v598);
    float v777 = v640.x + v676;
    float v779 = mad(input.t1.z, v660, (mad(input.t1.x, v655, (input.t1.y * v652))));
    precise float v783 = 1.0f / input.t10.w;
    precise float v784 = input.t10.x * v783;
    float v785 = (input.t10.x == 0.0f) ? 0.0f : v784;
    float v788 = float((v772 + 19u) & 63u);
    float v792 = mad(0.06711056f, mad(5.588238f, v788, input.pos.x), (0.00583715f * mad(5.588238f, v788, input.pos.y)));
    float v793 = frac(v792);
    precise float v798 = input.t10.y * v783;
    float v799 = (input.t10.y == 0.0f) ? 0.0f : v798;
    float v804 = frac(52.982918f * ((v793 >= 1.0f) ? 0.99999994f : v793));
    float v806 = (v804 >= 1.0f) ? 0.99999994f : v804;
    float v807 = (mad((v769.y - v769.x), saturate(v767), v769.x)) * v777;
    float v808 = saturate(v263);
    uint v810 = QuadReadAcrossX(asuint(v808));
    uint v811 = QuadReadAcrossX(v749);
    float v813 = asfloat(v810) + v808;
    uint v815 = QuadReadAcrossY(asuint(v813));
    uint v816 = v811 + v749;
    uint v817 = QuadReadAcrossY(v816);
    float v819 = v813 + asfloat(v815);
    float v820 = v732 + v637;
    float4 v822 = cb128[8u + zero];
    float v873;
    if (v822.y <= 0.0f) {
        v873 = v820;
    } else {
        uint v826 = asuint(v556);
        uint v830 = asuint(v557);
        uint v834 = asuint(v555);
        float v839 = stream129.Load<float>(1568u + v598);
        float v843 = ddy_coarse(asfloat(v826));
        float v846 = ddy_coarse(asfloat(v830));
        float v849 = ddy_coarse(asfloat(v834));
        float v851 = ddx_coarse(asfloat(v826));
        float v854 = ddx_coarse(asfloat(v830));
        float v859 = ddx_coarse(asfloat(v834));
        float v862 = (mad(v849, v849, (mad(v846, v846, (v843 * v843))))) + (mad(v859, v859, (mad(v854, v854, (v851 * v851)))));
        float v868 = sqrt(min(0.18f, (((v822.y * 0.15915494f) * v862) * (v839 + 1.0f))));
        v873 = (saturate(v868 + v820));
    }
    bool v875 = v816 != (0u - v817);
    precise float v882 = 1.0f / ((abs(v556) + abs(v557)) + abs(v555));
    precise float v883 = v557 * v882;
    float v884 = (v557 == 0.0f) ? 0.0f : v883;
    precise float v887 = v555 * -v882;
    precise float v889 = v556 * v882;
    uint v893 = asuint(saturate((v555 == 0.0f) ? 0.0f : v887));
    uint v894 = v893 ^ 0x80000000u;
    float v902 = mad(v556, v882, (asfloat((0.0f <= ((v556 == 0.0f) ? 0.0f : v889)) ? v893 : v894)));
    float v903 = mad(2047.5f, v902, 2047.5f);
    float v904 = mad(2047.5f, (mad(v557, v882, (asfloat((0.0f <= v884) ? v893 : v894)))), 2047.5f);
    bool v905 = 0.0f < v819;
    uint v925;
    float v926;
    if (v875) {
        float v915 = 15.0f * (saturate(mad(0.13333334f, v806, (-0.06666667f + v808))));
        float v922 = v905 ? (0.003921569f * (float(((uint(v915) << 4u) | v749) & 255u))) : (0.003921569f * float(v749));
        v925 = (v905 ? 27u : 26u);
        v926 = v922;
    } else {
        v925 = (v905 ? 5u : 0u);
        v926 = (v905 ? v808 : 0.0f);
    }
    uint v928 = uint(v903) << 12u;
    uint v929 = uint(v904);
    float2 v931 = stream129.Load<float2>(1728u + v598);
    float v936 = (0u != v925) ? v926 : 0.5f;
    float v938 = (v785 - input.pos.x) + (v49.x * 0.5f);
    float v941 = (v799 - input.pos.y) + (v49.y * 0.5f);
    float v944 = (max(max(v719, v731), v726)) - v931.x;
    uint v946 = stream131.Load(20u + v623);
    precise float v948 = v931.y - v931.x;
    precise float v949 = 1.0f / v948;
    uint v951 = asuint(v949);
    float v957 = (v944 == 0.0f) ? 0.0f : ((asfloat(isinf(v949) ? (0x7fffffffu & v951) : v951)) * v944);
    float v959 = -saturate(v957);
    float v962 = saturate(mad(v259.y, 0.04f, 0.04f));
    float v963 = mad(v959, v962, 1.0f);
    float v965 = saturate(1.0f - v225.x);

    // Keep the packed material bits and per-target rounding in form-0 order.
    output.rt0.x = (v965 * v719);
    output.rt0.y = (v965 * v731);
    output.rt0.z = (v965 * v726);
    output.rt0.w = (0.003921569f * float(v925));
    output.rt1.x = (1.0f - v873);
    output.rt1.y = (0.003921569f * (float(v929 & 255u)));
    uint v975 = v928 | v929;
    output.rt1.z = (0.003921569f * (float((v975 >> 8u) & 255u)));
    output.rt1.w = (0.003921569f * (float((v975 >> 16u) & 255u)));
    float v984 = mad((-mad(v959, v962, v726)), v225.x, v963);
    precise float v989 = 1.0f / ((2.879521f * max(0.17364f, v779)) * v769.y);
    precise float v990 = v807 * v989;
    float v991 = (v807 == 0.0f) ? 0.0f : v990;
    uint v998 = (0x80000000u & asuint(v991)) | (0x7fffffffu & (asuint(sqrt(abs(v991)))));
    float v999 = mad(v806, 0.007843138f, -0.003921569f);
    float v1008 = sqrt(1.0f - (sqrt(mad(v225.x, (-mad(v959, v962, v719)), v963))));
    output.rt2.x = v1008;
    float v1014 = sqrt(1.0f - (sqrt(mad(v225.x, (-mad(v959, v962, v731)), v963))));
    output.rt2.y = v1014;
    output.rt2.z = (sqrt(1.0f - sqrt(v984)));
    output.rt2.w = v936;
    output.rt3.x = (saturate((saturate(mad(asfloat(v998), 0.5f, 0.5f))) + v999));
    output.rt3.y = saturate(v999 + (min(max(v730, -1.0f), 1.0f)));
    output.rt3.z = (0.003921569f * (float(v946 & 255u)));
    output.rt3.w = (0.003921569f * (float((v946 >> 8u) & 255u)));
    output.rt4.x = v938;
    output.rt4.y = v941;
    return output;
}
