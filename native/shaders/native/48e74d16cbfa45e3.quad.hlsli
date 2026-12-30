// Build with build_ada_lighting.py to retain form-0 FMad contraction.
// Tiled lighting with the packed quad-mask root layout and bundled
// descriptors. SSA numbers refer to the masked listing. Keep scalar
// reciprocal rounding, mask discard and both 128-iteration watchdogs.
cbuffer CB0 : register(b0, space0) { uint4 root[5]; };
cbuffer CB129 : register(b129, space1) { float4 cb129[4096]; };
cbuffer CB128 : register(b128, space1) { float4 frame[4096]; };
cbuffer CB130 : register(b130, space1) { float4 cb130[4096]; };
SamplerState smp0 : register(s0, space0);
SamplerState smp1 : register(s1, space0);
SamplerState smp2 : register(s2, space0);
SamplerState smp3 : register(s3, space0);
SamplerState smp4 : register(s4, space0);
ByteAddressBuffer view : register(t129, space1);
ByteAddressBuffer scene : register(t128, space1);
ByteAddressBuffer descriptors : register(t252, space1);
ByteAddressBuffer t1_131 : register(t131, space1);
ByteAddressBuffer t1_130 : register(t130, space1);
Texture2D<float4> t2_31 : register(t31, space2);
Texture2D<float4> t2_27 : register(t27, space2);
Texture2D<float4> t2_17 : register(t17, space2);
Texture2D<float4> t2_24 : register(t24, space2);
Texture2D<uint4> t2_20 : register(t20, space2);
Texture2D<float4> t2_26 : register(t26, space2);
Texture2D<float4> t2_22 : register(t22, space2);
ByteAddressBuffer materialIDs : register(t5, space2);
ByteAddressBuffer materials : register(t4, space2);
Texture2D<float4> t2_35 : register(t35, space2);
Texture2D<float4> t2_23 : register(t23, space2);
Texture2D<float4> t2_25 : register(t25, space2);
Texture2D<float4> t2_21 : register(t21, space2);
Texture2D<float4> t2_33 : register(t33, space2);
Texture2D<float4> t2_18 : register(t18, space2);
Texture2D<float4> t2_16 : register(t16, space2);
Texture2D<float4> t2_34 : register(t34, space2);
Texture2D<float4> t2_36 : register(t36, space2);
Texture2D<float4> t2_13 : register(t13, space2);
Texture2D<float4> t2_15 : register(t15, space2);
Texture2D<float4> t2_14 : register(t14, space2);
ByteAddressBuffer t2_8 : register(t8, space2);
Texture1D<float4> t2_32 : register(t32, space2);
Texture3D<uint4> lightGrid : register(t12, space2);
ByteAddressBuffer lights : register(t0, space2);
ByteAddressBuffer shadowSlots : register(t3, space2);
Texture2D<uint4> shadowTiles : register(t10, space2);
Texture2D<uint4> shadowAtlas : register(t11, space2);
ByteAddressBuffer t2_1 : register(t1, space2);
Texture2D<float4> t2_9 : register(t9, space2);
ByteAddressBuffer t2_2 : register(t2, space2);
ByteAddressBuffer exposure : register(t6, space2);
Texture2D<float4> t2_29 : register(t29, space2);
Texture2D<float4> t2_19 : register(t19, space2);
Texture2D<float4> t2_28 : register(t28, space2);
ByteAddressBuffer t2_7 : register(t7, space2);
Texture2D<float4> t2_30 : register(t30, space2);
ByteAddressBuffer rawView(uint slot) { ByteAddressBuffer b = ResourceDescriptorHeap[slot]; return b; }
TextureCube<float4> cubeView(uint slot) { TextureCube<float4> t = ResourceDescriptorHeap[slot]; return t; }
Texture2D<float4> texView(uint slot) { Texture2D<float4> t = ResourceDescriptorHeap[slot]; return t; }
float exactRcp(float x) { precise float r = 1.0f / x; return r; }

#include "tiled_quad_shadow.hlsli"

void main(noperspective float4 position : SV_Position, out float4 color : SV_Target0, out uint matte : SV_Target1)
{
    float v335, v693, v694, v695, v740, v1064, v1065, v1066, v1067, v1070;
    float v1071, v1072, v1073, v1079, v1080, v1081, v1082, v1085, v1086, v1087;
    float v1088, v1089, v1090, v1330, v1331, v1334, v1335, v1398, v1399, v1400;
    float v1421, v1422, v1423, v1424, v1425, v1426, v1427, v1428, v1429, v1439;
    float v1440, v1441, v1442, v1443, v1444, v1445, v1446, v1447, v1489, v1490;
    float v1491, v1492, v1628, v1653, v1660, v1881, v1937, v2124;
    float v2125, v2126, v2522, v2523, v2524, v3106, v3107, v3108, v3135, v3136;
    float v3137, v3138, v3139, v3140, v3141, v3142, v3143, v3144, v3145, v3146;
    float v3147, v3148, v3149, v3150, v3152, v3153, v3154, v3155, v3156, v3157;
    float v3158, v3159, v3160, v3161, v3162, v3163, v3164, v3165, v3166, v3167;
    float v3379, v3380, v3381, v3428, v3429, v3430, v3431, v3432, v3433, v3434;
    float v3435, v3436, v3437, v3438, v3439, v3440, v3441, v3442, v3443, v3444;
    float v3445, v3446, v3447, v3503, v3504, v3505, v3524, v3525, v3526, v3527;
    float v3548, v3549, v3550, v3563, v3564, v3565, v3620, v3621, v3622, v3623;
    float v3624, v3625, v3641, v3642, v3643, v3644, v3645, v3646, v3647, v3648;
    float v3649, v3650, v3651, v3652, v3653, v3654, v3655, v3656, v3770, v3771;
    float v3772, v3773, v3774, v3775, v3776, v3777, v3778, v3787, v3788, v3789;
    float v3790, v3791, v3792, v3793, v3794, v3795, v3804, v3805, v3806, v3807;
    float v3808, v3809, v3810, v3811, v3812, v3980, v3981, v3982, v3983, v3984;
    float v3985, v4107, v4108, v4109, v4212, v4213, v4214;
    uint v211, v242, v245, v285, v311, v324, v475, v476, v477, v478;
    uint v479, v480, v510, v511, v512, v513, v514, v515, v556, v557;
    uint v558, v559, v560, v561, v1068, v1069, v1083, v1084, v1091, v1092;
    uint v1093, v1094, v1420, v1430, v1438, v1448, v1592, v1626, v1627, v1675;
    uint v3923;

    uint zero = root[4u].x;
    uint pixelX = uint(position.x);
    uint pixelY = uint(position.y);
    uint lane = (pixelX & 1u) | ((pixelY & 1u) << 1u);
    if (((root[3u + zero].w >> lane) & 1u) == 0u) discard;
    uint4 v23 = root[2u + zero];
    float v25 = float(pixelY);
    float v26 = float(pixelX);
    float v27 = 0.5f + v26;
    float4 v31 = t2_31.Load(int3(pixelX, pixelY, 0u));
    float v32 = v31.x;
    uint shifts = root[4u + zero].y;
    uint v41 = shifts & 12u;
    float4 v43 = view.Load<float4>((68u + v41));
    float v44 = v43.x;
    float v45 = v43.y;
    float v46 = v43.z;
    float v47 = v43.w;
    uint v51 = (shifts & 3u) << 2u;
    uint4 v53 = uint4(scene.Load2((900u + v51)), 0u, 0u);
    float v59 = mad((v27 + v27), v46, -1.0f);
    float4 v63 = t2_27.Load(int3(pixelX, pixelY, 0u));
    uint v70 = asuint(((t2_17.Load(int3(pixelX, pixelY, 0u))).y));
    uint v72 = min((v53.y + 0xffffffffu), (pixelY >> 4u));
    float4 v76 = t2_24.Load(int3(pixelX, pixelY, 0u));
    float v77 = v76.x;
    float v78 = v76.y;
    float v79 = v76.z;
    uint v83 = (t2_20.Load(int3((min((v53.x + 0xffffffffu), pixelX)), v72, 0u))).x;
    float v87 = (t2_26.Load(int3(pixelX, pixelY, 0u))).x;
    float4 v90 = t2_22.Load(int3(pixelX, pixelY, 0u));
    float v91 = v90.x;
    float v92 = v90.y;
    float v93 = v90.z;
    float v94 = v90.w;
    float4 v96 = float4(view.Load<float3>((16u + v41)), 0.0f);
    float4 v101 = view.Load<float4>((28u + v41));
    float4 depthRow = view.Load<float4>((44u + v41));
    bool v111 = ((scene.Load((1804u + v51))) & 2097152u) == 0u;
    uint v118 = ((uint((255.0f * v31.z))) << 8u) | (uint((255.0f * v31.y)));
    float v125 = float((((((uint((255.0f * v31.w))) << 16u) | v118) >> 12u) & 0xfffu));
    float v126 = mad(asfloat(0x3a000801u), (float((4095u & v118))), -1.0f);
    float v127 = mad(asfloat(0x3a000801u), v125, -1.0f);
    bool v130 = 0.0f <= v127;
    float v132 = (1.0f - abs(v126)) - abs(v127);
    uint v135 = asuint((saturate((-v132))));
    uint v138 = v135 ^ 2147483648u;
    bool v140 = 0.0f <= v126;
    float v145 = (asfloat((v130 ? v138 : v135))) + v127;
    float v147 = 0.5f + v25;
    float v150 = (asfloat((v140 ? v138 : v135))) + v126;
    float v157 = mad((-(v147 + v147)), v47, 1.0f);
    float v158 = (v78 * v78) * (mad((-v78), v78, 2.0f));
    uint v160 = ((uint((255.0f * v63.w))) << 8u) | (uint((255.0f * v63.z)));
    float v168 = rsqrt((max((mad(v132, v132, (mad(v150, v150, (v145 * v145))))), asfloat(0x00800000u))));
    float v172 = mad(v101.x, v59, mad(v101.y, v157, v101.z));
    float v173 = mad(v101.w, v59, mad(depthRow.x, v157, depthRow.y));
    float v174 = mad(v96.x, v59, mad(v157, v96.y, v96.z));
    float v175 = (v79 * v79) * (mad((-v79), v79, 2.0f));
    float v176 = (v77 * v77) * (mad((-v77), v77, 2.0f));
    float v177 = v168 * v132;
    float v178 = v145 * v168;
    float v179 = v150 * v168;
    if (v111)
    {
        v245 = 0u;
    }
    else
    {
        uint v201 = 7u & v70;
        bool v202 = 2u == v201;
        if (v202)
        {
            v211 = (asuint((float((((uint((255.0f * v94))) >> 7u) & 0x1u)))));
        }
        else
        {
            v211 = v201;
        }
        if (v202)
        {
            v242 = v211;
        }
        else
        {
            bool v214 = 0u == v211;
            bool v215 = 1u == (3u & v70);
            bool v216 = v215 || v214;
            if (v216)
            {
                uint v222 = (shifts >> 18u) & 12u;
                uint v229 = ((materialIDs.Load(((min(((v160 * 48u) + 12u), (0x7fffffc0u - v222))) + v222))) >> 16u) << 5u;
                float v238 = asfloat(0x3b808081u) * (float(((materials.Load(((v229 + 24u) + ((shifts >> 20u) & 12u)))) & 255u)));
                v242 = asuint(v238);
            }
            else
            {
                v242 = 0u;
            }
        }
        v245 = v242;
    }
    bool v253 = 0u != (v83 & (1u << (15u & pixelY)));
    float4 v258 = depthRow;
    float v259 = v258.z;
    float v260 = v258.w;
    float v261 = v260 - v259;
    float v262 = v260 * v259;
    float v265 = exactRcp((mad(v261, (asfloat((2147483647u & asuint(v87)))), v259)));
    float v266 = v262 * v265;
    bool v267 = v262 == 0.0f;
    float v268 = v267 ? 0.0f : v266;
    float v269 = v268 * v173;
    if (v253)
    {
        uint v274 = (asuint(frame[(147u + zero)])).x;
        float v275 = asfloat(v274);
        bool v276 = v275 < -1.0f;
        bool v277 = v275 > -1.0f;
        bool v278 = v276 || v277;
        if (v278)
        {
            v285 = v274;
        }
        else
        {
            v285 = ((asuint(frame[(116u + zero)])).w);
        }
        float v292 = (cb129[(12u + zero)]).z;
        float v294 = (t2_35.Load(int3(pixelX, pixelY, 0u))).x;
        float v296 = (t2_23.Load(int3(pixelX, pixelY, 0u))).x;
        bool v297 = 0.0f < v294;
        bool v298 = 0.0f < v296;
        bool v299 = v298 || v297;
        if (v299)
        {
            bool v302 = v296 > v294;
            if (v302)
            {
                v311 = (scene.Load((880u + ((shifts & 3u) << 2u))));
            }
            else
            {
                v311 = 3296329728u;
            }
            if (v302)
            {
                v324 = v311;
            }
            else
            {
                float v316 = exactRcp(mad(v261, v294, depthRow.z));
                float v317 = v262 * v316;
                float v319 = -v292;
                v324 = (asuint((mad((v267 ? 0.0f : v317), v173, v319))));
            }
        }
        else
        {
            v324 = 3296329728u;
        }
        float v325 = asfloat(v324);
        bool v326 = -1000.0f < v325;
        bool v327 = -1000.0f > v325;
        bool v328 = v326 || v327;
        v335 = (max(((v292 - v269) + (asfloat((v328 ? v324 : v285)))), asfloat(0x38d1b717u)));
    }
    else
    {
        v335 = 0.0f;
    }
    float v338 = v268 * v174;
    float v339 = v268 * v172;
    float4 v341 = cb129[(12u + zero)];
    uint4 v345 = asuint(frame[(115u + zero)]);
    uint v346 = v345.x;
    uint v347 = v345.y;
    uint v348 = v345.z;
    uint v349 = v345.w;
    uint4 v351 = asuint(frame[(116u + zero)]);
    uint v352 = v351.x;
    uint v353 = v351.y;
    uint v354 = v351.z;
    float v355 = v338 - v341.x;
    float v356 = v339 - v341.y;
    bool v358 = (v349 & 8u) == 0u;
    if (v358)
    {
        v475 = v348;
        v476 = v347;
        v477 = v346;
        v478 = v352;
        v479 = v353;
        v480 = v354;
    }
    else
    {
        float4 v371 = cb130[(0u + zero)];
        float4 v377 = cb130[(1u + zero)];
        float v378 = v377.x;
        float v379 = v377.y;
        float v380 = v377.z;
        float v381 = v377.w;
        float v382 = exactRcp(v380);
        float v383 = v355 - v378;
        float v385 = v355 - v371.x;
        float v387 = exactRcp(v381);
        float v388 = v380 * 0.5f;
        float v389 = v381 * 0.5f;
        float v390 = exactRcp(v371.z);
        float v391 = v383 * v382;
        bool v392 = v383 == 0.0f;
        float v393 = v392 ? 0.0f : v391;
        float v394 = exactRcp(v371.w);
        float v396 = mad((-(v356 - v379)), v387, 1.0f);
        float v397 = v385 * v390;
        bool v398 = v385 == 0.0f;
        float v399 = v398 ? 0.0f : v397;
        float v400 = exactRcp(v388);
        float v403 = mad((-(v356 - v371.y)), v394, 1.0f);
        float4 v404 = t2_25.SampleLevel(smp0, float2(v393, v396), 0.0f);
        float v405 = v404.x;
        float v406 = v404.y;
        float v407 = v404.z;
        float v408 = v404.w;
        float v409 = exactRcp(v389);
        float4 v412 = t2_21.SampleLevel(smp0, float2(v399, v403), 0.0f);
        float4 v417 = t2_33.SampleLevel(smp0, float2(v393, v396), 0.0f);
        float v418 = v417.x;
        float v419 = v417.y;
        float v420 = v417.z;
        float v421 = v417.w;
        float4 v422 = t2_18.SampleLevel(smp0, float2(v399, v403), 0.0f);
        float v428 = abs(((v355 - v388) - v378));
        float v429 = v428 * v400;
        bool v430 = v428 == 0.0f;
        float v433 = abs(((v356 - v389) - v379));
        float v434 = v433 * v409;
        bool v435 = v433 == 0.0f;
        float v437 = saturate((v435 ? 0.0f : v434));
        float v440 = asfloat(0x40a00001u) * (asfloat(0xbf4ccccdu) + (max((saturate((v430 ? 0.0f : v429))), v437)));
        float v441 = saturate(v440);
        float v444 = (v441 * v441) * mad(-2.0f, v441, 3.0f);
        float v455 = mad(v444, (v412.w - v408), v408);
        float v459 = mad(v444, (v422.w - v421), v421);
        v475 = (asuint(((mad(v444, (v412.z - v407), v407)) * v455)));
        v476 = (asuint(((mad(v444, (v412.y - v406), v406)) * v455)));
        v477 = (asuint(((mad(v444, (v412.x - v405), v405)) * v455)));
        v478 = (asuint(((mad(v444, (v422.x - v418), v418)) * v459)));
        v479 = (asuint(((mad(v444, (v422.y - v419), v419)) * v459)));
        v480 = (asuint(((mad(v444, (v422.z - v420), v420)) * v459)));
    }
    bool v482 = (v349 & 40u) != 40u;
    if (v482)
    {
        v510 = v475;
        v511 = v476;
        v512 = v477;
        v513 = v478;
        v514 = v479;
        v515 = v480;
    }
    else
    {
        v510 = (asuint((asfloat(v348) * asfloat(v475))));
        v511 = (asuint((asfloat(v347) * asfloat(v476))));
        v512 = (asuint((asfloat(v346) * asfloat(v477))));
        v513 = (asuint((asfloat(v352) * asfloat(v478))));
        v514 = (asuint((asfloat(v353) * asfloat(v479))));
        v515 = (asuint((asfloat(v354) * asfloat(v480))));
    }
    bool v517 = (v349 & 16u) == 0u;
    if (v517)
    {
        v556 = v510;
        v557 = v511;
        v558 = v512;
        v559 = v513;
        v560 = v514;
        v561 = v515;
    }
    else
    {
        float4 v520 = frame[(112u + zero)];
        float v524 = v520.w;
        float4 v526 = frame[(113u + zero)];
        float v530 = asfloat(v512);
        float v532 = asfloat(v511);
        float v534 = asfloat(v510);
        float v536 = asfloat(v513);
        float v538 = asfloat(v514);
        float v540 = asfloat(v515);
        v556 = (asuint((mad(v524, (v520.z - v534), v534))));
        v557 = (asuint((mad(v524, (v520.y - v532), v532))));
        v558 = (asuint((mad(v524, (v520.x - v530), v530))));
        v559 = (asuint((mad(v524, (v526.x - v536), v536))));
        v560 = (asuint((mad(v524, (v526.y - v538), v538))));
        v561 = (asuint((mad(v524, (v526.z - v540), v540))));
    }
    bool v567 = v174 == 0.0f;
    bool v568 = v172 == 0.0f;
    bool v569 = v173 == 0.0f;
    float v572 = max(asfloat(v559), asfloat(v558));
    float v574 = max(0.0f, (15.0f * v93));
    float v575 = mad(v91, 0.05859375f, 0.001953125f);
    float v576 = mad(v92, 0.9375f, 0.03125f);
    float v577 = floor(v574);
    float v583 = max(asfloat(v560), asfloat(v557));
    float v586 = max(asfloat(v561), asfloat(v556));
    float4 v592 = float4(scene.Load<float3>((1588u + ((shifts & 3u) << 2u))), 0.0f);
    float4 v596 = t2_16.SampleLevel(smp1, float2(mad(0.0625f, v577, v575), v576), 0.0f);
    float v597 = v596.x;
    float v598 = v596.y;
    float v599 = v596.z;
    float v600 = frac(v574);
    bool v601 = v600 >= 1.0f;
    float v602 = v601 ? asfloat(0x3f7fffffu) : v600;
    float4 v604 = t2_16.SampleLevel(smp1, float2((mad(0.0625f, (1.0f + v577), v575)), v576), 0.0f);
    float v609 = rsqrt((mad(v173, v173, (mad(v174, v174, (v172 * v172))))));
    float v611 = mad(16.5f, v175, (mad(16.5f, v176, (16.5f * v158))));
    float v612 = v609 * v172;
    float v613 = v568 ? 0.0f : v612;
    float v614 = v609 * v174;
    float v615 = v567 ? 0.0f : v614;
    float v617 = saturate(((1.0f - v32) + v592.x));
    float v618 = v609 * v173;
    float v619 = v569 ? 0.0f : v618;
    float v620 = v613 * v178;
    float v626 = mad(v592.z, (v592.y - v617), v617);
    float v630 = (mad(v619, v177, mad(v615, v179, v620))) * 2.0f;
    float v634 = max(asfloat(0x38d1b717u), (abs((mad((-v619), v177, (mad((-v615), v179, (-v620))))))));
    float v636 = max(asfloat(0x3a83126fu), (v626 * v626));
    float v639 = v634 * v634;
    float v641 = mad(v609, v174, (-(v630 * v179)));
    float v646 = mad(v609, v172, (-(v630 * v178)));
    float v648 = mad(v609, v173, (-(v630 * v177)));
    float v650 = sqrt((mad(v639, (mad((-v636), v636, 1.0f)), (v636 * v636))));
    float v658 = saturate((asfloat(0x3f8b2164u) * (asfloat(0xbda3d70au) + v626)));
    float v659 = asfloat(0x3ea2f983u) * (mad((v604.x - v597), v602, v597));
    float v660 = asfloat(0x3ea2f983u) * (mad((v604.y - v598), v602, v598));
    float v661 = asfloat(0x3ea2f983u) * (mad((v604.z - v599), v602, v599));
    bool v662 = 0.0f < v335;
    if (v662)
    {
        float v665 = sqrt(v176);
        float v666 = sqrt(v158);
        float v667 = sqrt(v175);
        float v670 = exactRcp((mad(asfloat(0xbea8f5c4u), v665, asfloat(0x40151eb8u))));
        float v672 = exactRcp((mad(asfloat(0xbea8f5c4u), v666, asfloat(0x40151eb8u))));
        float v673 = mad(asfloat(0x40151eb8u), v665, asfloat(0xbea8f5c4u));
        float v674 = mad(asfloat(0x40151eb8u), v666, asfloat(0xbea8f5c4u));
        float v675 = exactRcp((mad(asfloat(0xbea8f5c4u), v667, asfloat(0x40151eb8u))));
        float v676 = mad(asfloat(0x40151eb8u), v667, asfloat(0xbea8f5c4u));
        float v677 = v673 * v670;
        bool v678 = v673 == 0.0f;
        float v680 = saturate((v678 ? 0.0f : v677));
        float v681 = v674 * v672;
        bool v682 = v674 == 0.0f;
        float v684 = saturate((v682 ? 0.0f : v681));
        float v686 = v676 * v675;
        bool v687 = v676 == 0.0f;
        float v689 = saturate((v687 ? 0.0f : v686));
        v693 = (v689 * v689);
        v694 = (v684 * v684);
        v695 = (v680 * v680);
    }
    else
    {
        v693 = v175;
        v694 = v158;
        v695 = v176;
    }
    uint v697 = v23.x;
    bool v699 = 65535u != v160;
    if (v699)
    {
        uint v705 = (shifts >> 18u) & 12u;
        uint v712 = ((materialIDs.Load(((min(((v160 * 48u) + 12u), (0x7fffffc0u - v705))) + v705))) >> 16u) << 5u;
        bool v720 = 1u == (((materials.Load(((v712 + 4u) + ((shifts >> 20u) & 12u)))) >> 2u) & 0x1u);
        if (v720)
        {
            uint v727 = descriptors.Load((((v697 >> 5u) << 2u) + 712u));
            bool v728 = int(v727) < int(0u);
            uint v729 = v727 & 268435455u;
            uint v731 = v727 << 4u;
            uint v736 = (v728 ? v731 : 0u) + 492u;
            v740 = (rawView((min((v728 ? 606783u : v729), 999999u))).Load<float>(v736));
        }
        else
        {
            v740 = 0.0f;
        }
    }
    else
    {
        v740 = 0.0f;
    }
    bool v745 = 1u == ((v70 >> 3u) & 0x1u);
    float v748 = v269 - v341.z;
    float v750 = (t2_34.Load(int3(pixelX, pixelY, 0u))).x;
    uint v755 = descriptors.Load((((v697 >> 5u) << 2u) + 712u));
    bool v756 = int(v755) < int(0u);
    uint v757 = v755 & 268435455u;
    uint v759 = v755 << 4u;
    uint v760 = v756 ? v759 : 0u;
    uint v761 = min((v756 ? 606783u : v757), 999999u);
    float4 v765 = float4(rawView(v761).Load<float2>((v760 + 472u)), 0.0f, 0.0f);
    float v766 = v765.x;
    float v767 = v765.y;
    bool v768 = v767 <= 0.0f;
    bool v769 = v766 <= 0.0f;
    float v771 = max((v745 ? 1.0f : 0.0f), v750);
    bool v772 = v769 && v768;
    if (v772)
    {
        v1334 = 0.0f;
        v1335 = 0.0f;
    }
    else
    {
        float4 v786 = t2_36.GatherRed(smp0, float2((v46 * (1.0f + v26)), (v47 * (1.0f + v25))));
        uint v788 = asuint(v786.x);
        uint v790 = asuint(v786.y);
        uint v792 = asuint(v786.z);
        uint v794 = asuint(v786.w);
        float v801 = saturate((asfloat(0x3d042108u) * (float(((v788 >> 6u) & 0x1fu)))));
        float v804 = saturate((asfloat(0x3d042108u) * (float(((v790 >> 6u) & 0x1fu)))));
        bool v805 = 0.0f < v801;
        bool v807 = 0.0f < v804;
        float v809 = saturate((asfloat(0x3d042108u) * (float(((v792 >> 6u) & 0x1fu)))));
        bool v811 = 0.0f < v809;
        float v814 = saturate((asfloat(0x3d042108u) * (float(((v794 >> 6u) & 0x1fu)))));
        bool v816 = 0.0f < v814;
        float v819 = saturate((asfloat(0x3d042108u) * (float(((v788 >> 11u) & 0x1fu)))));
        float v823 = saturate((asfloat(0x3d042108u) * (float(((v790 >> 11u) & 0x1fu)))));
        float v827 = saturate((asfloat(0x3d042108u) * (float(((v792 >> 11u) & 0x1fu)))));
        float v828 = float(((v794 >> 11u) & 0x1fu));
        float v830 = saturate((asfloat(0x3d042108u) * v828));
        bool v831 = v807 || v805;
        bool v832 = v811 || v831;
        bool v833 = v816 || v832;
        if (v833)
        {
            uint v838 = 4294967294u & pixelY;
            uint v839 = 4294967294u & pixelX;
            uint v841 = uint((v45 + -1.0f));
            uint v842 = uint((v44 + -1.0f));
            float v845 = 0.125f * (max(asfloat(0x3727c5acu), v268));
            uint v847 = min(v842, v839);
            uint v848 = min(v841, (2u + v838));
            uint v849 = min(v842, (2u + v839));
            uint v850 = min(v841, v838);
            float v864 = depthRow.z;
            float v871 = frac((0.5f * v26));
            bool v872 = v871 >= 1.0f;
            float v873 = v872 ? asfloat(0x3f7fffffu) : v871;
            float v874 = frac((0.5f * v25));
            bool v875 = v874 >= 1.0f;
            float v876 = v875 ? asfloat(0x3f7fffffu) : v874;
            float v881 = saturate((asfloat(0x3c820821u) * (float((63u & v794)))));
            float v882 = 1.0f - v873;
            float v883 = 1.0f - v876;
            float v885 = v882 * v876;
            float v887 = v883 * v873;
            float4 v889 = float4(rawView(v761).Load<float2>((v760 + 484u)), 0.0f, 0.0f);
            float v890 = v889.x;
            float v896 = exactRcp((mad(v261, ((t2_13.Load(int3(v849, v848, 0u))).x), v864)));
            float v897 = exactRcp((mad(v261, ((t2_13.Load(int3(v847, v850, 0u))).x), v864)));
            float v898 = exactRcp((mad(v261, ((t2_13.Load(int3(v847, v848, 0u))).x), v864)));
            float v899 = -v268;
            float v901 = exactRcp((mad(v261, ((t2_13.Load(int3(v849, v850, 0u))).x), v864)));
            bool v903 = (abs(mad(v262, v896, v899))) < v845;
            bool v907 = (abs(mad(v262, v897, v899))) < v845;
            float v910 = (v876 * v873) * (v903 ? 1.0f : 0.0f);
            bool v912 = (abs(mad(v262, v898, v899))) < v845;
            float v913 = (saturate((asfloat(0x3c820821u) * (float((63u & v790)))))) * v910;
            float v915 = (v883 * v882) * (v907 ? 1.0f : 0.0f);
            bool v917 = (abs(mad(v262, v901, v899))) < v845;
            float v919 = v912 ? 1.0f : 0.0f;
            float v920 = v885 * v919;
            float v924 = v917 ? 1.0f : 0.0f;
            float v928 = v887 * v924;
            float v930 = mad(v881, v915, (mad((saturate((asfloat(0x3c820821u) * (float((63u & v788)))))), v920, v913)));
            float v934 = mad((saturate((asfloat(0x3c820821u) * (float((63u & v792)))))), v928, v930);
            float v935 = exactRcp((mad(v885, v919, v910) + mad(v887, v924, v915)));
            float v937 = mad(v809, v928, (mad(v814, v915, (mad(v801, v920, (v804 * v910))))));
            float v938 = mad(v827, v928, (mad(v830, v915, (mad(v819, v920, (v823 * v910))))));
            float v939 = v934 * v935;
            bool v940 = v934 == 0.0f;
            float v942 = saturate((v940 ? 0.0f : v939));
            float v943 = -v934;
            float v944 = v943 * v935;
            bool v945 = v943 == 0.0f;
            float v948 = saturate(((v945 ? 0.0f : v944) + 1.0f));
            float v949 = v937 * v935;
            bool v950 = v937 == 0.0f;
            float v953 = v938 * v935;
            bool v954 = v938 == 0.0f;
            float v957 = asfloat(0x3e4ccccdu) + v942;
            float v959 = v948 * (saturate((v954 ? 0.0f : v953)));
            float v960 = v957 * v957;
            float v961 = exactRcp(v960);
            float v964 = mad(v889.y, ((mad(v961, asfloat(0x3d23d70au), asfloat(0xbcea4a8cu))) - v948), v948);
            float v965 = (v766 * (saturate((v950 ? 0.0f : v949)))) * v964;
            float v966 = v767 * v959;
            bool v967 = 0.0f < v965;
            bool v968 = 0.0f < v966;
            bool v969 = v968 || v967;
            if (v969)
            {
                float v981 = (exp2((mad((-v890), v942, -0.5f)))) * v748;
                bool v982 = v748 == 0.0f;
                float v983 = v982 ? 0.0f : v981;
                uint v985 = (shifts & 3u) << 2u;
                float v994 = asfloat(0x40b2d2d8u) * (float(((scene.Load((1520u + v985))) & 63u)));
                float v1000 = saturate(((abs(v179) + -0.5f) * 2.0f));
                float4 v1011 = frame[(118u + zero)];
                float v1012 = v1011.y;
                float v1014 = frac((mad(asfloat(0x3d897143u), (v994 + v26), (asfloat(0x3bbf4590u) * (v994 + v25)))));
                bool v1015 = v1014 >= 1.0f;
                float v1017 = v1000 + (saturate(((abs(v178) + -0.5f) * 2.0f)));
                float v1020 = frac((asfloat(0x4253ee82u) * (v1015 ? asfloat(0x3f7fffffu) : v1014)));
                bool v1021 = v1020 >= 1.0f;
                float v1023 = (v1017 + (saturate(((abs(v177) + -0.5f) * 2.0f)))) * (v1021 ? asfloat(0x3f7fffffu) : v1020);
                float v1024 = asfloat(0x3cc391d1u) * (scene.Load<float>((1544u + v985)));
                bool v1025 = v1023 < v1017;
                bool v1026 = v1023 < v1000;
                bool v1027 = v1026 || v1025;
                float v1031 = v1027 ? v983 : v356;
                float v1033 = v1026 ? v356 : v355;
                float v1036 = mad(v1012, v1031, 0.5f);
                float v1038 = asfloat(0x3d99999au) * mad(v1012, v1031, v1024);
                float v1040 = mad(v1012, v1033, 0.5f) - v1024;
                float4 v1041 = t2_15.SampleLevel(smp2, float2((asfloat(0x3d99999au) * (v1012 * v1033)), v1038), 0.0f);
                float v1042 = v1041.y;
                float v1043 = v1041.z;
                float v1047 = max(0.0f, (log2((mad((((frame[(172u + zero)]).w) * v942), v1011.w, 1.0f)))));
                float v1049 = mad(v1012, v1031, v1043);
                float v1051 = mad(v1012, v1033, v1024) + v1042;
                float v1057 = (t2_14.SampleLevel(smp2, float2(v1051, v1049), v1047)).z;
                float v1058 = ((t2_14.SampleLevel(smp2, float2((v1040 - v1042), (v1036 - v1043)), v1047)).z) + v1057;
                float v1059 = v1058 * 0.5f;
                float v1060 = ((frame[(117u + zero)]).w) * v1059;
                v1064 = (v1060 * v966);
                v1065 = v1059;
                v1066 = v1060;
                v1067 = v1051;
                v1068 = asuint(v1047);
                v1069 = asuint(v1049);
                v1070 = v1040;
                v1071 = v1024;
                v1072 = v1036;
                v1073 = (v1060 * v965);
            }
            else
            {
                v1064 = v966;
                v1065 = v25;
                v1066 = v26;
                v1067 = v356;
                v1068 = asuint(v942);
                v1069 = asuint(v959);
                v1070 = v948;
                v1071 = v964;
                v1072 = v827;
                v1073 = v965;
            }
            v1079 = v1064;
            v1080 = v1065;
            v1081 = v1066;
            v1082 = v1067;
            v1083 = v1068;
            v1084 = v1069;
            v1085 = v1070;
            v1086 = v1071;
            v1087 = v1072;
            v1088 = v937;
            v1089 = v961;
            v1090 = v1073;
            v1091 = asuint(v960);
            v1092 = asuint(v934);
            v1093 = asuint(v935);
            v1094 = asuint(v881);
        }
        else
        {
            v1079 = v828;
            v1080 = v25;
            v1081 = v26;
            v1082 = v356;
            v1083 = pixelX;
            v1084 = pixelY;
            v1085 = v809;
            v1086 = v814;
            v1087 = v827;
            v1088 = v804;
            v1089 = v801;
            v1090 = 0.0f;
            v1091 = v788;
            v1092 = v790;
            v1093 = v792;
            v1094 = v794;
        }
        if (v833)
        {
            v1330 = v1079;
            v1331 = v1090;
        }
        else
        {
            bool v1096 = 0.0f < v823;
            bool v1097 = 0.0f < v819;
            bool v1098 = 0.0f < v1087;
            bool v1099 = 0.0f < v830;
            bool v1100 = v1097 || v1096;
            bool v1101 = v1098 || v1100;
            bool v1102 = v1099 || v1101;
            if (v1102)
            {
                uint v1107 = 4294967294u & v1084;
                uint v1108 = 4294967294u & v1083;
                uint v1110 = uint((v45 + -1.0f));
                uint v1111 = uint((v44 + -1.0f));
                float v1114 = 0.125f * (max(asfloat(0x3727c5acu), v268));
                uint v1116 = min(v1111, v1108);
                uint v1117 = min(v1110, (2u + v1107));
                uint v1118 = min(v1111, (2u + v1108));
                uint v1119 = min(v1110, v1107);
                float v1133 = depthRow.z;
                float v1138 = frac((0.5f * v1081));
                bool v1139 = v1138 >= 1.0f;
                float v1140 = v1139 ? asfloat(0x3f7fffffu) : v1138;
                float v1141 = frac((0.5f * v1080));
                bool v1142 = v1141 >= 1.0f;
                float v1143 = v1142 ? asfloat(0x3f7fffffu) : v1141;
                float v1144 = 1.0f - v1140;
                float4 v1147 = float4(rawView(v761).Load<float2>((v760 + 484u)), 0.0f, 0.0f);
                float v1148 = v1147.x;
                float v1154 = exactRcp((mad(v261, ((t2_13.Load(int3(v1118, v1117, 0u))).x), v1133)));
                float v1155 = 1.0f - v1143;
                float v1156 = v1144 * v1143;
                float v1157 = exactRcp((mad(v261, ((t2_13.Load(int3(v1116, v1119, 0u))).x), v1133)));
                float v1158 = v1155 * v1140;
                float v1160 = exactRcp((mad(v261, ((t2_13.Load(int3(v1116, v1117, 0u))).x), v1133)));
                float v1161 = -v268;
                float v1163 = exactRcp((mad(v261, ((t2_13.Load(int3(v1118, v1119, 0u))).x), v1133)));
                bool v1166 = (abs(mad(v262, v1154, v1161))) < v1114;
                bool v1170 = (abs(mad(v262, v1157, v1161))) < v1114;
                float v1172 = (v1143 * v1140) * (v1166 ? 1.0f : 0.0f);
                bool v1174 = (abs(mad(v262, v1160, v1161))) < v1114;
                float v1179 = (v1155 * v1144) * (v1170 ? 1.0f : 0.0f);
                bool v1181 = (abs(mad(v262, v1163, v1161))) < v1114;
                float v1185 = v1174 ? 1.0f : 0.0f;
                float v1186 = v1156 * v1185;
                float v1188 = (saturate((asfloat(0x3c820821u) * (float((63u & v1092)))))) * v1172;
                float v1192 = v1181 ? 1.0f : 0.0f;
                float v1194 = v1158 * v1192;
                float v1195 = mad((saturate((asfloat(0x3c820821u) * (float((63u & v1091)))))), v1186, v1188);
                float v1201 = mad((saturate((asfloat(0x3c820821u) * (float((63u & v1094)))))), v1179, v1195);
                float v1203 = exactRcp((mad(v1156, v1185, v1172) + mad(v1158, v1192, v1179)));
                float v1205 = mad((saturate((asfloat(0x3c820821u) * (float((63u & v1093)))))), v1194, v1201);
                float v1206 = mad(v1085, v1194, (mad(v1086, v1179, (mad(v1089, v1186, (v1088 * v1172))))));
                float v1207 = mad(v1087, v1194, (mad(v830, v1179, (mad(v819, v1186, (v823 * v1172))))));
                float v1208 = v1205 * v1203;
                bool v1209 = v1205 == 0.0f;
                float v1211 = saturate((v1209 ? 0.0f : v1208));
                float v1212 = -v1205;
                float v1213 = v1212 * v1203;
                bool v1214 = v1212 == 0.0f;
                float v1217 = saturate(((v1214 ? 0.0f : v1213) + 1.0f));
                float v1218 = v1206 * v1203;
                bool v1219 = v1206 == 0.0f;
                float v1222 = v1207 * v1203;
                bool v1223 = v1207 == 0.0f;
                float v1226 = asfloat(0x3e4ccccdu) + v1211;
                float v1229 = exactRcp((v1226 * v1226));
                float v1232 = mad(v1147.y, ((mad(v1229, asfloat(0x3d23d70au), asfloat(0xbcea4a8cu))) - v1217), v1217);
                float v1234 = (v766 * (saturate((v1219 ? 0.0f : v1218)))) * v1232;
                float v1235 = v767 * (v1217 * (saturate((v1223 ? 0.0f : v1222))));
                bool v1236 = 0.0f < v1234;
                bool v1237 = 0.0f < v1235;
                bool v1238 = v1237 || v1236;
                if (v1238)
                {
                    float v1248 = (exp2((mad((-v1148), v1211, -0.5f)))) * v748;
                    bool v1249 = v748 == 0.0f;
                    float v1250 = v1249 ? 0.0f : v1248;
                    uint v1252 = (shifts & 3u) << 2u;
                    float v1261 = asfloat(0x40b2d2d8u) * (float(((scene.Load((1520u + v1252))) & 63u)));
                    float v1267 = saturate(((abs(v179) + -0.5f) * 2.0f));
                    float4 v1278 = frame[(118u + zero)];
                    float v1279 = v1278.y;
                    float v1281 = frac((mad(asfloat(0x3d897143u), (v1261 + v1081), (asfloat(0x3bbf4590u) * (v1261 + v1080)))));
                    bool v1282 = v1281 >= 1.0f;
                    float v1284 = v1267 + (saturate(((abs(v178) + -0.5f) * 2.0f)));
                    float v1287 = frac((asfloat(0x4253ee82u) * (v1282 ? asfloat(0x3f7fffffu) : v1281)));
                    bool v1288 = v1287 >= 1.0f;
                    float v1290 = (v1284 + (saturate(((abs(v177) + -0.5f) * 2.0f)))) * (v1288 ? asfloat(0x3f7fffffu) : v1287);
                    float v1291 = asfloat(0x3cc391d1u) * (scene.Load<float>((1544u + v1252)));
                    bool v1292 = v1290 < v1284;
                    bool v1293 = v1290 < v1267;
                    bool v1294 = v1293 || v1292;
                    float v1295 = v1294 ? v1250 : v1082;
                    float v1296 = v1293 ? v1082 : v355;
                    float v1305 = asfloat(0x3d99999au) * mad(v1279, v1295, v1291);
                    float4 v1308 = t2_15.SampleLevel(smp2, float2((asfloat(0x3d99999au) * (v1279 * v1296)), v1305), 0.0f);
                    float v1309 = v1308.y;
                    float v1310 = v1308.z;
                    float v1314 = max(0.0f, (log2((mad((((frame[(172u + zero)]).w) * v1211), v1278.w, 1.0f)))));
                    float v1315 = mad(v1279, v1295, v1310);
                    float v1317 = mad(v1279, v1295, 0.5f) - v1310;
                    float4 v1319 = t2_14.SampleLevel(smp2, float2(((mad(v1279, v1296, 0.5f) - v1291) - v1309), v1317), v1314);
                    float v1322 = (t2_14.SampleLevel(smp2, float2((mad(v1279, v1296, v1291) + v1309), v1315), v1314)).z;
                    float v1325 = ((frame[(117u + zero)]).w) * ((v1319.z + v1322) * 0.5f);
                    v1330 = (v1325 * v1235);
                    v1331 = (v1325 * v1234);
                }
                else
                {
                    v1330 = v1235;
                    v1331 = v1234;
                }
            }
            else
            {
                v1330 = 0.0f;
                v1331 = 0.0f;
            }
        }
        v1334 = v1330;
        v1335 = v1331;
    }
    bool v1336 = 0.0f < v1335;
    if (v1336)
    {
        float v1348 = 0.25f * (log2((asfloat(0x3903126fu) * v748)));
        float v1354 = t2_8.Load<float>((84u + ((shifts >> 12u) & 12u)));
        uint v1356 = (shifts >> 4u) & 12u;
        float4 v1358 = float4(t1_131.Load<float3>((272u + v1356)), 0.0f);
        float v1361 = v1358.z;
        float4 v1363 = float4(t1_131.Load<float3>((300u + v1356)), 0.0f);
        float4 v1367 = t2_32.SampleLevel(smp0, exp2(v1348), 0.0f);
        float v1377 = v1361 - (v1361 + v1361);
        float v1382 = saturate((mad((-v1377), v177, (mad((-v1358.x), v179, ((-v1358.y) * v178))))));
        float v1384 = 1.0f - abs(v1377);
        float v1385 = (asfloat(0x3ea2f983u) * v1335) * v1382;
        float v1386 = v1384 * v1384;
        float v1390 = (mad((asfloat(0x3f7ae148u) * v1384), (v1386 * v1386), asfloat(0x3ca3d70au))) * v1385;
        v1398 = (((v1354 * v1363.z) * v1367.z) * v1390);
        v1399 = (((v1354 * v1363.y) * v1367.y) * v1390);
        v1400 = (((v1354 * v1363.x) * v1367.x) * v1390);
    }
    else
    {
        v1398 = 0.0f;
        v1399 = 0.0f;
        v1400 = 0.0f;
    }
    float v1403 = saturate(v611);
    // All render target coordinates fit in 16 bits. The cell uses
    // floor((pixel + 0.5) / 8), including exact tile boundaries.
    uint v1406 = pixelX >> 3u;
    uint v1407 = pixelY >> 3u;
    uint lightBias = (shifts >> 28u) & 12u;
    uint v1409 = (lightGrid.Load(int4(v1406, v1407, 0u, 0u))).x;
    bool v1410 = 0xffffffffu != v1409;
    if (v1410)
    {
        uint v1415 = WaveActiveMin((65535u & v1409));
        uint v1416 = WaveActiveMax((v1409 >> 16u));
        bool v1417 = v1415 > v1416;
        if (v1417)
        {
            v3804 = 0.0f;
            v3805 = 0.0f;
            v3806 = 0.0f;
            v3807 = v1398;
            v3808 = v1399;
            v3809 = v1400;
            v3810 = 0.0f;
            v3811 = 0.0f;
            v3812 = 0.0f;
        }
        else
        {
            v1420 = 0u;
            v1421 = 0.0f;
            v1422 = 0.0f;
            v1423 = 0.0f;
            v1424 = v1398;
            v1425 = v1399;
            v1426 = v1400;
            v1427 = 0.0f;
            v1428 = 0.0f;
            v1429 = 0.0f;
            v1430 = v1415;
            [loop] while (true)
            {
                uint v1431 = v1430 + 1u;
                uint v1433 = (lightGrid.Load(int4(v1406, v1407, v1431, 0u))).x;
                uint v1434 = WaveActiveBitOr(v1433);
                bool v1435 = v1434 == 0u;
                if (v1435)
                {
                    v3787 = v1421;
                    v3788 = v1422;
                    v3789 = v1423;
                    v3790 = v1424;
                    v3791 = v1425;
                    v3792 = v1426;
                    v3793 = v1427;
                    v3794 = v1428;
                    v3795 = v1429;
                }
                else
                {
                    v1438 = 0u;
                    v1439 = v1421;
                    v1440 = v1422;
                    v1441 = v1423;
                    v1442 = v1424;
                    v1443 = v1425;
                    v1444 = v1426;
                    v1445 = v1427;
                    v1446 = v1428;
                    v1447 = v1429;
                    v1448 = v1434;
                    [loop] while (true)
                    {
                        uint v1449 = firstbitlow(v1448);
                        uint v1451 = 1u << (v1449 & 31u);
                        bool v1453 = 0u != (v1451 & v1433);
                        if (v1453)
                        {
                            uint v1457 = v1449 + (v1430 << 5u);
                            // Both ends of the grid range are 16-bit words.
                            // Even the last bit's 512-byte record plus the
                            // 8-bit plane index is below the raw address cap.
                            uint lightBase = (v1457 << 9u) + lightBias;
                            uint4 v1465 = lights.Load4(lightBase + 64u);
                            uint v1466 = v1465.x;
                            uint v1467 = v1465.y;
                            uint v1468 = v1465.z;
                            uint v1469 = v1465.w;
                            float v1472 = asfloat(0x3b808081u) * (float((v1469 >> 24u)));
                            bool v1473 = 0.0f >= v1472;
                            if (v1473)
                            {
                                v1489 = v636;
                                v1490 = v650;
                                v1491 = v658;
                                v1492 = v626;
                            }
                            else
                            {
                                float v1476 = mad(v1472, (1.0f - v626), v626);
                                float v1478 = max(asfloat(0x3a83126fu), (v1476 * v1476));
                                v1489 = v1478;
                                v1490 = (sqrt((mad(v639, (mad((-v1478), v1478, 1.0f)), (v1478 * v1478)))));
                                v1491 = (saturate((asfloat(0x3f8b2164u) * (asfloat(0xbda3d70au) + v1476))));
                                v1492 = v1476;
                            }
                            float4 lightPos = lights.Load<float4>(lightBase);
                            uint4 lightParams = lights.Load4(lightBase + 16u);
                            uint v1505 = lightParams.y;
                            uint lightFlags = lightParams.z;
                            uint4 v1509 = lights.Load4(lightBase + 32u);
                            uint v1510 = v1509.x;
                            uint v1512 = v1509.z;
                            uint v1513 = v1509.w;
                            float v1514 = f16tof32(v1505);
                            float v1516 = f16tof32((v1505 >> 16u));
                            float v1517 = f16tof32(lightFlags);
                            float v1518 = lightPos.y - v339;
                            float v1525 = f16tof32(v1510);
                            float v1526 = f16tof32((v1510 >> 16u));
                            float v1527 = f16tof32(v1509.y);
                            float v1529 = rsqrt((max((mad(v1517, v1517, (mad(v1516, v1516, (v1514 * v1514))))), asfloat(0x00800000u))));
                            bool v1531 = (131072u & lightFlags) == 0u;
                            float v1533 = lightPos.x - v338;
                            float v1534 = v1514 * v1529;
                            float v1535 = v1516 * v1529;
                            float v1536 = v1517 * v1529;
                            float v1539 = lightPos.z - v269;
                            float v1540 = mad(v1533, v1533, (v1518 * v1518));
                            bool v1541 = 1u == (3u & v70);
                            float v1543 = rsqrt((max((mad(v1527, v1527, (mad(v1526, v1526, (v1525 * v1525))))), asfloat(0x00800000u))));
                            float v1544 = v1527 * v1543;
                            float v1545 = v1526 * v1543;
                            float v1546 = v1525 * v1543;
                            float v1553 = (v1544 * v1535) - (v1545 * v1536);
                            float v1554 = (v1546 * v1536) - (v1544 * v1534);
                            float v1555 = (v1545 * v1534) - (v1546 * v1535);
                            bool v1556 = v1531 || v1541;
                            if (v1556)
                            {
                                bool v1565 = 1u == (((lightFlags) >> 26u) & 0x1u);
                                bool v1566 = v1531 ? v1541 : true;
                                bool v1567 = v1565 && v1566;
                                if (v1567)
                                {
                                    v1675 = 0u;
                                }
                                else
                                {
                                    bool v1569 = v1541 ? false : v111;
                                    bool v1570 = v1531 && v1569;
                                    bool v1571 = v1565 ? v1570 : v111;
                                    if (v1571)
                                    {
                                        v1592 = 1065353216u;
                                    }
                                    else
                                    {
                                        uint v1575 = asuint((1.0f - asfloat(v245)));
                                        uint v1578 = lightFlags;
                                        bool v1581 = 1u == ((v1578 >> 22u) & 0x1u);
                                        bool v1582 = v1541 == false;
                                        bool v1583 = v1531 && v1582;
                                        bool v1584 = v1565 ? v1583 : true;
                                        bool v1585 = v1581 && v1584;
                                        uint v1586 = v1585 ? v245 : 1065353216u;
                                        bool v1587 = 1u == ((v1578 >> 23u) & 0x1u);
                                        bool v1588 = v1587 && v1584;
                                        v1592 = (v1588 ? v1575 : v1586);
                                    }
                                    uint v1595 = lightFlags;
                                    uint v1598 = asuint((asfloat(v1592) * v771));
                                    bool v1601 = (16777216u & v1595) == 0u;
                                    bool v1603 = 1u == ((v1595 >> 20u) & 0x1u);
                                    bool v1604 = v1541 == false;
                                    bool v1605 = v1531 && v1604;
                                    bool v1606 = v1565 ? v1605 : true;
                                    bool v1607 = v1603 && v1606;
                                    uint v1608 = v1607 ? v1598 : v1592;
                                    uint v1612 = asuint((asfloat(v1608) * (1.0f - v771)));
                                    bool v1613 = 1u == ((v1595 >> 21u) & 0x1u);
                                    bool v1614 = v1613 && v1606;
                                    uint v1615 = v1614 ? v1612 : v1608;
                                    bool v1616 = v1601 && v1606;
                                    if (v1616)
                                    {
                                        v1675 = v1615;
                                    }
                                    else
                                    {
                                        uint v1622 = lights.Load(lightBase + 60u);
                                        bool v1623 = v1622 < 16777216u;
                                        if (v1623)
                                        {
                                            v1660 = 1.0f;
                                        }
                                        else
                                        {
                                            v1626 = 0u;
                                            v1627 = 0u;
                                            v1628 = 1.0f;
                                            [loop] while (true)
                                            {
                                                uint v1630 = v1627 + 1u;
                                                uint v1636 = lightBase + 160u + (v1627 << 5u);
                                                float4 v1637 = lights.Load<float4>(v1636);
                                                bool v1647 = v1630 >= (v1622 >> 24u);
                                                float v1651 = saturate(((mad((-v1539), v1637.z, (mad((-v1533), v1637.x, ((-v1518) * v1637.y))))) + v1637.w));
                                                v1653 = (v1651 * v1651) * v1628;
                                                uint v1654 = v1626 + 1u;
                                                bool v1655 = v1654 >= 128u;
                                                bool v1656 = v1647 || v1655;
                                                if (v1656)
                                                {
                                                    break;
                                                }
                                                else
                                                {
                                                    v1626 = v1654;
                                                    v1627 = v1630;
                                                    v1628 = v1653;
                                                    continue;
                                                }
                                            }
                                            v1660 = v1653;
                                        }
                                        float v1661 = 1.0f - v1660;
                                        bool v1666 = 1u == (((lightFlags) >> 27u) & 0x1u);
                                        bool v1667 = v1666 && v1606;
                                        float v1669 = asfloat(v1615);
                                        v1675 = (asuint(((v1667 ? v1661 : v1660) * v1669)));
                                    }
                                }
                            }
                            else
                            {
                                v1675 = 0u;
                            }
                            float v1676 = asfloat(v1675);
                            bool v1677 = 0.0f < v1676;
                            bool v1678 = 0.0f > v1676;
                            bool v1679 = v1677 || v1678;
                            if (v1679)
                            {
                                float4 v1685 = lights.Load<float4>(lightBase + 80u);
                                float v1686 = v1685.x;
                                uint v1688 = asuint(v1685.y);
                                float v1689 = v1685.z;
                                float v1690 = v1685.w;
                                uint v1691 = v1688 & 511u;
                                bool v1692 = v1691 == 511u;
                                if (v1692)
                                {
                                    v1881 = 1.0f;
                                }
                                else
                                {
                                    v1881 = readShadow(v1691, uint2(pixelX, pixelY), shifts, rawView(v761), v760);
                                }
                                float4 v1887 = float4(lights.Load<float2>(lightBase + 96u), 0.0f, 0.0f);
                                float v1890 = v1887.y;
                                float v1893 = mad((asfloat(0x3b808081u) * (-1.0f + v1881)), (float((asuint(v1887.x) >> 24u))), 1.0f);
                                float v1894 = v1893 * v1676;
                                bool v1896 = abs(v1894) > 0.0f;
                                if (v1896)
                                {
                                    float v1899 = f16tof32(v1513);
                                    uint v1900 = lightFlags >> 30u;
                                    bool v1902 = 1u != v1900;
                                    float4 v1905 = lights.Load<float4>(lightBase + 48u);
                                    float v1906 = v1905.x;
                                    float v1907 = v1905.y;
                                    float v1908 = v1905.z;
                                    float v1909 = v1905.w;
                                    uint v1914 = lightParams.x;
                                    uint4 v1917 = uint4(lights.Load3(lightBase + 112u), 0u);
                                    uint v1918 = v1917.x;
                                    uint v1919 = v1917.y;
                                    uint v1920 = v1917.z;
                                    if (v1902)
                                    {
                                        v1937 = v1491;
                                    }
                                    else
                                    {
                                        uint v1926 = scene.Load((2044u + ((shifts & 3u) << 2u)));
                                        float v1931 = sqrt(v1491);
                                        float v1933 = v1491 - v1931;
                                        float v1934 = mad((saturate((mad(v1899, (f16tof32((v1926 >> 16u))), f16tof32(v1926))))), v1933, v1931);
                                        v1937 = v1934;
                                    }
                                    float v1938 = mad(v1539, v1539, v1540);
                                    uint v1940 = asuint(v1686);
                                    uint v1942 = asuint(v1906);
                                    float v1943 = rsqrt((max(v1938, asfloat(0x00800000u))));
                                    uint v1945 = v1942 & 16777215u;
                                    uint v1946 = v1469 & 16777215u;
                                    float v1950 = v1943 * v1533;
                                    float v1951 = v1943 * v1518;
                                    float v1952 = v1943 * v1539;
                                    float v1953 = f16tof32(v1940);
                                    float v1954 = mad(v1536, v1539, (mad(v1534, v1533, (v1535 * v1518))));
                                    bool v1956 = v1945 != 0u;
                                    bool v1957 = v1946 != 0u;
                                    float v1958 = f16tof32((v1919 >> 16u));
                                    float v1959 = f16tof32(v1920);
                                    float v1960 = f16tof32(v1919);
                                    float v1961 = float(((v1914 >> 18u) & 0xfu));
                                    float v1962 = f16tof32((v1920 >> 16u));
                                    bool v1963 = 1u == v1900;
                                    float v1970 = v1961 * v1937;
                                    float v1971 = f16tof32(asuint(v1909));
                                    float v1973 = mad(v177, v1952, (mad(v179, v1950, (v178 * v1951))));
                                    float v1974 = f16tof32((asuint(lightPos.w)));
                                    uint v1975 = min(v1945, 606782u);
                                    uint v1976 = min(v1946, 606782u);
                                    if (v1963)
                                    {
                                        float v3169 = v1899 * v1899;
                                        uint v3170 = asuint(v1690);
                                        float4 v3175 = lightPos;
                                        uint v3183 = lightParams.w;
                                        float v3186 = asfloat(0x3b808081u) * (float((v1466 >> 24u)));
                                        uint v3189 = asuint((sqrt(abs(v1973))));
                                        bool v3190 = 0.0f > v1973;
                                        float v3193 = -v1954;
                                        float v3195 = mad(v1535, v1954, (-v1518));
                                        float v3196 = v1535 * v1951;
                                        float v3198 = mad(v1534, v1954, (-v1533));
                                        float v3201 = mad(v1536, v1954, (-v1539));
                                        float v3202 = mad(v1535, v3186, v3175.y);
                                        float v3203 = v3202 - v339;
                                        float v3204 = mad(v1534, v3186, v3175.x);
                                        float v3205 = mad(v1536, v3186, v3175.z);
                                        float v3206 = v3204 - v338;
                                        float v3208 = v3205 - v269;
                                        uint v3210 = v3189 ^ 2147483648u;
                                        float v3215 = mad(v3208, v3208, (mad(v3206, v3206, (v3203 * v3203))));
                                        float v3217 = mad((asfloat((v3190 ? v3210 : v3189))), 0.5f, 0.5f);
                                        float v3223 = mad(v1536, v3208, (mad(v1534, v3206, (v1535 * v3203))));
                                        float v3225 = exactRcp((v3169 + v3215));
                                        uint v3231 = (shifts >> 26u) & 12u;
                                        float v3241 = f16tof32((v1467 >> 16u));
                                        float v3242 = v3169 * v3225;
                                        bool v3243 = v3169 == 0.0f;
                                        float v3244 = v3243 ? 0.0f : v3242;
                                        float v3247 = f16tof32((v3183 >> 16u));
                                        float v3249 = sqrt((mad(v3201, v3201, (mad(v3198, v3198, (v3195 * v3195))))));
                                        bool v3250 = v3193 <= (t2_1.Load<float>(((min((v1457 << 3u), (0x7fffffc0u - v3231))) + v3231)));
                                        float v3253 = sqrt((saturate((mad(rsqrt(v3244), asfloat(0x3c257eb5u), asfloat(0xbc257eb5u))))));
                                        float v3255 = (t2_9.SampleLevel(smp0, float2(v3217, v3253), 0.0f)).x;
                                        float v3260 = asfloat(0x3a83126fu) + (saturate((mad(v648, v1536, (mad(v1534, v641, (v1535 * v646)))))));
                                        float v3261 = -v3260;
                                        float v3262 = mad(v1535, v3261, v646);
                                        float v3263 = mad(v1534, v3261, v641);
                                        float v3264 = mad(v1536, v3261, v648);
                                        float v3268 = exactRcp((mad(v1536, v3264, (mad(v1534, v3263, (v1535 * v3262))))));
                                        float v3269 = v3223 * v3268;
                                        bool v3270 = v3223 == 0.0f;
                                        float v3271 = v3270 ? 0.0f : v3269;
                                        float v3274 = v3193 - v3186;
                                        float v3275 = mad(v3262, v3271, (v339 - v3202));
                                        float v3276 = mad(v3263, v3271, (v338 - v3204));
                                        float v3277 = mad(v3264, v3271, (v269 - v3205));
                                        float v3279 = v1974 * v1938;
                                        float v3281 = f16tof32(v3183);
                                        float v3283 = saturate(((max(0.0f, (v3193 - (f16tof32((v3170 >> 16u)))))) * f16tof32(v3170)));
                                        float v3286 = saturate((mad((-v3279), v3279, 1.0f)));
                                        float v3288 = mad((saturate((mad((-v1536), v1952, (mad(v1534, (-v1950), (-v3196))))))), v3281, v3247);
                                        float v3289 = saturate(v3288);
                                        float v3297 = -v3289;
                                        float v3302 = saturate(mad(v1971, v1938, v1908));
                                        float v3304 = v3289 * v3289;
                                        float v3307 = (mad(((f16tof32(v1467) - v3241) * (v3283 * v3283)), mad(v3283, -2.0f, 3.0f), v3241)) * v3249;
                                        float v3308 = saturate(v3307);
                                        float v3310 = v1899 * (rsqrt((mad(v3277, v3277, (mad(v3276, v3276, (v3275 * v3275)))))));
                                        bool v3311 = v1899 == 0.0f;
                                        float v3313 = saturate((v3311 ? 0.0f : v3310));
                                        float v3315 = mad((v3304 * v3304), (mad(v3297, v3289, mad(v3297, v3289, 3.0f))), mad(v3289, v3297, v3289));
                                        float v3316 = mad(v3313, v3275, v3203);
                                        float v3317 = mad(v3313, v3276, v3206);
                                        float v3318 = mad(v3313, v3277, v3208);
                                        float v3326 = mad((-(v3308 * v3308)), mad(v3308, -2.0f, 3.0f), 1.0f);
                                        float v3328 = (((((v3286 * v3286) * ((v3250 ? 1.0f : 0.0f) * v1894)) * v3302) * v3289) * v3315) * v3326;
                                        float v3331 = (v1689 * v3244) * v3328;
                                        float v3332 = rsqrt((asfloat(0x358637bdu) + (mad(v3318, v3318, (mad(v3317, v3317, (v3316 * v3316)))))));
                                        float v3333 = v3332 * v3332;
                                        float v3334 = v3318 * v3332;
                                        bool v3335 = v3318 == 0.0f;
                                        float v3336 = v3335 ? 0.0f : v3334;
                                        float v3337 = v3316 * v3332;
                                        bool v3338 = v3316 == 0.0f;
                                        float v3339 = v3338 ? 0.0f : v3337;
                                        float v3340 = v3317 * v3332;
                                        bool v3341 = v3317 == 0.0f;
                                        float v3342 = v3341 ? 0.0f : v3340;
                                        float v3343 = v3333 * v3328;
                                        if (v1956)
                                        {
                                            float v3357 = f16tof32(v1512);
                                            float v3358 = exactRcp(((f16tof32((v1512 >> 16u))) * (mad(v1536, v1952, mad(v1534, v1950, v3196)))));
                                            float v3359 = v3357 * (mad(v1555, v1952, (mad(v1553, v1950, (v1554 * v1951)))));
                                            float v3360 = v3357 * (mad(v1544, v1952, (mad(v1546, v1950, (v1545 * v1951)))));
                                            float v3365 = v3359 * v3358;
                                            bool v3366 = v3359 == 0.0f;
                                            float v3368 = v3360 * v3358;
                                            bool v3369 = v3360 == 0.0f;
                                            float v3371 = mad((0.5f * f16tof32(v1918)), (v3366 ? 0.0f : v3365), 0.5f);
                                            float v3373 = mad((mad(-0.5f, (f16tof32((v1918 >> 16u))), -0.0f)), (v3369 ? 0.0f : v3368), 0.5f);
                                            float4 v3374 = texView(v1975).SampleLevel(smp3, float2(v3371, v3373), 0.0f);
                                            v3379 = v3374.x;
                                            v3380 = v3374.y;
                                            v3381 = v3374.z;
                                        }
                                        else
                                        {
                                            v3379 = 1.0f;
                                            v3380 = 1.0f;
                                            v3381 = 1.0f;
                                        }
                                        float v3383 = rsqrt((max(v3215, asfloat(0x00800000u))));
                                        float v3384 = v3203 * v3383;
                                        float v3385 = v3208 * v3383;
                                        float v3386 = v3206 * v3383;
                                        float v3387 = v3331 * v3255;
                                        if (v1957)
                                        {
                                            float v3393 = -v3206;
                                            float v3400 = exactRcp((1.0f + v3274));
                                            float v3401 = -v3208;
                                            float v3407 = mad((v1960 * (mad(v3401, v1555, (mad(v3393, v1553, (-(v1554 * v3203))))))), v3400, v1959);
                                            float v3409 = mad((-(v1958 * (mad(v3401, v1544, (mad(v3393, v1546, (-(v1545 * v3203)))))))), v3400, v1962);
                                            float4 v3410 = texView(v1976).SampleLevel(smp1, float2(v3407, v3409), (v1961 * (saturate((v3274 * v1953)))));
                                            float v3420 = mad((mad(v1555, v3277, (mad(v1553, v3276, (v1554 * v3275))))), v1960, v1959);
                                            float v3422 = mad((-(mad(v1544, v3277, (mad(v1546, v3276, (v1545 * v3275)))))), v1958, v1962);
                                            float4 v3423 = texView(v1976).SampleLevel(smp1, float2(v3420, v3422), v1970);
                                            v3428 = v1938;
                                            v3429 = v3386;
                                            v3430 = v3385;
                                            v3431 = v3384;
                                            v3432 = v3343;
                                            v3433 = v3387;
                                            v3434 = v3332;
                                            v3435 = v3336;
                                            v3436 = v3342;
                                            v3437 = v3339;
                                            v3438 = v3331;
                                            v3439 = v3379;
                                            v3440 = v3380;
                                            v3441 = v3381;
                                            v3442 = v3423.x;
                                            v3443 = v3423.y;
                                            v3444 = v3423.z;
                                            v3445 = v3410.x;
                                            v3446 = v3410.y;
                                            v3447 = v3410.z;
                                        }
                                        else
                                        {
                                            v3428 = v1938;
                                            v3429 = v3386;
                                            v3430 = v3385;
                                            v3431 = v3384;
                                            v3432 = v3343;
                                            v3433 = v3387;
                                            v3434 = v3332;
                                            v3435 = v3336;
                                            v3436 = v3342;
                                            v3437 = v3339;
                                            v3438 = v3331;
                                            v3439 = v3379;
                                            v3440 = v3380;
                                            v3441 = v3381;
                                            v3442 = 1.0f;
                                            v3443 = 1.0f;
                                            v3444 = 1.0f;
                                            v3445 = 1.0f;
                                            v3446 = 1.0f;
                                            v3447 = 1.0f;
                                        }
                                    }
                                    else
                                    {
                                        bool v1982 = 0u != v1900;
                                        if (v1982)
                                        {
                                            float v2280 = f16tof32((v1513 >> 16u));
                                            bool v2281 = 2u != v1900;
                                            if (v2281)
                                            {
                                                bool v2694 = -0.0f > v1954;
                                                if (v2694)
                                                {
                                                    float v2698 = f16tof32((v1940 >> 16u));
                                                    float4 v2703 = lightPos;
                                                    uint v2711 = lightParams.w;
                                                    float v2716 = 0.0f - v1899;
                                                    float v2717 = 0.0f - v2280;
                                                    float v2719 = -v1533;
                                                    float v2724 = v1974 * v1938;
                                                    float v2725 = -v1539;
                                                    float v2726 = mad(v2725, v1544, (mad(v2719, v1546, (-(v1545 * v1518)))));
                                                    float v2727 = mad(v2725, v1555, (mad(v2719, v1553, (-(v1554 * v1518)))));
                                                    float v2729 = f16tof32(v1512);
                                                    float v2730 = f16tof32((v1512 >> 16u));
                                                    bool v2731 = 0.0f <= v2726;
                                                    bool v2732 = 0.0f <= v2727;
                                                    float v2733 = -v2727;
                                                    float v2734 = -v1518;
                                                    float v2738 = -v2726;
                                                    float v2745 = -(v2731 ? v1899 : v2716);
                                                    float v2746 = mad(v2745, v1545, mad(v2733, v1554, v2734));
                                                    float v2747 = mad(v2745, v1546, mad(v2733, v1553, v2719));
                                                    float v2749 = -(v2732 ? v2280 : v2717);
                                                    float v2750 = mad(v2749, v1554, mad(v2738, v1545, v2734));
                                                    float v2751 = mad(v2745, v1544, mad(v2733, v1555, v2725));
                                                    float v2752 = mad(v2749, v1553, mad(v2738, v1546, v2719));
                                                    float v2754 = mad(v2749, v1555, mad(v2738, v1544, v2725));
                                                    float v2756 = f16tof32(v2711);
                                                    float v2758 = f16tof32((v2711 >> 16u));
                                                    float v2766 = v1555 * v2280;
                                                    float v2768 = rsqrt((max((mad(v2751, v2751, (mad(v2747, v2747, (v2746 * v2746))))), asfloat(0x00800000u))));
                                                    float v2771 = rsqrt((max((mad(v2754, v2754, (mad(v2752, v2752, (v2750 * v2750))))), asfloat(0x00800000u))));
                                                    float v2781 = v1544 * v1899;
                                                    float v2782 = v2781 - v2766;
                                                    float v2783 = mad(v1544, (v2768 * v2751), (mad(v1546, (v2768 * v2747), (v1545 * (v2768 * v2746)))));
                                                    uint v2784 = asuint(v2783);
                                                    float v2786 = v1546 * v1899;
                                                    float v2787 = mad(v1555, (v2771 * v2754), (mad(v1553, (v2771 * v2752), (v1554 * (v2771 * v2750)))));
                                                    uint v2788 = asuint(v2787);
                                                    uint v2789 = v2784 ^ 2147483648u;
                                                    float v2791 = v1553 * v2280;
                                                    uint v2792 = v2788 ^ 2147483648u;
                                                    float v2796 = saturate((mad((asfloat((v2731 ? v2789 : v2784))), v2756, v2758)));
                                                    float v2797 = v2786 - v2791;
                                                    float v2800 = saturate((mad((asfloat((v2732 ? v2792 : v2788))), v2729, v2730)));
                                                    float v2803 = mad(v2800, -2.0f, 3.0f);
                                                    float v2805 = ((saturate((mad((-v2724), v2724, 1.0f)))) * v2796) * v2800;
                                                    float v2806 = v1554 * v2280;
                                                    float v2809 = v2805 * v2805;
                                                    float v2810 = (v1533 - v2786) - v2791;
                                                    float v2812 = v1545 * v1899;
                                                    float v2814 = ((((saturate(mad(v1971, v1938, v1908))) * v1894) * mad(-2.0f, v2796, 3.0f)) * v2803) * v2809;
                                                    float v2815 = v2791 + (v2786 + v1533);
                                                    float v2817 = v2812 - v2806;
                                                    float v2818 = (v1518 - v2812) - v2806;
                                                    float v2820 = v2817 + v1518;
                                                    float v2821 = v1518 - v2817;
                                                    float v2822 = v2806 + (v2812 + v1518);
                                                    float v2823 = (v1539 - v2781) - v2766;
                                                    float v2826 = v2782 + v1539;
                                                    float v2829 = v2766 + (v2781 + v1539);
                                                    float v2830 = v1539 - v2782;
                                                    float v2834 = rsqrt((max((mad(v2829, v2829, (mad(v2815, v2815, (v2822 * v2822))))), asfloat(0x00800000u))));
                                                    float v2835 = v2834 * v2829;
                                                    float v2836 = v2834 * v2815;
                                                    float v2837 = v2834 * v2822;
                                                    float v2838 = v2797 + v1533;
                                                    float v2839 = v1533 - v2797;
                                                    float v2845 = rsqrt((max((mad(v2826, v2826, (mad(v2838, v2838, (v2820 * v2820))))), asfloat(0x00800000u))));
                                                    float v2847 = rsqrt((max((mad(v2830, v2830, (mad(v2839, v2839, (v2821 * v2821))))), asfloat(0x00800000u))));
                                                    float v2848 = v2845 * v2820;
                                                    float v2849 = v2845 * v2826;
                                                    float v2850 = v2845 * v2838;
                                                    float v2852 = v2847 * v2821;
                                                    float v2853 = v2847 * v2839;
                                                    float v2854 = v2847 * v2830;
                                                    float v2857 = mad(v2837, v2850, (-(v2836 * v2848)));
                                                    float v2863 = mad(v2836, v2849, (-(v2835 * v2850)));
                                                    float v2865 = mad(v2854, v2837, (-(v2852 * v2835)));
                                                    float v2868 = mad(v2852, v2836, (-(v2853 * v2837)));
                                                    float v2870 = mad(v2853, v2835, (-(v2854 * v2836)));
                                                    float v2872 = mad(v2835, v2848, (-(v2837 * v2849)));
                                                    float v2876 = saturate((mad(v177, v2835, (mad(v179, v2836, (v178 * v2837))))));
                                                    float v2880 = rsqrt((max((mad(v2823, v2823, (mad(v2810, v2810, (v2818 * v2818))))), asfloat(0x00800000u))));
                                                    float v2881 = v2880 * v2823;
                                                    float v2882 = v2880 * v2810;
                                                    float v2883 = v2880 * v2818;
                                                    float v2890 = mad(v2854, v2882, (-(v2853 * v2881)));
                                                    float v2893 = mad(v2853, v2883, (-(v2852 * v2882)));
                                                    float v2897 = mad(v2849, v2883, (-(v2848 * v2881)));
                                                    float v2899 = mad(v2852, v2881, (-(v2854 * v2883)));
                                                    float v2901 = asfloat(0x3a83126fu) + (saturate((mad(v648, v1536, (mad(v1534, v641, (v1535 * v646)))))));
                                                    float v2903 = -v2901;
                                                    float v2904 = mad(v1535, v2903, v646);
                                                    float v2906 = saturate((mad(v177, v2854, (mad(v179, v2853, (v178 * v2852))))));
                                                    float v2907 = mad(v1534, v2903, v641);
                                                    float v2909 = mad(v1536, v2903, v648);
                                                    float v2912 = exactRcp((mad(v1536, v2909, (mad(v1534, v2907, (v1535 * v2904))))));
                                                    float v2913 = v1954 * v2912;
                                                    bool v2914 = v1954 == 0.0f;
                                                    float v2915 = v2914 ? 0.0f : v2913;
                                                    float v2916 = mad(v2904, v2915, (v339 - v2703.y));
                                                    float v2917 = mad(v2907, v2915, (v338 - v2703.x));
                                                    float v2918 = mad(v2909, v2915, (v269 - v2703.z));
                                                    float v2927 = mad(v2848, v2882, (-(v2850 * v2883)));
                                                    float v2930 = saturate((mad(v177, v2881, (mad(v179, v2882, (v178 * v2883))))));
                                                    float v2931 = mad(v1544, v2918, (mad(v1546, v2917, (v1545 * v2916))));
                                                    float v2932 = mad(v1555, v2918, (mad(v1553, v2917, (v1554 * v2916))));
                                                    float v2937 = max(min(v2931, v2716), (min(max(v2931, v2716), v1899)));
                                                    float v2941 = max(min(v2932, v2717), (min(max(v2932, v2717), v2280)));
                                                    float v2947 = mad(v1554, v2941, mad(v1545, v2937, v1518));
                                                    float v2948 = mad(v1553, v2941, mad(v1546, v2937, v1533));
                                                    float v2949 = mad(v1555, v2941, mad(v1544, v2937, v1539));
                                                    float v2954 = rsqrt((asfloat(0x358637bdu) + (mad(v2949, v2949, (mad(v2948, v2948, (v2947 * v2947)))))));
                                                    float v2955 = v2947 * v2954;
                                                    bool v2956 = v2947 == 0.0f;
                                                    float v2957 = v2956 ? 0.0f : v2955;
                                                    float v2958 = v2948 * v2954;
                                                    bool v2959 = v2948 == 0.0f;
                                                    float v2960 = v2959 ? 0.0f : v2958;
                                                    float v2961 = v2949 * v2954;
                                                    bool v2962 = v2949 == 0.0f;
                                                    float v2963 = v2962 ? 0.0f : v2961;
                                                    float v2964 = v2954 * v2954;
                                                    float v2973 = (v2964 * v2814) * (saturate((mad(v1536, (-v2963), (-(mad(v1534, v2960, (v1535 * v2957))))))));
                                                    float v2978 = mad(v2850, v2881, (-(v2849 * v2882)));
                                                    float v2985 = (((saturate((mad(v177, v2849, (mad(v179, v2850, (v178 * v2848))))))) + v2930) + v2876) + v2906;
                                                    float v2989 = rsqrt((max((mad(v2868, v2868, (mad(v2865, v2865, (v2870 * v2870))))), asfloat(0x00800000u))));
                                                    float v2992 = rsqrt((max((mad(v2857, v2857, (mad(v2872, v2872, (v2863 * v2863))))), asfloat(0x00800000u))));
                                                    float v2994 = rsqrt((max((mad(v2927, v2927, (mad(v2897, v2897, (v2978 * v2978))))), asfloat(0x00800000u))));
                                                    float v2995 = v2989 * v2870;
                                                    float v2996 = v2989 * v2865;
                                                    float v2997 = v2989 * v2868;
                                                    float v2998 = v2992 * v2863;
                                                    float v2999 = v2994 * v2978;
                                                    float v3000 = v2994 * v2897;
                                                    float v3001 = v2994 * v2927;
                                                    float v3002 = v2992 * v2872;
                                                    float v3003 = v2992 * v2857;
                                                    float v3009 = mad(v3001, v3003, (mad(v3000, v3002, (v2999 * v2998))));
                                                    float v3010 = mad(v3003, v2997, (mad(v3002, v2996, (v2998 * v2995))));
                                                    float v3012 = abs(v3009);
                                                    bool v3016 = -0.0f > v3009;
                                                    float v3017 = abs(v3010);
                                                    float v3019 = mad((mad(asfloat(0xbb8edf71u), v3012, asfloat(0x3c9f7a3du))), v3012, asfloat(0xbd38da84u));
                                                    float v3020 = sqrt((1.0f - v3012));
                                                    float v3023 = rsqrt((max((mad(v2893, v2893, (mad(v2899, v2899, (v2890 * v2890))))), asfloat(0x00800000u))));
                                                    float v3024 = mad((mad(v3019, v3012, asfloat(0x3db42b3cu))), v3012, asfloat(0xbe5bae85u));
                                                    float v3025 = sqrt((1.0f - v3017));
                                                    float v3026 = mad(v3024, v3012, asfloat(0x3fc90fdbu));
                                                    float v3027 = v3023 * v2890;
                                                    float v3028 = v3023 * v2899;
                                                    float v3029 = v3023 * v2893;
                                                    float v3035 = mad((-v3026), v3020, asfloat(0x40490fdbu));
                                                    float v3036 = mad(v2997, v3029, (mad(v2996, v3028, (v2995 * v3027))));
                                                    float v3037 = v3026 * v3020;
                                                    float v3038 = mad(v3029, v3001, (mad(v3028, v3000, (v3027 * v2999))));
                                                    bool v3040 = -0.0f > v3010;
                                                    float v3043 = mad((mad(asfloat(0xbb8edf71u), v3017, asfloat(0x3c9f7a3du))), v3017, asfloat(0xbd38da84u));
                                                    float v3045 = mad((mad(v3043, v3017, asfloat(0x3db42b3cu))), v3017, asfloat(0xbe5bae85u));
                                                    float v3046 = mad(v3045, v3017, asfloat(0x3fc90fdbu));
                                                    float v3047 = abs(v3038);
                                                    float v3049 = v3046 * v3025;
                                                    float v3051 = mad((-v3046), v3025, asfloat(0x40490fdbu));
                                                    float v3052 = mad((mad(asfloat(0xbb8edf71u), v3047, asfloat(0x3c9f7a3du))), v3047, asfloat(0xbd38da84u));
                                                    float v3054 = abs(v3036);
                                                    bool v3056 = -0.0f > v3038;
                                                    float v3057 = v3040 ? v3049 : v3051;
                                                    float v3060 = mad((mad(v3052, v3047, asfloat(0x3db42b3cu))), v3047, asfloat(0xbe5bae85u));
                                                    float v3061 = mad((mad(asfloat(0xbb8edf71u), v3054, asfloat(0x3c9f7a3du))), v3054, asfloat(0xbd38da84u));
                                                    float v3062 = sqrt((1.0f - v3047));
                                                    float v3063 = mad(v3060, v3047, asfloat(0x3fc90fdbu));
                                                    float v3065 = mad((mad(v3061, v3054, asfloat(0x3db42b3cu))), v3054, asfloat(0xbe5bae85u));
                                                    float v3066 = v3063 * v3062;
                                                    float v3068 = mad((-v3063), v3062, asfloat(0x40490fdbu));
                                                    float v3069 = mad(v3065, v3054, asfloat(0x3fc90fdbu));
                                                    bool v3071 = -0.0f > v3036;
                                                    float v3072 = sqrt((1.0f - v3054));
                                                    float v3073 = v3069 * v3072;
                                                    float v3075 = mad((-v3069), v3072, asfloat(0x40490fdbu));
                                                    float v3076 = v3071 ? v3073 : v3075;
                                                    float v3079 = v3056 ? v3066 : v3068;
                                                    float v3082 = max(0.0f, ((((asfloat(0xc0c90fdbu) + (v3016 ? v3037 : v3035)) + v3057) + v3076) + v3079));
                                                    float v3083 = (v1689 * v2814) * v3082;
                                                    float v3085 = (asfloat(0x3d22f983u) * v3083) * (mad(4.0f, saturate(v1973), v2985));
                                                    if (v1956)
                                                    {
                                                        float v3093 = exactRcp((1.0f - v1954));
                                                        float v3094 = v3093 * 0.5f;
                                                        float v3098 = mad((f16tof32(v1918) * (v2698 * v2727)), v3094, 0.5f);
                                                        float v3100 = mad((-((f16tof32((v1918 >> 16u))) * (v1953 * v2726))), v3094, 0.5f);
                                                        float4 v3101 = texView(v1975).SampleLevel(smp0, float2(v3098, v3100), 0.0f);
                                                        v3106 = v3101.x;
                                                        v3107 = v3101.y;
                                                        v3108 = v3101.z;
                                                    }
                                                    else
                                                    {
                                                        v3106 = 1.0f;
                                                        v3107 = 1.0f;
                                                        v3108 = 1.0f;
                                                    }
                                                    if (v1957)
                                                    {
                                                        float v3115 = exactRcp((1.0f - v1954));
                                                        float v3121 = mad((-v2931), v1958, v1962);
                                                        float v3122 = v1961 * (saturate(((-0.5f * v1954) * (v2698 + v1953))));
                                                        float v3125 = mad((-(v1958 * v2726)), v3115, v1962);
                                                        float4 v3126 = texView(v1976).SampleLevel(smp1, float2((mad((v1960 * v2727), v3115, v1959)), v3125), v3122);
                                                        float4 v3130 = texView(v1976).SampleLevel(smp1, float2(mad(v2932, v1960, v1959), v3121), v1970);
                                                        v3135 = v2973;
                                                        v3136 = v3085;
                                                        v3137 = v2954;
                                                        v3138 = v2963;
                                                        v3139 = v2960;
                                                        v3140 = v2957;
                                                        v3141 = v3083;
                                                        v3142 = v3106;
                                                        v3143 = v3107;
                                                        v3144 = v3108;
                                                        v3145 = v3130.x;
                                                        v3146 = v3130.y;
                                                        v3147 = v3130.z;
                                                        v3148 = v3126.x;
                                                        v3149 = v3126.y;
                                                        v3150 = v3126.z;
                                                    }
                                                    else
                                                    {
                                                        v3135 = v2973;
                                                        v3136 = v3085;
                                                        v3137 = v2954;
                                                        v3138 = v2963;
                                                        v3139 = v2960;
                                                        v3140 = v2957;
                                                        v3141 = v3083;
                                                        v3142 = v3106;
                                                        v3143 = v3107;
                                                        v3144 = v3108;
                                                        v3145 = 1.0f;
                                                        v3146 = 1.0f;
                                                        v3147 = 1.0f;
                                                        v3148 = 1.0f;
                                                        v3149 = 1.0f;
                                                        v3150 = 1.0f;
                                                    }
                                                }
                                                else
                                                {
                                                    v3135 = 0.0f;
                                                    v3136 = 0.0f;
                                                    v3137 = 1.0f;
                                                    v3138 = v1952;
                                                    v3139 = v1950;
                                                    v3140 = v1951;
                                                    v3141 = 0.0f;
                                                    v3142 = 1.0f;
                                                    v3143 = 1.0f;
                                                    v3144 = 1.0f;
                                                    v3145 = 1.0f;
                                                    v3146 = 1.0f;
                                                    v3147 = 1.0f;
                                                    v3148 = 1.0f;
                                                    v3149 = 1.0f;
                                                    v3150 = 1.0f;
                                                }
                                                v3152 = v3135;
                                                v3153 = v3136;
                                                v3154 = v3137;
                                                v3155 = v3138;
                                                v3156 = v3139;
                                                v3157 = v3140;
                                                v3158 = v3141;
                                                v3159 = v3142;
                                                v3160 = v3143;
                                                v3161 = v3144;
                                                v3162 = v3145;
                                                v3163 = v3146;
                                                v3164 = v3147;
                                                v3165 = v3148;
                                                v3166 = v3149;
                                                v3167 = v3150;
                                                v3428 = v1938;
                                                v3429 = v1950;
                                                v3430 = v1952;
                                                v3431 = v1951;
                                                v3432 = v3152;
                                                v3433 = v3153;
                                                v3434 = v3154;
                                                v3435 = v3155;
                                                v3436 = v3156;
                                                v3437 = v3157;
                                                v3438 = v3158;
                                                v3439 = v3159;
                                                v3440 = v3160;
                                                v3441 = v3161;
                                                v3442 = v3162;
                                                v3443 = v3163;
                                                v3444 = v3164;
                                                v3445 = v3165;
                                                v3446 = v3166;
                                                v3447 = v3167;
                                            }
                                            else
                                            {
                                                float v2283 = v1899 * v1899;
                                                float4 v2286 = lightPos;
                                                float v2287 = v2286.x;
                                                float v2288 = v2286.y;
                                                float v2289 = v2286.z;
                                                float v2290 = v2280 * 0.5f;
                                                float v2291 = v2280 * v1534;
                                                float v2292 = v2280 * v1535;
                                                float v2296 = v2280 * v1536;
                                                float v2299 = v2288 - (v1535 * v2290);
                                                float v2300 = v2287 - (v1534 * v2290);
                                                float v2302 = v2289 - (v1536 * v2290);
                                                float v2309 = exactRcp((mad(v2296, v2296, (mad(v2292, v2292, (v2291 * v2291))))));
                                                float v2310 = mad(v2296, (v269 - v2302), (mad(v2291, (v338 - v2300), (v2292 * (v339 - v2299)))));
                                                float v2311 = v2310 * v2309;
                                                bool v2312 = v2310 == 0.0f;
                                                float v2314 = saturate((v2312 ? 0.0f : v2311));
                                                float v2315 = mad(v2314, v2292, v2299);
                                                float v2316 = mad(v2314, v2291, v2300);
                                                float v2317 = mad(v2314, v2296, v2302);
                                                float v2318 = v2315 - v339;
                                                float v2319 = v2316 - v338;
                                                float v2320 = v2317 - v269;
                                                float v2326 = mad(v2320, v2320, (mad(v2319, v2319, (v2318 * v2318))));
                                                float v2327 = rsqrt(v2326);
                                                float v2328 = exactRcp(v2326);
                                                float v2329 = v2318 * v2327;
                                                bool v2330 = v2318 == 0.0f;
                                                float v2331 = v2330 ? 0.0f : v2329;
                                                float v2332 = v2319 * v2327;
                                                bool v2333 = v2319 == 0.0f;
                                                float v2334 = v2333 ? 0.0f : v2332;
                                                float v2335 = v2320 * v2327;
                                                bool v2336 = v2320 == 0.0f;
                                                float v2337 = v2336 ? 0.0f : v2335;
                                                float v2341 = v2283 * v2328;
                                                bool v2342 = v2283 == 0.0f;
                                                float v2343 = v2342 ? 0.0f : v2341;
                                                float v2346 = mad(v177, v2337, (mad(v179, v2334, (v178 * v2331))));
                                                uint v2349 = asuint((sqrt(abs(v2346))));
                                                bool v2352 = 0.0f > v2346;
                                                float v2353 = sqrt((saturate((mad(rsqrt(v2343), asfloat(0x3c257eb5u), asfloat(0xbc257eb5u))))));
                                                uint v2354 = v2349 ^ 2147483648u;
                                                float v2357 = mad((asfloat((v2352 ? v2354 : v2349))), 0.5f, 0.5f);
                                                float v2359 = (t2_9.SampleLevel(smp0, float2(v2357, v2353), 0.0f)).x;
                                                float v2360 = v1489 * v1489;
                                                float v2363 = mad((mad(v2319, v2327, (-v641))), v2360, v641);
                                                float v2364 = mad((mad(v2318, v2327, (-v646))), v2360, v646);
                                                float v2367 = v2299 - v339;
                                                float v2369 = mad((mad(v2320, v2327, (-v648))), v2360, v648);
                                                float v2370 = v2300 - v338;
                                                float v2374 = v2302 - v269;
                                                float v2377 = mad(v2296, v2369, (mad(v2291, v2363, (v2292 * v2364))));
                                                float v2382 = -(mad(v2296, v2374, (mad(v2291, v2370, (v2292 * v2367)))));
                                                float v2383 = mad(v2377, (mad(v2369, v2374, (mad(v2363, v2370, (v2364 * v2367))))), v2382);
                                                float v2384 = exactRcp((mad((-v2377), v2377, (v2280 * v2280))));
                                                float v2385 = v2383 * v2384;
                                                bool v2386 = v2383 == 0.0f;
                                                float v2388 = saturate((v2386 ? 0.0f : v2385));
                                                float v2389 = mad(v2292, v2388, v2367);
                                                float v2390 = mad(v2291, v2388, v2370);
                                                float v2391 = mad(v2296, v2388, v2374);
                                                float v2396 = mad(v2391, v2369, (mad(v2390, v2363, (v2389 * v2364))));
                                                float v2398 = mad(v2396, v2364, (-v2389));
                                                float v2400 = mad(v2396, v2363, (-v2390));
                                                float v2402 = mad(v2396, v2369, (-v2391));
                                                float v2406 = asfloat(0x3b808081u) * (float((v1942 >> 24u)));
                                                float v2407 = mad(v2406, (v2288 - v2315), v2318);
                                                float v2408 = mad(v2406, (v2289 - v2317), v2320);
                                                float v2410 = mad(v2406, (v2287 - v2316), v2319);
                                                float v2418 = mad((-v1544), v2408, (-(mad(v1546, v2410, (v1545 * v2407)))));
                                                float v2419 = rsqrt((asfloat(0x38d1b717u) + (mad(v2402, v2402, (mad(v2400, v2400, (v2398 * v2398)))))));
                                                float v2420 = v2419 * v1899;
                                                bool v2421 = v1899 == 0.0f;
                                                float v2423 = saturate((v2421 ? 0.0f : v2420));
                                                float v2424 = v1974 * v2326;
                                                float v2425 = mad(v2423, v2398, v2389);
                                                float v2426 = mad(v2423, v2400, v2390);
                                                float v2427 = mad(v2423, v2402, v2391);
                                                float v2430 = saturate((mad((-v2424), v2424, 1.0f)));
                                                float v2431 = v2423 * v2400;
                                                float v2433 = v2423 * v2398;
                                                float v2434 = v2423 * v2402;
                                                float v2440 = ((v2430 * v2430) * v1894) * (saturate(mad(v2326, v1971, v1908)));
                                                float v2444 = (v1689 * v2343) * v2440;
                                                float v2445 = mad(v1555, v2408, (mad(v1553, v2410, (v1554 * v2407))));
                                                float v2446 = rsqrt((asfloat(0x38d1b717u) + (mad(v2427, v2427, (mad(v2426, v2426, (v2425 * v2425)))))));
                                                float v2448 = mad(v1536, v2408, (mad(v1534, v2410, (v1535 * v2407))));
                                                float v2449 = v2446 * v2446;
                                                float v2450 = v2426 * v2446;
                                                bool v2451 = v2426 == 0.0f;
                                                float v2452 = v2451 ? 0.0f : v2450;
                                                float v2453 = v2425 * v2446;
                                                bool v2454 = v2425 == 0.0f;
                                                float v2455 = v2454 ? 0.0f : v2453;
                                                float v2456 = v2427 * v2446;
                                                bool v2457 = v2427 == 0.0f;
                                                float v2458 = v2457 ? 0.0f : v2456;
                                                float v2459 = v2449 * v2440;
                                                if (v1956)
                                                {
                                                    float v2462 = abs(v2445);
                                                    float v2463 = abs(v2418);
                                                    float v2464 = abs(v2448);
                                                    bool v2465 = v2464 >= v2462;
                                                    bool v2466 = v2464 >= v2463;
                                                    bool v2467 = v2465 && v2466;
                                                    bool v2468 = v2463 >= v2462;
                                                    float v2469 = v2468 ? v2418 : v2445;
                                                    bool v2472 = v2448 < 0.0f;
                                                    bool v2473 = v2445 < 0.0f;
                                                    float v2474 = -v2445;
                                                    float v2475 = -v2448;
                                                    float v2476 = v2472 ? v2474 : v2445;
                                                    float v2477 = v2473 ? v2448 : v2475;
                                                    float v2478 = v2468 ? v2445 : v2477;
                                                    bool v2480 = v2418 < 0.0f;
                                                    float v2481 = -v2418;
                                                    float v2482 = v2480 ? v2475 : v2448;
                                                    float v2483 = v2468 ? v2482 : v2481;
                                                    float v2486 = exactRcp((abs(((v2467 ? v2448 : v2469) * 2.0f))));
                                                    uint v2487 = v2472 ? 5u : 4u;
                                                    uint v2488 = v2480 ? 3u : 2u;
                                                    uint v2489 = v2473 ? 1u : 0u;
                                                    uint v2490 = v2468 ? v2488 : v2489;
                                                    uint v2491 = v2467 ? v2487 : v2490;
                                                    float v2492 = (v2467 ? v2476 : v2478) * v2486;
                                                    float v2494 = (v2467 ? v2481 : v2483) * v2486;
                                                    float v2496 = mad((v2492 + 1.5f), 2.0f, -3.0f);
                                                    float v2497 = mad((v2494 + 1.5f), 2.0f, -3.0f);
                                                    float v2498 = -v2496;
                                                    float v2499 = -v2497;
                                                    bool v2500 = v2491 == 1u;
                                                    float v2501 = v2500 ? -1.0f : 1.0f;
                                                    bool v2502 = v2491 == 2u;
                                                    bool v2503 = v2491 == 3u;
                                                    bool v2504 = v2503 || v2502;
                                                    bool v2505 = v2491 == 4u;
                                                    bool v2506 = v2505 || v2504;
                                                    float v2507 = v2506 ? v2496 : v2501;
                                                    bool v2508 = v2491 == 5u;
                                                    float v2510 = v2502 ? 1.0f : v2499;
                                                    float v2511 = v2503 ? -1.0f : v2510;
                                                    float v2512 = v2500 ? v2496 : v2498;
                                                    float v2513 = v2502 ? v2497 : v2512;
                                                    float v2514 = v2503 ? v2499 : v2513;
                                                    float v2515 = v2505 ? 1.0f : v2514;
                                                    float v2516 = v2508 ? -1.0f : v2515;
                                                    float4 v2517 = cubeView(v1975).SampleLevel(smp0, float3((v2508 ? v2498 : v2507), v2511, v2516), 0.0f);
                                                    v2522 = v2517.x;
                                                    v2523 = v2517.y;
                                                    v2524 = v2517.z;
                                                }
                                                else
                                                {
                                                    v2522 = 1.0f;
                                                    v2523 = 1.0f;
                                                    v2524 = 1.0f;
                                                }
                                                float v2525 = v2444 * v2359;
                                                if (v1957)
                                                {
                                                    float v2529 = abs(v2445);
                                                    float v2530 = abs(v2418);
                                                    float v2531 = abs(v2448);
                                                    bool v2532 = v2531 >= v2529;
                                                    bool v2533 = v2531 >= v2530;
                                                    bool v2534 = v2532 && v2533;
                                                    bool v2535 = v2530 >= v2529;
                                                    bool v2536 = v2448 < 0.0f;
                                                    bool v2537 = v2445 < 0.0f;
                                                    float v2538 = -v2445;
                                                    float v2539 = -v2448;
                                                    float v2540 = v2536 ? v2538 : v2445;
                                                    float v2541 = v2537 ? v2448 : v2539;
                                                    float v2542 = v2535 ? v2445 : v2541;
                                                    bool v2544 = v2418 < 0.0f;
                                                    float v2545 = -v2418;
                                                    float v2546 = v2544 ? v2539 : v2448;
                                                    float v2547 = v2535 ? v2546 : v2545;
                                                    uint v2549 = v2536 ? 5u : 4u;
                                                    uint v2550 = v2544 ? 3u : 2u;
                                                    uint v2551 = v2537 ? 1u : 0u;
                                                    uint v2552 = v2535 ? v2550 : v2551;
                                                    uint v2553 = v2534 ? v2549 : v2552;
                                                    float v2554 = v2535 ? v2418 : v2445;
                                                    float v2558 = mad((-v2433), v1492, v2425);
                                                    float v2560 = exactRcp((abs(((v2534 ? v2448 : v2554) * 2.0f))));
                                                    float v2561 = 40.0f * v1899;
                                                    float v2563 = mad((-v2431), v1492, v2426);
                                                    float v2564 = v2558 * v2446;
                                                    bool v2565 = v2558 == 0.0f;
                                                    float v2566 = v2565 ? 0.0f : v2564;
                                                    float v2568 = mad((-v2434), v1492, v2427);
                                                    float4 v2570 = lightPos;
                                                    float v2574 = (v2534 ? v2540 : v2542) * v2560;
                                                    float v2576 = (v2534 ? v2545 : v2547) * v2560;
                                                    float v2578 = v2568 * v2446;
                                                    bool v2579 = v2568 == 0.0f;
                                                    float v2580 = v2579 ? 0.0f : v2578;
                                                    float v2581 = mad((v2574 + 1.5f), 2.0f, -3.0f);
                                                    float v2582 = mad((v2576 + 1.5f), 2.0f, -3.0f);
                                                    float v2583 = -v2581;
                                                    float v2584 = -v2582;
                                                    bool v2585 = v2553 == 1u;
                                                    float v2586 = v2585 ? -1.0f : 1.0f;
                                                    bool v2587 = v2553 == 2u;
                                                    bool v2588 = v2553 == 3u;
                                                    bool v2589 = v2588 || v2587;
                                                    bool v2590 = v2553 == 4u;
                                                    bool v2591 = v2590 || v2589;
                                                    float v2592 = v2591 ? v2581 : v2586;
                                                    bool v2593 = v2553 == 5u;
                                                    float v2595 = v2587 ? 1.0f : v2584;
                                                    float v2596 = v2588 ? -1.0f : v2595;
                                                    float v2597 = v2585 ? v2581 : v2583;
                                                    float v2598 = v2587 ? v2582 : v2597;
                                                    float v2599 = v2588 ? v2584 : v2598;
                                                    float v2600 = v2590 ? 1.0f : v2599;
                                                    float v2601 = v2593 ? -1.0f : v2600;
                                                    float4 v2602 = cubeView(v1976).SampleLevel(smp2, float3((v2593 ? v2583 : v2592), v2596, v2601), v2561);
                                                    float v2607 = v2563 * v2446;
                                                    bool v2608 = v2563 == 0.0f;
                                                    float v2609 = v2608 ? 0.0f : v2607;
                                                    float v2614 = mad(v2580, v2391, (mad(v2609, v2390, (v2566 * v2389))));
                                                    float v2616 = (v1899 * v1899) - (mad(v2391, v2391, (mad(v2390, v2390, (v2389 * v2389)))));
                                                    float v2620 = v2614 - (sqrt(mad(v2614, v2614, v2616)));
                                                    float v2622 = mad(v2620, v2609, (v338 - v2570.x));
                                                    float v2623 = mad(v2620, v2566, (v339 - v2570.y));
                                                    float v2624 = mad(v2620, v2580, (v269 - v2570.z));
                                                    float v2631 = mad(v1555, v2624, (mad(v1553, v2622, (v1554 * v2623))));
                                                    float v2632 = mad(v1544, v2624, (mad(v1546, v2622, (v1545 * v2623))));
                                                    float v2633 = mad(v1536, v2624, (mad(v1534, v2622, (v1535 * v2623))));
                                                    float v2634 = -v2631;
                                                    float v2635 = -v2633;
                                                    float v2636 = abs(v2631);
                                                    float v2637 = abs(v2632);
                                                    float v2638 = abs(v2633);
                                                    bool v2639 = v2638 >= v2636;
                                                    bool v2640 = v2638 >= v2637;
                                                    bool v2641 = v2639 && v2640;
                                                    bool v2642 = v2637 >= v2636;
                                                    float v2643 = v2642 ? v2632 : v2634;
                                                    bool v2646 = v2632 < 0.0f;
                                                    float v2647 = -v2632;
                                                    float v2648 = v2646 ? v2633 : v2635;
                                                    float v2649 = v2642 ? v2648 : v2647;
                                                    bool v2651 = v2635 < 0.0f;
                                                    bool v2652 = v2634 < 0.0f;
                                                    float v2653 = v2651 ? v2631 : v2634;
                                                    float v2654 = v2652 ? v2635 : v2633;
                                                    float v2655 = v2642 ? v2634 : v2654;
                                                    uint v2657 = v2651 ? 5u : 4u;
                                                    uint v2658 = v2646 ? 3u : 2u;
                                                    uint v2659 = v2652 ? 1u : 0u;
                                                    uint v2660 = v2642 ? v2658 : v2659;
                                                    uint v2661 = v2641 ? v2657 : v2660;
                                                    float v2663 = exactRcp((abs(((v2641 ? v2635 : v2643) * 2.0f))));
                                                    float v2664 = (v2641 ? v2653 : v2655) * v2663;
                                                    float v2666 = (v2641 ? v2647 : v2649) * v2663;
                                                    float v2668 = mad((v2664 + 1.5f), 2.0f, -3.0f);
                                                    float v2669 = mad((v2666 + 1.5f), 2.0f, -3.0f);
                                                    float v2670 = -v2668;
                                                    float v2671 = -v2669;
                                                    bool v2672 = v2661 == 1u;
                                                    float v2673 = v2672 ? -1.0f : 1.0f;
                                                    bool v2674 = v2661 == 2u;
                                                    bool v2675 = v2661 == 3u;
                                                    bool v2676 = v2675 || v2674;
                                                    bool v2677 = v2661 == 4u;
                                                    bool v2678 = v2677 || v2676;
                                                    float v2679 = v2678 ? v2668 : v2673;
                                                    bool v2680 = v2661 == 5u;
                                                    float v2682 = v2674 ? 1.0f : v2671;
                                                    float v2683 = v2675 ? -1.0f : v2682;
                                                    float v2684 = v2672 ? v2668 : v2670;
                                                    float v2685 = v2674 ? v2669 : v2684;
                                                    float v2686 = v2675 ? v2671 : v2685;
                                                    float v2687 = v2677 ? 1.0f : v2686;
                                                    float v2688 = v2680 ? -1.0f : v2687;
                                                    float4 v2689 = cubeView(v1976).SampleLevel(smp2, float3((v2680 ? v2670 : v2679), v2683, v2688), v1970);
                                                    v3428 = v2326;
                                                    v3429 = v2334;
                                                    v3430 = v2337;
                                                    v3431 = v2331;
                                                    v3432 = v2459;
                                                    v3433 = v2525;
                                                    v3434 = v2446;
                                                    v3435 = v2458;
                                                    v3436 = v2452;
                                                    v3437 = v2455;
                                                    v3438 = v2444;
                                                    v3439 = v2522;
                                                    v3440 = v2523;
                                                    v3441 = v2524;
                                                    v3442 = v2689.x;
                                                    v3443 = v2689.y;
                                                    v3444 = v2689.z;
                                                    v3445 = v2602.x;
                                                    v3446 = v2602.y;
                                                    v3447 = v2602.z;
                                                }
                                                else
                                                {
                                                    v3428 = v2326;
                                                    v3429 = v2334;
                                                    v3430 = v2337;
                                                    v3431 = v2331;
                                                    v3432 = v2459;
                                                    v3433 = v2525;
                                                    v3434 = v2446;
                                                    v3435 = v2458;
                                                    v3436 = v2452;
                                                    v3437 = v2455;
                                                    v3438 = v2444;
                                                    v3439 = v2522;
                                                    v3440 = v2523;
                                                    v3441 = v2524;
                                                    v3442 = 1.0f;
                                                    v3443 = 1.0f;
                                                    v3444 = 1.0f;
                                                    v3445 = 1.0f;
                                                    v3446 = 1.0f;
                                                    v3447 = 1.0f;
                                                }
                                            }
                                        }
                                        else
                                        {
                                            float v1986 = v1899 * v1899;
                                            float v1987 = exactRcp(v1938);
                                            bool v1988 = 0.0f > v1973;
                                            uint v1991 = asuint((sqrt(abs(v1973))));
                                            float v1993 = v1986 * v1987;
                                            bool v1994 = v1986 == 0.0f;
                                            float v1995 = v1994 ? 0.0f : v1993;
                                            uint v1998 = v1991 ^ 2147483648u;
                                            float v2003 = mad((-v1544), v1952, (-(mad(v1546, v1950, (v1545 * v1951)))));
                                            float v2005 = mad((asfloat((v1988 ? v1998 : v1991))), 0.5f, 0.5f);
                                            float v2008 = sqrt((saturate((mad(rsqrt(v1995), asfloat(0x3c257eb5u), asfloat(0xbc257eb5u))))));
                                            float v2010 = (t2_9.SampleLevel(smp0, float2(v2005, v2008), 0.0f)).x;
                                            float v2013 = mad(v1539, v648, (mad(v1533, v641, (v1518 * v646))));
                                            float v2015 = mad(v2013, v646, (-v1518));
                                            float v2017 = mad(v2013, v641, (-v1533));
                                            float v2019 = mad(v2013, v648, (-v1539));
                                            float v2024 = (rsqrt((mad(v2019, v2019, (mad(v2017, v2017, (v2015 * v2015))))))) * v1899;
                                            bool v2025 = v1899 == 0.0f;
                                            float v2027 = saturate((v2025 ? 0.0f : v2024));
                                            float v2028 = mad(v2027, v2015, v1518);
                                            float v2029 = v1974 * v1938;
                                            float v2030 = mad(v2027, v2017, v1533);
                                            float v2031 = mad(v2027, v2019, v1539);
                                            float v2035 = saturate((mad((-v2029), v2029, 1.0f)));
                                            float v2043 = rsqrt((mad(v2031, v2031, (mad(v2030, v2030, (v2028 * v2028))))));
                                            float v2044 = ((v2035 * v2035) * v1894) * (saturate(mad(v1971, v1938, v1908)));
                                            float v2047 = (v1689 * v1995) * v2044;
                                            float v2049 = mad(v1555, v1952, (mad(v1553, v1950, (v1554 * v1951))));
                                            float v2050 = v2043 * v2043;
                                            float v2051 = v2031 * v2043;
                                            bool v2052 = v2031 == 0.0f;
                                            float v2053 = v2052 ? 0.0f : v2051;
                                            float v2054 = mad(v1536, v1952, (mad(v1534, v1950, (v1535 * v1951))));
                                            float v2055 = v2028 * v2043;
                                            bool v2056 = v2028 == 0.0f;
                                            float v2057 = v2056 ? 0.0f : v2055;
                                            float v2058 = v2030 * v2043;
                                            bool v2059 = v2030 == 0.0f;
                                            float v2060 = v2059 ? 0.0f : v2058;
                                            float v2061 = v2050 * v2044;
                                            if (v1956)
                                            {
                                                float v2064 = abs(v2049);
                                                float v2065 = abs(v2003);
                                                float v2066 = abs(v2054);
                                                bool v2067 = v2066 >= v2064;
                                                bool v2068 = v2066 >= v2065;
                                                bool v2069 = v2067 && v2068;
                                                bool v2070 = v2065 >= v2064;
                                                float v2071 = v2070 ? v2003 : v2049;
                                                bool v2074 = v2054 < 0.0f;
                                                bool v2075 = v2049 < 0.0f;
                                                float v2076 = -v2049;
                                                float v2077 = -v2054;
                                                float v2078 = v2074 ? v2076 : v2049;
                                                float v2079 = v2075 ? v2054 : v2077;
                                                float v2080 = v2070 ? v2049 : v2079;
                                                bool v2082 = v2003 < 0.0f;
                                                float v2083 = -v2003;
                                                float v2084 = v2082 ? v2077 : v2054;
                                                float v2085 = v2070 ? v2084 : v2083;
                                                float v2088 = exactRcp((abs(((v2069 ? v2054 : v2071) * 2.0f))));
                                                uint v2089 = v2074 ? 5u : 4u;
                                                uint v2090 = v2082 ? 3u : 2u;
                                                uint v2091 = v2075 ? 1u : 0u;
                                                uint v2092 = v2070 ? v2090 : v2091;
                                                uint v2093 = v2069 ? v2089 : v2092;
                                                float v2094 = (v2069 ? v2078 : v2080) * v2088;
                                                float v2096 = (v2069 ? v2083 : v2085) * v2088;
                                                float v2098 = mad((v2094 + 1.5f), 2.0f, -3.0f);
                                                float v2099 = mad((v2096 + 1.5f), 2.0f, -3.0f);
                                                float v2100 = -v2098;
                                                float v2101 = -v2099;
                                                bool v2102 = v2093 == 1u;
                                                float v2103 = v2102 ? -1.0f : 1.0f;
                                                bool v2104 = v2093 == 2u;
                                                bool v2105 = v2093 == 3u;
                                                bool v2106 = v2105 || v2104;
                                                bool v2107 = v2093 == 4u;
                                                bool v2108 = v2107 || v2106;
                                                float v2109 = v2108 ? v2098 : v2103;
                                                bool v2110 = v2093 == 5u;
                                                float v2112 = v2104 ? 1.0f : v2101;
                                                float v2113 = v2105 ? -1.0f : v2112;
                                                float v2114 = v2102 ? v2098 : v2100;
                                                float v2115 = v2104 ? v2099 : v2114;
                                                float v2116 = v2105 ? v2101 : v2115;
                                                float v2117 = v2107 ? 1.0f : v2116;
                                                float v2118 = v2110 ? -1.0f : v2117;
                                                float4 v2119 = cubeView(v1975).SampleLevel(smp0, float3((v2110 ? v2100 : v2109), v2113, v2118), 0.0f);
                                                v2124 = v2119.x;
                                                v2125 = v2119.y;
                                                v2126 = v2119.z;
                                            }
                                            else
                                            {
                                                v2124 = 1.0f;
                                                v2125 = 1.0f;
                                                v2126 = 1.0f;
                                            }
                                            float v2127 = v2047 * v2010;
                                            if (v1957)
                                            {
                                                float v2134 = abs(v2049);
                                                float v2135 = abs(v2003);
                                                float v2136 = abs(v2054);
                                                bool v2137 = v2136 >= v2134;
                                                bool v2138 = v2136 >= v2135;
                                                bool v2139 = v2137 && v2138;
                                                bool v2140 = v2135 >= v2134;
                                                float v2141 = v2140 ? v2003 : v2049;
                                                bool v2144 = v2003 < 0.0f;
                                                float v2145 = -v2003;
                                                float v2146 = -v2054;
                                                float v2147 = v2144 ? v2146 : v2054;
                                                float v2148 = v2140 ? v2147 : v2145;
                                                bool v2150 = v2054 < 0.0f;
                                                bool v2151 = v2049 < 0.0f;
                                                uint v2152 = v2150 ? 5u : 4u;
                                                uint v2153 = v2144 ? 3u : 2u;
                                                uint v2154 = v2151 ? 1u : 0u;
                                                uint v2155 = v2140 ? v2153 : v2154;
                                                uint v2156 = v2139 ? v2152 : v2155;
                                                float v2157 = -v2049;
                                                float v2158 = v2150 ? v2157 : v2049;
                                                float v2159 = v2151 ? v2054 : v2146;
                                                float v2160 = v2140 ? v2049 : v2159;
                                                float v2163 = exactRcp((abs(((v2139 ? v2054 : v2141) * 2.0f))));
                                                float v2164 = 40.0f * v1899;
                                                float v2167 = (v2139 ? v2158 : v2160) * v2163;
                                                float v2169 = (v2139 ? v2145 : v2148) * v2163;
                                                float v2171 = mad((v2167 + 1.5f), 2.0f, -3.0f);
                                                float v2172 = mad((v2169 + 1.5f), 2.0f, -3.0f);
                                                float v2173 = -v2171;
                                                float v2174 = -v2172;
                                                bool v2175 = v2156 == 1u;
                                                float v2176 = v2175 ? -1.0f : 1.0f;
                                                bool v2177 = v2156 == 2u;
                                                bool v2178 = v2156 == 3u;
                                                bool v2179 = v2178 || v2177;
                                                bool v2180 = v2156 == 4u;
                                                bool v2181 = v2180 || v2179;
                                                float v2182 = v2181 ? v2171 : v2176;
                                                bool v2183 = v2156 == 5u;
                                                float v2185 = v2177 ? 1.0f : v2174;
                                                float v2186 = v2178 ? -1.0f : v2185;
                                                float v2187 = v2175 ? v2171 : v2173;
                                                float v2188 = v2177 ? v2172 : v2187;
                                                float v2189 = v2178 ? v2174 : v2188;
                                                float v2190 = v2180 ? 1.0f : v2189;
                                                float v2191 = v2183 ? -1.0f : v2190;
                                                float4 v2192 = cubeView(v1976).SampleLevel(smp2, float3((v2183 ? v2173 : v2182), v2186, v2191), v2164);
                                                float v2198 = mad((v1951 - v2057), v1492, v2057);
                                                float v2199 = mad((v1950 - v2060), v1492, v2060);
                                                float v2200 = mad((v1952 - v2053), v1492, v2053);
                                                float v2203 = mad(v2200, v1539, (mad(v2199, v1533, (v2198 * v1518))));
                                                float v2206 = v2203 - (sqrt((mad(v2203, v2203, ((v1899 * v1899) - v1938)))));
                                                float v2207 = mad(v2206, v2198, (-v1518));
                                                float v2208 = mad(v2206, v2200, (-v1539));
                                                float v2209 = mad(v2206, v2199, (-v1533));
                                                float v2216 = mad(v1544, v2208, (mad(v1546, v2209, (v1545 * v2207))));
                                                float v2217 = mad(v1555, v2208, (mad(v1553, v2209, (v1554 * v2207))));
                                                float v2218 = mad(v1536, v2208, (mad(v1534, v2209, (v1535 * v2207))));
                                                float v2219 = -v2217;
                                                float v2220 = -v2218;
                                                float v2221 = abs(v2217);
                                                float v2222 = abs(v2216);
                                                float v2223 = abs(v2218);
                                                bool v2224 = v2223 >= v2221;
                                                bool v2225 = v2223 >= v2222;
                                                bool v2226 = v2224 && v2225;
                                                bool v2227 = v2222 >= v2221;
                                                float v2228 = v2227 ? v2216 : v2219;
                                                bool v2231 = v2216 < 0.0f;
                                                float v2232 = -v2216;
                                                float v2233 = v2231 ? v2218 : v2220;
                                                float v2234 = v2227 ? v2233 : v2232;
                                                bool v2236 = v2220 < 0.0f;
                                                bool v2237 = v2219 < 0.0f;
                                                float v2238 = v2236 ? v2217 : v2219;
                                                float v2239 = v2237 ? v2220 : v2218;
                                                float v2240 = v2227 ? v2219 : v2239;
                                                uint v2242 = v2236 ? 5u : 4u;
                                                uint v2243 = v2231 ? 3u : 2u;
                                                uint v2244 = v2237 ? 1u : 0u;
                                                uint v2245 = v2227 ? v2243 : v2244;
                                                uint v2246 = v2226 ? v2242 : v2245;
                                                float v2248 = exactRcp((abs(((v2226 ? v2220 : v2228) * 2.0f))));
                                                float v2249 = (v2226 ? v2238 : v2240) * v2248;
                                                float v2251 = (v2226 ? v2232 : v2234) * v2248;
                                                float v2253 = mad((v2249 + 1.5f), 2.0f, -3.0f);
                                                float v2254 = mad((v2251 + 1.5f), 2.0f, -3.0f);
                                                float v2255 = -v2253;
                                                float v2256 = -v2254;
                                                bool v2257 = v2246 == 1u;
                                                float v2258 = v2257 ? -1.0f : 1.0f;
                                                bool v2259 = v2246 == 2u;
                                                bool v2260 = v2246 == 3u;
                                                bool v2261 = v2260 || v2259;
                                                bool v2262 = v2246 == 4u;
                                                bool v2263 = v2262 || v2261;
                                                float v2264 = v2263 ? v2253 : v2258;
                                                bool v2265 = v2246 == 5u;
                                                float v2267 = v2259 ? 1.0f : v2256;
                                                float v2268 = v2260 ? -1.0f : v2267;
                                                float v2269 = v2257 ? v2253 : v2255;
                                                float v2270 = v2259 ? v2254 : v2269;
                                                float v2271 = v2260 ? v2256 : v2270;
                                                float v2272 = v2262 ? 1.0f : v2271;
                                                float v2273 = v2265 ? -1.0f : v2272;
                                                float4 v2274 = cubeView(v1976).SampleLevel(smp2, float3((v2265 ? v2255 : v2264), v2268, v2273), v1970);
                                                v3152 = v2061;
                                                v3153 = v2127;
                                                v3154 = v2043;
                                                v3155 = v2053;
                                                v3156 = v2060;
                                                v3157 = v2057;
                                                v3158 = v2047;
                                                v3159 = v2124;
                                                v3160 = v2125;
                                                v3161 = v2126;
                                                v3162 = v2274.x;
                                                v3163 = v2274.y;
                                                v3164 = v2274.z;
                                                v3165 = v2192.x;
                                                v3166 = v2192.y;
                                                v3167 = v2192.z;
                                            }
                                            else
                                            {
                                                v3152 = v2061;
                                                v3153 = v2127;
                                                v3154 = v2043;
                                                v3155 = v2053;
                                                v3156 = v2060;
                                                v3157 = v2057;
                                                v3158 = v2047;
                                                v3159 = v2124;
                                                v3160 = v2125;
                                                v3161 = v2126;
                                                v3162 = 1.0f;
                                                v3163 = 1.0f;
                                                v3164 = 1.0f;
                                                v3165 = 1.0f;
                                                v3166 = 1.0f;
                                                v3167 = 1.0f;
                                            }
                                            v3428 = v1938;
                                            v3429 = v1950;
                                            v3430 = v1952;
                                            v3431 = v1951;
                                            v3432 = v3152;
                                            v3433 = v3153;
                                            v3434 = v3154;
                                            v3435 = v3155;
                                            v3436 = v3156;
                                            v3437 = v3157;
                                            v3438 = v3158;
                                            v3439 = v3159;
                                            v3440 = v3160;
                                            v3441 = v3161;
                                            v3442 = v3162;
                                            v3443 = v3163;
                                            v3444 = v3164;
                                            v3445 = v3165;
                                            v3446 = v3166;
                                            v3447 = v3167;
                                        }
                                    }
                                    float v3459 = asfloat(0x3b808081u) * (float(((v1688 >> 9u) & 0xffu)));
                                    float v3463 = f16tof32((32736u & (v1468 << 5u)));
                                    float v3464 = mad(v3459, (-1.0f + v3447), 1.0f);
                                    float v3465 = mad(v3459, (-1.0f + v3446), 1.0f);
                                    float v3466 = mad(v3459, (-1.0f + v3445), 1.0f);
                                    uint v3470 = (shifts >> 24u) & 12u;
                                    uint v3471 = ((511u & (lightParams.x)) << 4u) + v3470;
                                    float4 v3472 = t2_2.Load<float4>(v3471);
                                    float v3476 = v3472.w;
                                    float v3477 = v3472.x * v3476;
                                    float v3478 = v3472.y * v3476;
                                    float v3479 = v3472.z * v3476;
                                    if (v1956)
                                    {
                                        uint v3482 = v1466 & 16777215u;
                                        bool v3483 = v3482 == 0u;
                                        if (v3483)
                                        {
                                            v3503 = v3439;
                                            v3504 = v3440;
                                            v3505 = v3441;
                                        }
                                        else
                                        {
                                            float v3491 = 1.0f - v3440;
                                            float v3499 = (saturate((mad(asfloat(0x3b808081u), (float(((v3482 >> 8u) & 0xffu))), v3491)))) * v3439;
                                            v3503 = ((saturate((mad(asfloat(0x3b808081u), (float((v1466 & 255u))), v3491)))) * v3439);
                                            v3504 = v3499;
                                            v3505 = ((saturate((mad(asfloat(0x3b808081u), (float((v3482 >> 16u))), v3491)))) * v3439);
                                        }
                                        float v3511 = saturate((mad((f16tof32(asuint(v1907))), v3428, v1890)));
                                        float v3513 = mad(v3511, (1.0f - v3503), v3503);
                                        float v3514 = mad(v3511, (1.0f - v3504), v3504);
                                        float v3515 = mad(v3511, (1.0f - v3505), v3505);
                                        v3524 = ((asfloat(0x3eaaaaabu) * v3463) * ((v3513 + v3514) + v3515));
                                        v3525 = (v3479 * v3515);
                                        v3526 = (v3478 * v3514);
                                        v3527 = (v3477 * v3513);
                                    }
                                    else
                                    {
                                        v3524 = v3463;
                                        v3525 = v3479;
                                        v3526 = v3478;
                                        v3527 = v3477;
                                    }
                                    uint v3532 = lightFlags;
                                    bool v3534 = (262144u & v3532) == 0u;
                                    if (v3534)
                                    {
                                        v3548 = 1.0f;
                                        v3549 = 1.0f;
                                        v3550 = 1.0f;
                                    }
                                    else
                                    {
                                        float v3536 = sqrt(v1938);
                                        v3548 = (exp2(((asfloat(0xbfb8aa3bu) * v586) * v3536)));
                                        v3549 = (exp2(((asfloat(0xbfb8aa3bu) * v572) * v3536)));
                                        v3550 = (exp2(((asfloat(0xbfb8aa3bu) * v583) * v3536)));
                                    }
                                    bool v3552 = 1u == ((v3532 >> 18u) & 0x1u);
                                    if (v3552)
                                    {
                                        float v3556 = max((-v1952), 0.0f);
                                        float v3558 = (v3556 * v3556) * v3556;
                                        float v3559 = v3558 * v3549;
                                        float v3560 = v3558 * v3550;
                                        float v3561 = v3558 * v3548;
                                        v3563 = v3561;
                                        v3564 = v3559;
                                        v3565 = v3560;
                                    }
                                    else
                                    {
                                        v3563 = v3548;
                                        v3564 = v3549;
                                        v3565 = v3550;
                                    }
                                    float v3566 = v3431 - v613;
                                    float v3567 = v3437 - v613;
                                    float v3568 = v3436 - v615;
                                    float v3569 = v3429 - v615;
                                    float v3570 = v3435 - v619;
                                    float v3573 = v3430 - v619;
                                    float v3574 = v3565 * v3526;
                                    float v3578 = v3564 * v3527;
                                    float v3587 = rsqrt((max((mad(v3573, v3573, (mad(v3569, v3569, (v3566 * v3566))))), asfloat(0x00800000u))));
                                    float v3588 = v3563 * v3525;
                                    float v3589 = mad(v177, v3430, (mad(v179, v3429, (v178 * v3431))));
                                    float v3590 = mad(v177, v3435, (mad(v179, v3436, (v178 * v3437))));
                                    float v3592 = rsqrt((max((mad(v3570, v3570, (mad(v3568, v3568, (v3567 * v3567))))), asfloat(0x00800000u))));
                                    float v3595 = (v3476 * v3433) * v3524;
                                    float v3597 = (f16tof32((v1468 >> 16u))) * v3434;
                                    float v3599 = v3592 * v3567;
                                    float v3600 = v3592 * v3568;
                                    float v3601 = v3592 * v3570;
                                    float v3608 = mad(v3430, (v3587 * v3573), (mad(v3429, (v3587 * v3569), (v3431 * (v3587 * v3566)))));
                                    float v3609 = mad(v177, v3601, (mad(v179, v3600, (v178 * v3599))));
                                    float v3610 = mad(v3435, v3601, (mad(v3436, v3600, (v3437 * v3599))));
                                    if (v1957)
                                    {
                                        v3620 = (v3578 * v3466);
                                        v3621 = (v3574 * v3465);
                                        v3622 = (v3578 * v3442);
                                        v3623 = (v3574 * v3443);
                                        v3624 = (v3588 * v3444);
                                        v3625 = (v3588 * v3464);
                                    }
                                    else
                                    {
                                        v3620 = v3578;
                                        v3621 = v3574;
                                        v3622 = v3578;
                                        v3623 = v3574;
                                        v3624 = v3588;
                                        v3625 = v3588;
                                    }
                                    float v3632 = mad(asfloat(0x3e59999au), v3622, (asfloat(0x3f372474u) * v3623));
                                    float v3633 = mad(asfloat(0x3d93a92au), v3624, v3632);
                                    v3641 = v3432;
                                    v3642 = v3433;
                                    v3643 = v3620;
                                    v3644 = v3621;
                                    v3645 = v3595;
                                    v3646 = v3438;
                                    v3647 = (mad((v3633 - v3622), v740, v3622));
                                    v3648 = (mad((v3633 - v3623), v740, v3623));
                                    v3649 = (mad((v3633 - v3624), v740, v3624));
                                    v3650 = saturate(v3590);
                                    v3651 = v3625;
                                    v3652 = v3597;
                                    v3653 = saturate(v3610);
                                    v3654 = saturate(v3589);
                                    v3655 = saturate(v3608);
                                    v3656 = saturate(v3609);
                                }
                                else
                                {
                                    v3641 = 0.0f;
                                    v3642 = 0.0f;
                                    v3643 = 0.0f;
                                    v3644 = 0.0f;
                                    v3645 = 0.0f;
                                    v3646 = 0.0f;
                                    v3647 = 0.0f;
                                    v3648 = 0.0f;
                                    v3649 = 0.0f;
                                    v3650 = 0.0f;
                                    v3651 = 0.0f;
                                    v3652 = 0.0f;
                                    v3653 = 0.0f;
                                    v3654 = 0.0f;
                                    v3655 = 0.0f;
                                    v3656 = 0.0f;
                                }
                            }
                            else
                            {
                                v3641 = 0.0f;
                                v3642 = 0.0f;
                                v3643 = 0.0f;
                                v3644 = 0.0f;
                                v3645 = 0.0f;
                                v3646 = 0.0f;
                                v3647 = 0.0f;
                                v3648 = 0.0f;
                                v3649 = 0.0f;
                                v3650 = 0.0f;
                                v3651 = 0.0f;
                                v3652 = 0.0f;
                                v3653 = 0.0f;
                                v3654 = 0.0f;
                                v3655 = 0.0f;
                                v3656 = 0.0f;
                            }
                            bool v3657 = 0.0f < v3646;
                            if (v3657)
                            {
                                float v3660 = 1.0f - v634;
                                float v3661 = 1.0f - v3654;
                                float v3662 = v1489 + v1489;
                                float v3663 = v3655 * v3655;
                                float v3664 = v3656 * v1489;
                                float v3665 = v3660 * v3660;
                                float v3666 = v3661 * v3661;
                                float v3669 = mad(v1489, 0.5f, -1.0f);
                                float v3671 = v3666 * v3666;
                                float v3673 = v1489 * v1489;
                                float v3676 = (v3665 * v3665) * v3660;
                                float v3678 = v3671 * v3661;
                                float v3679 = exactRcp((mad(v3664, v3664, (mad((-v3656), v3656, 1.0f)))));
                                float v3680 = v3663 * v3662;
                                float v3690 = mad(v3678, v3669, 1.0f) * mad(v3669, v3676, 1.0f);
                                float v3691 = v1489 * v3679;
                                float v3692 = mad((mad(v1489, asfloat(0x3f3bc212u), asfloat(0xc02784cbu))), v1489, asfloat(0x403168f1u));
                                float v3694 = (asfloat(0x3a83126fu) + v3653) * v3673;
                                float v3698 = mad((mad(v3650, asfloat(0x4090924fu), asfloat(0xc15b4140u))), v3650, asfloat(0x417e370du));
                                float v3699 = v3650 * v1490;
                                float v3705 = mad((sqrt((mad((v3650 * v3650), (mad((-v1489), v1489, 1.0f)), v3673)))), v634, v3699);
                                float v3707 = 1.0f - v3653;
                                float v3708 = ((asfloat(0xbfbacd9fu) * v1489) * (mad(v3692, v1489, asfloat(0xbe4fa051u)))) * v3650;
                                float v3709 = mad((mad(v3698, v3650, asfloat(0xc111d1a2u))), v3650, asfloat(0x404615a0u));
                                float v3710 = exactRcp(v3705);
                                float v3711 = v3710 * 0.5f;
                                float v3713 = v3707 * v3707;
                                float v3714 = mad((mad((mad(v3663, v3662, -1.0f) * v3676), v3678, mad(v3671, v3661, v3676))), v3680, v3690);
                                float v3716 = exactRcp((mad((0.25f * v3652), mad(3.0f, v1489, v3652), v3694)));
                                float v3721 = exactRcp(mad(v3708, v3709, 1.0f));
                                float v3723 = (v3713 * v3713) * v3707;
                                float v3726 = v3694 * v3716;
                                bool v3727 = v3694 == 0.0f;
                                float v3730 = mad(v3723, (v1403 - v695), v695);
                                float v3731 = mad(v3723, (v1403 - v694), v694);
                                float v3732 = mad(v3723, (v1403 - v693), v693);
                                float v3733 = (((v3691 * v3691) * (asfloat(0x3ea2f983u) * v3650)) * v3711) * (v3727 ? 0.0f : v3726);
                                float v3734 = -1.0f + v3721;
                                float v3735 = asfloat(0x3ea2f983u) * ((mad(asfloat(0xbeaced5au), v1489, 1.0f)) * v3714);
                                float v3744 = 1.0f - v3730;
                                float v3745 = 1.0f - v3732;
                                float v3749 = 1.0f - v3731;
                                v3770 = (mad((v661 * v3745), v3645, v1439));
                                v3771 = (mad((v660 * v3749), v3645, v1440));
                                v3772 = (mad((v659 * v3744), v3645, v1441));
                                v3773 = (mad((v3651 * v3642), (v3735 * v3745), v1442));
                                v3774 = (mad((v3644 * v3642), (v3735 * v3749), v1443));
                                v3775 = (mad((v3643 * v3642), (v3735 * v3744), v1444));
                                v3776 = (mad((v3649 * ((v3732 * v3733) * mad(v3734, v693, 1.0f))), v3641, v1445));
                                v3777 = (mad((v3648 * ((v3731 * v3733) * mad(v3734, v694, 1.0f))), v3641, v1446));
                                v3778 = (mad((v3647 * ((v3730 * v3733) * mad(v3734, v695, 1.0f))), v3641, v1447));
                            }
                            else
                            {
                                v3770 = v1439;
                                v3771 = v1440;
                                v3772 = v1441;
                                v3773 = v1442;
                                v3774 = v1443;
                                v3775 = v1444;
                                v3776 = v1445;
                                v3777 = v1446;
                                v3778 = v1447;
                            }
                        }
                        else
                        {
                            v3770 = v1439;
                            v3771 = v1440;
                            v3772 = v1441;
                            v3773 = v1442;
                            v3774 = v1443;
                            v3775 = v1444;
                            v3776 = v1445;
                            v3777 = v1446;
                            v3778 = v1447;
                        }
                        bool v3779 = v1448 == v1451;
                        if (v3779)
                        {
                            break;
                        }
                        else
                        {
                            uint v3781 = v1451 ^ v1448;
                            uint v3782 = v1438 + 1u;
                            bool v3783 = v3782 < 128u;
                            if (v3783)
                            {
                                v1438 = v3782;
                                v1439 = v3770;
                                v1440 = v3771;
                                v1441 = v3772;
                                v1442 = v3773;
                                v1443 = v3774;
                                v1444 = v3775;
                                v1445 = v3776;
                                v1446 = v3777;
                                v1447 = v3778;
                                v1448 = v3781;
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
                    v3787 = v3770;
                    v3788 = v3771;
                    v3789 = v3772;
                    v3790 = v3773;
                    v3791 = v3774;
                    v3792 = v3775;
                    v3793 = v3776;
                    v3794 = v3777;
                    v3795 = v3778;
                }
                bool v3796 = v1431 > v1416;
                if (v3796)
                {
                    break;
                }
                else
                {
                    uint v3798 = v1420 + 1u;
                    bool v3799 = v3798 < 128u;
                    if (v3799)
                    {
                        v1420 = v3798;
                        v1421 = v3787;
                        v1422 = v3788;
                        v1423 = v3789;
                        v1424 = v3790;
                        v1425 = v3791;
                        v1426 = v3792;
                        v1427 = v3793;
                        v1428 = v3794;
                        v1429 = v3795;
                        v1430 = v1431;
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
            v3804 = v3787;
            v3805 = v3788;
            v3806 = v3789;
            v3807 = v3790;
            v3808 = v3791;
            v3809 = v3792;
            v3810 = v3793;
            v3811 = v3794;
            v3812 = v3795;
        }
    }
    else
    {
        v3804 = 0.0f;
        v3805 = 0.0f;
        v3806 = 0.0f;
        v3807 = v1398;
        v3808 = v1399;
        v3809 = v1400;
        v3810 = 0.0f;
        v3811 = 0.0f;
        v3812 = 0.0f;
    }
    bool v3823 = 65535u == v160;
    float v3824 = v1403 - v693;
    float v3825 = v1403 - v694;
    float v3826 = v1403 - v695;
    float4 v3829 = float4(exposure.Load<float2>(((shifts >> 16u) & 12u)), 0.0f, 0.0f);
    float v3830 = v3829.x;
    float v3831 = v3829.y;
    float4 v3834 = float4(view.Load<float2>((76u + (shifts & 12u))), 0.0f, 0.0f);
    float v3837 = v3834.x * v27;
    float v3838 = v3834.y * v147;
    float4 v3839 = t2_29.SampleLevel(smp1, float2(v634, v626), 0.0f);
    float v3840 = v3839.x;
    float v3841 = v3839.y;
    float v3842 = v3839.z;
    float4 v3843 = t2_19.SampleLevel(smp4, float2(v3837, v3838), 0.0f);
    float v3844 = v3843.x;
    float v3845 = v3843.y;
    float v3846 = v3843.z;
    float4 v3847 = t2_28.SampleLevel(smp0, float2(v3837, v3838), 0.0f);
    float v3851 = exactRcp(v3841);
    float v3852 = -v3841;
    float v3856 = v3830 * v3845;
    float v3857 = v3830 * v3844;
    float v3858 = v3830 * v3846;
    float v3863 = -1.0f + v3851;
    float v3864 = -v3840;
    float v3867 = mad(asfloat(0x3e59999au), v3857, (asfloat(0x3f372474u) * v3856));
    float v3872 = mad(asfloat(0x3d93a92au), v3858, v3867);
    float v3877 = -v3830;
    float v3886 = mad(mad(v3845, v3877, v3872), v740, v3856);
    float v3890 = mad(mad(v3844, v3877, v3872), v740, v3857);
    bool v3891 = 1u == (3u & v70);
    float v3893 = mad(mad(v3877, v3846, v3872), v740, v3858);
    float v3894 = v3830 * (((mad(v3864, v3824, mad(v3852, v693, 1.0f))) * v3842) * v3847.z);
    float v3895 = v3830 * (((mad(v3864, v3825, mad(v3852, v694, 1.0f))) * v3842) * v3847.y);
    float v3896 = v3830 * (((mad(v3864, v3826, mad(v3852, v695, 1.0f))) * v3842) * v3847.x);
    uint v3897 = v3891 ? 1u : 0u;
    float v3898 = (mad(v3863, v693, 1.0f) * (mad(v3840, v3824, (v3841 * v693)))) * v3893;
    float v3899 = (mad(v3863, v694, 1.0f) * (mad(v3840, v3825, (v3841 * v694)))) * v3886;
    float v3900 = (mad(v3863, v695, 1.0f) * (mad(v3840, v3826, (v3841 * v695)))) * v3890;
    if (v3823)
    {
        v3923 = v3897;
    }
    else
    {
        uint v3905 = (shifts >> 18u) & 12u;
        uint v3912 = ((materialIDs.Load(((min(((v160 * 48u) + 12u), (0x7fffffc0u - v3905))) + v3905))) >> 16u) << 5u;
        v3923 = ((((materials.Load(((v3912 + 4u) + ((shifts >> 20u) & 12u)))) >> 1u) & 0x1u) | v3897);
    }
    bool v3924 = 0u != v3923;
    if (v3924)
    {
        bool v3929 = v268 == 0.0f;
        uint v3934 = (shifts >> 2u) & 12u;
        float4 v3936 = t1_130.Load<float4>((144u + v3934));
        float v3938 = v3936.y;
        float v3940 = v3936.w;
        float4 v3942 = float4(t1_130.Load<float3>((164u + v3934)), 0.0f);
        float v3943 = v3942.x;
        float v3946 = exactRcp(v3936.x);
        float v3947 = v3940 * (log2((saturate((1.0f - v634)))));
        bool v3948 = v3940 == 0.0f;
        float4 v3953 = float4(t1_130.Load<float3>(v3934), 0.0f);
        float v3960 = v268 * v3946;
        float v3965 = mad((v3936.z - v3938), (saturate((v3929 ? 0.0f : v3960))), v3938);
        float v3966 = mad((v3942.y - v3943), (exp2((v3948 ? 0.0f : v3947))), v3943);
        float v3969 = (t1_130.Load<float>((24u + v3934))) * (((saturate((v3942.z + v177))) * v3965) * v3966);
        float v3970 = v3953.x * v3969;
        float v3971 = v3953.y * v3969;
        float v3972 = v3953.z * v3969;
        v3980 = mad(v3971, v3899, v3899);
        v3981 = mad(v3970, v3900, v3900);
        v3982 = mad(v3970, v3896, v3896);
        v3983 = mad(v3972, v3894, v3894);
        v3984 = mad(v3971, v3895, v3895);
        v3985 = mad(v3972, v3898, v3898);
    }
    else
    {
        v3980 = v3899;
        v3981 = v3900;
        v3982 = v3896;
        v3983 = v3894;
        v3984 = v3895;
        v3985 = v3898;
    }
    float v3992 = v3981 + v3812;
    bool v3993 = 6u == (7u & v70);
    float v3994 = mad(v3982, v1334, (v3982 + v3809));
    float v3995 = mad(v3984, v1334, (v3984 + v3808));
    float v3996 = mad(v3983, v1334, (v3983 + v3807));
    float v3997 = v3980 + v3811;
    float v3998 = v3985 + v3810;
    float v4003 = t2_7.Load<float>((552u + ((shifts >> 14u) & 12u)));
    bool v4004 = v4003 <= 0.0f;
    bool v4005 = v4004 || v3993;
    if (v4005)
    {
        v4107 = v3998;
        v4108 = v3997;
        v4109 = v3992;
    }
    else
    {
        uint4 v4010 = uint4(rawView(v761).Load2((v760 + 528u)), 0u, 0u);
        float4 v4019 = t2_30.Load(int3((uint((float(v4010.x) * v3837))), (uint((float(v4010.y) * v3838))), 0u));
        float v4023 = mad(v4019.y, 2.0f, -1.0f);
        float v4024 = mad(v4019.x, 2.0f, -1.0f);
        float v4025 = mad(v4019.z, 2.0f, -1.0f);
        float v4028 = mad(v4025, v4025, (mad(v4024, v4024, (v4023 * v4023))));
        float v4030 = saturate(sqrt(v4028));
        bool v4031 = 1.0f > v4030;
        if (v4031)
        {
            float v4035 = rsqrt(v4028);
            float v4036 = exactRcp((max(asfloat(0x38d1b717u), v4030)));
            float v4037 = v4035 * v4023;
            bool v4038 = v4023 == 0.0f;
            float v4040 = -v4035;
            float v4042 = v4035 * v4024;
            bool v4043 = v4024 == 0.0f;
            float v4047 = mad(mad(v4040, v4023, v178), v4030, (v4038 ? 0.0f : v4037));
            float v4048 = v4035 * v4025;
            bool v4049 = v4025 == 0.0f;
            float v4051 = mad(mad(v4040, v4024, v179), v4030, (v4043 ? 0.0f : v4042));
            float4 v4053 = float4(rawView(v761).Load<float3>((v760 + 68u)), 0.0f);
            float v4055 = v4053.y;
            float v4058 = mad(mad(v4040, v4025, v177), v4030, (v4049 ? 0.0f : v4048));
            float v4062 = rsqrt((max((mad(v4058, v4058, (mad(v4051, v4051, (v4047 * v4047))))), asfloat(0x00800000u))));
            float v4065 = max(asfloat(0x3dcccccdu), v626);
            float v4068 = v4053.z - v4055;
            float v4072 = exactRcp(v4068);
            uint v4073 = asuint(v4072);
            float v4074 = abs((v4065 - v4030));
            float v4077 = mad(asfloat(0x40490fdbu), (v4065 + v4030), (mad(asfloat(0xc0490fdbu), v4074, -0.0f)));
            float v4078 = (mad((v4058 * v4062), v648, (mad((v4051 * v4062), v641, ((v4047 * v4062) * v646))))) * v4036;
            float v4079 = mad(v4074, asfloat(0xc0490fdbu), asfloat(0x3fc90fdbu));
            float v4080 = exactRcp(v4077);
            bool v4082 = isinf(v4072);
            uint v4084 = v4073 & 2147483647u;
            float v4087 = -(mad((mad((v4078 * v4078), asfloat(0xbf32b8b7u), asfloat(0xbf5f66e8u))), v4078, v4079));
            float v4088 = v4087 * v4080;
            bool v4089 = v4087 == 0.0f;
            float v4095 = (saturate(((v4089 ? 0.0f : v4088) + 1.0f))) - v4055;
            float v4100 = -1.0f + (saturate(((asfloat((v4082 ? v4084 : v4073))) * v4095)));
            float v4101 = mad((max(0.0f, (mad((-v4053.x), v626, v4003)))), v4100, 1.0f);
            v4107 = (v4101 * v3998);
            v4108 = (v4101 * v3997);
            v4109 = (v4101 * v3992);
        }
        else
        {
            v4107 = v3998;
            v4108 = v3997;
            v4109 = v3992;
        }
    }
    float v4110 = v4109 + v3806;
    float v4111 = v4108 + v3805;
    float v4112 = v4107 + v3804;
    if (v3823)
    {
        v4212 = v4111;
        v4213 = v4112;
        v4214 = v4110;
    }
    else
    {
        uint v4117 = (shifts >> 18u) & 12u;
        uint v4128 = ((materialIDs.Load(((min(((v160 * 48u) + 12u), (0x7fffffc0u - v4117))) + v4117))) >> 16u) << 5u;
        uint v4131 = (shifts >> 20u) & 12u;
        uint v4134 = materials.Load(((v4128 + 4u) + v4131));
        float v4137 = asfloat(0x3b808081u) * (float((v4134 >> 24u)));
        float v4138 = (1.0f - (rawView(v761).Load<float>((v760 + 492u)))) * v4137;
        bool v4140 = 0u != asuint(v4138);
        if (v4140)
        {
            float4 v4152 = float4(rawView(v761).Load<float3>((v760 + ((14u + (14u & (v4134 >> 2u))) << 4u))), 0.0f);
            float4 v4162 = rawView(v761).Load<float4>((v760 + 176u));
            float v4164 = v4162.w;
            float4 v4166 = float4(rawView(v761).Load<float3>((v760 + 208u)), 0.0f);
            float v4169 = v4166.z;
            float v4170 = mad(v4166.x, v268, v4166.y);
            float v4171 = (materials.Load<float>(((v4128 + 20u) + v4131))) + v355;
            float v4172 = mad(v4162.x, (scene.Load<float>((1544u + ((shifts & 3u) << 2u)))), v4171);
            float v4179 = mad(v4172, asfloat(0x3e22f983u), (-(trunc((asfloat(0x3e22f983u) * v4172)))));
            float v4185 = abs((sin(((v4179 - round(v4179)) * asfloat(0x40c90fdbu)))));
            float v4188 = exactRcp((max(asfloat(0x3c23d70au), (mad(v4185, (1.0f - v4169), v4169)))));
            float v4189 = v4185 * v4188;
            float v4194 = mad(asfloat(0x3e59999au), v3994, (asfloat(0x3f372474u) * v3995));
            float v4197 = saturate(((v4170 * v4170) * mad(-2.0f, v4170, 3.0f)));
            float v4203 = max(asfloat(0x3e4ccccdu), (mad(asfloat(0x3d93a92au), v3996, v4194)));
            v4212 = (mad((v4164 * (((v4152.y * v4138) * v4189) * v4197)), v4203, v4111));
            v4213 = (mad((v4164 * (((v4152.z * v4138) * v4189) * v4197)), v4203, v4112));
            v4214 = (mad((v4164 * (((v4152.x * v4138) * v4189) * v4197)), v4203, v4110));
        }
        else
        {
            v4212 = v4111;
            v4213 = v4112;
            v4214 = v4110;
        }
    }
    float v4217 = v3831 * v4213;
    float v4218 = v3831 * v4212;
    float v4219 = v3831 * v4214;
    float v4220 = mad(asfloat(0x3e59999au), v3994, (asfloat(0x3f372474u) * v3995));
    float v4221 = mad(asfloat(0x3d93a92au), v3996, v4220);
    float v4227 = rawView(v761).Load<float>((v760 + 64u));
    float v4231 = v3831 * (mad((v4221 - v3994), v740, v3994));
    float v4232 = v3831 * (mad((v4221 - v3995), v740, v3995));
    float v4233 = v3831 * (mad((v4221 - v3996), v740, v3996));
    float v4235 = min(65504.0f, v4232);
    float v4237 = mad(v4233, v93, v4217);
    float v4238 = mad(v4231, v91, v4219);
    float v4242 = mad(v4232, v92, v4218);
    float v4243 = min(65504.0f, v4233);
    uint v4251 = f32tof16(v4243);
    float v4255 = asfloat(0x3f372474u) * mad(v4227, v4232, v4218);
    uint v4257 = 4290772992u & (((asuint(v93) & 4294901760u) | (f32tof16(min(65504.0f, v4231)))) << 17u);
    float v4263 = mad(asfloat(0x3e59999au), mad(v4227, v4231, v4219), v4255);
    uint v4264 = ((((asuint(v4243) & 4294901760u) | v4251) & 4294901760u) | ((v4251 & 65535u) >> 3u)) & 4092u;
    float v4265 = mad(asfloat(0x3d93a92au), mad(v4227, v4233, v4217), v4263);
    uint v4267 = ((4190208u & (((asuint(v4235) & 4294901760u) | f32tof16(v4235)) << 7u)) | v4257) | v4264;
    color.x = v4238;
    color.y = v4242;
    color.z = v4237;
    color.w = v4265;
    matte = v4267;
    return;
}
