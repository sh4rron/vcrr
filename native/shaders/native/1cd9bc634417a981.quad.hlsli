// Build with build_ada_lighting.py to retain form-0 FMad contraction.
// Tiled lighting with the packed quad-mask root layout and bundled
// descriptors. SSA numbers refer to the masked listing. Keep scalar
// reciprocal rounding, mask discard and both 128-iteration watchdogs.
cbuffer CB0 : register(b0, space0) { uint4 root[5]; };
cbuffer CB128 : register(b128, space1) { float4 frame[4096]; };
cbuffer CB129 : register(b129, space1) { float4 cb129[4096]; };
SamplerState smp0 : register(s0, space0);
SamplerState smp1 : register(s1, space0);
SamplerState smp2 : register(s2, space0);
SamplerState smp3 : register(s3, space0);
SamplerState smp4 : register(s4, space0);
ByteAddressBuffer view : register(t129, space1);
ByteAddressBuffer scene : register(t128, space1);
ByteAddressBuffer descriptors : register(t252, space1);
ByteAddressBuffer t1_130 : register(t130, space1);
ByteAddressBuffer t1_131 : register(t131, space1);
ByteAddressBuffer t1_132 : register(t132, space1);
Texture2D<float4> t2_35 : register(t35, space2);
Texture2D<float4> t2_31 : register(t31, space2);
Texture2D<uint4> t2_19 : register(t19, space2);
Texture2D<float4> t2_26 : register(t26, space2);
Texture2D<uint4> t2_22 : register(t22, space2);
Texture2D<float4> t2_30 : register(t30, space2);
Texture2D<float4> t2_24 : register(t24, space2);
ByteAddressBuffer materialIDs : register(t5, space2);
ByteAddressBuffer materials : register(t4, space2);
Texture2D<float4> t2_38 : register(t38, space2);
Texture2D<float4> t2_25 : register(t25, space2);
Texture2D<float4> t2_28 : register(t28, space2);
Texture2D<float4> t2_23 : register(t23, space2);
Texture2D<float4> t2_36 : register(t36, space2);
Texture2D<float4> t2_20 : register(t20, space2);
Texture2D<float4> t2_17 : register(t17, space2);
Buffer<float4> t2_40 : register(t40, space2);
Texture2D<float4> t2_12 : register(t12, space2);
Texture2D<float4> t2_11 : register(t11, space2);
Texture2D<float4> t2_29 : register(t29, space2);
Texture2D<float4> t2_37 : register(t37, space2);
Texture2D<float4> t2_39 : register(t39, space2);
Texture2D<float4> t2_16 : register(t16, space2);
Texture2D<float4> t2_15 : register(t15, space2);
Texture2DArray<float4> t2_14 : register(t14, space2);
ByteAddressBuffer t2_7 : register(t7, space2);
ByteAddressBuffer exposure : register(t6, space2);
Texture1D<float4> t2_18 : register(t18, space2);
Texture2D<float4> t2_27 : register(t27, space2);
Texture2D<float4> t2_8 : register(t8, space2);
Texture3D<uint4> lightGrid : register(t13, space2);
ByteAddressBuffer lights : register(t0, space2);
ByteAddressBuffer shadowSlots : register(t3, space2);
Texture2D<uint4> shadowTiles : register(t9, space2);
Texture2D<uint4> shadowAtlas : register(t10, space2);
ByteAddressBuffer t2_1 : register(t1, space2);
ByteAddressBuffer t2_2 : register(t2, space2);
Texture2D<float4> t2_33 : register(t33, space2);
Texture2D<float4> t2_21 : register(t21, space2);
Texture2D<float4> t2_32 : register(t32, space2);
Texture2D<float4> t2_34 : register(t34, space2);
ByteAddressBuffer rawView(uint slot) { ByteAddressBuffer b = ResourceDescriptorHeap[slot]; return b; }
TextureCube<float4> cubeView(uint slot) { TextureCube<float4> t = ResourceDescriptorHeap[slot]; return t; }
Texture2D<float4> texView(uint slot) { Texture2D<float4> t = ResourceDescriptorHeap[slot]; return t; }
float exactRcp(float x) { precise float r = 1.0f / x; return r; }

#include "tiled_quad_shadow.hlsli"

void main(noperspective float4 position : SV_Position, out float4 color : SV_Target0, out uint matte : SV_Target1)
{
    float v207, v237, v240, v344, v719, v720, v721, v763, v960, v963;
    float v1030, v1031, v1032, v1033, v1353, v1354, v1355, v1356, v1360, v1361;
    float v1362, v1369, v1370, v1371, v1372, v1376, v1377, v1378, v1620, v1624;
    float v1896, v1897, v1898, v2057, v2058, v2059, v2060, v2061, v2062, v2120;
    float v2121, v2122, v2142, v2143, v2144, v2145, v2146, v2147, v2148, v2149;
    float v2150, v2160, v2161, v2162, v2163, v2164, v2165, v2166, v2167, v2168;
    float v2210, v2211, v2212, v2213, v2311, v2344, v2366, v2375, v2389;
    float v2594, v2650, v2837, v2838, v2839, v3235, v3236, v3237, v3819;
    float v3820, v3821, v3848, v3849, v3850, v3851, v3852, v3853, v3854, v3855;
    float v3856, v3857, v3858, v3859, v3860, v3861, v3862, v3863, v3865, v3866;
    float v3867, v3868, v3869, v3870, v3871, v3872, v3873, v3874, v3875, v3876;
    float v3877, v3878, v3879, v3880, v4092, v4093, v4094, v4141, v4142, v4143;
    float v4144, v4145, v4146, v4147, v4148, v4149, v4150, v4151, v4152, v4153;
    float v4154, v4155, v4156, v4157, v4158, v4159, v4160, v4216, v4217, v4218;
    float v4237, v4238, v4239, v4240, v4261, v4262, v4263, v4276, v4277, v4278;
    float v4333, v4334, v4335, v4336, v4337, v4338, v4354, v4355, v4356, v4357;
    float v4358, v4359, v4360, v4361, v4362, v4363, v4364, v4365, v4366, v4367;
    float v4368, v4369, v4483, v4484, v4485, v4486, v4487, v4488, v4489, v4490;
    float v4491, v4500, v4501, v4502, v4503, v4504, v4505, v4506, v4507, v4508;
    float v4517, v4518, v4519, v4520, v4521, v4522, v4523, v4524, v4525, v4691;
    float v4692, v4693, v4694, v4695, v4696, v4816, v4817, v4818, v4921, v4922;
    float v4923;
    uint v297, v320, v333, v509, v510, v511, v512, v513, v514, v544;
    uint v545, v546, v547, v548, v549, v590, v591, v592, v593, v594;
    uint v595, v1357, v1358, v1359, v1373, v1374, v1375, v1379, v1380, v1381;
    uint v1382, v1621, v1625, v2141, v2151, v2159, v2169, v2342, v2343;
    uint v4634;

    uint zero = root[4u].x;
    uint pixelY = uint(position.y);
    uint pixelX = uint(position.x);
    uint lane = (pixelX & 1u) | ((pixelY & 1u) << 1u);
    if (((root[3u + zero].w >> lane) & 1u) == 0u) discard;
    uint4 v23 = root[2u + zero];
    float4 v26 = t2_35.Load(int3(pixelX, pixelY, 0u));
    float v27 = v26.x;
    uint shifts = root[4u + zero].y;
    uint v34 = shifts & 12u;
    float4 v38 = view.Load<float4>((68u + v34));
    float v39 = v38.x;
    float v40 = v38.y;
    float v41 = v38.z;
    float v42 = v38.w;
    uint v44 = (shifts & 3u) << 2u;
    uint4 v48 = uint4(scene.Load2((900u + v44)), 0u, 0u);
    float4 v56 = t2_31.Load(int3(pixelX, pixelY, 0u));
    uint v62 = (t2_19.Load(int3(pixelX, pixelY, 0u))).y;
    uint v64 = pixelY >> 4u;
    float4 v68 = t2_26.Load(int3(pixelX, pixelY, 0u));
    float v69 = v68.x;
    float v70 = v68.y;
    float v71 = v68.z;
    uint4 v76 = t2_22.Load(int3((min((v48.x + 0xffffffffu), pixelX)), (min((v48.y + 0xffffffffu), v64)), 0u));
    uint v77 = v76.x;
    float v81 = (t2_30.Load(int3(pixelX, pixelY, 0u))).x;
    float4 v84 = t2_24.Load(int3(pixelX, pixelY, 0u));
    float v85 = v84.x;
    float v86 = v84.y;
    float v87 = v84.z;
    float v88 = v84.w;
    float4 v90 = float4(view.Load<float3>((16u + v34)), 0.0f);
    float4 v95 = view.Load<float4>((28u + v34));
    float4 depthRow = view.Load<float4>((44u + v34));
    uint v109 = ((uint((255.0f * v26.z))) << 8u) | (uint((255.0f * v26.y)));
    float v115 = float((((((uint((255.0f * v26.w))) << 16u) | v109) >> 12u) & 0xfffu));
    float v116 = mad(asfloat(0x3a000801u), v115, -1.0f);
    float v120 = mad(asfloat(0x3a000801u), (float((4095u & v109))), -1.0f);
    float v123 = (1.0f - abs(v120)) - abs(v116);
    uint v126 = asuint((saturate((-v123))));
    uint v127 = v126 ^ 2147483648u;
    bool v128 = 0.0f <= v116;
    float v131 = (asfloat((v128 ? v127 : v126))) + v116;
    bool v132 = 0.0f <= v120;
    float v135 = (asfloat((v132 ? v127 : v126))) + v120;
    float v139 = (v70 * v70) * (mad((-v70), v70, 2.0f));
    uint v145 = ((uint((255.0f * v56.w))) << 8u) | (uint((255.0f * v56.z)));
    float v146 = float(pixelY);
    float v147 = 0.5f + v146;
    float v150 = mad((-(v147 + v147)), v42, 1.0f);
    float v156 = float(pixelX);
    float v157 = 0.5f + v156;
    float v159 = mad((v157 + v157), v41, -1.0f);
    float v160 = mad(v95.x, v159, mad(v95.y, v150, v95.z));
    float v161 = mad(v95.w, v159, mad(depthRow.x, v150, depthRow.y));
    float v162 = mad(v90.x, v159, mad(v150, v90.y, v90.z));
    float v166 = (v71 * v71) * (mad((-v71), v71, 2.0f));
    float v168 = (v69 * v69) * (mad((-v69), v69, 2.0f));
    float v173 = rsqrt((max((mad(v123, v123, (mad(v135, v135, (v131 * v131))))), asfloat(0x00800000u))));
    float v174 = v135 * v173;
    float v193 = v131 * v173;
    float v194 = v173 * v123;
    bool v196 = ((scene.Load((1804u + v44))) & 2097152u) == 0u;
    if (v196)
    {
        v240 = 0.0f;
    }
    else
    {
        uint v198 = 7u & v62;
        bool v199 = 2u == v198;
        if (v199)
        {
            v207 = (float((((uint((255.0f * v88))) >> 7u) & 0x1u)));
        }
        else
        {
            v207 = 0.0f;
        }
        if (v199)
        {
            v237 = v207;
        }
        else
        {
            bool v210 = 0u == v198;
            bool v211 = 1u == (3u & v62);
            bool v212 = v211 || v210;
            if (v212)
            {
                uint v216 = (shifts >> 18u) & 12u;
                uint v227 = ((materialIDs.Load(((min(((v145 * 48u) + 12u), (0x7fffffc0u - v216))) + v216))) >> 16u) << 5u;
                float v234 = asfloat(0x3b808081u) * (float(((materials.Load(((v227 + 24u) + ((shifts >> 20u) & 12u)))) & 255u)));
                v237 = v234;
            }
            else
            {
                v237 = 0.0f;
            }
        }
        v240 = v237;
    }
    float4 v250 = depthRow;
    float v251 = v250.z;
    float v252 = v250.w;
    float v253 = v252 * v251;
    bool v254 = v253 == 0.0f;
    float v257 = asfloat((2147483647u & asuint(v81)));
    float v258 = v252 - v251;
    float v260 = exactRcp(mad(v258, v257, v251));
    float v261 = v253 * v260;
    float v262 = v254 ? 0.0f : v261;
    float v263 = v262 * v161;
    bool v264 = 0u != (v77 & (1u << (15u & pixelY)));
    uint v265 = v23.y;
    if (v264)
    {
        uint v272 = descriptors.Load((((v265 >> 5u) << 2u) + 48u));
        uint v273 = v272 << 4u;
        bool v274 = int(v272) < int(0u);
        uint v276 = (v274 ? v273 : 0u) + 200u;
        uint v277 = v272 & 268435455u;
        float v283 = rawView((min((v274 ? 606783u : v277), 999999u))).Load<float>(v276);
        uint v286 = (asuint(frame[(147u + zero)])).x;
        float v287 = asfloat(v286);
        bool v288 = v287 > -1.0f;
        bool v289 = v287 < -1.0f;
        bool v290 = v289 || v288;
        if (v290)
        {
            v297 = v286;
        }
        else
        {
            v297 = ((asuint(frame[(116u + zero)])).w);
        }
        float v301 = (t2_38.Load(int3(pixelX, pixelY, 0u))).x;
        float v305 = (t2_25.Load(int3(pixelX, pixelY, 0u))).x;
        bool v306 = 0.0f < v305;
        bool v307 = 0.0f < v301;
        bool v308 = v306 || v307;
        if (v308)
        {
            bool v311 = v305 > v301;
            if (v311)
            {
                v320 = (scene.Load((880u + ((shifts & 3u) << 2u))));
            }
            else
            {
                v320 = 3296329728u;
            }
            if (v311)
            {
                v333 = v320;
            }
            else
            {
                float v325 = exactRcp(mad(v258, v301, depthRow.z));
                float v326 = v253 * v325;
                float v328 = -v283;
                v333 = (asuint((mad((v254 ? 0.0f : v326), v161, v328))));
            }
        }
        else
        {
            v333 = 3296329728u;
        }
        float v334 = asfloat(v333);
        bool v335 = -1000.0f < v334;
        bool v336 = -1000.0f > v334;
        bool v337 = v335 || v336;
        v344 = (max(((v283 - v263) + (asfloat((v337 ? v333 : v297)))), asfloat(0x38d1b717u)));
    }
    else
    {
        v344 = 0.0f;
    }
    uint v351 = descriptors.Load((((v265 >> 5u) << 2u) + 48u));
    uint v352 = v351 << 4u;
    bool v353 = int(v351) < int(0u);
    uint v355 = (v353 ? v352 : 0u) + 192u;
    uint v356 = v351 & 268435455u;
    float4 v361 = float4(rawView((min((v353 ? 606783u : v356), 999999u))).Load<float3>(v355), 0.0f);
    float v364 = v361.z;
    uint4 v366 = asuint(frame[(115u + zero)]);
    uint v367 = v366.w;
    bool v369 = (v367 & 8u) == 0u;
    float v370 = v262 * v160;
    float v371 = v370 - v361.y;
    float v372 = v262 * v162;
    float v373 = v372 - v361.x;
    uint4 v375 = asuint(frame[(116u + zero)]);
    uint v376 = v375.z;
    uint v377 = v375.y;
    uint v378 = v375.x;
    uint v379 = v366.z;
    uint v380 = v366.y;
    uint v381 = v366.x;
    uint v382 = v23.x;
    if (v369)
    {
        v509 = v379;
        v510 = v380;
        v511 = v381;
        v512 = v378;
        v513 = v377;
        v514 = v376;
    }
    else
    {
        uint v388 = descriptors.Load((((v382 >> 5u) << 2u) + 720u));
        uint v389 = v388 << 4u;
        bool v390 = int(v388) < int(0u);
        uint v391 = v390 ? v389 : 0u;
        uint v392 = v388 & 268435455u;
        uint v394 = min((v390 ? 606783u : v392), 999999u);
        float4 v397 = rawView(v394).Load<float4>(v391);
        float4 v403 = rawView(v394).Load<float4>((v391 + 16u));
        float v404 = v403.x;
        float v405 = v403.y;
        float v406 = v403.z;
        float v407 = v403.w;
        float v408 = v373 - v404;
        bool v409 = v408 == 0.0f;
        float v410 = exactRcp(v406);
        float v411 = v408 * v410;
        float v412 = v409 ? 0.0f : v411;
        float v415 = exactRcp(v407);
        float v416 = mad((-(v371 - v405)), v415, 1.0f);
        float v417 = v373 - v397.x;
        bool v418 = v417 == 0.0f;
        float v419 = exactRcp(v397.z);
        float v420 = v417 * v419;
        float v421 = v418 ? 0.0f : v420;
        float v424 = exactRcp(v397.w);
        float v425 = mad((-(v371 - v397.y)), v424, 1.0f);
        float4 v428 = t2_28.SampleLevel(smp0, float2(v412, v416), 0.0f);
        float v429 = v428.x;
        float v430 = v428.y;
        float v431 = v428.z;
        float v432 = v428.w;
        float v433 = v406 * 0.5f;
        float4 v438 = t2_23.SampleLevel(smp0, float2(v421, v425), 0.0f);
        float4 v445 = t2_36.SampleLevel(smp0, float2(v412, v416), 0.0f);
        float v446 = v445.x;
        float v447 = v445.y;
        float v448 = v445.z;
        float v449 = v445.w;
        float4 v452 = t2_20.SampleLevel(smp0, float2(v421, v425), 0.0f);
        float v457 = v407 * 0.5f;
        float v460 = abs(((v373 - v433) - v404));
        bool v461 = v460 == 0.0f;
        float v462 = exactRcp(v433);
        float v463 = v460 * v462;
        float v465 = abs(((v371 - v457) - v405));
        bool v466 = v465 == 0.0f;
        float v467 = exactRcp(v457);
        float v468 = v465 * v467;
        float v470 = saturate((v466 ? 0.0f : v468));
        float v474 = asfloat(0x40a00001u) * (asfloat(0xbf4ccccdu) + (max((saturate((v461 ? 0.0f : v463))), v470)));
        float v475 = saturate(v474);
        float v478 = (v475 * v475) * mad(-2.0f, v475, 3.0f);
        float v484 = mad(v478, (v438.w - v432), v432);
        float v492 = mad(v478, (v452.w - v449), v449);
        v509 = (asuint(((mad(v478, (v438.z - v431), v431)) * v484)));
        v510 = (asuint(((mad(v478, (v438.y - v430), v430)) * v484)));
        v511 = (asuint(((mad(v478, (v438.x - v429), v429)) * v484)));
        v512 = (asuint(((mad(v478, (v452.x - v446), v446)) * v492)));
        v513 = (asuint(((mad(v478, (v452.y - v447), v447)) * v492)));
        v514 = (asuint(((mad(v478, (v452.z - v448), v448)) * v492)));
    }
    bool v516 = (v367 & 40u) != 40u;
    if (v516)
    {
        v544 = v509;
        v545 = v510;
        v546 = v511;
        v547 = v512;
        v548 = v513;
        v549 = v514;
    }
    else
    {
        v544 = (asuint((asfloat(v379) * asfloat(v509))));
        v545 = (asuint((asfloat(v380) * asfloat(v510))));
        v546 = (asuint((asfloat(v381) * asfloat(v511))));
        v547 = (asuint((asfloat(v378) * asfloat(v512))));
        v548 = (asuint((asfloat(v377) * asfloat(v513))));
        v549 = (asuint((asfloat(v376) * asfloat(v514))));
    }
    bool v551 = (v367 & 16u) == 0u;
    if (v551)
    {
        v590 = v544;
        v591 = v545;
        v592 = v546;
        v593 = v547;
        v594 = v548;
        v595 = v549;
    }
    else
    {
        float4 v554 = frame[(112u + zero)];
        float v555 = v554.w;
        float v556 = asfloat(v546);
        float v560 = asfloat(v545);
        float v564 = asfloat(v544);
        float v568 = asfloat(v547);
        float4 v570 = frame[(113u + zero)];
        float v574 = asfloat(v548);
        float v578 = asfloat(v549);
        v590 = (asuint((mad(v555, (v554.z - v564), v564))));
        v591 = (asuint((mad(v555, (v554.y - v560), v560))));
        v592 = (asuint((mad(v555, (v554.x - v556), v556))));
        v593 = (asuint((mad(v555, (v570.x - v568), v568))));
        v594 = (asuint((mad(v555, (v570.y - v574), v574))));
        v595 = (asuint((mad(v555, (v570.z - v578), v578))));
    }
    float v598 = max(asfloat(v593), asfloat(v592));
    float v601 = max(asfloat(v594), asfloat(v591));
    float v604 = max(asfloat(v595), asfloat(v590));
    float v606 = max(0.0f, (15.0f * v87));
    float v607 = floor(v606);
    float v609 = mad(v85, 0.05859375f, 0.001953125f);
    float4 v614 = float4(scene.Load<float3>((1588u + ((shifts & 3u) << 2u))), 0.0f);
    float v619 = mad(v86, 0.9375f, 0.03125f);
    float4 v624 = t2_17.SampleLevel(smp1, float2(mad(0.0625f, v607, v609), v619), 0.0f);
    float v625 = v624.x;
    float v626 = v624.y;
    float v627 = v624.z;
    float v628 = frac(v606);
    bool v629 = v628 >= 1.0f;
    float v630 = v629 ? asfloat(0x3f7fffffu) : v628;
    float4 v631 = t2_17.SampleLevel(smp1, float2((mad(0.0625f, (1.0f + v607), v609)), v619), 0.0f);
    float v638 = rsqrt((mad(v161, v161, (mad(v162, v162, (v160 * v160))))));
    float v639 = v638 * v160;
    bool v640 = v160 == 0.0f;
    float v641 = v640 ? 0.0f : v639;
    float v642 = v638 * v162;
    bool v643 = v162 == 0.0f;
    float v644 = v643 ? 0.0f : v642;
    float v647 = v638 * v161;
    bool v648 = v161 == 0.0f;
    float v649 = v648 ? 0.0f : v647;
    float v650 = v641 * v193;
    float v654 = saturate(((1.0f - v27) + v614.x));
    float v656 = mad(v614.z, (v614.y - v654), v654);
    float v658 = mad((-v649), v194, (mad((-v644), v174, (-v650))));
    float v661 = (mad(v649, v194, mad(v644, v174, v650))) * 2.0f;
    float v664 = mad(v638, v162, (-(v661 * v174)));
    float v667 = mad(v638, v160, (-(v661 * v193)));
    float v670 = mad(v638, v161, (-(v661 * v194)));
    bool v677 = 0.0f < v344;
    float v678 = asfloat(0x3ea2f983u) * (mad((v631.z - v627), v630, v627));
    float v679 = asfloat(0x3ea2f983u) * (mad((v631.y - v626), v630, v626));
    float v680 = asfloat(0x3ea2f983u) * (mad((v631.x - v625), v630, v625));
    float v683 = saturate((asfloat(0x3f8b2164u) * (asfloat(0xbda3d70au) + v656)));
    float v685 = max(asfloat(0x3a83126fu), (v656 * v656));
    float v688 = mad(16.5f, v166, (mad(16.5f, v168, (16.5f * v139))));
    if (v677)
    {
        float v691 = sqrt(v168);
        float v692 = mad(asfloat(0x40151eb8u), v691, asfloat(0xbea8f5c4u));
        bool v693 = v692 == 0.0f;
        float v695 = exactRcp((mad(asfloat(0xbea8f5c4u), v691, asfloat(0x40151eb8u))));
        float v696 = v692 * v695;
        float v698 = sqrt(v139);
        float v699 = mad(asfloat(0x40151eb8u), v698, asfloat(0xbea8f5c4u));
        bool v700 = v699 == 0.0f;
        float v702 = exactRcp((mad(asfloat(0xbea8f5c4u), v698, asfloat(0x40151eb8u))));
        float v703 = v699 * v702;
        float v705 = sqrt(v166);
        float v706 = mad(asfloat(0x40151eb8u), v705, asfloat(0xbea8f5c4u));
        bool v707 = v706 == 0.0f;
        float v709 = exactRcp((mad(asfloat(0xbea8f5c4u), v705, asfloat(0x40151eb8u))));
        float v710 = v706 * v709;
        float v712 = saturate((v707 ? 0.0f : v710));
        float v714 = saturate((v700 ? 0.0f : v703));
        float v716 = saturate((v693 ? 0.0f : v696));
        v719 = (v712 * v712);
        v720 = (v714 * v714);
        v721 = (v716 * v716);
    }
    else
    {
        v719 = v166;
        v720 = v139;
        v721 = v168;
    }
    bool v722 = 65535u != v145;
    if (v722)
    {
        uint v726 = (shifts >> 18u) & 12u;
        uint v737 = ((materialIDs.Load(((min(((v145 * 48u) + 12u), (0x7fffffc0u - v726))) + v726))) >> 16u) << 5u;
        bool v743 = 1u == (((materials.Load(((v737 + 4u) + ((shifts >> 20u) & 12u)))) >> 2u) & 0x1u);
        if (v743)
        {
            uint v750 = descriptors.Load((((v382 >> 5u) << 2u) + 712u));
            uint v751 = v750 << 4u;
            bool v752 = int(v750) < int(0u);
            uint v754 = (v752 ? v751 : 0u) + 492u;
            uint v755 = v750 & 268435455u;
            v763 = (rawView((min((v752 ? 606783u : v755), 999999u))).Load<float>(v754));
        }
        else
        {
            v763 = 0.0f;
        }
    }
    else
    {
        v763 = 0.0f;
    }
    uint v770 = descriptors.Load((((v382 >> 5u) << 2u) + 712u));
    uint v771 = v770 << 4u;
    bool v772 = int(v770) < int(0u);
    uint v773 = v772 ? v771 : 0u;
    uint v775 = v770 & 268435455u;
    uint v777 = min((v772 ? 606783u : v775), 999999u);
    bool v782 = (rawView(v777).Load((v773 + 48u))) == 0u;
    if (v782)
    {
        v963 = 0.0f;
    }
    else
    {
        uint v789 = (uint(v39) + 15u) >> 4u;
        uint v796 = min((((v789 * v64) + (pixelX >> 4u)) + ((((uint(v40) + 15u) >> 4u) * v789) << 1u)), 134217727u);
        float v804 = (t2_12.Load(int3(pixelX, pixelY, 0u))).x;
        bool v807 = 1u == (((asuint((t2_40.Load(v796).x))) >> 14u) & 0x1u);
        float v808 = v804 * v804;
        if (v807)
        {
            uint v811 = 0xffffffffu + pixelY;
            uint v812 = 0xffffffffu + pixelX;
            uint v815 = 1u + pixelX;
            float v819 = (t2_12.Load(int3(v812, v811, 0u))).x;
            uint v820 = 1u + pixelY;
            float v824 = (t2_12.Load(int3(v815, v811, 0u))).x;
            float v828 = (t2_12.Load(int3(v812, v820, 0u))).x;
            uint v829 = 4294967294u + pixelX;
            float v833 = (t2_12.Load(int3(v815, v820, 0u))).x;
            uint v834 = 2u + pixelX;
            float v838 = (t2_12.Load(int3(v829, pixelY, 0u))).x;
            uint v839 = 4294967294u + pixelY;
            float v843 = (t2_12.Load(int3(v834, pixelY, 0u))).x;
            uint v844 = 2u + pixelY;
            float v848 = (t2_12.Load(int3(pixelX, v839, 0u))).x;
            uint v849 = 4294967292u + pixelX;
            float v853 = (t2_12.Load(int3(pixelX, v844, 0u))).x;
            uint v854 = 4u + pixelX;
            float v858 = (t2_12.Load(int3(v849, pixelY, 0u))).x;
            uint v859 = 4294967292u + pixelY;
            float v863 = (t2_12.Load(int3(v854, pixelY, 0u))).x;
            uint v864 = 4u + pixelY;
            float v868 = (t2_12.Load(int3(pixelX, v859, 0u))).x;
            float v870 = (t2_12.Load(int3(pixelX, v864, 0u))).x;
            float v873 = asfloat(0x3b343958u) * v257;
            bool v874 = (abs((((t2_11.Load(int3(v812, v811, 0u))).x) - v257))) < v873;
            float v875 = mad(v819, v819, v808);
            float v876 = v874 ? v875 : v808;
            float v877 = v874 ? 2.0f : 1.0f;
            float v878 = 1.0f + v877;
            bool v881 = (abs((((t2_11.Load(int3(v815, v811, 0u))).x) - v257))) < v873;
            float v882 = v881 ? v878 : v877;
            float v883 = mad(v824, v824, v876);
            float v884 = v881 ? v883 : v876;
            float v885 = 1.0f + v882;
            bool v888 = (abs((((t2_11.Load(int3(v812, v820, 0u))).x) - v257))) < v873;
            float v889 = v888 ? v885 : v882;
            float v890 = mad(v828, v828, v884);
            float v891 = v888 ? v890 : v884;
            float v892 = 1.0f + v889;
            bool v895 = (abs((((t2_11.Load(int3(v815, v820, 0u))).x) - v257))) < v873;
            float v896 = v895 ? v892 : v889;
            float v897 = mad(v833, v833, v891);
            float v898 = v895 ? v897 : v891;
            float v899 = 1.0f + v896;
            bool v902 = (abs((((t2_11.Load(int3(v829, pixelY, 0u))).x) - v257))) < v873;
            float v903 = v902 ? v899 : v896;
            float v904 = mad(v838, v838, v898);
            float v905 = v902 ? v904 : v898;
            float v906 = 1.0f + v903;
            bool v909 = (abs((((t2_11.Load(int3(v834, pixelY, 0u))).x) - v257))) < v873;
            float v910 = v909 ? v906 : v903;
            float v911 = mad(v843, v843, v905);
            float v912 = v909 ? v911 : v905;
            float v913 = 1.0f + v910;
            bool v916 = (abs((((t2_11.Load(int3(pixelX, v839, 0u))).x) - v257))) < v873;
            float v917 = v916 ? v913 : v910;
            float v918 = mad(v848, v848, v912);
            float v919 = v916 ? v918 : v912;
            float v920 = 1.0f + v917;
            bool v923 = (abs((((t2_11.Load(int3(pixelX, v844, 0u))).x) - v257))) < v873;
            float v924 = v923 ? v920 : v917;
            float v925 = mad(v853, v853, v919);
            float v926 = v923 ? v925 : v919;
            float v927 = 1.0f + v924;
            bool v930 = (abs((((t2_11.Load(int3(v849, pixelY, 0u))).x) - v257))) < v873;
            float v931 = v930 ? v927 : v924;
            float v932 = mad(v858, v858, v926);
            float v933 = v930 ? v932 : v926;
            float v935 = 1.0f + v931;
            bool v938 = (abs((((t2_11.Load(int3(v854, pixelY, 0u))).x) - v257))) < v873;
            float v939 = v938 ? v935 : v931;
            float v940 = mad(v863, v863, v933);
            float v941 = v938 ? v940 : v933;
            bool v943 = (abs((((t2_11.Load(int3(pixelX, v864, 0u))).x) - v257))) < v873;
            float v944 = 1.0f + v939;
            bool v947 = (abs((((t2_11.Load(int3(pixelX, v859, 0u))).x) - v257))) < v873;
            float v948 = v947 ? v944 : v939;
            float v949 = mad(v868, v868, v941);
            float v950 = v947 ? v949 : v941;
            float v951 = 1.0f + v948;
            float v953 = mad(v870, v870, v950);
            float v954 = v943 ? v953 : v950;
            bool v955 = v954 == 0.0f;
            float v956 = exactRcp((v943 ? v951 : v948));
            float v957 = v954 * v956;
            v960 = (v955 ? 0.0f : v957);
        }
        else
        {
            v960 = v808;
        }
        v963 = v960;
    }
    uint v964 = shifts >> 2u;
    float4 v969 = float4(t1_130.Load<float2>((580u + (v964 & 12u))), 0.0f, 0.0f);
    float v970 = v969.x;
    float v971 = v969.y;
    float4 v975 = cb129[(33u + zero)];
    float4 v981 = cb129[(34u + zero)];
    float4 v987 = cb129[(35u + zero)];
    float v999 = v975.w + (mad(v975.z, v263, (mad(v975.y, v370, (v975.x * v372)))));
    float v1001 = v981.w + (mad(v981.z, v263, (mad(v981.y, v370, (v981.x * v372)))));
    float v1003 = v987.w + (mad(v987.z, v263, (mad(v987.y, v370, (v987.x * v372)))));
    float v1004 = mad(v1001, 2.0f, -1.0f);
    bool v1006 = abs(v1004) > 1.0f;
    float v1007 = mad(v999, 2.0f, -1.0f);
    bool v1009 = abs(v1007) > 1.0f;
    bool v1010 = v1006 || v1009;
    if (v1010)
    {
        v1030 = 1.0f;
        v1031 = 0.0f;
        v1032 = 0.0f;
        v1033 = 0.0f;
    }
    else
    {
        float4 v1014 = t2_29.SampleLevel(smp0, float2(v999, v1001), 1.0f);
        float v1024 = max((asfloat((2147483647u & asuint(v1007)))), (asfloat((2147483647u & asuint(v1004)))));
        v1030 = (saturate((10.0f * (asfloat(0xbf666666u) + v1024))));
        v1031 = v1014.x;
        v1032 = v1014.y;
        v1033 = v1014.z;
    }
    float v1043 = (t2_37.Load(int3(pixelX, pixelY, 0u))).x;
    float4 v1045 = float4(rawView(v777).Load<float2>((v773 + 472u)), 0.0f, 0.0f);
    float v1046 = v1045.x;
    float v1047 = v1045.y;
    float v1049 = exp2((asfloat(0xbfb8aa3bu) * (min(v1033, (max(0.0f, (mad(v1032, v1003, (-v1031)))))))));
    float v1051 = saturate((v1049 + v971));
    float v1053 = mad((v970 - v1051), v1030, v1051);
    bool v1055 = 1u == ((v62 >> 3u) & 0x1u);
    float v1057 = max((v1055 ? 1.0f : 0.0f), v1043);
    bool v1058 = v1046 <= 0.0f;
    bool v1059 = v1047 <= 0.0f;
    bool v1060 = v1058 && v1059;
    float v1061 = v263 - v364;
    if (v1060)
    {
        v1624 = 0.0f;
        v1625 = 0u;
    }
    else
    {
        float4 v1073 = t2_39.GatherRed(smp0, float2((v41 * (1.0f + v156)), (v42 * (1.0f + v146))));
        uint v1078 = asuint(v1073.y);
        float v1082 = saturate((asfloat(0x3d042108u) * (float(((v1078 >> 6u) & 0x1fu)))));
        bool v1083 = 0.0f < v1082;
        uint v1084 = asuint(v1073.x);
        float v1088 = saturate((asfloat(0x3d042108u) * (float(((v1084 >> 6u) & 0x1fu)))));
        bool v1089 = 0.0f < v1088;
        bool v1090 = v1083 || v1089;
        uint v1091 = asuint(v1073.z);
        float v1095 = saturate((asfloat(0x3d042108u) * (float(((v1091 >> 6u) & 0x1fu)))));
        bool v1096 = 0.0f < v1095;
        bool v1097 = v1096 || v1090;
        uint v1098 = asuint(v1073.w);
        float v1102 = saturate((asfloat(0x3d042108u) * (float(((v1098 >> 6u) & 0x1fu)))));
        bool v1103 = 0.0f < v1102;
        bool v1104 = v1103 || v1097;
        bool v1105 = v1104 == false;
        uint v1106 = (v1098 >> 11u) & 0x1fu;
        float v1107 = float(v1106);
        float v1109 = saturate((asfloat(0x3d042108u) * v1107));
        float v1113 = saturate((asfloat(0x3d042108u) * (float(((v1091 >> 11u) & 0x1fu)))));
        float v1117 = saturate((asfloat(0x3d042108u) * (float(((v1078 >> 11u) & 0x1fu)))));
        float v1121 = saturate((asfloat(0x3d042108u) * (float(((v1084 >> 11u) & 0x1fu)))));
        if (v1105)
        {
            v1369 = v1107;
            v1370 = v156;
            v1371 = v146;
            v1372 = v371;
            v1373 = pixelX;
            v1374 = pixelY;
            v1375 = v1106;
            v1376 = v1095;
            v1377 = v1088;
            v1378 = v1082;
            v1379 = v1084;
            v1380 = v1078;
            v1381 = v1091;
            v1382 = v1098;
        }
        else
        {
            uint v1123 = 4294967294u & pixelX;
            uint v1126 = uint((v39 + -1.0f));
            uint v1127 = min(v1126, (2u + v1123));
            uint v1129 = uint((v40 + -1.0f));
            uint v1130 = 4294967294u & pixelY;
            uint v1131 = min(v1129, v1130);
            uint v1133 = min(v1129, (2u + v1130));
            uint v1136 = min(v1126, v1123);
            float v1144 = depthRow.z;
            float v1146 = frac((0.5f * v156));
            bool v1147 = v1146 >= 1.0f;
            float v1148 = v1147 ? asfloat(0x3f7fffffu) : v1146;
            float v1150 = frac((0.5f * v146));
            bool v1151 = v1150 >= 1.0f;
            float v1152 = v1151 ? asfloat(0x3f7fffffu) : v1150;
            float v1153 = 1.0f - v1152;
            float v1154 = v1153 * v1148;
            float4 v1156 = float4(rawView(v777).Load<float2>((v773 + 484u)), 0.0f, 0.0f);
            float v1157 = v1156.x;
            float v1160 = exactRcp((mad(v258, ((t2_11.Load(int3(v1127, v1131, 0u))).x), v1144)));
            float v1161 = -v262;
            float v1164 = exactRcp((mad(v258, ((t2_11.Load(int3(v1127, v1133, 0u))).x), v1144)));
            float v1168 = 0.125f * (max(asfloat(0x3727c5acu), v262));
            bool v1169 = (abs(mad(v253, v1164, v1161))) < v1168;
            float v1172 = (v1152 * v1148) * (v1169 ? 1.0f : 0.0f);
            float v1174 = exactRcp((mad(v258, ((t2_11.Load(int3(v1136, v1131, 0u))).x), v1144)));
            bool v1177 = (abs(mad(v253, v1174, v1161))) < v1168;
            float v1179 = 1.0f - v1148;
            float v1181 = (v1153 * v1179) * (v1177 ? 1.0f : 0.0f);
            bool v1183 = (abs(mad(v253, v1160, v1161))) < v1168;
            float v1185 = exactRcp((mad(v258, ((t2_11.Load(int3(v1136, v1133, 0u))).x), v1144)));
            bool v1188 = (abs(mad(v253, v1185, v1161))) < v1168;
            float v1189 = v1188 ? 1.0f : 0.0f;
            float v1190 = v1179 * v1152;
            float v1192 = v1190 * v1189;
            float v1197 = (saturate((asfloat(0x3c820821u) * (float((63u & v1078)))))) * v1172;
            float v1202 = mad((saturate((asfloat(0x3c820821u) * (float((63u & v1084)))))), v1192, v1197);
            float v1203 = v1183 ? 1.0f : 0.0f;
            float v1204 = v1154 * v1203;
            float v1214 = saturate((asfloat(0x3c820821u) * (float((63u & v1098)))));
            float v1215 = mad(v1214, v1181, v1202);
            float v1220 = mad((saturate((asfloat(0x3c820821u) * (float((63u & v1091)))))), v1204, v1215);
            float v1223 = mad(v1095, v1204, (mad(v1102, v1181, (mad(v1088, v1192, (v1082 * v1172))))));
            float v1224 = mad(v1113, v1204, (mad(v1109, v1181, (mad(v1121, v1192, (v1117 * v1172))))));
            bool v1225 = v1220 == 0.0f;
            float v1226 = exactRcp((mad(v1190, v1189, v1172) + mad(v1154, v1203, v1181)));
            float v1227 = v1220 * v1226;
            float v1229 = -v1220;
            bool v1230 = v1229 == 0.0f;
            float v1231 = v1229 * v1226;
            bool v1233 = v1223 == 0.0f;
            float v1234 = v1223 * v1226;
            bool v1236 = v1224 == 0.0f;
            float v1237 = v1224 * v1226;
            float v1239 = saturate((v1225 ? 0.0f : v1227));
            float v1240 = asfloat(0x3e4ccccdu) + v1239;
            float v1241 = v1240 * v1240;
            float v1242 = exactRcp(v1241);
            float v1245 = saturate(((v1230 ? 0.0f : v1231) + 1.0f));
            float v1247 = mad(v1156.y, ((mad(v1242, asfloat(0x3d23d70au), asfloat(0xbcea4a8cu))) - v1245), v1245);
            float v1249 = v1245 * (saturate((v1236 ? 0.0f : v1237)));
            float v1250 = v1047 * v1249;
            bool v1251 = 0.0f < v1250;
            float v1254 = (v1046 * (saturate((v1233 ? 0.0f : v1234)))) * v1247;
            bool v1255 = 0.0f < v1254;
            bool v1256 = v1251 || v1255;
            if (v1256)
            {
                bool v1262 = v1061 == 0.0f;
                float v1266 = (exp2((mad((-v1157), v1239, -0.5f)))) * v1061;
                float v1267 = v1262 ? 0.0f : v1266;
                uint v1269 = (shifts & 3u) << 2u;
                float v1278 = asfloat(0x40b2d2d8u) * (float(((scene.Load((1520u + v1269))) & 63u)));
                float v1283 = frac((mad(asfloat(0x3d897143u), (v1278 + v156), (asfloat(0x3bbf4590u) * (v1278 + v146)))));
                bool v1284 = v1283 >= 1.0f;
                float v1287 = frac((asfloat(0x4253ee82u) * (v1284 ? asfloat(0x3f7fffffu) : v1283)));
                bool v1288 = v1287 >= 1.0f;
                float v1297 = saturate(((abs(v174) + -0.5f) * 2.0f));
                float v1298 = v1297 + (saturate(((abs(v193) + -0.5f) * 2.0f)));
                float v1304 = (v1298 + (saturate(((abs(v194) + -0.5f) * 2.0f)))) * (v1288 ? asfloat(0x3f7fffffu) : v1287);
                bool v1305 = v1304 < v1297;
                bool v1306 = v1304 < v1298;
                bool v1307 = v1305 || v1306;
                float v1308 = v1307 ? v1267 : v371;
                float v1309 = v1305 ? v371 : v373;
                float4 v1311 = frame[(118u + zero)];
                float v1312 = v1311.y;
                float v1315 = asfloat(0x3cc391d1u) * (scene.Load<float>((1544u + v1269)));
                float v1317 = asfloat(0x3d99999au) * mad(v1312, v1308, v1315);
                float4 v1318 = t2_16.SampleLevel(smp2, float2((asfloat(0x3d99999au) * (v1312 * v1309)), v1317), 0.0f);
                float v1319 = v1318.y;
                float v1320 = v1318.z;
                float v1327 = mad(v1312, v1308, v1320);
                float v1329 = mad(v1312, v1309, 0.5f) - v1315;
                float v1331 = mad(v1312, v1308, 0.5f);
                float v1334 = max(0.0f, (log2((mad((((frame[(172u + zero)]).w) * v1239), v1311.w, 1.0f)))));
                float v1338 = mad(v1312, v1309, v1315) + v1319;
                float v1340 = (t2_15.SampleLevel(smp2, float2(v1338, v1327), v1334)).z;
                float v1341 = ((t2_15.SampleLevel(smp2, float2((v1329 - v1319), (v1331 - v1320)), v1334)).z) + v1340;
                float v1345 = v1341 * 0.5f;
                float v1346 = ((frame[(117u + zero)]).w) * v1345;
                v1353 = (v1346 * v1250);
                v1354 = v1345;
                v1355 = v1346;
                v1356 = v1338;
                v1357 = asuint(v1334);
                v1358 = asuint(v1327);
                v1359 = (asuint((v1346 * v1254)));
                v1360 = v1329;
                v1361 = v1315;
                v1362 = v1331;
            }
            else
            {
                v1353 = v1250;
                v1354 = v156;
                v1355 = v146;
                v1356 = v371;
                v1357 = asuint(v1239);
                v1358 = asuint(v1249);
                v1359 = asuint(v1254);
                v1360 = v1247;
                v1361 = v1242;
                v1362 = v1223;
            }
            v1369 = v1353;
            v1370 = v1354;
            v1371 = v1355;
            v1372 = v1356;
            v1373 = v1357;
            v1374 = v1358;
            v1375 = v1359;
            v1376 = v1360;
            v1377 = v1361;
            v1378 = v1362;
            v1379 = asuint(v1241);
            v1380 = asuint(v1220);
            v1381 = asuint(v1226);
            v1382 = asuint(v1214);
        }
        if (v1104)
        {
            v1620 = v1369;
            v1621 = v1375;
        }
        else
        {
            bool v1384 = 0.0f < v1117;
            bool v1385 = 0.0f < v1121;
            bool v1386 = 0.0f < v1113;
            bool v1387 = 0.0f < v1109;
            bool v1388 = v1385 || v1384;
            bool v1389 = v1386 || v1388;
            bool v1390 = v1387 || v1389;
            if (v1390)
            {
                uint v1393 = 4294967294u & v1373;
                uint v1396 = uint((v39 + -1.0f));
                uint v1397 = min(v1396, (2u + v1393));
                uint v1399 = uint((v40 + -1.0f));
                uint v1400 = 4294967294u & v1374;
                uint v1401 = min(v1399, v1400);
                uint v1403 = min(v1399, (2u + v1400));
                uint v1406 = min(v1396, v1393);
                float v1414 = depthRow.z;
                float v1416 = frac((0.5f * v1370));
                bool v1417 = v1416 >= 1.0f;
                float v1418 = v1417 ? asfloat(0x3f7fffffu) : v1416;
                float v1420 = frac((0.5f * v1371));
                bool v1421 = v1420 >= 1.0f;
                float v1422 = v1421 ? asfloat(0x3f7fffffu) : v1420;
                float4 v1424 = float4(rawView(v777).Load<float2>((v773 + 484u)), 0.0f, 0.0f);
                float v1425 = v1424.x;
                float v1428 = 1.0f - v1422;
                float v1429 = 1.0f - v1418;
                float v1431 = exactRcp((mad(v258, ((t2_11.Load(int3(v1397, v1401, 0u))).x), v1414)));
                float v1432 = -v262;
                float v1435 = exactRcp((mad(v258, ((t2_11.Load(int3(v1397, v1403, 0u))).x), v1414)));
                float v1439 = 0.125f * (max(asfloat(0x3727c5acu), v262));
                bool v1440 = (abs(mad(v253, v1435, v1432))) < v1439;
                float v1443 = (v1422 * v1418) * (v1440 ? 1.0f : 0.0f);
                float v1445 = exactRcp((mad(v258, ((t2_11.Load(int3(v1406, v1401, 0u))).x), v1414)));
                bool v1448 = (abs(mad(v253, v1445, v1432))) < v1439;
                float v1450 = (v1428 * v1429) * (v1448 ? 1.0f : 0.0f);
                bool v1452 = (abs(mad(v253, v1431, v1432))) < v1439;
                float v1454 = exactRcp((mad(v258, ((t2_11.Load(int3(v1406, v1403, 0u))).x), v1414)));
                bool v1457 = (abs(mad(v253, v1454, v1432))) < v1439;
                float v1458 = v1457 ? 1.0f : 0.0f;
                float v1459 = v1429 * v1422;
                float v1461 = v1452 ? 1.0f : 0.0f;
                float v1462 = v1428 * v1418;
                float v1463 = v1462 * v1461;
                float v1468 = (saturate((asfloat(0x3c820821u) * (float((63u & v1380)))))) * v1443;
                float v1469 = v1459 * v1458;
                float v1474 = mad((saturate((asfloat(0x3c820821u) * (float((63u & v1379)))))), v1469, v1468);
                float v1484 = mad((saturate((asfloat(0x3c820821u) * (float((63u & v1382)))))), v1450, v1474);
                float v1491 = mad((saturate((asfloat(0x3c820821u) * (float((63u & v1381)))))), v1463, v1484);
                float v1493 = mad(v1376, v1463, (mad(v1102, v1450, (mad(v1377, v1469, (v1378 * v1443))))));
                float v1494 = mad(v1113, v1463, (mad(v1109, v1450, (mad(v1121, v1469, (v1117 * v1443))))));
                bool v1495 = v1491 == 0.0f;
                float v1496 = exactRcp((mad(v1459, v1458, v1443) + mad(v1462, v1461, v1450)));
                float v1497 = v1491 * v1496;
                float v1499 = -v1491;
                bool v1500 = v1499 == 0.0f;
                float v1501 = v1499 * v1496;
                bool v1503 = v1493 == 0.0f;
                float v1504 = v1493 * v1496;
                bool v1506 = v1494 == 0.0f;
                float v1507 = v1494 * v1496;
                float v1511 = saturate((v1495 ? 0.0f : v1497));
                float v1512 = asfloat(0x3e4ccccdu) + v1511;
                float v1514 = exactRcp((v1512 * v1512));
                float v1517 = saturate(((v1500 ? 0.0f : v1501) + 1.0f));
                float v1519 = mad(v1424.y, ((mad(v1514, asfloat(0x3d23d70au), asfloat(0xbcea4a8cu))) - v1517), v1517);
                float v1522 = (v1046 * (saturate((v1503 ? 0.0f : v1504)))) * v1519;
                float v1523 = v1047 * (v1517 * (saturate((v1506 ? 0.0f : v1507))));
                bool v1524 = 0.0f < v1523;
                bool v1525 = 0.0f < v1522;
                bool v1526 = v1524 || v1525;
                if (v1526)
                {
                    bool v1530 = v1061 == 0.0f;
                    float v1534 = (exp2((mad((-v1425), v1511, -0.5f)))) * v1061;
                    float v1535 = v1530 ? 0.0f : v1534;
                    uint v1537 = (shifts & 3u) << 2u;
                    float v1546 = asfloat(0x40b2d2d8u) * (float(((scene.Load((1520u + v1537))) & 63u)));
                    float v1551 = frac((mad(asfloat(0x3d897143u), (v1546 + v1370), (asfloat(0x3bbf4590u) * (v1546 + v1371)))));
                    bool v1552 = v1551 >= 1.0f;
                    float v1555 = frac((asfloat(0x4253ee82u) * (v1552 ? asfloat(0x3f7fffffu) : v1551)));
                    bool v1556 = v1555 >= 1.0f;
                    float v1565 = saturate(((abs(v174) + -0.5f) * 2.0f));
                    float v1566 = v1565 + (saturate(((abs(v193) + -0.5f) * 2.0f)));
                    float v1572 = (v1566 + (saturate(((abs(v194) + -0.5f) * 2.0f)))) * (v1556 ? asfloat(0x3f7fffffu) : v1555);
                    bool v1573 = v1572 < v1565;
                    bool v1574 = v1572 < v1566;
                    bool v1575 = v1573 || v1574;
                    float v1576 = v1575 ? v1535 : v1372;
                    float v1577 = v1573 ? v1372 : v373;
                    float4 v1579 = frame[(118u + zero)];
                    float v1580 = v1579.y;
                    float v1582 = asfloat(0x3cc391d1u) * (scene.Load<float>((1544u + v1537)));
                    float v1587 = asfloat(0x3d99999au) * mad(v1580, v1576, v1582);
                    float4 v1588 = t2_16.SampleLevel(smp2, float2((asfloat(0x3d99999au) * (v1580 * v1577)), v1587), 0.0f);
                    float v1589 = v1588.y;
                    float v1590 = v1588.z;
                    float v1597 = mad(v1580, v1576, v1590);
                    float v1599 = mad(v1580, v1576, 0.5f) - v1590;
                    float v1602 = max(0.0f, (log2((mad((((frame[(172u + zero)]).w) * v1511), v1579.w, 1.0f)))));
                    float4 v1603 = t2_15.SampleLevel(smp2, float2(((mad(v1580, v1577, 0.5f) - v1582) - v1589), v1599), v1602);
                    float v1608 = (t2_15.SampleLevel(smp2, float2((mad(v1580, v1577, v1582) + v1589), v1597), v1602)).z;
                    float v1614 = ((frame[(117u + zero)]).w) * ((v1603.z + v1608) * 0.5f);
                    v1620 = (v1614 * v1523);
                    v1621 = (asuint((v1614 * v1522)));
                }
                else
                {
                    v1620 = v1523;
                    v1621 = asuint(v1522);
                }
            }
            else
            {
                v1620 = 0.0f;
                v1621 = 0u;
            }
        }
        v1624 = v1620;
        v1625 = v1621;
    }
    bool v1637 = 0.0f < v963;
    float v1639 = mad((-v685), v685, 1.0f);
    float v1641 = max(asfloat(0x38d1b717u), abs(v658));
    float v1642 = v1641 * v1641;
    float v1644 = sqrt((mad(v1642, v1639, (v685 * v685))));
    float v1645 = saturate(v688);
    if (v1637)
    {
        uint v1648 = v964 & 12u;
        float4 v1650 = float4(t1_130.Load<float2>((280u + v1648)), 0.0f, 0.0f);
        float v1651 = v1650.x;
        float4 v1654 = t1_130.Load<float4>((264u + v1648));
        float v1656 = v1654.y;
        float v1657 = v1654.z;
        float4 v1660 = float4(t1_130.Load<float3>((1996u + v1648)), 0.0f);
        float v1663 = v1660.z;
        float4 v1665 = float4(t1_130.Load<float3>((236u + v1648)), 0.0f);
        float v1666 = v1665.x;
        float v1667 = v1665.y;
        float v1668 = v1665.z;
        float v1669 = mad(v1663, v370, v1660.y);
        float v1670 = mad(v1663, v372, v1660.x);
        float4 v1673 = t2_14.SampleLevel(smp0, float3(v1670, v1669, 0.0f), 0.0f);
        float4 v1678 = t2_14.SampleLevel(smp0, float3(v1670, v1669, 2.0f), 0.0f);
        float4 v1683 = t2_14.SampleLevel(smp0, float3(v1670, v1669, 1.0f), 0.0f);
        uint v1689 = (shifts >> 4u) & 12u;
        float4 v1691 = float4(t1_131.Load<float3>((272u + v1689)), 0.0f);
        float v1692 = v1691.x;
        float v1693 = v1691.y;
        float v1694 = v1691.z;
        float4 v1696 = float4(t1_131.Load<float3>((300u + v1689)), 0.0f);
        float v1704 = t2_7.Load<float>((84u + ((shifts >> 14u) & 12u)));
        float v1709 = exposure.Load<float>((8u + ((shifts >> 16u) & 12u)));
        float v1710 = -v1694;
        float v1711 = -v1692;
        float v1712 = -v1693;
        float v1715 = mad(v1710, v194, (mad(v1711, v174, (v1712 * v193))));
        uint v1718 = asuint((sqrt(abs(v1715))));
        uint v1719 = v1718 ^ 2147483648u;
        bool v1720 = 0.0f > v1715;
        float v1723 = asfloat(0x3f82fc67u) * v1668;
        float v1727 = 0.25f * (log2((asfloat(0x3903126fu) * v1061)));
        float4 v1729 = t2_18.SampleLevel(smp0, exp2(v1727), 0.0f);
        float v1730 = v1729.x;
        float v1731 = v1729.y;
        float v1732 = v1729.z;
        float v1737 = asfloat(0x3f82fc67u) * v1667;
        float v1738 = mad(v1737, v1683.y, (mad(v1723, v1678.y, (asfloat(0x3f62dfcfu) * v1673.y))));
        float4 v1739 = t2_14.SampleLevel(smp0, float3(v1670, v1669, 3.0f), 0.0f);
        float4 v1744 = t2_14.SampleLevel(smp0, float3(v1670, v1669, 4.0f), 0.0f);
        float4 v1749 = t2_14.SampleLevel(smp0, float3(v1670, v1669, 6.0f), 0.0f);
        float4 v1753 = t2_14.SampleLevel(smp0, float3(v1670, v1669, 5.0f), 0.0f);
        float4 v1762 = t2_27.SampleLevel(smp1, float2((v41 * v157), (v42 * v147)), 0.0f);
        float v1767 = mad((asfloat((v1720 ? v1719 : v1718))), 0.5f, 0.5f);
        float v1769 = (t2_8.SampleLevel(smp0, float2(v1767, 1.0f), 0.0f)).x;
        float v1770 = mad(v1737, v1683.x, (mad(v1723, v1678.x, (asfloat(0x3f62dfcfu) * v1673.x))));
        float v1771 = asfloat(0x3f82fc67u) * v1666;
        float v1773 = mad(v1737, v1683.z, (mad(v1723, v1678.z, (asfloat(0x3f62dfcfu) * v1673.z))));
        float v1774 = asfloat(0x3f5bab79u) * v1667;
        float v1775 = v1666 * v1774;
        float4 v1782 = float4(t1_131.Load<float3>((328u + v1689)), 0.0f);
        float v1786 = v1704 * v1696.z;
        float v1788 = v1654.w * (1.0f - v1053);
        float v1789 = v1668 * v1774;
        float v1794 = v1668 * (asfloat(0x3f5bab79u) * v1666);
        float v1798 = mad(v1775, v1753.y, (mad(v1794, v1739.y, (mad(v1789, v1744.y, mad(v1771, v1683.w, v1738))))));
        float v1799 = mad(v1775, v1753.x, (mad(v1794, v1739.x, (mad(v1789, v1744.x, mad(v1771, v1673.w, v1770))))));
        float v1800 = mad(v1775, v1753.z, (mad(v1794, v1739.z, (mad(v1789, v1744.z, mad(v1771, v1678.w, v1773))))));
        float v1802 = mad(asfloat(0x3f3e3d6fu), (v1668 * v1668), asfloat(0xbe7da73eu));
        float v1806 = asfloat(0x3edbab79u) * ((v1666 * v1666) - (v1667 * v1667));
        float v1814 = exactRcp((max(asfloat(0x3a83126fu), v1053)));
        float v1815 = (v1657 * (max(0.0f, (v1709 * (mad(v1806, v1753.w, mad(v1802, v1749.z, v1800))))))) * v1814;
        float v1816 = v1704 * v1696.y;
        float v1821 = (v1657 * (max(0.0f, (v1709 * (mad(v1806, v1744.w, mad(v1802, v1749.y, v1798))))))) * v1814;
        float v1823 = v1704 * v1696.x;
        float v1828 = (v1657 * (max(0.0f, (v1709 * (mad(v1806, v1739.w, mad(v1802, v1749.x, v1799))))))) * v1814;
        float v1839 = ((mad(v1788, (mad((-v1816), v1731, v1821)), (v1816 * v1731))) * v963) * v1762.y;
        float v1842 = ((mad(v1788, (mad((-v1823), v1730, v1828)), (v1823 * v1730))) * v963) * v1762.x;
        float v1845 = ((mad(v1788, (mad((-v1786), v1732, v1815)), (v1786 * v1732))) * v963) * v1762.z;
        float v1848 = mad((v1654.x - v1656), v1053, v1656);
        float v1851 = mad((v1782.y + -1.0f), v1057, 1.0f);
        float v1852 = v1839 * v1851;
        float v1855 = mad((v1782.x + -1.0f), v1057, 1.0f);
        float v1856 = v1842 * v1855;
        float v1857 = mad(asfloat(0x3e59999au), v1856, (asfloat(0x3f372474u) * v1852));
        float v1859 = mad((v1782.z + -1.0f), v1057, 1.0f);
        float v1860 = v1845 * v1859;
        float v1861 = mad(asfloat(0x3d93a92au), v1860, v1857);
        float v1862 = mad(v1855, (-v1842), v1861);
        float v1864 = mad(v1859, (-v1845), v1861);
        float v1866 = mad(v1851, (-v1839), v1861);
        float v1867 = saturate((mad(v1710, v670, (mad(v1711, v664, (v1712 * v667))))));
        bool v1868 = v1650.y > v1867;
        if (v1868)
        {
            float v1871 = mad(v1693, v1867, v667);
            float v1873 = mad(v1692, v1867, v664);
            float v1875 = mad(v1694, v1867, v670);
            float v1877 = rsqrt((mad(v1875, v1875, (mad(v1873, v1873, (v1871 * v1871))))));
            float v1880 = mad((v1651 * v1871), v1877, (-v1693));
            float v1883 = mad((v1651 * v1873), v1877, (-v1692));
            float v1886 = mad((v1651 * v1875), v1877, (-v1694));
            float v1891 = rsqrt((max((mad(v1886, v1886, (mad(v1883, v1883, (v1880 * v1880))))), asfloat(0x00800000u))));
            v1896 = (v1883 * v1891);
            v1897 = (v1886 * v1891);
            v1898 = (v1880 * v1891);
        }
        else
        {
            v1896 = v664;
            v1897 = v670;
            v1898 = v667;
        }
        float v1899 = v1898 - v641;
        float v1901 = v1896 - v644;
        float v1903 = v1897 - v649;
        float v1906 = rsqrt((max((mad(v1903, v1903, (mad(v1901, v1901, (v1899 * v1899))))), asfloat(0x00800000u))));
        float v1907 = v1906 * v1903;
        float v1908 = 0.0f - v1693;
        float v1909 = v1908 - v641;
        float v1911 = 0.0f - v1692;
        float v1912 = v1911 - v644;
        float v1914 = 0.0f - v1694;
        float v1915 = v1914 - v649;
        float v1918 = rsqrt((max((mad(v1915, v1915, (mad(v1912, v1912, (v1909 * v1909))))), asfloat(0x00800000u))));
        float v1924 = mad(v1914, (v1918 * v1915), (mad(v1911, (v1918 * v1912), (v1908 * (v1918 * v1909)))));
        float v1925 = v1906 * v1899;
        float v1927 = v1906 * v1901;
        float v1934 = mad(v1848, (1.0f - v656), v656);
        float v1936 = max(asfloat(0x3a83126fu), (v1934 * v1934));
        float v1938 = mad((-v1936), v1936, 1.0f);
        float v1939 = v1936 * v1936;
        float v1941 = sqrt(mad(v1642, v1938, v1939));
        bool v1942 = 0.0f < v1848;
        float v1944 = 1.0f - v1641;
        float v1945 = v1944 * v1944;
        float v1947 = (v1945 * v1945) * v1944;
        float v1949 = 1.0f - saturate(v1715);
        float v1950 = v1949 * v1949;
        float v1951 = v1950 * v1950;
        float v1953 = saturate(v1924);
        float v1955 = mad(v1953, v1953, (v1953 * v1953));
        float v1956 = v1942 ? v1936 : v685;
        float v1958 = v1951 * v1949;
        float v1962 = (mad((v1958 * v1947), mad(v1955, v1956, -1.0f), mad(v1951, v1949, v1947))) * (v1955 * v1956);
        float v1963 = mad(v1956, 0.5f, -1.0f);
        float v1966 = mad(mad(v1963, v1958, 1.0f), mad(v1963, v1947, 1.0f), v1962);
        float v1969 = saturate((mad(v194, v1907, (mad(v174, v1927, (v193 * v1925))))));
        float v1972 = v1956 * v1969;
        float v1974 = saturate((mad(v1897, v1907, (mad(v1896, v1927, (v1898 * v1925))))));
        float v1975 = 1.0f - v1974;
        float v1976 = v1975 * v1975;
        float v1978 = (v1976 * v1976) * v1975;
        float v1982 = saturate((mad(v194, v1897, (mad(v174, v1896, (v193 * v1898))))));
        float v1985 = v685 * v685;
        float v1986 = v1942 ? v1939 : v1985;
        float v1989 = v1986 * (asfloat(0x3a83126fu) + v1974);
        float v1991 = (v1942 ? v1941 : v1644) * v1982;
        float v1994 = mad(v1978, (v1645 - v721), v721);
        bool v1998 = v1989 == 0.0f;
        float v1999 = exactRcp((mad((0.25f * v1651), mad(3.0f, v1956, v1651), v1989)));
        float v2000 = v1989 * v1999;
        float v2003 = exactRcp((mad(v1972, v1972, (mad((-v1969), v1969, 1.0f)))));
        float v2004 = v1956 * v2003;
        float v2007 = exactRcp((mad((sqrt((mad((v1982 * v1982), (v1942 ? v1938 : v1639), v1986)))), v1641, v1991)));
        float v2008 = v2007 * 0.5f;
        float v2010 = (((v2004 * v2004) * (asfloat(0x3ea2f983u) * v1982)) * v2008) * (v1998 ? 0.0f : v2000);
        float v2013 = mad((mad(v1982, asfloat(0x4090924fu), asfloat(0xc15b4140u))), v1982, asfloat(0x417e370du));
        float v2015 = mad((mad(v2013, v1982, asfloat(0xc111d1a2u))), v1982, asfloat(0x404615a0u));
        float v2019 = mad((mad(v1956, asfloat(0x3f3bc212u), asfloat(0xc02784cbu))), v1956, asfloat(0x403168f1u));
        float v2020 = mad(v2019, v1956, asfloat(0xbe4fa051u));
        float v2022 = exactRcp((mad((((asfloat(0xbfbacd9fu) * v1982) * v2015) * v1956), v2020, 1.0f)));
        float v2023 = -1.0f + v2022;
        float v2029 = mad(v1978, (v1645 - v720), v720);
        float v2034 = mad(v1978, (v1645 - v719), v719);
        float v2042 = asfloat(0x3ea2f983u) * ((mad(asfloat(0xbeaced5au), v1956, 1.0f)) * v1966);
        v2057 = (mad(v1864, v763, v1860) * ((v2034 * v2010) * mad(v2023, v719, 1.0f)));
        v2058 = (mad(v1866, v763, v1852) * ((v2029 * v2010) * mad(v2023, v720, 1.0f)));
        v2059 = (mad(v1862, v763, v1856) * ((v1994 * v2010) * mad(v2023, v721, 1.0f)));
        v2060 = ((v1769 * v1860) * ((1.0f - v2034) * v2042));
        v2061 = ((v1769 * v1856) * ((1.0f - v1994) * v2042));
        v2062 = ((v1769 * v1852) * ((1.0f - v2029) * v2042));
    }
    else
    {
        v2057 = 0.0f;
        v2058 = 0.0f;
        v2059 = 0.0f;
        v2060 = 0.0f;
        v2061 = 0.0f;
        v2062 = 0.0f;
    }
    float v2063 = asfloat(v1625);
    bool v2064 = 0.0f < v2063;
    if (v2064)
    {
        uint v2068 = (shifts >> 4u) & 12u;
        float4 v2070 = float4(t1_131.Load<float3>((300u + v2068)), 0.0f);
        float v2078 = t2_7.Load<float>((84u + ((shifts >> 14u) & 12u)));
        float v2081 = 0.25f * (log2((asfloat(0x3903126fu) * v1061)));
        float4 v2083 = t2_18.SampleLevel(smp0, exp2(v2081), 0.0f);
        float4 v2088 = float4(t1_131.Load<float3>((272u + v2068)), 0.0f);
        float v2091 = v2088.z;
        float v2094 = v2091 - (v2091 + v2091);
        float v2101 = saturate((mad((-v2094), v194, (mad((-v2088.x), v174, ((-v2088.y) * v193))))));
        float v2103 = (asfloat(0x3ea2f983u) * v2063) * v2101;
        float v2105 = 1.0f - abs(v2094);
        float v2106 = v2105 * v2105;
        float v2110 = (mad((asfloat(0x3f7ae148u) * v2105), (v2106 * v2106), asfloat(0x3ca3d70au))) * v2103;
        v2120 = (mad(((v2078 * v2070.z) * v2083.z), v2110, v2060));
        v2121 = (mad(((v2078 * v2070.x) * v2083.x), v2110, v2061));
        v2122 = (mad(((v2078 * v2070.y) * v2083.y), v2110, v2062));
    }
    else
    {
        v2120 = v2060;
        v2121 = v2061;
        v2122 = v2062;
    }
    // All render target coordinates fit in 16 bits. The cell uses
    // floor((pixel + 0.5) / 8), including exact tile boundaries.
    uint v2127 = pixelX >> 3u;
    uint v2128 = pixelY >> 3u;
    uint lightBias = (shifts >> 28u) & 12u;
    uint v2130 = (lightGrid.Load(int4(v2127, v2128, 0u, 0u))).x;
    bool v2131 = 0xffffffffu != v2130;
    if (v2131)
    {
        uint v2136 = WaveActiveMin((65535u & v2130));
        uint v2137 = WaveActiveMax((v2130 >> 16u));
        bool v2138 = v2136 > v2137;
        if (v2138)
        {
            v4517 = v2057;
            v4518 = v2058;
            v4519 = v2059;
            v4520 = 0.0f;
            v4521 = v2120;
            v4522 = 0.0f;
            v4523 = v2121;
            v4524 = 0.0f;
            v4525 = v2122;
        }
        else
        {
            v2141 = 0u;
            v2142 = v2057;
            v2143 = v2058;
            v2144 = v2059;
            v2145 = 0.0f;
            v2146 = v2120;
            v2147 = 0.0f;
            v2148 = v2121;
            v2149 = 0.0f;
            v2150 = v2122;
            v2151 = v2136;
            [loop] while (true)
            {
                uint v2152 = v2151 + 1u;
                uint v2154 = (lightGrid.Load(int4(v2127, v2128, v2152, 0u))).x;
                uint v2155 = WaveActiveBitOr(v2154);
                bool v2156 = v2155 == 0u;
                if (v2156)
                {
                    v4500 = v2142;
                    v4501 = v2143;
                    v4502 = v2144;
                    v4503 = v2145;
                    v4504 = v2146;
                    v4505 = v2147;
                    v4506 = v2148;
                    v4507 = v2149;
                    v4508 = v2150;
                }
                else
                {
                    v2159 = 0u;
                    v2160 = v2142;
                    v2161 = v2143;
                    v2162 = v2144;
                    v2163 = v2145;
                    v2164 = v2146;
                    v2165 = v2147;
                    v2166 = v2148;
                    v2167 = v2149;
                    v2168 = v2150;
                    v2169 = v2155;
                    [loop] while (true)
                    {
                        uint v2170 = firstbitlow(v2169);
                        uint v2172 = 1u << (v2170 & 31u);
                        bool v2174 = 0u != (v2172 & v2154);
                        if (v2174)
                        {
                            uint v2178 = v2170 + (v2151 << 5u);
                            // Both ends of the grid range are 16-bit words.
                            // Even the last bit's 512-byte record plus the
                            // 8-bit plane index is below the raw address cap.
                            uint lightBase = (v2178 << 9u) + lightBias;
                            uint4 v2186 = lights.Load4(lightBase + 64u);
                            uint v2187 = v2186.x;
                            uint v2188 = v2186.y;
                            uint v2189 = v2186.z;
                            uint v2190 = v2186.w;
                            float v2193 = asfloat(0x3b808081u) * (float((v2190 >> 24u)));
                            bool v2194 = 0.0f >= v2193;
                            if (v2194)
                            {
                                v2210 = v685;
                                v2211 = v1644;
                                v2212 = v683;
                                v2213 = v656;
                            }
                            else
                            {
                                float v2197 = mad(v2193, (1.0f - v656), v656);
                                float v2199 = max(asfloat(0x3a83126fu), (v2197 * v2197));
                                v2210 = v2199;
                                v2211 = (sqrt((mad(v1642, (mad((-v2199), v2199, 1.0f)), (v2199 * v2199)))));
                                v2212 = (saturate((asfloat(0x3f8b2164u) * (asfloat(0xbda3d70au) + v2197))));
                                v2213 = v2197;
                            }
                            float4 lightPos = lights.Load<float4>(lightBase);
                            uint4 lightParams = lights.Load4(lightBase + 16u);
                            uint v2225 = lightParams.y;
                            uint lightFlags = lightParams.z;
                            uint4 v2230 = lights.Load4(lightBase + 32u);
                            uint v2231 = v2230.x;
                            uint v2233 = v2230.z;
                            uint v2234 = v2230.w;
                            float v2235 = f16tof32(v2225);
                            float v2238 = f16tof32((v2225 >> 16u));
                            float v2240 = f16tof32(lightFlags);
                            float v2243 = rsqrt((max((mad(v2240, v2240, (mad(v2238, v2238, (v2235 * v2235))))), asfloat(0x00800000u))));
                            float v2244 = v2240 * v2243;
                            float v2245 = f16tof32(v2231);
                            float v2248 = f16tof32((v2231 >> 16u));
                            float v2250 = f16tof32(v2230.y);
                            float v2253 = rsqrt((max((mad(v2250, v2250, (mad(v2248, v2248, (v2245 * v2245))))), asfloat(0x00800000u))));
                            float v2254 = v2245 * v2253;
                            float v2255 = v2248 * v2253;
                            float v2257 = v2250 * v2253;
                            float v2258 = v2238 * v2243;
                            float v2260 = (v2257 * v2258) - (v2255 * v2244);
                            float v2261 = v2235 * v2243;
                            float v2264 = (v2254 * v2244) - (v2257 * v2261);
                            float v2267 = (v2255 * v2261) - (v2254 * v2258);
                            bool v2269 = 1u == (3u & v62);
                            bool v2271 = (131072u & lightFlags) == 0u;
                            bool v2273 = (v2271 || v2269) == false;
                            float v2274 = lightPos.x - v372;
                            float v2275 = lightPos.y - v370;
                            float v2277 = mad(v2274, v2274, (v2275 * v2275));
                            float v2278 = lightPos.z - v263;
                            if (v2273)
                            {
                                v2389 = 0.0f;
                            }
                            else
                            {
                                bool v2285 = v2271 ? v2269 : true;
                                bool v2287 = 1u == (((lightFlags) >> 26u) & 0x1u);
                                bool v2288 = v2287 && v2285;
                                if (v2288)
                                {
                                    v2389 = 0.0f;
                                }
                                else
                                {
                                    bool v2290 = v2269 ? false : v196;
                                    bool v2291 = v2271 && v2290;
                                    bool v2292 = v2287 ? v2291 : v196;
                                    if (v2292)
                                    {
                                        v2311 = 1.0f;
                                    }
                                    else
                                    {
                                        uint v2296 = lightFlags;
                                        bool v2298 = 1u == ((v2296 >> 23u) & 0x1u);
                                        bool v2299 = v2269 == false;
                                        bool v2300 = v2271 && v2299;
                                        bool v2301 = v2287 ? v2300 : true;
                                        bool v2302 = v2298 && v2301;
                                        bool v2304 = 1u == ((v2296 >> 22u) & 0x1u);
                                        bool v2305 = v2304 && v2301;
                                        float v2306 = v2305 ? v240 : 1.0f;
                                        float v2307 = 1.0f - v240;
                                        v2311 = (v2302 ? v2307 : v2306);
                                    }
                                    uint v2314 = lightFlags;
                                    bool v2315 = v2269 == false;
                                    bool v2316 = v2271 && v2315;
                                    bool v2317 = v2287 ? v2316 : true;
                                    bool v2319 = 1u == ((v2314 >> 20u) & 0x1u);
                                    bool v2320 = v2319 && v2317;
                                    float v2321 = v2311 * v1057;
                                    float v2322 = v2320 ? v2321 : v2311;
                                    bool v2324 = 1u == ((v2314 >> 21u) & 0x1u);
                                    bool v2325 = v2324 && v2317;
                                    float v2327 = v2322 * (1.0f - v1057);
                                    float v2328 = v2325 ? v2327 : v2322;
                                    bool v2330 = (16777216u & v2314) == 0u;
                                    bool v2331 = v2330 && v2317;
                                    if (v2331)
                                    {
                                        v2389 = v2328;
                                    }
                                    else
                                    {
                                        uint v2337 = lights.Load(lightBase + 60u);
                                        bool v2338 = v2337 < 16777216u;
                                        if (v2338)
                                        {
                                            v2375 = 1.0f;
                                        }
                                        else
                                        {
                                            uint v2340 = v2337 >> 24u;
                                            v2342 = 0u;
                                            v2343 = 0u;
                                            v2344 = 1.0f;
                                            [loop] while (true)
                                            {
                                                uint v2351 = lightBase + 160u + (v2343 << 5u);
                                                float4 v2352 = lights.Load<float4>(v2351);
                                                float v2364 = saturate(((mad((-v2278), v2352.z, (mad((-v2274), v2352.x, ((-v2275) * v2352.y))))) + v2352.w));
                                                v2366 = (v2364 * v2364) * v2344;
                                                uint v2367 = v2342 + 1u;
                                                bool v2368 = v2367 >= 128u;
                                                uint v2369 = v2343 + 1u;
                                                bool v2370 = v2369 >= v2340;
                                                bool v2371 = v2370 || v2368;
                                                if (v2371)
                                                {
                                                    break;
                                                }
                                                else
                                                {
                                                    v2342 = v2367;
                                                    v2343 = v2369;
                                                    v2344 = v2366;
                                                    continue;
                                                }
                                            }
                                            v2375 = v2366;
                                        }
                                        bool v2380 = 1u == (((lightFlags) >> 27u) & 0x1u);
                                        bool v2381 = v2380 && v2317;
                                        float v2382 = 1.0f - v2375;
                                        v2389 = ((v2381 ? v2382 : v2375) * v2328);
                                    }
                                }
                            }
                            bool v2390 = 0.0f < v2389;
                            bool v2391 = 0.0f > v2389;
                            bool v2392 = v2390 || v2391;
                            if (v2392)
                            {
                                float4 v2398 = lights.Load<float4>(lightBase + 80u);
                                float v2399 = v2398.x;
                                float v2401 = v2398.z;
                                float v2402 = v2398.w;
                                uint v2403 = asuint(v2398.y);
                                uint v2404 = v2403 & 511u;
                                bool v2405 = v2404 == 511u;
                                if (v2405)
                                {
                                    v2594 = 1.0f;
                                }
                                else
                                {
                                    v2594 = readShadow(v2404, uint2(pixelX, pixelY), shifts, rawView(v777), v773);
                                }
                                float4 v2598 = float4(lights.Load<float2>(lightBase + 96u), 0.0f, 0.0f);
                                float v2600 = v2598.y;
                                float v2606 = mad((asfloat(0x3b808081u) * (-1.0f + v2594)), (float((asuint(v2598.x) >> 24u))), 1.0f);
                                float v2607 = v2606 * v2389;
                                bool v2609 = abs(v2607) > 0.0f;
                                if (v2609)
                                {
                                    float4 v2615 = lights.Load<float4>(lightBase + 48u);
                                    float v2616 = v2615.x;
                                    float v2617 = v2615.y;
                                    float v2618 = v2615.z;
                                    float v2619 = v2615.w;
                                    uint v2623 = lightParams.x;
                                    uint4 v2627 = uint4(lights.Load3(lightBase + 112u), 0u);
                                    uint v2628 = v2627.x;
                                    uint v2629 = v2627.y;
                                    uint v2630 = v2627.z;
                                    uint v2631 = lightFlags >> 30u;
                                    bool v2632 = 1u != v2631;
                                    float v2633 = f16tof32(v2234);
                                    if (v2632)
                                    {
                                        v2650 = v2212;
                                    }
                                    else
                                    {
                                        uint v2639 = scene.Load((2044u + ((shifts & 3u) << 2u)));
                                        float v2644 = sqrt(v2212);
                                        float v2645 = v2212 - v2644;
                                        float v2647 = mad((saturate((mad(v2633, (f16tof32((v2639 >> 16u))), f16tof32(v2639))))), v2645, v2644);
                                        v2650 = v2647;
                                    }
                                    uint v2656 = v2190 & 16777215u;
                                    uint v2657 = min(v2656, 606782u);
                                    uint v2660 = asuint(v2616);
                                    uint v2661 = v2660 & 16777215u;
                                    uint v2662 = min(v2661, 606782u);
                                    float v2665 = f16tof32((asuint(lightPos.w)));
                                    float v2666 = mad(v2278, v2278, v2277);
                                    float v2668 = rsqrt((max(v2666, asfloat(0x00800000u))));
                                    float v2669 = v2668 * v2275;
                                    float v2671 = v2668 * v2274;
                                    float v2673 = v2668 * v2278;
                                    float v2674 = mad(v194, v2673, (mad(v174, v2671, (v193 * v2669))));
                                    float v2676 = f16tof32(asuint(v2619));
                                    float v2678 = float(((v2623 >> 18u) & 0xfu));
                                    float v2679 = v2678 * v2650;
                                    bool v2680 = 1u == v2631;
                                    float v2682 = f16tof32((v2630 >> 16u));
                                    float v2683 = f16tof32(v2629);
                                    float v2684 = f16tof32(v2630);
                                    float v2686 = f16tof32((v2629 >> 16u));
                                    bool v2687 = v2656 != 0u;
                                    bool v2688 = v2661 != 0u;
                                    float v2691 = mad(v2244, v2278, (mad(v2261, v2274, (v2258 * v2275))));
                                    uint v2692 = asuint(v2399);
                                    float v2693 = f16tof32(v2692);
                                    if (v2680)
                                    {
                                        float4 v3886 = lightPos;
                                        uint v3894 = lightParams.w;
                                        float v3896 = mad(v2244, v2691, (-v2278));
                                        uint v3899 = asuint((sqrt(abs(v2674))));
                                        uint v3900 = v3899 ^ 2147483648u;
                                        bool v3901 = 0.0f > v2674;
                                        float v3904 = mad(v2258, v2691, (-v2275));
                                        float v3907 = mad(v2261, v2691, (-v2274));
                                        float v3909 = v2258 * v2669;
                                        uint v3914 = (shifts >> 26u) & 12u;
                                        float v3924 = v2633 * v2633;
                                        bool v3925 = v3924 == 0.0f;
                                        float v3928 = asfloat(0x3b808081u) * (float((v2187 >> 24u)));
                                        float v3929 = mad(v2258, v3928, v3886.y);
                                        float v3930 = v3929 - v370;
                                        float v3932 = mad(v2261, v3928, v3886.x);
                                        float v3933 = v3932 - v372;
                                        float v3935 = mad(v2244, v3928, v3886.z);
                                        float v3936 = v3935 - v263;
                                        float v3937 = mad(v3936, v3936, (mad(v3933, v3933, (v3930 * v3930))));
                                        float v3939 = exactRcp((v3924 + v3937));
                                        float v3940 = v3924 * v3939;
                                        float v3941 = v3925 ? 0.0f : v3940;
                                        float v3945 = sqrt((saturate((mad(rsqrt(v3941), asfloat(0x3c257eb5u), asfloat(0xbc257eb5u))))));
                                        float v3947 = mad((asfloat((v3901 ? v3900 : v3899))), 0.5f, 0.5f);
                                        float v3949 = (t2_8.SampleLevel(smp0, float2(v3947, v3945), 0.0f)).x;
                                        float v3952 = mad(v2244, v3936, (mad(v2261, v3933, (v2258 * v3930))));
                                        bool v3953 = v3952 == 0.0f;
                                        float v3958 = asfloat(0x3a83126fu) + (saturate((mad(v670, v2244, (mad(v2261, v664, (v2258 * v667)))))));
                                        float v3959 = -v3958;
                                        float v3960 = mad(v2258, v3959, v667);
                                        float v3962 = mad(v2261, v3959, v664);
                                        float v3964 = mad(v2244, v3959, v670);
                                        float v3966 = exactRcp((mad(v2244, v3964, (mad(v2261, v3962, (v2258 * v3960))))));
                                        float v3967 = v3952 * v3966;
                                        float v3968 = v3953 ? 0.0f : v3967;
                                        float v3969 = -v2691;
                                        float v3970 = v3969 - v3928;
                                        float v3972 = mad(v3960, v3968, (v370 - v3929));
                                        float v3974 = mad(v3962, v3968, (v372 - v3932));
                                        float v3976 = mad(v3964, v3968, (v263 - v3935));
                                        uint v3977 = asuint(v2402);
                                        float v3984 = v2665 * v2666;
                                        float v3987 = f16tof32(v3894);
                                        float v3989 = f16tof32((v3894 >> 16u));
                                        float v3991 = mad((saturate((mad((-v2244), v2673, (mad(v2261, (-v2671), (-v3909))))))), v3987, v3989);
                                        bool v3992 = v3969 <= (t2_1.Load<float>(((min((v2178 << 3u), (0x7fffffc0u - v3914))) + v3914)));
                                        float v3995 = saturate(((max(0.0f, (v3969 - (f16tof32((v3977 >> 16u)))))) * f16tof32(v3977)));
                                        float v3998 = f16tof32((v2188 >> 16u));
                                        float v4002 = saturate((mad((-v3984), v3984, 1.0f)));
                                        float v4008 = sqrt((mad(v3896, v3896, (mad(v3907, v3907, (v3904 * v3904))))));
                                        float v4009 = (mad(((f16tof32(v2188) - v3998) * (v3995 * v3995)), mad(v3995, -2.0f, 3.0f), v3998)) * v4008;
                                        bool v4010 = v2633 == 0.0f;
                                        float v4015 = v2633 * (rsqrt((mad(v3976, v3976, (mad(v3974, v3974, (v3972 * v3972)))))));
                                        float v4017 = saturate(mad(v2676, v2666, v2618));
                                        float v4019 = saturate(v3991);
                                        float v4020 = v4019 * v4019;
                                        float v4022 = -v4019;
                                        float v4026 = mad((v4020 * v4020), (mad(v4022, v4019, mad(v4022, v4019, 3.0f))), mad(v4019, v4022, v4019));
                                        float v4029 = saturate(v4009);
                                        float v4033 = mad((-(v4029 * v4029)), mad(v4029, -2.0f, 3.0f), 1.0f);
                                        float v4034 = (((((v4002 * v4002) * ((v3992 ? 1.0f : 0.0f) * v2607)) * v4017) * v4019) * v4026) * v4033;
                                        float v4036 = saturate((v4010 ? 0.0f : v4015));
                                        float v4037 = mad(v4036, v3976, v3936);
                                        bool v4038 = v4037 == 0.0f;
                                        float v4039 = mad(v4036, v3972, v3930);
                                        float v4041 = mad(v4036, v3974, v3933);
                                        float v4045 = rsqrt((asfloat(0x358637bdu) + (mad(v4037, v4037, (mad(v4041, v4041, (v4039 * v4039)))))));
                                        float v4046 = v4037 * v4045;
                                        float v4047 = v4038 ? 0.0f : v4046;
                                        bool v4048 = v4039 == 0.0f;
                                        float v4049 = v4039 * v4045;
                                        float v4050 = v4048 ? 0.0f : v4049;
                                        bool v4051 = v4041 == 0.0f;
                                        float v4052 = v4041 * v4045;
                                        float v4053 = v4051 ? 0.0f : v4052;
                                        float v4054 = v4045 * v4045;
                                        float v4055 = v4054 * v4034;
                                        float v4056 = (v2401 * v3941) * v4034;
                                        if (v2688)
                                        {
                                            float v4066 = f16tof32(v2233);
                                            float v4068 = v4066 * (mad(v2257, v2673, (mad(v2254, v2671, (v2255 * v2669)))));
                                            float v4072 = v4066 * (mad(v2267, v2673, (mad(v2260, v2671, (v2264 * v2669)))));
                                            bool v4073 = v4072 == 0.0f;
                                            float v4074 = exactRcp(((f16tof32((v2233 >> 16u))) * (mad(v2244, v2673, mad(v2261, v2671, v3909)))));
                                            float v4075 = v4072 * v4074;
                                            bool v4077 = v4068 == 0.0f;
                                            float v4078 = v4068 * v4074;
                                            float v4082 = mad((0.5f * f16tof32(v2628)), (v4073 ? 0.0f : v4075), 0.5f);
                                            float v4086 = mad((mad(-0.5f, (f16tof32((v2628 >> 16u))), -0.0f)), (v4077 ? 0.0f : v4078), 0.5f);
                                            float4 v4087 = texView(v2662).SampleLevel(smp3, float2(v4082, v4086), 0.0f);
                                            v4092 = v4087.x;
                                            v4093 = v4087.y;
                                            v4094 = v4087.z;
                                        }
                                        else
                                        {
                                            v4092 = 1.0f;
                                            v4093 = 1.0f;
                                            v4094 = 1.0f;
                                        }
                                        float v4096 = rsqrt((max(v3937, asfloat(0x00800000u))));
                                        float v4097 = v3930 * v4096;
                                        float v4098 = v3936 * v4096;
                                        float v4099 = v3933 * v4096;
                                        float v4100 = v4056 * v3949;
                                        if (v2687)
                                        {
                                            float v4105 = -v3933;
                                            float v4108 = -v3936;
                                            float v4115 = exactRcp((1.0f + v3970));
                                            float v4116 = mad((-(v2686 * (mad(v4108, v2257, (mad(v4105, v2254, (-(v2255 * v3930)))))))), v4115, v2682);
                                            float v4122 = mad((v2683 * (mad(v4108, v2267, (mad(v4105, v2260, (-(v2264 * v3930))))))), v4115, v2684);
                                            float4 v4123 = texView(v2657).SampleLevel(smp1, float2(v4122, v4116), (v2678 * (saturate((v3970 * v2693)))));
                                            float v4133 = mad((mad(v2267, v3976, (mad(v2260, v3974, (v2264 * v3972))))), v2683, v2684);
                                            float v4135 = mad((-(mad(v2257, v3976, (mad(v2254, v3974, (v2255 * v3972)))))), v2686, v2682);
                                            float4 v4136 = texView(v2657).SampleLevel(smp1, float2(v4133, v4135), v2679);
                                            v4141 = v2666;
                                            v4142 = v4099;
                                            v4143 = v4098;
                                            v4144 = v4097;
                                            v4145 = v4055;
                                            v4146 = v4100;
                                            v4147 = v4045;
                                            v4148 = v4047;
                                            v4149 = v4053;
                                            v4150 = v4050;
                                            v4151 = v4056;
                                            v4152 = v4092;
                                            v4153 = v4093;
                                            v4154 = v4094;
                                            v4155 = v4136.x;
                                            v4156 = v4136.y;
                                            v4157 = v4136.z;
                                            v4158 = v4123.x;
                                            v4159 = v4123.y;
                                            v4160 = v4123.z;
                                        }
                                        else
                                        {
                                            v4141 = v2666;
                                            v4142 = v4099;
                                            v4143 = v4098;
                                            v4144 = v4097;
                                            v4145 = v4055;
                                            v4146 = v4100;
                                            v4147 = v4045;
                                            v4148 = v4047;
                                            v4149 = v4053;
                                            v4150 = v4050;
                                            v4151 = v4056;
                                            v4152 = v4092;
                                            v4153 = v4093;
                                            v4154 = v4094;
                                            v4155 = 1.0f;
                                            v4156 = 1.0f;
                                            v4157 = 1.0f;
                                            v4158 = 1.0f;
                                            v4159 = 1.0f;
                                            v4160 = 1.0f;
                                        }
                                    }
                                    else
                                    {
                                        bool v2695 = 0u != v2631;
                                        if (v2695)
                                        {
                                            float v2993 = f16tof32((v2234 >> 16u));
                                            bool v2994 = 2u != v2631;
                                            if (v2994)
                                            {
                                                bool v3407 = -0.0f > v2691;
                                                if (v3407)
                                                {
                                                    float4 v3414 = lightPos;
                                                    uint v3422 = lightParams.w;
                                                    float v3426 = -v2278;
                                                    float v3429 = -v2274;
                                                    float v3431 = mad(v3426, v2257, (mad(v3429, v2254, (-(v2255 * v2275)))));
                                                    float v3432 = -v3431;
                                                    bool v3434 = 0.0f <= v3431;
                                                    float v3435 = 0.0f - v2633;
                                                    float v3437 = -(v3434 ? v2633 : v3435);
                                                    float v3441 = mad(v3426, v2267, (mad(v3429, v2260, (-(v2264 * v2275)))));
                                                    float v3442 = -v3441;
                                                    float v3444 = mad(v3437, v2257, mad(v3442, v2267, v3426));
                                                    bool v3445 = 0.0f <= v3441;
                                                    float v3446 = 0.0f - v2993;
                                                    float v3448 = -(v3445 ? v2993 : v3446);
                                                    float v3449 = mad(v3448, v2267, mad(v3432, v2257, v3426));
                                                    float v3450 = v2665 * v2666;
                                                    float v3453 = -v2275;
                                                    float v3455 = mad(v3437, v2255, mad(v3442, v2264, v3453));
                                                    float v3458 = mad(v3437, v2254, mad(v3442, v2260, v3429));
                                                    float v3462 = rsqrt((max((mad(v3444, v3444, (mad(v3458, v3458, (v3455 * v3455))))), asfloat(0x00800000u))));
                                                    float v3465 = mad(v3448, v2264, mad(v3432, v2255, v3453));
                                                    float v3468 = mad(v3448, v2260, mad(v3432, v2254, v3429));
                                                    float v3472 = rsqrt((max((mad(v3449, v3449, (mad(v3468, v3468, (v3465 * v3465))))), asfloat(0x00800000u))));
                                                    float v3478 = mad(v2257, (v3462 * v3444), (mad(v2254, (v3462 * v3458), (v2255 * (v3462 * v3455)))));
                                                    float v3483 = mad(v2267, (v3472 * v3449), (mad(v2260, (v3472 * v3468), (v2264 * (v3472 * v3465)))));
                                                    uint v3484 = asuint(v3478);
                                                    uint v3485 = v3484 ^ 2147483648u;
                                                    uint v3487 = asuint(v3483);
                                                    uint v3488 = v3487 ^ 2147483648u;
                                                    float v3492 = f16tof32((v3422 >> 16u));
                                                    float v3493 = f16tof32(v3422);
                                                    float v3497 = f16tof32((v2233 >> 16u));
                                                    float v3498 = f16tof32(v2233);
                                                    float v3500 = saturate((mad((asfloat((v3434 ? v3485 : v3484))), v3493, v3492)));
                                                    float v3505 = saturate((mad((asfloat((v3445 ? v3488 : v3487))), v3498, v3497)));
                                                    float v3506 = ((saturate((mad((-v3450), v3450, 1.0f)))) * v3500) * v3505;
                                                    float v3507 = mad(v3505, -2.0f, 3.0f);
                                                    float v3509 = v3506 * v3506;
                                                    float v3510 = ((((saturate(mad(v2676, v2666, v2618))) * v2607) * mad(-2.0f, v3500, 3.0f)) * v3507) * v3509;
                                                    float v3511 = v2254 * v2633;
                                                    float v3513 = v2260 * v2993;
                                                    float v3514 = v3513 + (v3511 + v2274);
                                                    float v3515 = v2255 * v2633;
                                                    float v3517 = v2264 * v2993;
                                                    float v3518 = v3517 + (v3515 + v2275);
                                                    float v3519 = v2257 * v2633;
                                                    float v3521 = v2267 * v2993;
                                                    float v3522 = v3521 + (v3519 + v2278);
                                                    float v3527 = rsqrt((max((mad(v3522, v3522, (mad(v3514, v3514, (v3518 * v3518))))), asfloat(0x00800000u))));
                                                    float v3528 = v3527 * v3518;
                                                    float v3529 = v3511 - v3513;
                                                    float v3530 = v3529 + v2274;
                                                    float v3531 = v3515 - v3517;
                                                    float v3532 = v3531 + v2275;
                                                    float v3535 = v3519 - v3521;
                                                    float v3536 = v3535 + v2278;
                                                    float v3539 = rsqrt((max((mad(v3536, v3536, (mad(v3530, v3530, (v3532 * v3532))))), asfloat(0x00800000u))));
                                                    float v3540 = v3539 * v3530;
                                                    float v3541 = v2274 - v3529;
                                                    float v3542 = v2275 - v3531;
                                                    float v3545 = v2278 - v3535;
                                                    float v3548 = rsqrt((max((mad(v3545, v3545, (mad(v3541, v3541, (v3542 * v3542))))), asfloat(0x00800000u))));
                                                    float v3549 = v3548 * v3545;
                                                    float v3551 = v3527 * v3514;
                                                    float v3553 = v3527 * v3522;
                                                    float v3556 = (v2275 - v3515) - v3517;
                                                    float v3559 = (v2274 - v3511) - v3513;
                                                    float v3562 = (v2278 - v3519) - v3521;
                                                    float v3565 = rsqrt((max((mad(v3562, v3562, (mad(v3559, v3559, (v3556 * v3556))))), asfloat(0x00800000u))));
                                                    float v3566 = v3565 * v3556;
                                                    float v3567 = v3548 * v3542;
                                                    float v3569 = v3548 * v3541;
                                                    bool v3572 = v2691 == 0.0f;
                                                    float v3577 = asfloat(0x3a83126fu) + (saturate((mad(v670, v2244, (mad(v2261, v664, (v2258 * v667)))))));
                                                    float v3578 = -v3577;
                                                    float v3579 = mad(v2258, v3578, v667);
                                                    float v3581 = mad(v2261, v3578, v664);
                                                    float v3583 = mad(v2244, v3578, v670);
                                                    float v3585 = exactRcp((mad(v2244, v3583, (mad(v2261, v3581, (v2258 * v3579))))));
                                                    float v3586 = v2691 * v3585;
                                                    float v3587 = v3572 ? 0.0f : v3586;
                                                    float v3589 = mad(v3579, v3587, (v370 - v3414.y));
                                                    float v3591 = mad(v3581, v3587, (v372 - v3414.x));
                                                    float v3593 = mad(v3583, v3587, (v263 - v3414.z));
                                                    float v3596 = mad(v2267, v3593, (mad(v2260, v3591, (v2264 * v3589))));
                                                    float v3599 = mad(v2257, v3593, (mad(v2254, v3591, (v2255 * v3589))));
                                                    float v3603 = max(min(v3599, v3435), (min(max(v3599, v3435), v2633)));
                                                    float v3607 = max(min(v3596, v3446), (min(max(v3596, v3446), v2993)));
                                                    float v3611 = mad(v2264, v3607, mad(v2255, v3603, v2275));
                                                    float v3612 = mad(v2260, v3607, mad(v2254, v3603, v2274));
                                                    float v3613 = mad(v2267, v3607, mad(v2257, v3603, v2278));
                                                    bool v3614 = v3611 == 0.0f;
                                                    float v3619 = rsqrt((asfloat(0x358637bdu) + (mad(v3613, v3613, (mad(v3612, v3612, (v3611 * v3611)))))));
                                                    float v3620 = v3611 * v3619;
                                                    float v3621 = v3614 ? 0.0f : v3620;
                                                    bool v3622 = v3612 == 0.0f;
                                                    float v3623 = v3612 * v3619;
                                                    float v3624 = v3622 ? 0.0f : v3623;
                                                    bool v3625 = v3613 == 0.0f;
                                                    float v3626 = v3613 * v3619;
                                                    float v3627 = v3625 ? 0.0f : v3626;
                                                    float v3628 = v3619 * v3619;
                                                    float v3636 = (v3628 * v3510) * (saturate((mad(v2244, (-v3627), (-(mad(v2261, v3624, (v2258 * v3621))))))));
                                                    float v3637 = v3565 * v3559;
                                                    float v3638 = v3539 * v3536;
                                                    float v3640 = v3539 * v3532;
                                                    float v3647 = v3565 * v3562;
                                                    float v3649 = saturate((mad(v194, v3647, (mad(v174, v3637, (v193 * v3566))))));
                                                    float v3652 = mad(v3540, v3647, (-(v3638 * v3637)));
                                                    float v3653 = saturate((mad(v194, v3553, (mad(v174, v3551, (v193 * v3528))))));
                                                    float v3655 = saturate((mad(v194, v3549, (mad(v174, v3569, (v193 * v3567))))));
                                                    float v3656 = (((saturate((mad(v194, v3638, (mad(v174, v3540, (v193 * v3640))))))) + v3649) + v3653) + v3655;
                                                    float v3659 = mad(v3569, v3553, (-(v3549 * v3551)));
                                                    float v3663 = mad(v3549, v3528, (-(v3567 * v3553)));
                                                    float v3667 = mad(v3567, v3551, (-(v3569 * v3528)));
                                                    float v3670 = rsqrt((max((mad(v3667, v3667, (mad(v3663, v3663, (v3659 * v3659))))), asfloat(0x00800000u))));
                                                    float v3671 = v3670 * v3667;
                                                    float v3675 = mad(v3638, v3566, (-(v3640 * v3647)));
                                                    float v3679 = mad(v3640, v3637, (-(v3540 * v3566)));
                                                    float v3682 = rsqrt((max((mad(v3679, v3679, (mad(v3675, v3675, (v3652 * v3652))))), asfloat(0x00800000u))));
                                                    float v3683 = v3682 * v3679;
                                                    float v3686 = mad(v3551, v3638, (-(v3553 * v3540)));
                                                    float v3690 = mad(v3553, v3640, (-(v3528 * v3638)));
                                                    float v3694 = mad(v3528, v3540, (-(v3551 * v3640)));
                                                    float v3697 = rsqrt((max((mad(v3694, v3694, (mad(v3690, v3690, (v3686 * v3686))))), asfloat(0x00800000u))));
                                                    float v3698 = v3697 * v3694;
                                                    float v3699 = v3697 * v3686;
                                                    float v3700 = v3670 * v3659;
                                                    float v3702 = v3697 * v3690;
                                                    float v3703 = v3670 * v3663;
                                                    float v3705 = mad(v3698, v3671, (mad(v3702, v3703, (v3699 * v3700))));
                                                    float v3706 = v3682 * v3652;
                                                    float v3708 = v3682 * v3675;
                                                    float v3710 = mad(v3683, v3698, (mad(v3708, v3702, (v3706 * v3699))));
                                                    float v3711 = abs(v3710);
                                                    float v3713 = mad((mad(asfloat(0xbb8edf71u), v3711, asfloat(0x3c9f7a3du))), v3711, asfloat(0xbd38da84u));
                                                    float v3715 = mad((mad(v3713, v3711, asfloat(0x3db42b3cu))), v3711, asfloat(0xbe5bae85u));
                                                    float v3716 = mad(v3715, v3711, asfloat(0x3fc90fdbu));
                                                    float v3719 = mad(v3549, v3637, (-(v3569 * v3647)));
                                                    float v3723 = mad(v3567, v3647, (-(v3549 * v3566)));
                                                    float v3727 = mad(v3569, v3566, (-(v3567 * v3637)));
                                                    float v3730 = rsqrt((max((mad(v3727, v3727, (mad(v3723, v3723, (v3719 * v3719))))), asfloat(0x00800000u))));
                                                    float v3731 = v3730 * v3727;
                                                    float v3732 = v3730 * v3719;
                                                    float v3735 = v3730 * v3723;
                                                    float v3738 = mad(v3671, v3731, (mad(v3703, v3735, (v3700 * v3732))));
                                                    float v3740 = sqrt((1.0f - v3711));
                                                    float v3741 = v3716 * v3740;
                                                    float v3742 = mad(v3731, v3683, (mad(v3735, v3708, (v3732 * v3706))));
                                                    float v3744 = mad((-v3716), v3740, asfloat(0x40490fdbu));
                                                    bool v3745 = -0.0f > v3710;
                                                    float v3747 = abs(v3705);
                                                    float v3749 = mad((mad(asfloat(0xbb8edf71u), v3747, asfloat(0x3c9f7a3du))), v3747, asfloat(0xbd38da84u));
                                                    float v3751 = mad((mad(v3749, v3747, asfloat(0x3db42b3cu))), v3747, asfloat(0xbe5bae85u));
                                                    float v3752 = mad(v3751, v3747, asfloat(0x3fc90fdbu));
                                                    float v3755 = sqrt((1.0f - v3747));
                                                    float v3756 = mad((-v3752), v3755, asfloat(0x40490fdbu));
                                                    float v3757 = v3752 * v3755;
                                                    bool v3758 = -0.0f > v3705;
                                                    float v3759 = v3758 ? v3757 : v3756;
                                                    float v3762 = abs(v3742);
                                                    float v3764 = mad((mad(asfloat(0xbb8edf71u), v3762, asfloat(0x3c9f7a3du))), v3762, asfloat(0xbd38da84u));
                                                    float v3766 = mad((mad(v3764, v3762, asfloat(0x3db42b3cu))), v3762, asfloat(0xbe5bae85u));
                                                    float v3767 = mad(v3766, v3762, asfloat(0x3fc90fdbu));
                                                    float v3770 = sqrt((1.0f - v3762));
                                                    float v3771 = mad((-v3767), v3770, asfloat(0x40490fdbu));
                                                    float v3772 = abs(v3738);
                                                    float v3774 = mad((mad(asfloat(0xbb8edf71u), v3772, asfloat(0x3c9f7a3du))), v3772, asfloat(0xbd38da84u));
                                                    float v3776 = mad((mad(v3774, v3772, asfloat(0x3db42b3cu))), v3772, asfloat(0xbe5bae85u));
                                                    float v3777 = mad(v3776, v3772, asfloat(0x3fc90fdbu));
                                                    float v3780 = sqrt((1.0f - v3772));
                                                    float v3781 = mad((-v3777), v3780, asfloat(0x40490fdbu));
                                                    float v3782 = v3777 * v3780;
                                                    bool v3783 = -0.0f > v3738;
                                                    float v3784 = v3783 ? v3782 : v3781;
                                                    float v3786 = v3767 * v3770;
                                                    bool v3787 = -0.0f > v3742;
                                                    float v3788 = v3787 ? v3786 : v3771;
                                                    float v3792 = max(0.0f, ((((asfloat(0xc0c90fdbu) + (v3745 ? v3741 : v3744)) + v3759) + v3784) + v3788));
                                                    float v3794 = (v2401 * v3510) * v3792;
                                                    float v3796 = (asfloat(0x3d22f983u) * v3794) * (mad(4.0f, saturate(v2674), v3656));
                                                    float v3798 = f16tof32((v2692 >> 16u));
                                                    if (v2688)
                                                    {
                                                        float v3810 = exactRcp((1.0f - v2691));
                                                        float v3811 = v3810 * 0.5f;
                                                        float v3812 = mad((-((f16tof32((v2628 >> 16u))) * (v2693 * v3431))), v3811, 0.5f);
                                                        float v3813 = mad((f16tof32(v2628) * (v3798 * v3441)), v3811, 0.5f);
                                                        float4 v3814 = texView(v2662).SampleLevel(smp0, float2(v3813, v3812), 0.0f);
                                                        v3819 = v3814.x;
                                                        v3820 = v3814.y;
                                                        v3821 = v3814.z;
                                                    }
                                                    else
                                                    {
                                                        v3819 = 1.0f;
                                                        v3820 = 1.0f;
                                                        v3821 = 1.0f;
                                                    }
                                                    if (v2687)
                                                    {
                                                        float v3829 = mad((-v3599), v2686, v2682);
                                                        float v3831 = v2678 * (saturate(((-0.5f * v2691) * (v3798 + v2693))));
                                                        float v3833 = exactRcp((1.0f - v2691));
                                                        float v3838 = mad((-(v2686 * v3431)), v3833, v2682);
                                                        float4 v3839 = texView(v2657).SampleLevel(smp1, float2((mad((v2683 * v3441), v3833, v2684)), v3838), v3831);
                                                        float4 v3843 = texView(v2657).SampleLevel(smp1, float2(mad(v3596, v2683, v2684), v3829), v2679);
                                                        v3848 = v3636;
                                                        v3849 = v3796;
                                                        v3850 = v3619;
                                                        v3851 = v3627;
                                                        v3852 = v3624;
                                                        v3853 = v3621;
                                                        v3854 = v3794;
                                                        v3855 = v3819;
                                                        v3856 = v3820;
                                                        v3857 = v3821;
                                                        v3858 = v3843.x;
                                                        v3859 = v3843.y;
                                                        v3860 = v3843.z;
                                                        v3861 = v3839.x;
                                                        v3862 = v3839.y;
                                                        v3863 = v3839.z;
                                                    }
                                                    else
                                                    {
                                                        v3848 = v3636;
                                                        v3849 = v3796;
                                                        v3850 = v3619;
                                                        v3851 = v3627;
                                                        v3852 = v3624;
                                                        v3853 = v3621;
                                                        v3854 = v3794;
                                                        v3855 = v3819;
                                                        v3856 = v3820;
                                                        v3857 = v3821;
                                                        v3858 = 1.0f;
                                                        v3859 = 1.0f;
                                                        v3860 = 1.0f;
                                                        v3861 = 1.0f;
                                                        v3862 = 1.0f;
                                                        v3863 = 1.0f;
                                                    }
                                                }
                                                else
                                                {
                                                    v3848 = 0.0f;
                                                    v3849 = 0.0f;
                                                    v3850 = 1.0f;
                                                    v3851 = v2673;
                                                    v3852 = v2671;
                                                    v3853 = v2669;
                                                    v3854 = 0.0f;
                                                    v3855 = 1.0f;
                                                    v3856 = 1.0f;
                                                    v3857 = 1.0f;
                                                    v3858 = 1.0f;
                                                    v3859 = 1.0f;
                                                    v3860 = 1.0f;
                                                    v3861 = 1.0f;
                                                    v3862 = 1.0f;
                                                    v3863 = 1.0f;
                                                }
                                                v3865 = v3848;
                                                v3866 = v3849;
                                                v3867 = v3850;
                                                v3868 = v3851;
                                                v3869 = v3852;
                                                v3870 = v3853;
                                                v3871 = v3854;
                                                v3872 = v3855;
                                                v3873 = v3856;
                                                v3874 = v3857;
                                                v3875 = v3858;
                                                v3876 = v3859;
                                                v3877 = v3860;
                                                v3878 = v3861;
                                                v3879 = v3862;
                                                v3880 = v3863;
                                                v4141 = v2666;
                                                v4142 = v2671;
                                                v4143 = v2673;
                                                v4144 = v2669;
                                                v4145 = v3865;
                                                v4146 = v3866;
                                                v4147 = v3867;
                                                v4148 = v3868;
                                                v4149 = v3869;
                                                v4150 = v3870;
                                                v4151 = v3871;
                                                v4152 = v3872;
                                                v4153 = v3873;
                                                v4154 = v3874;
                                                v4155 = v3875;
                                                v4156 = v3876;
                                                v4157 = v3877;
                                                v4158 = v3878;
                                                v4159 = v3879;
                                                v4160 = v3880;
                                            }
                                            else
                                            {
                                                float4 v2998 = lightPos;
                                                float v2999 = v2998.x;
                                                float v3000 = v2998.y;
                                                float v3001 = v2998.z;
                                                float v3002 = v2993 * 0.5f;
                                                float v3004 = v3000 - (v2258 * v3002);
                                                float v3006 = v2993 * v2258;
                                                float v3009 = v2999 - (v2261 * v3002);
                                                float v3011 = v2993 * v2261;
                                                float v3014 = v3001 - (v2244 * v3002);
                                                float v3016 = v2993 * v2244;
                                                float v3017 = mad(v3016, (v263 - v3014), (mad(v3011, (v372 - v3009), (v3006 * (v370 - v3004)))));
                                                bool v3018 = v3017 == 0.0f;
                                                float v3022 = exactRcp((mad(v3016, v3016, (mad(v3006, v3006, (v3011 * v3011))))));
                                                float v3023 = v3017 * v3022;
                                                float v3025 = saturate((v3018 ? 0.0f : v3023));
                                                float v3026 = mad(v3025, v3006, v3004);
                                                float v3028 = mad(v3025, v3016, v3014);
                                                float v3030 = mad(v3025, v3011, v3009);
                                                float v3032 = v3026 - v370;
                                                bool v3033 = v3032 == 0.0f;
                                                float v3035 = v3030 - v372;
                                                float v3037 = v3028 - v263;
                                                float v3038 = mad(v3037, v3037, (mad(v3035, v3035, (v3032 * v3032))));
                                                float v3039 = rsqrt(v3038);
                                                float v3040 = v3032 * v3039;
                                                float v3041 = v3033 ? 0.0f : v3040;
                                                bool v3042 = v3035 == 0.0f;
                                                float v3043 = v3035 * v3039;
                                                float v3044 = v3042 ? 0.0f : v3043;
                                                bool v3045 = v3037 == 0.0f;
                                                float v3046 = v3037 * v3039;
                                                float v3047 = v3045 ? 0.0f : v3046;
                                                float v3048 = v2633 * v2633;
                                                bool v3049 = v3048 == 0.0f;
                                                float v3050 = exactRcp(v3038);
                                                float v3051 = v3048 * v3050;
                                                float v3052 = v3049 ? 0.0f : v3051;
                                                float v3055 = mad(v194, v3047, (mad(v174, v3044, (v193 * v3041))));
                                                uint v3058 = asuint((sqrt(abs(v3055))));
                                                uint v3059 = v3058 ^ 2147483648u;
                                                bool v3060 = 0.0f > v3055;
                                                float v3063 = mad((asfloat((v3060 ? v3059 : v3058))), 0.5f, 0.5f);
                                                float v3067 = sqrt((saturate((mad(rsqrt(v3052), asfloat(0x3c257eb5u), asfloat(0xbc257eb5u))))));
                                                float v3069 = (t2_8.SampleLevel(smp0, float2(v3063, v3067), 0.0f)).x;
                                                float v3072 = v2210 * v2210;
                                                float v3073 = mad((mad(v3037, v3039, (-v670))), v3072, v670);
                                                float v3076 = mad((mad(v3032, v3039, (-v667))), v3072, v667);
                                                float v3080 = mad((mad(v3035, v3039, (-v664))), v3072, v664);
                                                float v3082 = mad(v3016, v3073, (mad(v3011, v3080, (v3006 * v3076))));
                                                float v3086 = v3004 - v370;
                                                float v3088 = v3009 - v372;
                                                float v3090 = v3014 - v263;
                                                float v3092 = -(mad(v3016, v3090, (mad(v3011, v3088, (v3006 * v3086)))));
                                                float v3096 = mad(v3082, (mad(v3073, v3090, (mad(v3080, v3088, (v3076 * v3086))))), v3092);
                                                bool v3097 = v3096 == 0.0f;
                                                float v3098 = exactRcp((mad((-v3082), v3082, (v2993 * v2993))));
                                                float v3099 = v3096 * v3098;
                                                float v3101 = saturate((v3097 ? 0.0f : v3099));
                                                float v3102 = mad(v3006, v3101, v3086);
                                                float v3103 = mad(v3011, v3101, v3088);
                                                float v3104 = mad(v3016, v3101, v3090);
                                                float v3109 = mad(v3104, v3073, (mad(v3103, v3080, (v3102 * v3076))));
                                                float v3110 = mad(v3109, v3076, (-v3102));
                                                float v3112 = mad(v3109, v3080, (-v3103));
                                                float v3114 = mad(v3109, v3073, (-v3104));
                                                float v3117 = asfloat(0x3b808081u) * (float((v2660 >> 24u)));
                                                float v3118 = mad(v3117, (v3000 - v3026), v3032);
                                                float v3119 = mad(v3117, (v3001 - v3028), v3037);
                                                float v3120 = mad(v3117, (v2999 - v3030), v3035);
                                                float v3126 = mad((-v2257), v3119, (-(mad(v2254, v3120, (v2255 * v3118)))));
                                                bool v3127 = v2633 == 0.0f;
                                                float v3132 = rsqrt((asfloat(0x38d1b717u) + (mad(v3114, v3114, (mad(v3112, v3112, (v3110 * v3110)))))));
                                                float v3133 = v3132 * v2633;
                                                float v3135 = v2665 * v3038;
                                                float v3138 = saturate((v3127 ? 0.0f : v3133));
                                                float v3139 = v3138 * v3114;
                                                float v3140 = saturate((mad((-v3135), v3135, 1.0f)));
                                                float v3144 = ((v3140 * v3140) * v2607) * (saturate(mad(v3038, v2676, v2618)));
                                                float v3147 = mad(v2244, v3119, (mad(v2261, v3120, (v2258 * v3118))));
                                                float v3148 = mad(v3138, v3112, v3103);
                                                bool v3149 = v3148 == 0.0f;
                                                float v3150 = mad(v3138, v3110, v3102);
                                                float v3153 = mad(v3138, v3114, v3104);
                                                float v3156 = rsqrt((asfloat(0x38d1b717u) + (mad(v3153, v3153, (mad(v3148, v3148, (v3150 * v3150)))))));
                                                float v3157 = v3148 * v3156;
                                                float v3158 = v3149 ? 0.0f : v3157;
                                                bool v3159 = v3150 == 0.0f;
                                                float v3160 = v3150 * v3156;
                                                float v3161 = v3159 ? 0.0f : v3160;
                                                bool v3162 = v3153 == 0.0f;
                                                float v3163 = v3153 * v3156;
                                                float v3164 = v3162 ? 0.0f : v3163;
                                                float v3165 = v3156 * v3156;
                                                float v3166 = v3165 * v3144;
                                                float v3169 = mad(v2267, v3119, (mad(v2260, v3120, (v2264 * v3118))));
                                                float v3170 = (v2401 * v3052) * v3144;
                                                float v3171 = v3138 * v3110;
                                                float v3172 = v3138 * v3112;
                                                if (v2688)
                                                {
                                                    float v3175 = abs(v3147);
                                                    float v3176 = abs(v3126);
                                                    bool v3177 = v3175 >= v3176;
                                                    float v3178 = abs(v3169);
                                                    bool v3179 = v3175 >= v3178;
                                                    bool v3180 = v3179 && v3177;
                                                    bool v3181 = v3176 >= v3178;
                                                    float v3182 = -v3147;
                                                    bool v3183 = v3169 < 0.0f;
                                                    float v3184 = v3183 ? v3147 : v3182;
                                                    float v3185 = v3181 ? v3169 : v3184;
                                                    float v3186 = -v3169;
                                                    bool v3187 = v3147 < 0.0f;
                                                    float v3188 = v3187 ? v3186 : v3169;
                                                    bool v3190 = v3126 < 0.0f;
                                                    float v3191 = v3190 ? v3182 : v3147;
                                                    float v3192 = -v3126;
                                                    float v3193 = v3181 ? v3191 : v3192;
                                                    uint v3195 = v3183 ? 1u : 0u;
                                                    uint v3196 = v3190 ? 3u : 2u;
                                                    uint v3197 = v3181 ? v3196 : v3195;
                                                    uint v3198 = v3187 ? 5u : 4u;
                                                    uint v3199 = v3180 ? v3198 : v3197;
                                                    float v3200 = v3181 ? v3126 : v3169;
                                                    float v3204 = exactRcp((abs(((v3180 ? v3147 : v3200) * 2.0f))));
                                                    float v3205 = (v3180 ? v3192 : v3193) * v3204;
                                                    bool v3206 = v3199 == 4u;
                                                    bool v3207 = v3199 == 3u;
                                                    bool v3208 = v3199 == 2u;
                                                    bool v3209 = v3207 || v3208;
                                                    bool v3210 = v3206 || v3209;
                                                    bool v3211 = v3199 == 1u;
                                                    float v3212 = v3211 ? -1.0f : 1.0f;
                                                    float v3213 = (v3180 ? v3188 : v3185) * v3204;
                                                    float v3215 = mad((v3213 + 1.5f), 2.0f, -3.0f);
                                                    float v3216 = v3210 ? v3215 : v3212;
                                                    bool v3217 = v3199 == 5u;
                                                    float v3219 = mad((v3205 + 1.5f), 2.0f, -3.0f);
                                                    float v3220 = -v3219;
                                                    float v3221 = v3208 ? 1.0f : v3220;
                                                    float v3222 = v3207 ? -1.0f : v3221;
                                                    float v3223 = -v3215;
                                                    float v3224 = v3211 ? v3215 : v3223;
                                                    float v3225 = v3208 ? v3219 : v3224;
                                                    float v3226 = v3207 ? v3220 : v3225;
                                                    float v3227 = v3206 ? 1.0f : v3226;
                                                    float v3228 = v3217 ? -1.0f : v3227;
                                                    float4 v3230 = cubeView(v2662).SampleLevel(smp0, float3((v3217 ? v3223 : v3216), v3222, v3228), 0.0f);
                                                    v3235 = v3230.x;
                                                    v3236 = v3230.y;
                                                    v3237 = v3230.z;
                                                }
                                                else
                                                {
                                                    v3235 = 1.0f;
                                                    v3236 = 1.0f;
                                                    v3237 = 1.0f;
                                                }
                                                float v3238 = v3170 * v3069;
                                                if (v2687)
                                                {
                                                    float v3241 = abs(v3147);
                                                    float v3242 = abs(v3126);
                                                    bool v3243 = v3241 >= v3242;
                                                    float v3244 = abs(v3169);
                                                    bool v3245 = v3241 >= v3244;
                                                    bool v3246 = v3245 && v3243;
                                                    bool v3247 = v3242 >= v3244;
                                                    float v3248 = -v3147;
                                                    bool v3249 = v3169 < 0.0f;
                                                    float v3250 = v3249 ? v3147 : v3248;
                                                    float v3251 = v3247 ? v3169 : v3250;
                                                    float v3252 = -v3169;
                                                    bool v3253 = v3147 < 0.0f;
                                                    float v3254 = v3253 ? v3252 : v3169;
                                                    bool v3256 = v3126 < 0.0f;
                                                    float v3257 = v3256 ? v3248 : v3147;
                                                    float v3258 = -v3126;
                                                    float v3259 = v3247 ? v3257 : v3258;
                                                    uint v3261 = v3249 ? 1u : 0u;
                                                    uint v3262 = v3256 ? 3u : 2u;
                                                    uint v3263 = v3247 ? v3262 : v3261;
                                                    uint v3264 = v3253 ? 5u : 4u;
                                                    uint v3265 = v3246 ? v3264 : v3263;
                                                    float v3266 = v3247 ? v3126 : v3169;
                                                    float v3269 = mad((-v3171), v2213, v3150);
                                                    float v3271 = mad((-v3172), v2213, v3148);
                                                    bool v3272 = v3269 == 0.0f;
                                                    float v3273 = v3269 * v3156;
                                                    float v3274 = v3272 ? 0.0f : v3273;
                                                    float v3276 = mad((-v3139), v2213, v3153);
                                                    float4 v3278 = lightPos;
                                                    float v3284 = exactRcp((abs(((v3246 ? v3147 : v3266) * 2.0f))));
                                                    float v3285 = (v3246 ? v3258 : v3259) * v3284;
                                                    bool v3286 = v3276 == 0.0f;
                                                    float v3287 = v3276 * v3156;
                                                    float v3288 = v3286 ? 0.0f : v3287;
                                                    bool v3289 = v3265 == 4u;
                                                    bool v3290 = v3265 == 3u;
                                                    bool v3291 = v3265 == 2u;
                                                    bool v3292 = v3290 || v3291;
                                                    bool v3293 = v3289 || v3292;
                                                    bool v3294 = v3265 == 1u;
                                                    float v3295 = v3294 ? -1.0f : 1.0f;
                                                    float v3296 = (v3246 ? v3254 : v3251) * v3284;
                                                    float v3298 = mad((v3296 + 1.5f), 2.0f, -3.0f);
                                                    float v3299 = v3293 ? v3298 : v3295;
                                                    bool v3300 = v3265 == 5u;
                                                    float v3302 = mad((v3285 + 1.5f), 2.0f, -3.0f);
                                                    float v3303 = -v3302;
                                                    float v3304 = v3291 ? 1.0f : v3303;
                                                    float v3305 = v3290 ? -1.0f : v3304;
                                                    float v3306 = -v3298;
                                                    float v3307 = v3294 ? v3298 : v3306;
                                                    float v3308 = v3291 ? v3302 : v3307;
                                                    float v3309 = v3290 ? v3303 : v3308;
                                                    float v3310 = v3289 ? 1.0f : v3309;
                                                    float v3311 = v3300 ? -1.0f : v3310;
                                                    float v3313 = 40.0f * v2633;
                                                    float4 v3314 = cubeView(v2657).SampleLevel(smp2, float3((v3300 ? v3306 : v3299), v3305, v3311), v3313);
                                                    bool v3318 = v3271 == 0.0f;
                                                    float v3319 = v3271 * v3156;
                                                    float v3320 = v3318 ? 0.0f : v3319;
                                                    float v3323 = mad(v3288, v3104, (mad(v3320, v3103, (v3274 * v3102))));
                                                    float v3328 = (v2633 * v2633) - (mad(v3104, v3104, (mad(v3103, v3103, (v3102 * v3102)))));
                                                    float v3331 = v3323 - (sqrt(mad(v3323, v3323, v3328)));
                                                    float v3333 = mad(v3331, v3320, (v372 - v3278.x));
                                                    float v3335 = mad(v3331, v3274, (v370 - v3278.y));
                                                    float v3337 = mad(v3331, v3288, (v263 - v3278.z));
                                                    float v3344 = mad(v2267, v3337, (mad(v2260, v3333, (v2264 * v3335))));
                                                    float v3345 = mad(v2257, v3337, (mad(v2254, v3333, (v2255 * v3335))));
                                                    float v3346 = mad(v2244, v3337, (mad(v2261, v3333, (v2258 * v3335))));
                                                    float v3347 = abs(v3346);
                                                    float v3348 = abs(v3345);
                                                    bool v3349 = v3347 >= v3348;
                                                    float v3350 = abs(v3344);
                                                    bool v3351 = v3347 >= v3350;
                                                    bool v3352 = v3351 && v3349;
                                                    bool v3353 = v3348 >= v3350;
                                                    bool v3354 = v3345 < 0.0f;
                                                    float v3355 = -v3346;
                                                    float v3356 = v3354 ? v3346 : v3355;
                                                    float v3357 = -v3345;
                                                    float v3358 = v3353 ? v3356 : v3357;
                                                    float v3360 = -v3344;
                                                    bool v3361 = v3360 < 0.0f;
                                                    float v3362 = v3361 ? v3355 : v3346;
                                                    float v3363 = v3353 ? v3360 : v3362;
                                                    bool v3364 = v3355 < 0.0f;
                                                    float v3365 = v3364 ? v3344 : v3360;
                                                    uint v3367 = v3361 ? 1u : 0u;
                                                    uint v3368 = v3354 ? 3u : 2u;
                                                    uint v3369 = v3353 ? v3368 : v3367;
                                                    uint v3370 = v3364 ? 5u : 4u;
                                                    uint v3371 = v3352 ? v3370 : v3369;
                                                    float v3372 = v3353 ? v3345 : v3360;
                                                    float v3376 = exactRcp((abs(((v3352 ? v3355 : v3372) * 2.0f))));
                                                    float v3377 = (v3352 ? v3357 : v3358) * v3376;
                                                    bool v3378 = v3371 == 4u;
                                                    bool v3379 = v3371 == 3u;
                                                    bool v3380 = v3371 == 2u;
                                                    bool v3381 = v3379 || v3380;
                                                    bool v3382 = v3378 || v3381;
                                                    bool v3383 = v3371 == 1u;
                                                    float v3384 = v3383 ? -1.0f : 1.0f;
                                                    float v3385 = (v3352 ? v3365 : v3363) * v3376;
                                                    float v3387 = mad((v3385 + 1.5f), 2.0f, -3.0f);
                                                    float v3388 = v3382 ? v3387 : v3384;
                                                    bool v3389 = v3371 == 5u;
                                                    float v3391 = mad((v3377 + 1.5f), 2.0f, -3.0f);
                                                    float v3392 = -v3391;
                                                    float v3393 = v3380 ? 1.0f : v3392;
                                                    float v3394 = v3379 ? -1.0f : v3393;
                                                    float v3395 = -v3387;
                                                    float v3396 = v3383 ? v3387 : v3395;
                                                    float v3397 = v3380 ? v3391 : v3396;
                                                    float v3398 = v3379 ? v3392 : v3397;
                                                    float v3399 = v3378 ? 1.0f : v3398;
                                                    float v3400 = v3389 ? -1.0f : v3399;
                                                    float4 v3402 = cubeView(v2657).SampleLevel(smp2, float3((v3389 ? v3395 : v3388), v3394, v3400), v2679);
                                                    v4141 = v3038;
                                                    v4142 = v3044;
                                                    v4143 = v3047;
                                                    v4144 = v3041;
                                                    v4145 = v3166;
                                                    v4146 = v3238;
                                                    v4147 = v3156;
                                                    v4148 = v3164;
                                                    v4149 = v3158;
                                                    v4150 = v3161;
                                                    v4151 = v3170;
                                                    v4152 = v3235;
                                                    v4153 = v3236;
                                                    v4154 = v3237;
                                                    v4155 = v3402.x;
                                                    v4156 = v3402.y;
                                                    v4157 = v3402.z;
                                                    v4158 = v3314.x;
                                                    v4159 = v3314.y;
                                                    v4160 = v3314.z;
                                                }
                                                else
                                                {
                                                    v4141 = v3038;
                                                    v4142 = v3044;
                                                    v4143 = v3047;
                                                    v4144 = v3041;
                                                    v4145 = v3166;
                                                    v4146 = v3238;
                                                    v4147 = v3156;
                                                    v4148 = v3164;
                                                    v4149 = v3158;
                                                    v4150 = v3161;
                                                    v4151 = v3170;
                                                    v4152 = v3235;
                                                    v4153 = v3236;
                                                    v4154 = v3237;
                                                    v4155 = 1.0f;
                                                    v4156 = 1.0f;
                                                    v4157 = 1.0f;
                                                    v4158 = 1.0f;
                                                    v4159 = 1.0f;
                                                    v4160 = 1.0f;
                                                }
                                            }
                                        }
                                        else
                                        {
                                            float v2699 = v2633 * v2633;
                                            bool v2700 = v2699 == 0.0f;
                                            float v2701 = exactRcp(v2666);
                                            float v2702 = v2699 * v2701;
                                            float v2703 = v2700 ? 0.0f : v2702;
                                            uint v2706 = asuint((sqrt(abs(v2674))));
                                            uint v2707 = v2706 ^ 2147483648u;
                                            bool v2708 = 0.0f > v2674;
                                            float v2715 = mad((-v2257), v2673, (-(mad(v2254, v2671, (v2255 * v2669)))));
                                            float v2719 = sqrt((saturate((mad(rsqrt(v2703), asfloat(0x3c257eb5u), asfloat(0xbc257eb5u))))));
                                            float v2721 = mad((asfloat((v2708 ? v2707 : v2706))), 0.5f, 0.5f);
                                            float v2723 = (t2_8.SampleLevel(smp0, float2(v2721, v2719), 0.0f)).x;
                                            float v2727 = mad(v2278, v670, (mad(v2274, v664, (v2275 * v667))));
                                            float v2728 = mad(v2727, v670, (-v2278));
                                            bool v2729 = v2633 == 0.0f;
                                            float v2731 = mad(v2727, v667, (-v2275));
                                            float v2734 = mad(v2727, v664, (-v2274));
                                            float v2738 = (rsqrt((mad(v2728, v2728, (mad(v2734, v2734, (v2731 * v2731))))))) * v2633;
                                            float v2740 = saturate((v2729 ? 0.0f : v2738));
                                            float v2741 = mad(v2740, v2728, v2278);
                                            float v2742 = v2665 * v2666;
                                            float v2746 = saturate((mad((-v2742), v2742, 1.0f)));
                                            float v2750 = ((v2746 * v2746) * v2607) * (saturate(mad(v2676, v2666, v2618)));
                                            bool v2751 = v2741 == 0.0f;
                                            float v2752 = mad(v2740, v2731, v2275);
                                            float v2754 = mad(v2740, v2734, v2274);
                                            float v2757 = rsqrt((mad(v2741, v2741, (mad(v2754, v2754, (v2752 * v2752))))));
                                            float v2758 = v2741 * v2757;
                                            float v2759 = v2751 ? 0.0f : v2758;
                                            bool v2760 = v2752 == 0.0f;
                                            float v2761 = v2752 * v2757;
                                            float v2762 = v2760 ? 0.0f : v2761;
                                            bool v2763 = v2754 == 0.0f;
                                            float v2764 = v2754 * v2757;
                                            float v2765 = v2763 ? 0.0f : v2764;
                                            float v2766 = v2757 * v2757;
                                            float v2767 = v2766 * v2750;
                                            float v2770 = mad(v2244, v2673, (mad(v2261, v2671, (v2258 * v2669))));
                                            float v2773 = mad(v2267, v2673, (mad(v2260, v2671, (v2264 * v2669))));
                                            float v2774 = (v2401 * v2703) * v2750;
                                            if (v2688)
                                            {
                                                float v2777 = abs(v2770);
                                                float v2778 = abs(v2715);
                                                bool v2779 = v2777 >= v2778;
                                                float v2780 = abs(v2773);
                                                bool v2781 = v2777 >= v2780;
                                                bool v2782 = v2781 && v2779;
                                                bool v2783 = v2778 >= v2780;
                                                float v2784 = -v2770;
                                                bool v2785 = v2773 < 0.0f;
                                                float v2786 = v2785 ? v2770 : v2784;
                                                float v2787 = v2783 ? v2773 : v2786;
                                                float v2788 = -v2773;
                                                bool v2789 = v2770 < 0.0f;
                                                float v2790 = v2789 ? v2788 : v2773;
                                                bool v2792 = v2715 < 0.0f;
                                                float v2793 = v2792 ? v2784 : v2770;
                                                float v2794 = -v2715;
                                                float v2795 = v2783 ? v2793 : v2794;
                                                uint v2797 = v2785 ? 1u : 0u;
                                                uint v2798 = v2792 ? 3u : 2u;
                                                uint v2799 = v2783 ? v2798 : v2797;
                                                uint v2800 = v2789 ? 5u : 4u;
                                                uint v2801 = v2782 ? v2800 : v2799;
                                                float v2802 = v2783 ? v2715 : v2773;
                                                float v2806 = exactRcp((abs(((v2782 ? v2770 : v2802) * 2.0f))));
                                                float v2807 = (v2782 ? v2794 : v2795) * v2806;
                                                bool v2808 = v2801 == 4u;
                                                bool v2809 = v2801 == 3u;
                                                bool v2810 = v2801 == 2u;
                                                bool v2811 = v2809 || v2810;
                                                bool v2812 = v2808 || v2811;
                                                bool v2813 = v2801 == 1u;
                                                float v2814 = v2813 ? -1.0f : 1.0f;
                                                float v2815 = (v2782 ? v2790 : v2787) * v2806;
                                                float v2817 = mad((v2815 + 1.5f), 2.0f, -3.0f);
                                                float v2818 = v2812 ? v2817 : v2814;
                                                bool v2819 = v2801 == 5u;
                                                float v2821 = mad((v2807 + 1.5f), 2.0f, -3.0f);
                                                float v2822 = -v2821;
                                                float v2823 = v2810 ? 1.0f : v2822;
                                                float v2824 = v2809 ? -1.0f : v2823;
                                                float v2825 = -v2817;
                                                float v2826 = v2813 ? v2817 : v2825;
                                                float v2827 = v2810 ? v2821 : v2826;
                                                float v2828 = v2809 ? v2822 : v2827;
                                                float v2829 = v2808 ? 1.0f : v2828;
                                                float v2830 = v2819 ? -1.0f : v2829;
                                                float4 v2832 = cubeView(v2662).SampleLevel(smp0, float3((v2819 ? v2825 : v2818), v2824, v2830), 0.0f);
                                                v2837 = v2832.x;
                                                v2838 = v2832.y;
                                                v2839 = v2832.z;
                                            }
                                            else
                                            {
                                                v2837 = 1.0f;
                                                v2838 = 1.0f;
                                                v2839 = 1.0f;
                                            }
                                            float v2840 = v2774 * v2723;
                                            if (v2687)
                                            {
                                                float v2843 = abs(v2770);
                                                float v2844 = abs(v2715);
                                                bool v2845 = v2843 >= v2844;
                                                float v2846 = abs(v2773);
                                                bool v2847 = v2843 >= v2846;
                                                bool v2848 = v2847 && v2845;
                                                bool v2849 = v2844 >= v2846;
                                                float v2850 = -v2770;
                                                bool v2851 = v2715 < 0.0f;
                                                float v2852 = v2851 ? v2850 : v2770;
                                                float v2853 = -v2715;
                                                float v2854 = v2849 ? v2852 : v2853;
                                                bool v2856 = v2773 < 0.0f;
                                                uint v2857 = v2856 ? 1u : 0u;
                                                uint v2858 = v2851 ? 3u : 2u;
                                                uint v2859 = v2849 ? v2858 : v2857;
                                                bool v2860 = v2770 < 0.0f;
                                                uint v2861 = v2860 ? 5u : 4u;
                                                uint v2862 = v2848 ? v2861 : v2859;
                                                float v2863 = -v2773;
                                                float v2864 = v2860 ? v2863 : v2773;
                                                float v2865 = v2856 ? v2770 : v2850;
                                                float v2866 = v2849 ? v2773 : v2865;
                                                float v2868 = v2849 ? v2715 : v2773;
                                                float v2872 = exactRcp((abs(((v2848 ? v2770 : v2868) * 2.0f))));
                                                float v2873 = (v2848 ? v2853 : v2854) * v2872;
                                                bool v2874 = v2862 == 4u;
                                                bool v2875 = v2862 == 3u;
                                                bool v2876 = v2862 == 2u;
                                                bool v2877 = v2875 || v2876;
                                                bool v2878 = v2874 || v2877;
                                                bool v2879 = v2862 == 1u;
                                                float v2880 = v2879 ? -1.0f : 1.0f;
                                                float v2881 = (v2848 ? v2864 : v2866) * v2872;
                                                float v2883 = mad((v2881 + 1.5f), 2.0f, -3.0f);
                                                float v2884 = v2878 ? v2883 : v2880;
                                                bool v2885 = v2862 == 5u;
                                                float v2887 = mad((v2873 + 1.5f), 2.0f, -3.0f);
                                                float v2888 = -v2887;
                                                float v2889 = v2876 ? 1.0f : v2888;
                                                float v2890 = v2875 ? -1.0f : v2889;
                                                float v2891 = -v2883;
                                                float v2892 = v2879 ? v2883 : v2891;
                                                float v2893 = v2876 ? v2887 : v2892;
                                                float v2894 = v2875 ? v2888 : v2893;
                                                float v2895 = v2874 ? 1.0f : v2894;
                                                float v2896 = v2885 ? -1.0f : v2895;
                                                float v2898 = 40.0f * v2633;
                                                float4 v2899 = cubeView(v2657).SampleLevel(smp2, float3((v2885 ? v2891 : v2884), v2890, v2896), v2898);
                                                float v2904 = mad((v2673 - v2759), v2213, v2759);
                                                float v2906 = mad((v2669 - v2762), v2213, v2762);
                                                float v2909 = mad((v2671 - v2765), v2213, v2765);
                                                float v2911 = mad(v2904, v2278, (mad(v2909, v2274, (v2906 * v2275))));
                                                float v2916 = v2911 - (sqrt((mad(v2911, v2911, ((v2633 * v2633) - v2666)))));
                                                float v2918 = mad(v2916, v2906, (-v2275));
                                                float v2920 = mad(v2916, v2904, (-v2278));
                                                float v2922 = mad(v2916, v2909, (-v2274));
                                                float v2929 = mad(v2257, v2920, (mad(v2254, v2922, (v2255 * v2918))));
                                                float v2930 = mad(v2267, v2920, (mad(v2260, v2922, (v2264 * v2918))));
                                                float v2931 = mad(v2244, v2920, (mad(v2261, v2922, (v2258 * v2918))));
                                                float v2932 = abs(v2931);
                                                float v2933 = abs(v2929);
                                                bool v2934 = v2932 >= v2933;
                                                float v2935 = abs(v2930);
                                                bool v2936 = v2932 >= v2935;
                                                bool v2937 = v2936 && v2934;
                                                bool v2938 = v2933 >= v2935;
                                                bool v2939 = v2929 < 0.0f;
                                                float v2940 = -v2931;
                                                float v2941 = v2939 ? v2931 : v2940;
                                                float v2942 = -v2929;
                                                float v2943 = v2938 ? v2941 : v2942;
                                                float v2945 = -v2930;
                                                bool v2946 = v2945 < 0.0f;
                                                float v2947 = v2946 ? v2940 : v2931;
                                                float v2948 = v2938 ? v2945 : v2947;
                                                bool v2949 = v2940 < 0.0f;
                                                float v2950 = v2949 ? v2930 : v2945;
                                                uint v2952 = v2946 ? 1u : 0u;
                                                uint v2953 = v2939 ? 3u : 2u;
                                                uint v2954 = v2938 ? v2953 : v2952;
                                                uint v2955 = v2949 ? 5u : 4u;
                                                uint v2956 = v2937 ? v2955 : v2954;
                                                float v2957 = v2938 ? v2929 : v2945;
                                                float v2961 = exactRcp((abs(((v2937 ? v2940 : v2957) * 2.0f))));
                                                float v2962 = (v2937 ? v2942 : v2943) * v2961;
                                                bool v2963 = v2956 == 4u;
                                                bool v2964 = v2956 == 3u;
                                                bool v2965 = v2956 == 2u;
                                                bool v2966 = v2964 || v2965;
                                                bool v2967 = v2963 || v2966;
                                                bool v2968 = v2956 == 1u;
                                                float v2969 = v2968 ? -1.0f : 1.0f;
                                                float v2970 = (v2937 ? v2950 : v2948) * v2961;
                                                float v2972 = mad((v2970 + 1.5f), 2.0f, -3.0f);
                                                float v2973 = v2967 ? v2972 : v2969;
                                                bool v2974 = v2956 == 5u;
                                                float v2976 = mad((v2962 + 1.5f), 2.0f, -3.0f);
                                                float v2977 = -v2976;
                                                float v2978 = v2965 ? 1.0f : v2977;
                                                float v2979 = v2964 ? -1.0f : v2978;
                                                float v2980 = -v2972;
                                                float v2981 = v2968 ? v2972 : v2980;
                                                float v2982 = v2965 ? v2976 : v2981;
                                                float v2983 = v2964 ? v2977 : v2982;
                                                float v2984 = v2963 ? 1.0f : v2983;
                                                float v2985 = v2974 ? -1.0f : v2984;
                                                float4 v2987 = cubeView(v2657).SampleLevel(smp2, float3((v2974 ? v2980 : v2973), v2979, v2985), v2679);
                                                v3865 = v2767;
                                                v3866 = v2840;
                                                v3867 = v2757;
                                                v3868 = v2759;
                                                v3869 = v2765;
                                                v3870 = v2762;
                                                v3871 = v2774;
                                                v3872 = v2837;
                                                v3873 = v2838;
                                                v3874 = v2839;
                                                v3875 = v2987.x;
                                                v3876 = v2987.y;
                                                v3877 = v2987.z;
                                                v3878 = v2899.x;
                                                v3879 = v2899.y;
                                                v3880 = v2899.z;
                                            }
                                            else
                                            {
                                                v3865 = v2767;
                                                v3866 = v2840;
                                                v3867 = v2757;
                                                v3868 = v2759;
                                                v3869 = v2765;
                                                v3870 = v2762;
                                                v3871 = v2774;
                                                v3872 = v2837;
                                                v3873 = v2838;
                                                v3874 = v2839;
                                                v3875 = 1.0f;
                                                v3876 = 1.0f;
                                                v3877 = 1.0f;
                                                v3878 = 1.0f;
                                                v3879 = 1.0f;
                                                v3880 = 1.0f;
                                            }
                                            v4141 = v2666;
                                            v4142 = v2671;
                                            v4143 = v2673;
                                            v4144 = v2669;
                                            v4145 = v3865;
                                            v4146 = v3866;
                                            v4147 = v3867;
                                            v4148 = v3868;
                                            v4149 = v3869;
                                            v4150 = v3870;
                                            v4151 = v3871;
                                            v4152 = v3872;
                                            v4153 = v3873;
                                            v4154 = v3874;
                                            v4155 = v3875;
                                            v4156 = v3876;
                                            v4157 = v3877;
                                            v4158 = v3878;
                                            v4159 = v3879;
                                            v4160 = v3880;
                                        }
                                    }
                                    float v4170 = asfloat(0x3b808081u) * (float(((v2403 >> 9u) & 0xffu)));
                                    float v4172 = mad(v4170, (-1.0f + v4158), 1.0f);
                                    uint v4174 = (shifts >> 24u) & 12u;
                                    uint v4177 = ((511u & (lightParams.x)) << 4u) + v4174;
                                    float4 v4178 = t2_2.Load<float4>(v4177);
                                    float v4182 = v4178.w;
                                    float v4183 = v4178.z * v4182;
                                    float v4184 = v4178.y * v4182;
                                    float v4185 = v4178.x * v4182;
                                    float v4187 = mad(v4170, (-1.0f + v4159), 1.0f);
                                    float v4189 = mad(v4170, (-1.0f + v4160), 1.0f);
                                    float v4192 = f16tof32((32736u & (v2189 << 5u)));
                                    if (v2688)
                                    {
                                        uint v4195 = v2187 & 16777215u;
                                        bool v4196 = v4195 == 0u;
                                        if (v4196)
                                        {
                                            v4216 = v4152;
                                            v4217 = v4153;
                                            v4218 = v4154;
                                        }
                                        else
                                        {
                                            float v4198 = 1.0f - v4153;
                                            float v4208 = (saturate((mad(asfloat(0x3b808081u), (float(((v4195 >> 8u) & 0xffu))), v4198)))) * v4152;
                                            v4216 = ((saturate((mad(asfloat(0x3b808081u), (float((v2187 & 255u))), v4198)))) * v4152);
                                            v4217 = v4208;
                                            v4218 = ((saturate((mad(asfloat(0x3b808081u), (float((v4195 >> 16u))), v4198)))) * v4152);
                                        }
                                        float v4222 = saturate((mad((f16tof32(asuint(v2617))), v4141, v2600)));
                                        float v4224 = mad(v4222, (1.0f - v4216), v4216);
                                        float v4226 = mad(v4222, (1.0f - v4217), v4217);
                                        float v4228 = mad(v4222, (1.0f - v4218), v4218);
                                        v4237 = ((asfloat(0x3eaaaaabu) * v4192) * ((v4224 + v4226) + v4228));
                                        v4238 = (v4183 * v4228);
                                        v4239 = (v4184 * v4226);
                                        v4240 = (v4185 * v4224);
                                    }
                                    else
                                    {
                                        v4237 = v4192;
                                        v4238 = v4183;
                                        v4239 = v4184;
                                        v4240 = v4185;
                                    }
                                    uint v4245 = lightFlags;
                                    bool v4247 = (262144u & v4245) == 0u;
                                    if (v4247)
                                    {
                                        v4261 = 1.0f;
                                        v4262 = 1.0f;
                                        v4263 = 1.0f;
                                    }
                                    else
                                    {
                                        float v4249 = sqrt(v2666);
                                        v4261 = (exp2(((asfloat(0xbfb8aa3bu) * v604) * v4249)));
                                        v4262 = (exp2(((asfloat(0xbfb8aa3bu) * v598) * v4249)));
                                        v4263 = (exp2(((asfloat(0xbfb8aa3bu) * v601) * v4249)));
                                    }
                                    bool v4265 = 1u == ((v4245 >> 18u) & 0x1u);
                                    if (v4265)
                                    {
                                        float v4269 = max((-v2673), 0.0f);
                                        float v4271 = (v4269 * v4269) * v4269;
                                        float v4272 = v4271 * v4262;
                                        float v4273 = v4271 * v4263;
                                        float v4274 = v4271 * v4261;
                                        v4276 = v4274;
                                        v4277 = v4272;
                                        v4278 = v4273;
                                    }
                                    else
                                    {
                                        v4276 = v4261;
                                        v4277 = v4262;
                                        v4278 = v4263;
                                    }
                                    float v4279 = v4278 * v4239;
                                    float v4280 = v4277 * v4240;
                                    float v4281 = v4276 * v4238;
                                    float v4283 = (v4182 * v4146) * v4237;
                                    float v4286 = (f16tof32((v2189 >> 16u))) * v4147;
                                    float v4287 = v4144 - v641;
                                    float v4289 = v4142 - v644;
                                    float v4291 = v4143 - v649;
                                    float v4294 = rsqrt((max((mad(v4291, v4291, (mad(v4289, v4289, (v4287 * v4287))))), asfloat(0x00800000u))));
                                    float v4297 = v4150 - v641;
                                    float v4299 = v4149 - v644;
                                    float v4301 = v4148 - v649;
                                    float v4304 = rsqrt((max((mad(v4301, v4301, (mad(v4299, v4299, (v4297 * v4297))))), asfloat(0x00800000u))));
                                    float v4305 = v4304 * v4301;
                                    float v4308 = v4304 * v4297;
                                    float v4311 = v4304 * v4299;
                                    float v4313 = mad(v4143, (v4294 * v4291), (mad(v4142, (v4294 * v4289), (v4144 * (v4294 * v4287)))));
                                    float v4314 = mad(v4148, v4305, (mad(v4149, v4311, (v4150 * v4308))));
                                    float v4317 = mad(v194, v4305, (mad(v174, v4311, (v193 * v4308))));
                                    float v4320 = mad(v194, v4148, (mad(v174, v4149, (v193 * v4150))));
                                    float v4323 = mad(v194, v4143, (mad(v174, v4142, (v193 * v4144))));
                                    if (v2687)
                                    {
                                        v4333 = (v4280 * v4172);
                                        v4334 = (v4279 * v4187);
                                        v4335 = (v4280 * v4155);
                                        v4336 = (v4279 * v4156);
                                        v4337 = (v4281 * v4157);
                                        v4338 = (v4281 * v4189);
                                    }
                                    else
                                    {
                                        v4333 = v4280;
                                        v4334 = v4279;
                                        v4335 = v4280;
                                        v4336 = v4279;
                                        v4337 = v4281;
                                        v4338 = v4281;
                                    }
                                    float v4340 = mad(asfloat(0x3e59999au), v4335, (asfloat(0x3f372474u) * v4336));
                                    float v4341 = mad(asfloat(0x3d93a92au), v4337, v4340);
                                    v4354 = v4145;
                                    v4355 = v4146;
                                    v4356 = v4333;
                                    v4357 = v4334;
                                    v4358 = v4283;
                                    v4359 = v4151;
                                    v4360 = (mad((v4341 - v4335), v763, v4335));
                                    v4361 = (mad((v4341 - v4336), v763, v4336));
                                    v4362 = (mad((v4341 - v4337), v763, v4337));
                                    v4363 = saturate(v4320);
                                    v4364 = v4338;
                                    v4365 = v4286;
                                    v4366 = saturate(v4314);
                                    v4367 = saturate(v4323);
                                    v4368 = saturate(v4313);
                                    v4369 = saturate(v4317);
                                }
                                else
                                {
                                    v4354 = 0.0f;
                                    v4355 = 0.0f;
                                    v4356 = 0.0f;
                                    v4357 = 0.0f;
                                    v4358 = 0.0f;
                                    v4359 = 0.0f;
                                    v4360 = 0.0f;
                                    v4361 = 0.0f;
                                    v4362 = 0.0f;
                                    v4363 = 0.0f;
                                    v4364 = 0.0f;
                                    v4365 = 0.0f;
                                    v4366 = 0.0f;
                                    v4367 = 0.0f;
                                    v4368 = 0.0f;
                                    v4369 = 0.0f;
                                }
                            }
                            else
                            {
                                v4354 = 0.0f;
                                v4355 = 0.0f;
                                v4356 = 0.0f;
                                v4357 = 0.0f;
                                v4358 = 0.0f;
                                v4359 = 0.0f;
                                v4360 = 0.0f;
                                v4361 = 0.0f;
                                v4362 = 0.0f;
                                v4363 = 0.0f;
                                v4364 = 0.0f;
                                v4365 = 0.0f;
                                v4366 = 0.0f;
                                v4367 = 0.0f;
                                v4368 = 0.0f;
                                v4369 = 0.0f;
                            }
                            bool v4370 = 0.0f < v4359;
                            if (v4370)
                            {
                                float v4375 = v4369 * v2210;
                                float v4377 = 1.0f - v1641;
                                float v4378 = v4377 * v4377;
                                float v4380 = (v4378 * v4378) * v4377;
                                float v4381 = v4368 * v4368;
                                float v4382 = v2210 + v2210;
                                float v4383 = v4381 * v4382;
                                float v4384 = 1.0f - v4367;
                                float v4385 = v4384 * v4384;
                                float v4386 = v4385 * v4385;
                                float v4388 = mad(v2210, 0.5f, -1.0f);
                                float v4392 = v4386 * v4384;
                                float v4397 = v2210 * v2210;
                                float v4400 = mad(v4392, v4388, 1.0f) * mad(v4388, v4380, 1.0f);
                                float v4402 = (asfloat(0x3a83126fu) + v4366) * v4397;
                                float v4404 = mad((mad(v2210, asfloat(0x3f3bc212u), asfloat(0xc02784cbu))), v2210, asfloat(0x403168f1u));
                                float v4408 = v4363 * v2211;
                                float v4410 = mad((sqrt((mad((v4363 * v4363), (mad((-v2210), v2210, 1.0f)), v4397)))), v1641, v4408);
                                float v4415 = mad((mad(v4363, asfloat(0x4090924fu), asfloat(0xc15b4140u))), v4363, asfloat(0x417e370du));
                                float v4417 = mad((mad(v4415, v4363, asfloat(0xc111d1a2u))), v4363, asfloat(0x404615a0u));
                                float v4418 = mad((mad((mad(v4381, v4382, -1.0f) * v4380), v4392, mad(v4386, v4384, v4380))), v4383, v4400);
                                float v4419 = ((asfloat(0xbfbacd9fu) * v2210) * (mad(v4404, v2210, asfloat(0xbe4fa051u)))) * v4363;
                                float v4421 = exactRcp((mad(v4375, v4375, (mad((-v4369), v4369, 1.0f)))));
                                float v4422 = v2210 * v4421;
                                float v4426 = exactRcp(v4410);
                                float v4427 = v4426 * 0.5f;
                                float v4429 = 1.0f - v4366;
                                float v4430 = v4429 * v4429;
                                float v4432 = (v4430 * v4430) * v4429;
                                bool v4433 = v4402 == 0.0f;
                                float v4434 = exactRcp((mad((0.25f * v4365), mad(3.0f, v2210, v4365), v4402)));
                                float v4435 = v4402 * v4434;
                                float v4440 = mad(v4432, (v1645 - v719), v719);
                                float v4441 = (((v4422 * v4422) * (asfloat(0x3ea2f983u) * v4363)) * v4427) * (v4433 ? 0.0f : v4435);
                                float v4442 = exactRcp(mad(v4419, v4417, 1.0f));
                                float v4443 = -1.0f + v4442;
                                float v4446 = mad(v4432, (v1645 - v721), v721);
                                float v4454 = mad(v4432, (v1645 - v720), v720);
                                float v4461 = 1.0f - v4454;
                                float v4462 = asfloat(0x3ea2f983u) * ((mad(asfloat(0xbeaced5au), v2210, 1.0f)) * v4418);
                                float v4466 = 1.0f - v4440;
                                float v4470 = 1.0f - v4446;
                                v4483 = (mad((v4362 * ((v4440 * v4441) * mad(v4443, v719, 1.0f))), v4354, v2160));
                                v4484 = (mad((v4361 * ((v4454 * v4441) * mad(v4443, v720, 1.0f))), v4354, v2161));
                                v4485 = (mad((v4360 * ((v4446 * v4441) * mad(v4443, v721, 1.0f))), v4354, v2162));
                                v4486 = (mad((v678 * v4466), v4358, v2163));
                                v4487 = (mad((v4364 * v4355), (v4462 * v4466), v2164));
                                v4488 = (mad((v679 * v4461), v4358, v2165));
                                v4489 = (mad((v4356 * v4355), (v4462 * v4470), v2166));
                                v4490 = (mad((v680 * v4470), v4358, v2167));
                                v4491 = (mad((v4357 * v4355), (v4462 * v4461), v2168));
                            }
                            else
                            {
                                v4483 = v2160;
                                v4484 = v2161;
                                v4485 = v2162;
                                v4486 = v2163;
                                v4487 = v2164;
                                v4488 = v2165;
                                v4489 = v2166;
                                v4490 = v2167;
                                v4491 = v2168;
                            }
                        }
                        else
                        {
                            v4483 = v2160;
                            v4484 = v2161;
                            v4485 = v2162;
                            v4486 = v2163;
                            v4487 = v2164;
                            v4488 = v2165;
                            v4489 = v2166;
                            v4490 = v2167;
                            v4491 = v2168;
                        }
                        bool v4492 = v2169 == v2172;
                        if (v4492)
                        {
                            break;
                        }
                        else
                        {
                            uint v4494 = v2172 ^ v2169;
                            uint v4495 = v2159 + 1u;
                            bool v4496 = v4495 < 128u;
                            if (v4496)
                            {
                                v2159 = v4495;
                                v2160 = v4483;
                                v2161 = v4484;
                                v2162 = v4485;
                                v2163 = v4486;
                                v2164 = v4487;
                                v2165 = v4488;
                                v2166 = v4489;
                                v2167 = v4490;
                                v2168 = v4491;
                                v2169 = v4494;
                                continue;
                            }
                            else
                            {
                                discard;
                                color = 0.0f;
                                matte = 0u;
                                return;
                            }
                        }
                    }
                    v4500 = v4483;
                    v4501 = v4484;
                    v4502 = v4485;
                    v4503 = v4486;
                    v4504 = v4487;
                    v4505 = v4488;
                    v4506 = v4489;
                    v4507 = v4490;
                    v4508 = v4491;
                }
                bool v4509 = v2152 > v2137;
                if (v4509)
                {
                    break;
                }
                else
                {
                    uint v4511 = v2141 + 1u;
                    bool v4512 = v4511 < 128u;
                    if (v4512)
                    {
                        v2141 = v4511;
                        v2142 = v4500;
                        v2143 = v4501;
                        v2144 = v4502;
                        v2145 = v4503;
                        v2146 = v4504;
                        v2147 = v4505;
                        v2148 = v4506;
                        v2149 = v4507;
                        v2150 = v4508;
                        v2151 = v2152;
                        continue;
                    }
                    else
                    {
                        discard;
                        color = 0.0f;
                        matte = 0u;
                        return;
                    }
                }
            }
            v4517 = v4500;
            v4518 = v4501;
            v4519 = v4502;
            v4520 = v4503;
            v4521 = v4504;
            v4522 = v4505;
            v4523 = v4506;
            v4524 = v4507;
            v4525 = v4508;
        }
    }
    else
    {
        v4517 = v2057;
        v4518 = v2058;
        v4519 = v2059;
        v4520 = 0.0f;
        v4521 = v2120;
        v4522 = 0.0f;
        v4523 = v2121;
        v4524 = 0.0f;
        v4525 = v2122;
    }
    float4 v4528 = float4(exposure.Load<float2>(((shifts >> 16u) & 12u)), 0.0f, 0.0f);
    float v4529 = v4528.x;
    float v4530 = v4528.y;
    float4 v4533 = float4(view.Load<float2>((76u + (shifts & 12u))), 0.0f, 0.0f);
    float v4536 = v4533.x * v157;
    float v4537 = v4533.y * v147;
    float4 v4540 = t2_33.SampleLevel(smp1, float2(v1641, v656), 0.0f);
    float v4541 = v4540.x;
    float v4542 = v4540.y;
    float v4543 = v4540.z;
    float4 v4548 = t2_21.SampleLevel(smp4, float2(v4536, v4537), 0.0f);
    float v4549 = v4548.x;
    float v4550 = v4548.y;
    float v4551 = v4548.z;
    float4 v4554 = t2_32.SampleLevel(smp0, float2(v4536, v4537), 0.0f);
    float v4558 = -v4541;
    float v4559 = -v4542;
    float v4561 = v1645 - v719;
    float v4564 = v1645 - v720;
    float v4567 = v1645 - v721;
    float v4571 = exactRcp(v4542);
    float v4572 = -1.0f + v4571;
    float v4574 = -v4529;
    float v4575 = v4529 * v4550;
    float v4577 = v4529 * v4549;
    float v4578 = mad(asfloat(0x3e59999au), v4577, (asfloat(0x3f372474u) * v4575));
    float v4579 = v4529 * v4551;
    float v4580 = mad(asfloat(0x3d93a92au), v4579, v4578);
    float v4592 = mad(mad(v4550, v4574, v4580), v763, v4575);
    float v4598 = mad(mad(v4549, v4574, v4580), v763, v4577);
    float v4601 = mad(mad(v4574, v4551, v4580), v763, v4579);
    float v4602 = v4529 * (((mad(v4558, v4567, mad(v4559, v721, 1.0f))) * v4543) * v4554.x);
    float v4603 = (mad(v4572, v719, 1.0f) * (mad(v4541, v4561, (v4542 * v719)))) * v4601;
    float v4604 = (mad(v4572, v720, 1.0f) * (mad(v4541, v4564, (v4542 * v720)))) * v4592;
    float v4605 = (mad(v4572, v721, 1.0f) * (mad(v4541, v4567, (v4542 * v721)))) * v4598;
    bool v4607 = 1u == (3u & v62);
    uint v4608 = v4607 ? 1u : 0u;
    float v4609 = v4529 * (((mad(v4558, v4564, mad(v4559, v720, 1.0f))) * v4543) * v4554.y);
    float v4610 = v4529 * (((mad(v4558, v4561, mad(v4559, v719, 1.0f))) * v4543) * v4554.z);
    bool v4611 = 65535u == v145;
    if (v4611)
    {
        v4634 = v4608;
    }
    else
    {
        uint v4614 = (shifts >> 18u) & 12u;
        uint v4625 = ((materialIDs.Load(((min(((v145 * 48u) + 12u), (0x7fffffc0u - v4614))) + v4614))) >> 16u) << 5u;
        v4634 = ((((materials.Load(((v4625 + 4u) + ((shifts >> 20u) & 12u)))) >> 1u) & 0x1u) | v4608);
    }
    bool v4635 = 0u != v4634;
    if (v4635)
    {
        uint v4639 = (shifts >> 6u) & 12u;
        float4 v4643 = t1_132.Load<float4>((144u + v4639));
        float v4645 = v4643.y;
        float v4647 = v4643.w;
        float4 v4649 = float4(t1_132.Load<float3>((164u + v4639)), 0.0f);
        float v4650 = v4649.x;
        bool v4653 = v4647 == 0.0f;
        float v4657 = v4647 * (log2((saturate((1.0f - v1641)))));
        float4 v4662 = float4(t1_132.Load<float3>(v4639), 0.0f);
        float v4666 = exactRcp(v4643.x);
        float v4667 = v262 * v4666;
        bool v4668 = v262 == 0.0f;
        float v4672 = mad((v4643.z - v4645), (saturate((v4668 ? 0.0f : v4667))), v4645);
        float v4675 = mad((v4649.y - v4650), (exp2((v4653 ? 0.0f : v4657))), v4650);
        float v4680 = (t1_132.Load<float>((24u + v4639))) * (((saturate((v4649.z + v194))) * v4672) * v4675);
        float v4681 = v4662.z * v4680;
        float v4682 = v4662.x * v4680;
        float v4684 = v4662.y * v4680;
        v4691 = mad(v4684, v4604, v4604);
        v4692 = mad(v4681, v4603, v4603);
        v4693 = mad(v4682, v4605, v4605);
        v4694 = mad(v4682, v4602, v4602);
        v4695 = mad(v4684, v4609, v4609);
        v4696 = mad(v4681, v4610, v4610);
    }
    else
    {
        v4691 = v4604;
        v4692 = v4603;
        v4693 = v4605;
        v4694 = v4602;
        v4695 = v4609;
        v4696 = v4610;
    }
    float v4697 = v4693 + v4519;
    float v4699 = mad(v4694, v1624, (v4694 + v4523));
    float v4701 = mad(v4695, v1624, (v4695 + v4525));
    float v4703 = mad(v4696, v1624, (v4696 + v4521));
    float v4704 = v4691 + v4518;
    float v4705 = v4692 + v4517;
    float v4710 = t1_130.Load<float>((552u + ((shifts >> 2u) & 12u)));
    bool v4711 = v4710 <= 0.0f;
    bool v4713 = 6u == (7u & v62);
    bool v4714 = v4711 || v4713;
    if (v4714)
    {
        v4816 = v4704;
        v4817 = v4697;
        v4818 = v4705;
    }
    else
    {
        uint4 v4717 = uint4(rawView(v777).Load2((v773 + 528u)), 0u, 0u);
        float4 v4728 = t2_34.Load(int3((uint((float(v4717.x) * v4536))), (uint((float(v4717.y) * v4537))), 0u));
        float v4732 = mad(v4728.y, 2.0f, -1.0f);
        float v4734 = mad(v4728.x, 2.0f, -1.0f);
        float v4736 = mad(v4728.z, 2.0f, -1.0f);
        float v4737 = mad(v4736, v4736, (mad(v4734, v4734, (v4732 * v4732))));
        float v4739 = saturate(sqrt(v4737));
        bool v4740 = 1.0f > v4739;
        if (v4740)
        {
            bool v4743 = v4732 == 0.0f;
            float v4744 = rsqrt(v4737);
            float v4745 = v4744 * v4732;
            float v4747 = -v4744;
            bool v4749 = v4734 == 0.0f;
            float v4750 = v4744 * v4734;
            float v4754 = mad(mad(v4747, v4732, v193), v4739, (v4743 ? 0.0f : v4745));
            bool v4755 = v4736 == 0.0f;
            float v4756 = v4744 * v4736;
            float v4758 = mad(mad(v4747, v4734, v174), v4739, (v4749 ? 0.0f : v4750));
            float4 v4760 = float4(rawView(v777).Load<float3>((v773 + 68u)), 0.0f);
            float v4762 = v4760.y;
            float v4764 = mad(mad(v4747, v4736, v194), v4739, (v4755 ? 0.0f : v4756));
            float v4769 = rsqrt((max((mad(v4764, v4764, (mad(v4758, v4758, (v4754 * v4754))))), asfloat(0x00800000u))));
            float v4775 = max(asfloat(0x3dcccccdu), v656);
            float v4779 = abs((v4775 - v4739));
            float v4781 = mad(asfloat(0x40490fdbu), (v4775 + v4739), (mad(asfloat(0xc0490fdbu), v4779, -0.0f)));
            float v4783 = exactRcp((max(asfloat(0x38d1b717u), v4739)));
            float v4784 = (mad((v4764 * v4769), v670, (mad((v4758 * v4769), v664, ((v4754 * v4769) * v667))))) * v4783;
            float v4787 = mad(v4779, asfloat(0xc0490fdbu), asfloat(0x3fc90fdbu));
            float v4789 = v4760.z - v4762;
            float v4790 = exactRcp(v4789);
            uint v4791 = asuint(v4790);
            uint v4792 = v4791 & 2147483647u;
            bool v4793 = isinf(v4790);
            float v4795 = -(mad((mad((v4784 * v4784), asfloat(0xbf32b8b7u), asfloat(0xbf5f66e8u))), v4784, v4787));
            bool v4796 = v4795 == 0.0f;
            float v4797 = exactRcp(v4781);
            float v4798 = v4795 * v4797;
            float v4804 = (saturate(((v4796 ? 0.0f : v4798) + 1.0f))) - v4762;
            float v4808 = -1.0f + (saturate(((asfloat((v4793 ? v4792 : v4791))) * v4804)));
            float v4810 = mad((max(0.0f, (mad((-v4760.x), v656, v4710)))), v4808, 1.0f);
            v4816 = (v4810 * v4704);
            v4817 = (v4810 * v4697);
            v4818 = (v4810 * v4705);
        }
        else
        {
            v4816 = v4704;
            v4817 = v4697;
            v4818 = v4705;
        }
    }
    float v4819 = v4817 + v4524;
    float v4820 = v4816 + v4522;
    float v4821 = v4818 + v4520;
    if (v4611)
    {
        v4921 = v4820;
        v4922 = v4821;
        v4923 = v4819;
    }
    else
    {
        uint v4824 = (shifts >> 18u) & 12u;
        uint v4836 = (shifts >> 20u) & 12u;
        uint v4838 = ((materialIDs.Load(((min(((v145 * 48u) + 12u), (0x7fffffc0u - v4824))) + v4824))) >> 16u) << 5u;
        uint v4842 = materials.Load(((v4838 + 4u) + v4836));
        float v4845 = asfloat(0x3b808081u) * (float((v4842 >> 24u)));
        float v4847 = (1.0f - (rawView(v777).Load<float>((v773 + 492u)))) * v4845;
        bool v4849 = 0u != asuint(v4847);
        if (v4849)
        {
            float4 v4861 = float4(rawView(v777).Load<float3>((v773 + ((14u + (14u & (v4842 >> 2u))) << 4u))), 0.0f);
            float4 v4871 = rawView(v777).Load<float4>((v773 + 176u));
            float v4873 = v4871.w;
            float4 v4875 = float4(rawView(v777).Load<float3>((v773 + 208u)), 0.0f);
            float v4878 = v4875.z;
            float v4879 = mad(v4875.x, v262, v4875.y);
            float v4880 = (materials.Load<float>(((v4838 + 20u) + v4836))) + v373;
            float v4881 = mad(v4871.x, (scene.Load<float>((1544u + ((shifts & 3u) << 2u)))), v4880);
            float v4886 = mad(v4881, asfloat(0x3e22f983u), (-(trunc((asfloat(0x3e22f983u) * v4881)))));
            float v4891 = abs((sin(((v4886 - round(v4886)) * asfloat(0x40c90fdbu)))));
            float v4895 = exactRcp((max(asfloat(0x3c23d70au), (mad(v4891, (1.0f - v4878), v4878)))));
            float v4896 = v4891 * v4895;
            float v4901 = saturate(((v4879 * v4879) * mad(-2.0f, v4879, 3.0f)));
            float v4909 = mad(asfloat(0x3e59999au), v4699, (asfloat(0x3f372474u) * v4701));
            float v4911 = max(asfloat(0x3e4ccccdu), (mad(asfloat(0x3d93a92au), v4703, v4909)));
            v4921 = (mad((v4873 * (((v4861.y * v4847) * v4896) * v4901)), v4911, v4820));
            v4922 = (mad((v4873 * (((v4861.z * v4847) * v4896) * v4901)), v4911, v4821));
            v4923 = (mad((v4873 * (((v4861.x * v4847) * v4896) * v4901)), v4911, v4819));
        }
        else
        {
            v4921 = v4820;
            v4922 = v4821;
            v4923 = v4819;
        }
    }
    float v4926 = rawView(v777).Load<float>((v773 + 64u));
    float v4928 = mad(asfloat(0x3e59999au), v4699, (asfloat(0x3f372474u) * v4701));
    float v4929 = mad(asfloat(0x3d93a92au), v4703, v4928);
    float v4936 = v4530 * (mad((v4929 - v4703), v763, v4703));
    float v4939 = v4530 * (mad((v4929 - v4699), v763, v4699));
    float v4943 = v4530 * (mad((v4929 - v4701), v763, v4701));
    float v4944 = min(65504.0f, v4943);
    float v4949 = v4530 * v4921;
    float v4951 = v4530 * v4923;
    float v4953 = v4530 * v4922;
    float v4955 = min(65504.0f, v4936);
    uint v4958 = f32tof16(v4955);
    float v4964 = asfloat(0x3f372474u) * mad(v4926, v4943, v4949);
    float v4965 = mad(asfloat(0x3e59999au), mad(v4926, v4939, v4951), v4964);
    float v4966 = mad(asfloat(0x3d93a92au), mad(v4926, v4936, v4953), v4965);
    uint v4970 = 4290772992u & (((asuint(v87) & 4294901760u) | (f32tof16(min(65504.0f, v4939)))) << 17u);
    uint v4972 = ((((asuint(v4955) & 4294901760u) | v4958) & 4294901760u) | ((v4958 & 65535u) >> 3u)) & 4092u;
    uint v4973 = ((4190208u & (((asuint(v4944) & 4294901760u) | f32tof16(v4944)) << 7u)) | v4970) | v4972;
    float v4974 = mad(v4939, v85, v4951);
    color.x = v4974;
    float v4975 = mad(v4943, v86, v4949);
    color.y = v4975;
    float v4976 = mad(v4936, v87, v4953);
    color.z = v4976;
    color.w = v4966;
    matte = v4973;
    return;
}
