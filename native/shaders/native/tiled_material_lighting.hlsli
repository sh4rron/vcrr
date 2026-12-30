// Tiled lighting with promoted G-buffer views. SCATTER_LAYER adds the
// transmitting lobe. Both variants take the same shadow and material paths.
cbuffer CB0 : register(b0, space0) { uint4 cb0[5]; };
cbuffer CB128 : register(b128, space1) { uint4 cb128[4096]; };
cbuffer CB129 : register(b129, space1) { uint4 cb129[4096]; };
SamplerState smp0 : register(s0, space0);
SamplerState smp1 : register(s1, space0);
SamplerState smp2 : register(s2, space0);
SamplerState smp3 : register(s3, space0);
SamplerState smp4 : register(s4, space0);
#ifdef SCATTER_LAYER
ByteAddressBuffer scene : register(t128, space1);
ByteAddressBuffer view : register(t129, space1);
#else
ByteAddressBuffer view : register(t129, space1);
ByteAddressBuffer scene : register(t128, space1);
#endif
ByteAddressBuffer descriptors : register(t252, space1);
ByteAddressBuffer t1_130 : register(t130, space1);
ByteAddressBuffer t1_131 : register(t131, space1);
ByteAddressBuffer t1_132 : register(t132, space1);
Texture2D<float4> t2_44 : register(t44, space2);
#ifdef SCATTER_LAYER
Texture2D<float4> t2_32 : register(t32, space2);
Texture2D<float4> t2_33 : register(t33, space2);
Texture2D<float4> t2_39 : register(t39, space2);
Texture2D<float4> t2_38 : register(t38, space2);
Texture2D<uint4> t2_27 : register(t27, space2);
Texture2D<uint4> t2_30 : register(t30, space2);
#else
Texture2D<float4> t2_39 : register(t39, space2);
Texture2D<float4> t2_27 : register(t27, space2);
Texture2D<float4> t2_33 : register(t33, space2);
Texture2D<uint4> t2_30 : register(t30, space2);
Texture2D<float4> t2_38 : register(t38, space2);
Texture2D<float4> t2_32 : register(t32, space2);
#endif
ByteAddressBuffer materialIDs : register(t5, space2);
ByteAddressBuffer materials : register(t4, space2);
Texture2D<float4> t2_25 : register(t25, space2);
Texture2D<float4> t2_22 : register(t22, space2);
Texture2D<uint4> t2_41 : register(t41, space2);
Texture2D<float4> t2_45 : register(t45, space2);
ByteAddressBuffer t2_9 : register(t9, space2);
Texture2D<float4> t2_35 : register(t35, space2);
ByteAddressBuffer t2_6 : register(t6, space2);
Texture2D<float4> t2_36 : register(t36, space2);
Texture2D<float4> t2_31 : register(t31, space2);
Texture2D<float4> t2_46 : register(t46, space2);
Texture2D<float4> t2_28 : register(t28, space2);
Texture2D<float4> t2_23 : register(t23, space2);
Texture2D<float4> t2_18 : register(t18, space2);
Texture2D<float4> t2_17 : register(t17, space2);
Texture2D<float4> t2_37 : register(t37, space2);
Texture2D<float4> t2_47 : register(t47, space2);
Texture2D<float4> t2_26 : register(t26, space2);
Texture2D<float4> t2_21 : register(t21, space2);
Texture2D<float4> t2_11 : register(t11, space2);
Texture2DArray<float4> t2_20 : register(t20, space2);
ByteAddressBuffer t2_8 : register(t8, space2);
ByteAddressBuffer t2_7 : register(t7, space2);
Texture1D<float4> t2_24 : register(t24, space2);
Texture2D<float4> t2_34 : register(t34, space2);
Texture2D<float4> t2_14 : register(t14, space2);
Texture2D<float4> t2_13 : register(t13, space2);
Texture2D<float4> t2_12 : register(t12, space2);
Texture2D<float4> t2_10 : register(t10, space2);
Texture3D<uint4> t2_19 : register(t19, space2);
ByteAddressBuffer lights : register(t0, space2);
ByteAddressBuffer shadowSlots : register(t3, space2);
Texture2D<uint4> shadowTiles : register(t15, space2);
Texture2D<uint4> shadowAtlas : register(t16, space2);
ByteAddressBuffer t2_1 : register(t1, space2);
ByteAddressBuffer t2_2 : register(t2, space2);
Texture2D<float4> t2_42 : register(t42, space2);
Texture2D<float4> t2_29 : register(t29, space2);
Texture2D<float4> t2_40 : register(t40, space2);
Texture2D<float4> t2_43 : register(t43, space2);

#include "tiled_cube.hlsli"
#include "tiled_quad_shadow.hlsli"

struct Input {
    noperspective float4 position : SV_Position;
};

struct Output {
    float4 rt0 : SV_Target0;
    uint rt1 : SV_Target1;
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

    bool evaluateLobe;
    uint4 v10 = cb0[(2u + rootOffset)];
    uint pixelY = uint(input.position.y);
    uint pixelX = uint(input.position.x);
    uint v15 = pixelY >> 4u;
    float v16 = float(pixelY);
    float v17 = float(pixelX);
#ifdef SCATTER_LAYER
    float v135 = 0.5f + v17;
    float4 v20 = t2_44.Load(int3(pixelX, pixelY, 0u));
    uint v40 = (viewShifts & 3u) << 2u;
    uint2 v42 = scene.Load2((0x384u + v40));
    float4 v78 = t2_32.Load(int3(pixelX, pixelY, 0u));
    float4 v31846 = t2_33.Load(int3(pixelX, pixelY, 0u));
    float4 v51 = t2_39.Load(int3(pixelX, pixelY, 0u));
    float4 v74 = t2_38.Load(int3(pixelX, pixelY, 0u));
    uint4 v31847 = t2_27.Load(int3(pixelX, pixelY, 0u));
    uint v46 = scene.Load((0x70cu + v40));
    uint v60 = min((v42.x + 0xffffffffu), pixelX);
    uint v61 = min((v42.y + 0xffffffffu), v15);
    uint v30 = viewShifts & 12u;
    float3 v84 = asfloat(view.Load3((16u + v30)));
    float4 v89 = asfloat(view.Load4((28u + v30)));
    float2 v95 = asfloat(view.Load2((44u + v30)));
    uint4 v70 = t2_30.Load(int3(v60, v61, 0u));
    float4 v32 = asfloat(view.Load4((68u + v30)));
    bool v99 = (v46 & 0x200000u) == 0u;
    float v147 = mad((v135 + v135), v32.z, -1.0f);
    uint v106 = (uint((255.0f * v20.z)) << 8u) | uint((255.0f * v20.y));
    float v140 = 0.5f + v16;
    float v165 = (v31846.x * v31846.x) * mad((-v31846.x), v31846.x, 2.0f);
    float v114 = mad(0.0004884005f, float((0xfffu & v106)), -1.0f);
    float v153 = mad((-(v140 + v140)), v32.w, 1.0f);
    float v115 = mad(0.0004884005f, float(((((uint((255.0f * v20.w)) << 16u) | v106) >> 12u) & 0xfffu)), -1.0f);
    float v120 = (1.0f - abs(v114)) - abs(v115);
    float v161 = mad(v89.x, v147, mad(v89.y, v153, v89.z));
    float v162 = mad(v84.x, v147, mad(v153, v84.y, v84.z));
    uint v31848 = asuint(saturate((-v120)));
    float v163 = mad(v89.w, v147, mad(v95.x, v153, v95.y));
    uint v31849 = v31848 ^ 0x80000000u;
    float v133 = asfloat(((0.0f <= v115) ? v31849 : v31848)) + v115;
    float v164 = (v31846.y * v31846.y) * mad((-v31846.y), v31846.y, 2.0f);
    float v157 = asfloat(((0.0f <= v114) ? v31849 : v31848)) + v114;
    uint v31850 = uint((255.0f * v78.w));
    float v155 = (v31846.z * v31846.z) * mad((-v31846.z), v31846.z, 2.0f);
    uint materialID = (uint((255.0f * v51.w)) << 8u) | uint((255.0f * v51.z));
    float v139 = rsqrt(max(mad(v120, v120, mad(v157, v157, (v133 * v133))), 1.1754944e-38f));
    float v170 = v157 * v139;
    float v169 = v133 * v139;
    float v168 = v139 * v120;
    float v234;
    if (v99) {
        v234 = 0.0f;
    } else {
        uint v190 = 7u & v31847.y;
        bool v191 = 2u == v190;
        float v200 = v191 ? float(((v31850 >> 7u) & 1u)) : asfloat(v190);
        float v231;
        if (v191) {
            v231 = v200;
        } else {
            if ((1u == (3u & v31847.y)) || (0u == asuint(v200))) {
                uint v211 = (viewShifts >> 18u) & 12u;
                uint v215 = materialIDs.Load(((min(((materialID * 48u) + 12u), (0x7fffffc0u - v211))) + v211));
                uint v223 = materials.Load(((((v215 >> 16u) << 5u) + 24u) + ((viewShifts >> 20u) & 12u)));
                v231 = (0.003921569f * float((v223 & 255u)));
            } else {
                v231 = 0.0f;
#else
    float4 v20 = t2_44.Load(int3(pixelX, pixelY, 0u));
    uint v30 = viewShifts & 12u;
    float4 v32 = asfloat(view.Load4((68u + v30)));
    uint v40 = (viewShifts & 3u) << 2u;
    uint2 v42 = scene.Load2((0x384u + v40));
    uint v46 = scene.Load((0x70cu + v40));
    float4 v51 = t2_39.Load(int3(pixelX, pixelY, 0u));
    float4 v56 = t2_27.Load(int3(pixelX, pixelY, 0u));
    uint v58 = asuint(v56.y);
    uint v60 = min((v42.x + 0xffffffffu), pixelX);
    uint v61 = min((v42.y + 0xffffffffu), v15);
    float4 v64 = t2_33.Load(int3(pixelX, pixelY, 0u));
    uint4 v70 = t2_30.Load(int3(v60, v61, 0u));
    float4 v74 = t2_38.Load(int3(pixelX, pixelY, 0u));
    float4 v78 = t2_32.Load(int3(pixelX, pixelY, 0u));
    float3 v84 = asfloat(view.Load3((16u + v30)));
    float4 v89 = asfloat(view.Load4((28u + v30)));
    float2 v95 = asfloat(view.Load2((44u + v30)));
    bool v99 = (v46 & 0x200000u) == 0u;
    uint v106 = (uint((255.0f * v20.z)) << 8u) | uint((255.0f * v20.y));
    float v114 = mad(0.0004884005f, float((0xfffu & v106)), -1.0f);
    float v115 = mad(0.0004884005f, float(((((uint((255.0f * v20.w)) << 16u) | v106) >> 12u) & 0xfffu)), -1.0f);
    float v120 = (1.0f - abs(v114)) - abs(v115);
    uint v123 = asuint(saturate((-v120)));
    uint v126 = v123 ^ 0x80000000u;
    float v131 = mad((-v64.y), v64.y, 2.0f);
    float v133 = asfloat(((0.0f <= v115) ? v126 : v123)) + v115;
    float v135 = 0.5f + v17;
    float v139 = asfloat(((0.0f <= v114) ? v126 : v123)) + v114;
    float v140 = 0.5f + v16;
    float v144 = v64.x * v64.x;
    float v147 = mad((v135 + v135), v32.z, -1.0f);
    float v153 = mad((-(v140 + v140)), v32.w, 1.0f);
    float v155 = (v64.z * v64.z) * mad((-v64.z), v64.z, 2.0f);
    float v157 = rsqrt(max(mad(v120, v120, mad(v139, v139, (v133 * v133))), 1.1754944e-38f));
    float v161 = mad(v89.x, v147, mad(v89.y, v153, v89.z));
    float v162 = mad(v84.x, v147, mad(v153, v84.y, v84.z));
    float v163 = mad(v89.w, v147, mad(v95.x, v153, v95.y));
    float v164 = (v64.y * v64.y) * v131;
    float v165 = v144 * mad((-v64.x), v64.x, 2.0f);
    uint materialID = (uint((255.0f * v51.w)) << 8u) | uint((255.0f * v51.z));
    float v168 = v157 * v120;
    float v169 = v133 * v157;
    float v170 = v139 * v157;
    uint v234;
    if (v99) {
        v234 = 0u;
    } else {
        uint v190 = 7u & v58;
        bool v191 = 2u == v190;
        uint v200;
        if (v191) {
            v200 = asuint(float(((uint((255.0f * v78.w)) >> 7u) & 1u)));
        } else {
            v200 = v190;
        }
        uint v231;
        if (v191) {
            v231 = v200;
        } else {
            if ((1u == (3u & v58)) || (0u == v200)) {
                uint v211 = (viewShifts >> 18u) & 12u;
                uint v215 = materialIDs.Load(((min(((materialID * 48u) + 12u), (0x7fffffc0u - v211))) + v211));
                uint v223 = materials.Load(((((v215 >> 16u) << 5u) + 24u) + ((viewShifts >> 20u) & 12u)));
                v231 = asuint((0.003921569f * float((v223 & 255u))));
            } else {
                v231 = 0u;
#endif
            }
        }
        v234 = v231;
    }
    uint v236 = 1u << (15u & pixelY);
    uint v250 = 44u + (viewShifts & 12u);
    float4 v251 = asfloat(view.Load4(v250));
    float v254 = v251.w - v251.z;
    float v255 = v251.w * v251.z;
    float v256 = asfloat((0x7fffffffu & asuint(v74.x)));
    bool v260 = v255 == 0.0f;
    float v261 = v260 ? 0.0f : (v255 * (1.0f / mad(v254, v256, v251.z)));
    float v262 = v261 * v163;
    float v324;
#ifdef SCATTER_LAYER
    uint v326;
#endif
    if (0u != (v70.x & v236)) {
        uint4 v266 = cb128[(147u + rootOffset)];
        float v268 = asfloat(v266.x);
        uint v278;
        if ((v268 < -1.0f) || (v268 > -1.0f)) {
            v278 = v266.x;
        } else {
            v278 = (cb128[(116u + rootOffset)]).w;
        }
        float4 v280 = asfloat(cb129[(12u + rootOffset)]);
        float4 v282 = t2_25.Load(int3(pixelX, pixelY, 0u));
        float4 v284 = t2_22.Load(int3(pixelX, pixelY, 0u));
        uint v313;
        if ((0.0f < v284.x) || (0.0f < v282.x)) {
            bool v291 = v284.x > v282.x;
            uint v300;
            if (v291) {
                uint v297 = scene.Load((0x370u + ((viewShifts & 3u) << 2u)));
                v300 = v297;
            } else {
                v300 = 0xc47a0000u;
            }
            if (v291) {
                v313 = v300;
            } else {
                float3 v302 = asfloat(view.Load3(v250));
                v313 = asuint(mad((v260 ? 0.0f : (v255 * (1.0f / mad(v254, v282.x, v302.z)))), v163, (-v280.z)));
            }
        } else {
            v313 = 0xc47a0000u;
        }
        float v314 = asfloat(v313);
#ifdef SCATTER_LAYER
        float v31851 = v280.z - v262;
        uint v31852 = asuint(v31851);
        v324 = max((v31851 + asfloat((((-1e+03f < v314) || (-1e+03f > v314)) ? v313 : v278))), 0.0001f);
        v326 = v31852;
    } else {
        uint v31853 = asuint(v120);
        v324 = 0.0f;
        v326 = v31853;
    }
    float v31854 = (27u == (31u & v31850)) ? (0.06666667f * float(((uint((255.0f * v31846.w)) >> 4u) & 15u))) : v31846.w;
#else
        float v320 = asfloat((((-1e+03f < v314) || (-1e+03f > v314)) ? v313 : v278));
        v324 = (max(((v280.z - v262) + v320), 0.0001f));
    } else {
        v324 = 0.0f;
    }
    uint v326 = asuint(v144);
#endif
    uint4 v328 = t2_41.Load(int3(v60, v61, 0u));
    bool v331 = 0u == (v328.x & v236);
    uint v387;
    if (v331) {
        float4 v334 = t2_25.Load(int3(pixelX, pixelY, 0u));
        bool v337 = abs(v334.x) > 0.0f;
        uint v365;
        if (v337) {
            float4 v342 = t2_45.Load(int3(pixelX, pixelY, 0u));
            uint v344 = asuint(v342.x);
            uint v363;
            if (0u == (0x4000u & v344)) {
                uint v357 = t2_9.Load(((((0x3fffu & v344) * 84u) + 68u) + ((viewShifts >> 10u) & 12u)));
                uint v359 = (v357 >> 20u) & 127u;
                v363 = ((127u != v359) ? v359 : 0xffffffffu);
            } else {
                v363 = 0xffffffffu;
            }
            v365 = v363;
        } else {
            v365 = v326;
        }
        uint v385;
        if (v337) {
            v385 = v365;
        } else {
            float4 v367 = t2_22.Load(int3(pixelX, pixelY, 0u));
            if (abs(v367.x) > 0.0f) {
                float4 v375 = t2_35.Load(int3(pixelX, pixelY, 0u));
                uint v378 = uint((255.0f * v375.x));
                v385 = ((1u == ((v378 >> 6u) & 1u)) ? (63u & v378) : 0xffffffffu);
            } else {
                v385 = 0xffffffffu;
            }
        }
        v387 = v385;
    } else {
        v387 = v326;
    }
    uint v394;
    if (v331) {
        v394 = v387;
    } else {
        v394 = (cb128[(166u + rootOffset)]).w;
    }
    uint4 v396 = cb128[(115u + rootOffset)];
    uint4 v402 = cb128[(116u + rootOffset)];
    bool v407 = (v396.w & 8u) == 0u;
    bool v408 = asint(0xffffffffu) < asint(v394);
#ifndef SCATTER_LAYER
    float v549;
#endif
    uint v543, v544, v545, v546, v547, v548, v550;
    if (v408) {
        uint v444, v445, v446, v447, v448, v449;
        if (v407) {
#ifdef SCATTER_LAYER
            v444 = v402.z;
            v445 = v402.x;
            v446 = v402.y;
            v447 = v396.x;
            v448 = v396.z;
            v449 = v396.y;
#else
            v444 = v396.x;
            v445 = v396.y;
            v446 = v396.z;
            v447 = v402.y;
            v448 = v402.x;
            v449 = v402.z;
#endif
        } else {
            uint v414 = v394 << 6u;
            uint v417 = (viewShifts >> 16u) & 12u;
            uint v420 = t2_6.Load(min(((v414 + 24u) + v417), 0x7fffffc0u));
            uint3 v425 = t2_6.Load3(min(((v414 + 12u) + v417), 0x7fffffc0u));
            uint3 v431 = t2_6.Load3(min((v414 + v417), 0x7fffffc0u));
            bool v435 = 0u != v420;
#ifdef SCATTER_LAYER
            uint v436 = v435 ? v431.x : 0u;
            uint v440 = v435 ? v425.x : 0u;
            uint v441 = v435 ? v425.y : 0u;
            uint v437 = v435 ? v431.y : 0u;
            uint v438 = v435 ? v431.z : 0u;
            v444 = (v435 ? v425.z : 0u);
            v445 = v440;
            v446 = v441;
            v447 = v436;
            v448 = v438;
            v449 = v437;
#else
            uint v436 = v435 ? v425.x : 0u;
            uint v437 = v435 ? v425.y : 0u;
            uint v438 = v435 ? v425.z : 0u;
            uint v440 = v435 ? v431.y : 0u;
            uint v441 = v435 ? v431.z : 0u;
            v444 = (v435 ? v431.x : 0u);
            v445 = v440;
            v446 = v441;
            v447 = v437;
            v448 = v436;
            v449 = v438;
#endif
        }
        uint v479, v480, v481, v482, v483, v484;
        if ((v396.w & 40u) != 40u) {
            v479 = v444;
            v480 = v445;
            v481 = v446;
            v482 = v447;
            v483 = v448;
            v484 = v449;
        } else {
#ifdef SCATTER_LAYER
            uint v31855 = asuint((asfloat(v396.x) * asfloat(v447)));
            uint v460 = asuint((asfloat(v396.y) * asfloat(v449)));
            uint v464 = asuint((asfloat(v396.z) * asfloat(v448)));
            uint v468 = asuint((asfloat(v402.x) * asfloat(v445)));
            uint v472 = asuint((asfloat(v402.y) * asfloat(v446)));
            v479 = asuint((asfloat(v402.z) * asfloat(v444)));
            v480 = v468;
            v481 = v472;
            v482 = v31855;
            v483 = v464;
            v484 = v460;
#else
            uint v460 = asuint((asfloat(v396.y) * asfloat(v445)));
            uint v464 = asuint((asfloat(v396.z) * asfloat(v446)));
            uint v468 = asuint((asfloat(v402.x) * asfloat(v448)));
            uint v472 = asuint((asfloat(v402.y) * asfloat(v447)));
            uint v476 = asuint((asfloat(v402.z) * asfloat(v449)));
            v479 = asuint((asfloat(v396.x) * asfloat(v444)));
            v480 = v460;
            v481 = v464;
            v482 = v472;
            v483 = v468;
            v484 = v476;
#endif
        }
        uint v525, v526, v527, v528, v529, v530;
        if ((v396.w & 16u) == 0u) {
            v525 = v479;
            v526 = v480;
            v527 = v481;
            v528 = v482;
            v529 = v483;
            v530 = v484;
        } else {
            float4 v489 = asfloat(cb128[(112u + rootOffset)]);
            float4 v495 = asfloat(cb128[(113u + rootOffset)]);
#ifdef SCATTER_LAYER
            float v499 = asfloat(v482);
            float v501 = asfloat(v484);
            float v503 = asfloat(v483);
            float v505 = asfloat(v480);
            float v507 = asfloat(v481);
            float v509 = asfloat(v479);
            uint v31856 = asuint(mad(v489.w, (v489.x - v499), v499));
#else
            float v499 = asfloat(v479);
            float v501 = asfloat(v480);
            float v503 = asfloat(v481);
            float v505 = asfloat(v483);
            float v507 = asfloat(v482);
            float v509 = asfloat(v484);
#endif
            uint v514 = asuint(mad(v489.w, (v489.y - v501), v501));
            uint v516 = asuint(mad(v489.w, (v489.z - v503), v503));
            uint v518 = asuint(mad(v489.w, (v495.x - v505), v505));
            uint v520 = asuint(mad(v489.w, (v495.y - v507), v507));
#ifdef SCATTER_LAYER
            v525 = asuint(mad(v489.w, (v495.z - v509), v509));
            v526 = v518;
            v527 = v520;
            v528 = v31856;
            v529 = v516;
            v530 = v514;
        }
        uint v534 = asuint(max(asfloat(v526), asfloat(v528)));
        uint v538 = asuint(max(asfloat(v527), asfloat(v530)));
        uint v31857 = asuint(max(asfloat(v525), asfloat(v529)));
        v543 = v525;
        v544 = v534;
        v545 = v538;
        v546 = v31857;
        v547 = v528;
        v548 = v529;
        v550 = v530;
    } else {
        v543 = v402.z;
        v544 = v402.x;
        v545 = v402.y;
        v546 = v394;
        v547 = v396.x;
        v548 = v396.z;
        v550 = v396.y;
    }
    float v556 = v261 * v162;
    float v557 = v261 * v161;
    uint v791, v792, v793, v794, v795, v796;
    if (v408) {
        v791 = v544;
        v792 = v545;
        v793 = v546;
        v794 = v547;
        v795 = v548;
        v796 = v550;
#else
            uint v522 = asuint(mad(v489.w, (v495.z - v509), v509));
            v525 = asuint(mad(v489.w, (v489.x - v499), v499));
            v526 = v514;
            v527 = v516;
            v528 = v520;
            v529 = v518;
            v530 = v522;
        }
        uint v534 = asuint(max(asfloat(v529), asfloat(v525)));
        uint v538 = asuint(max(asfloat(v528), asfloat(v526)));
        float v541 = max(asfloat(v530), asfloat(v527));
        v543 = v525;
        v544 = v526;
        v545 = v527;
        v546 = v528;
        v547 = v534;
        v548 = v538;
        v549 = v541;
        v550 = v530;
    } else {
        v543 = v396.x;
        v544 = v396.y;
        v545 = v396.z;
        v546 = v402.y;
        v547 = v402.x;
        v548 = v394;
        v549 = v131;
        v550 = v402.z;
    }
    float v556 = v261 * v162;
    float v557 = v261 * v161;
    float v796;
    uint v791, v792, v793, v794, v795;
    if (v408) {
        v791 = v543;
        v792 = v544;
        v793 = v545;
        v794 = v547;
        v795 = v548;
        v796 = v549;
#endif
    } else {
        uint v691, v692, v693, v694, v695, v696;
        if (v407) {
            v691 = v543;
            v692 = v544;
            v693 = v545;
#ifdef SCATTER_LAYER
            v694 = v547;
            v695 = v548;
#else
            v694 = v546;
            v695 = v547;
#endif
            v696 = v550;
        } else {
            uint v571 = descriptors.Load((((v10.x >> 5u) << 2u) + 0x2d0u));
            bool v573 = asint(v571) < 0;
            uint v577 = v573 ? (v571 << 4u) : 0u;
            ByteAddressBuffer v580 = ResourceDescriptorHeap[min((v573 ? 606783u : (v571 & 0xfffffffu)), 999999u)];
            float4 v581 = asfloat(v580.Load4(v577));
            float4 v587 = asfloat(v580.Load4((v577 + 16u)));
            float4 v593 = asfloat(cb129[(12u + rootOffset)]);
            float v597 = v556 - v593.x;
            float v598 = v557 - v593.y;
#ifdef SCATTER_LAYER
            float v609 = v587.z * 0.5f;
#endif
            float v599 = v587.w * 0.5f;
            float v601 = v597 - v587.x;
            float v604 = v597 - v581.x;
            float v608 = (v601 == 0.0f) ? 0.0f : (v601 * (1.0f / v587.z));
#ifndef SCATTER_LAYER
            float v609 = v587.z * 0.5f;
#endif
            float v613 = mad((-(v598 - v587.y)), (1.0f / v587.w), 1.0f);
            float v617 = (v604 == 0.0f) ? 0.0f : (v604 * (1.0f / v581.z));
            float v621 = mad((-(v598 - v581.y)), (1.0f / v581.w), 1.0f);
            float4 v622 = t2_36.SampleLevel(smp0, float2(v608, v613), 0.0f);
            float4 v629 = t2_31.SampleLevel(smp0, float2(v617, v621), 0.0f);
            float4 v634 = t2_46.SampleLevel(smp0, float2(v608, v613), 0.0f);
            float4 v639 = t2_28.SampleLevel(smp0, float2(v617, v621), 0.0f);
            float v644 = abs(((v597 - v609) - v587.x));
            float v649 = abs(((v598 - v599) - v587.y));
            float v652 = (v649 == 0.0f) ? 0.0f : (v649 * (1.0f / v599));
            float v654 = max(saturate(((v644 == 0.0f) ? 0.0f : (v644 * (1.0f / v609)))), saturate(v652));
            float v657 = saturate((5.0000005f * (-0.8f + v654)));
            float v660 = (v657 * v657) * mad(-2.0f, v657, 3.0f);
            float v671 = mad(v660, (v629.w - v622.w), v622.w);
            float v675 = mad(v660, (v639.w - v634.w), v634.w);
#ifdef SCATTER_LAYER
            uint v682 = asuint((mad(v660, (v629.z - v622.z), v622.z) * v671));
            uint v684 = asuint((mad(v660, (v629.x - v622.x), v622.x) * v671));
            uint v686 = asuint((mad(v660, (v629.y - v622.y), v622.y) * v671));
            uint v680 = asuint((mad(v660, (v639.x - v634.x), v634.x) * v675));
            uint v31858 = asuint((mad(v660, (v639.y - v634.y), v634.y) * v675));
            v691 = asuint((mad(v660, (v639.z - v634.z), v634.z) * v675));
            v692 = v680;
            v693 = v31858;
            v694 = v684;
            v695 = v682;
            v696 = v686;
#else
            uint v680 = asuint((mad(v660, (v629.y - v622.y), v622.y) * v671));
            uint v682 = asuint((mad(v660, (v629.z - v622.z), v622.z) * v671));
            uint v684 = asuint((mad(v660, (v639.x - v634.x), v634.x) * v675));
            uint v686 = asuint((mad(v660, (v639.y - v634.y), v634.y) * v675));
            uint v688 = asuint((mad(v660, (v639.z - v634.z), v634.z) * v675));
            v691 = asuint((mad(v660, (v629.x - v622.x), v622.x) * v671));
            v692 = v680;
            v693 = v682;
            v694 = v686;
            v695 = v684;
            v696 = v688;
#endif
        }
        uint v726, v727, v728, v729, v730, v731;
        if ((v396.w & 40u) != 40u) {
            v726 = v691;
            v727 = v692;
            v728 = v693;
            v729 = v694;
            v730 = v695;
            v731 = v696;
        } else {
#ifdef SCATTER_LAYER
            uint v31859 = asuint((asfloat(v396.x) * asfloat(v694)));
            uint v707 = asuint((asfloat(v396.y) * asfloat(v696)));
            uint v711 = asuint((asfloat(v396.z) * asfloat(v695)));
            uint v715 = asuint((asfloat(v402.x) * asfloat(v692)));
            uint v719 = asuint((asfloat(v402.y) * asfloat(v693)));
            v726 = asuint((asfloat(v402.z) * asfloat(v691)));
            v727 = v715;
            v728 = v719;
            v729 = v31859;
            v730 = v711;
            v731 = v707;
#else
            uint v707 = asuint((asfloat(v396.y) * asfloat(v692)));
            uint v711 = asuint((asfloat(v396.z) * asfloat(v693)));
            uint v715 = asuint((asfloat(v402.x) * asfloat(v695)));
            uint v719 = asuint((asfloat(v402.y) * asfloat(v694)));
            uint v723 = asuint((asfloat(v402.z) * asfloat(v696)));
            v726 = asuint((asfloat(v396.x) * asfloat(v691)));
            v727 = v707;
            v728 = v711;
            v729 = v719;
            v730 = v715;
            v731 = v723;
#endif
        }
        uint v772, v773, v774, v775, v776, v777;
        if ((v396.w & 16u) == 0u) {
            v772 = v726;
            v773 = v727;
            v774 = v728;
            v775 = v729;
            v776 = v730;
            v777 = v731;
        } else {
            float4 v736 = asfloat(cb128[(112u + rootOffset)]);
            float4 v742 = asfloat(cb128[(113u + rootOffset)]);
#ifdef SCATTER_LAYER
            float v746 = asfloat(v729);
            float v748 = asfloat(v731);
            float v750 = asfloat(v730);
            float v752 = asfloat(v727);
            float v754 = asfloat(v728);
            float v756 = asfloat(v726);
            uint v31860 = asuint(mad(v736.w, (v736.x - v746), v746));
#else
            float v746 = asfloat(v726);
            float v748 = asfloat(v727);
            float v750 = asfloat(v728);
            float v752 = asfloat(v730);
            float v754 = asfloat(v729);
            float v756 = asfloat(v731);
#endif
            uint v761 = asuint(mad(v736.w, (v736.y - v748), v748));
            uint v763 = asuint(mad(v736.w, (v736.z - v750), v750));
            uint v765 = asuint(mad(v736.w, (v742.x - v752), v752));
            uint v767 = asuint(mad(v736.w, (v742.y - v754), v754));
#ifdef SCATTER_LAYER
            v772 = asuint(mad(v736.w, (v742.z - v756), v756));
            v773 = v765;
            v774 = v767;
            v775 = v31860;
            v776 = v763;
            v777 = v761;
        }
        uint v781 = asuint(max(asfloat(v774), asfloat(v777)));
        uint v785 = asuint(max(asfloat(v772), asfloat(v776)));
        v791 = asuint(max(asfloat(v773), asfloat(v775)));
        v792 = v781;
        v793 = v785;
        v794 = v775;
        v795 = v776;
        v796 = v777;
    }
    float v807 = mad(v78.x, 0.05859375f, 0.001953125f);
    float v806 = max(0.0f, (15.0f * v78.z));
    float v808 = mad(v78.y, 0.9375f, 0.03125f);
    float v809 = floor(v806);
    float v31861 = saturate((v31854 * (1.0f - v51.y)));
    float v831 = max(max(asfloat(v794), asfloat(v796)), asfloat(v795));
    float4 v823 = t2_23.SampleLevel(smp1, float2(mad(0.0625f, v809, v807), v808), 0.0f);
    float v31862 = 0.2f * v31861;
    float4 v833 = t2_23.SampleLevel(smp1, float2(mad(0.0625f, (1.0f + v809), v807), v808), 0.0f);
    float v31863 = saturate((v31861 + v31861));
    float v842 = rsqrt(mad(v163, v163, mad(v162, v162, (v161 * v161))));
    float v837 = frac(v806);
    float v839 = (v837 >= 1.0f) ? 0.99999994f : v837;
    float v843 = mad(16.5f, v155, mad(16.5f, v165, (16.5f * v164)));
    float v845 = (v161 == 0.0f) ? 0.0f : (v842 * v161);
    float v847 = (v162 == 0.0f) ? 0.0f : (v842 * v162);
    float v851 = (v163 == 0.0f) ? 0.0f : (v842 * v163);
    float v852 = v845 * v169;
    float v860 = mad(v851, v168, mad(v847, v170, v852)) * 2.0f;
    float v2321 = max(0.0001f, abs(mad((-v851), v168, mad((-v847), v170, (-v852)))));
    float v870 = mad(v842, v162, (-(v860 * v170)));
    float v874 = mad(v842, v163, (-(v860 * v168)));
    float v872 = mad(v842, v161, (-(v860 * v169)));
    float v881 = 0.31830987f * mad((v833.x - v823.x), v839, v823.x);
    float v882 = 0.31830987f * mad((v833.y - v823.y), v839, v823.y);
    float v883 = 0.31830987f * mad((v833.z - v823.z), v839, v823.z);
    float v31864 = exp2(((1.0f / max(0.0001f, v31862)) * mad((v31863 * v31863), 0.09137069f, -0.09617967f)));
    float v31865 = (0.0f < v31862) ? ((0.25f * v31864) * mad(v31864, v31864, 3.0f)) : 0.0f;
    float v2323 = v2321 * v2321;
    float3 v31866 = asfloat(scene.Load3((0x634u + ((viewShifts & 3u) << 2u))));
    float v31867 = saturate(((1.0f - v20.x) + v31866.x));
    bool v841 = 0.0f < v324;
    float v858 = mad(v31866.z, (v31866.y - v31867), v31867);
    float v866 = max(0.001f, (v858 * v858));
    float v885 = saturate((1.0869565f * (-0.08f + v858)));
    float v31868 = mad(v2323, mad((-v866), v866, 1.0f), (v866 * v866));
#else
            uint v769 = asuint(mad(v736.w, (v742.z - v756), v756));
            v772 = asuint(mad(v736.w, (v736.x - v746), v746));
            v773 = v761;
            v774 = v763;
            v775 = v767;
            v776 = v765;
            v777 = v769;
        }
        uint v781 = asuint(max(asfloat(v776), asfloat(v772)));
        uint v785 = asuint(max(asfloat(v775), asfloat(v773)));
        float v788 = max(asfloat(v777), asfloat(v774));
        v791 = v772;
        v792 = v773;
        v793 = v774;
        v794 = v781;
        v795 = v785;
        v796 = v788;
    }
    float v806 = max(0.0f, (15.0f * v78.z));
    float v807 = mad(v78.x, 0.05859375f, 0.001953125f);
    float v808 = mad(v78.y, 0.9375f, 0.03125f);
    float v809 = floor(v806);
    float3 v819 = asfloat(scene.Load3((0x634u + ((viewShifts & 3u) << 2u))));
    float4 v823 = t2_23.SampleLevel(smp1, float2(mad(0.0625f, v809, v807), v808), 0.0f);
    float v831 = max(max(asfloat(v791), asfloat(v792)), asfloat(v793));
    float4 v833 = t2_23.SampleLevel(smp1, float2(mad(0.0625f, (1.0f + v809), v807), v808), 0.0f);
    float v837 = frac(v806);
    float v839 = (v837 >= 1.0f) ? 0.99999994f : v837;
    bool v841 = 0.0f < v324;
    float v842 = rsqrt(mad(v163, v163, mad(v162, v162, (v161 * v161))));
    float v843 = mad(16.5f, v155, mad(16.5f, v165, (16.5f * v164)));
    float v845 = (v161 == 0.0f) ? 0.0f : (v842 * v161);
    float v847 = (v162 == 0.0f) ? 0.0f : (v842 * v162);
    float v849 = saturate(((1.0f - v20.x) + v819.x));
    float v851 = (v163 == 0.0f) ? 0.0f : (v842 * v163);
    float v852 = v845 * v169;
    float v858 = mad(v819.z, (v819.y - v849), v849);
    float v860 = mad(v851, v168, mad(v847, v170, v852)) * 2.0f;
    float v862 = mad((-v851), v168, mad((-v847), v170, (-v852)));
    float v866 = max(0.001f, (v858 * v858));
    float v870 = mad(v842, v162, (-(v860 * v170)));
    float v872 = mad(v842, v161, (-(v860 * v169)));
    float v874 = mad(v842, v163, (-(v860 * v168)));
    float v881 = 0.31830987f * mad((v833.x - v823.x), v839, v823.x);
    float v882 = 0.31830987f * mad((v833.y - v823.y), v839, v823.y);
    float v883 = 0.31830987f * mad((v833.z - v823.z), v839, v823.z);
    float v885 = saturate((1.0869565f * (-0.08f + v858)));
#endif
    float v916, v917, v918;
    if (v841) {
        float v888 = sqrt(v165);
        float v889 = sqrt(v164);
        float v890 = sqrt(v155);
        float v896 = mad(2.33f, v888, -0.33000004f);
        float v897 = mad(2.33f, v889, -0.33000004f);
        float v899 = mad(2.33f, v890, -0.33000004f);
        float v903 = saturate(((v896 == 0.0f) ? 0.0f : (v896 * (1.0f / mad(-0.33000004f, v888, 2.33f)))));
        float v907 = saturate(((v897 == 0.0f) ? 0.0f : (v897 * (1.0f / mad(-0.33000004f, v889, 2.33f)))));
#ifdef SCATTER_LAYER
        float v31869 = saturate(((v899 == 0.0f) ? 0.0f : (v899 * (1.0f / mad(-0.33000004f, v890, 2.33f)))));
        float v908 = v907 * v907;
        float v913 = v31869 * v31869;
        v916 = (v903 * v903);
        v917 = v908;
        v918 = v913;
    } else {
        v916 = v165;
        v917 = v164;
        v918 = v155;
#else
        float v908 = v903 * v903;
        float v912 = saturate(((v899 == 0.0f) ? 0.0f : (v899 * (1.0f / mad(-0.33000004f, v890, 2.33f)))));
        float v913 = v907 * v907;
        v916 = (v912 * v912);
        v917 = v913;
        v918 = v908;
    } else {
        v916 = v155;
        v917 = v164;
        v918 = v165;
#endif
    }
    float v960;
    // Keep the 16-bit record index between the low control bits and the
    // high tint byte. One word then serves all three material tests.
    uint materialMeta = 0u;
    if (0xffffu != materialID) {
        uint v925 = (viewShifts >> 18u) & 12u;
        uint materialRecord = materialIDs.Load(((min(((materialID * 48u) + 12u), (0x7fffffc0u - v925))) + v925));
        uint materialFlags = materials.Load(((((materialRecord >> 16u) << 5u) + 4u) + ((viewShifts >> 20u) & 12u)));
        materialMeta = ((materialRecord >> 16u) << 6u) | (materialFlags & 0xff00003eu);
        if (1u == ((materialFlags >> 2u) & 1u)) {
            uint v946 = descriptors.Load((((v10.x >> 5u) << 2u) + 0x2c8u));
            bool v948 = asint(v946) < 0;
            ByteAddressBuffer v955 = ResourceDescriptorHeap[min((v948 ? 606783u : (v946 & 0xfffffffu)), 999999u)];
            float v957 = asfloat(v955.Load(((v948 ? (v946 << 4u) : 0u) + 0x1ecu)));
            v960 = v957;
        } else {
            v960 = 0.0f;
        }
    } else {
        v960 = 0.0f;
    }
    uint v964 = (v10.x >> 5u) << 2u;
    uint v966 = descriptors.Load((v964 + 0x2c8u));
    bool v968 = asint(v966) < 0;
    uint v972 = v968 ? (v966 << 4u) : 0u;
    ByteAddressBuffer v975 = ResourceDescriptorHeap[min((v968 ? 606783u : (v966 & 0xfffffffu)), 999999u)];
    uint v977 = v975.Load((v972 + 48u));
    float v1165;
    if (v977 == 0u) {
        v1165 = 0.0f;
    } else {
        uint v987 = (uint(v32.x) + 15u) >> 4u;
#ifdef SCATTER_LAYER
        uint v31870 = (v987 * v15) + (pixelX >> 4u);
        uint v996 = descriptors.Load((v964 + 16u));
        Buffer<float4> v1001 = ResourceDescriptorHeap[min((v996 & 0xfffffffu), 999999u)];
        uint v1002 = min((v31870 + ((((uint(v32.y) + 15u) >> 4u) * v987) << 1u)), 0x7ffffffu);
#else
        uint v996 = descriptors.Load((v964 + 16u));
        Buffer<float4> v1001 = ResourceDescriptorHeap[min((v996 & 0xfffffffu), 999999u)];
        uint v1002 = min((((v987 * v15) + (pixelX >> 4u)) + ((((uint(v32.y) + 15u) >> 4u) * v987) << 1u)), 0x7ffffffu);
#endif
        float4 v1005 = t2_18.Load(int3(pixelX, pixelY, 0u));
        float v1009 = v1005.x * v1005.x;
        float v1162;
        if (1u == ((asuint((v1001[v1002]).x) >> 14u) & 1u)) {
            uint v1013 = 0xffffffffu + pixelX;
            uint v1014 = 0xffffffffu + pixelY;
            uint v1015 = 1u + pixelX;
            uint v1016 = 1u + pixelY;
            uint v1017 = 0xfffffffeu + pixelX;
            uint v1018 = 0xfffffffeu + pixelY;
            uint v1019 = 2u + pixelY;
            uint v1020 = 0xfffffffcu + pixelX;
            uint v1021 = 4u + pixelX;
            uint v1022 = 0xfffffffcu + pixelY;
            uint v1023 = 4u + pixelY;
            float v1024 = 0.00275f * v256;
            float4 v1025 = t2_17.Load(int3(v1013, v1014, 0u));
            float4 v1027 = t2_17.Load(int3(v1015, v1014, 0u));
            float4 v1029 = t2_18.Load(int3(v1013, v1014, 0u));
            float4 v1031 = t2_17.Load(int3(v1013, v1016, 0u));
            float4 v1033 = t2_18.Load(int3(v1015, v1014, 0u));
            float4 v1035 = t2_17.Load(int3(v1015, v1016, 0u));
            float4 v1037 = t2_18.Load(int3(v1013, v1016, 0u));
            float4 v1039 = t2_17.Load(int3(v1017, pixelY, 0u));
            float4 v1041 = t2_18.Load(int3(v1015, v1016, 0u));
            uint v1043 = 2u + pixelX;
            float4 v1044 = t2_17.Load(int3(v1043, pixelY, 0u));
            float4 v1046 = t2_18.Load(int3(v1017, pixelY, 0u));
            float4 v1048 = t2_17.Load(int3(pixelX, v1018, 0u));
            float4 v1050 = t2_18.Load(int3(v1043, pixelY, 0u));
            float4 v1052 = t2_17.Load(int3(pixelX, v1019, 0u));
            float4 v1054 = t2_18.Load(int3(pixelX, v1018, 0u));
            float4 v1056 = t2_17.Load(int3(v1020, pixelY, 0u));
            float4 v1058 = t2_18.Load(int3(pixelX, v1019, 0u));
            float4 v1060 = t2_17.Load(int3(v1021, pixelY, 0u));
            float4 v1062 = t2_18.Load(int3(v1020, pixelY, 0u));
            float4 v1064 = t2_17.Load(int3(pixelX, v1022, 0u));
            float4 v1066 = t2_18.Load(int3(v1021, pixelY, 0u));
            float4 v1068 = t2_17.Load(int3(pixelX, v1023, 0u));
            float4 v1070 = t2_18.Load(int3(pixelX, v1022, 0u));
            float4 v1072 = t2_18.Load(int3(pixelX, v1023, 0u));
            bool v1077 = abs((v1025.x - v256)) < v1024;
            float v1079 = v1077 ? 2.0f : 1.0f;
            bool v1081 = abs((v1027.x - v256)) < v1024;
            float v1082 = v1077 ? mad(v1029.x, v1029.x, v1009) : v1009;
            bool v1087 = abs((v1031.x - v256)) < v1024;
            float v1088 = v1081 ? (1.0f + v1079) : v1079;
            float v1089 = v1081 ? mad(v1033.x, v1033.x, v1082) : v1082;
            bool v1094 = abs((v1035.x - v256)) < v1024;
            float v1095 = v1087 ? (1.0f + v1088) : v1088;
            float v1096 = v1087 ? mad(v1037.x, v1037.x, v1089) : v1089;
            bool v1100 = abs((v1039.x - v256)) < v1024;
            float v1101 = v1094 ? (1.0f + v1095) : v1095;
            float v1104 = v1094 ? mad(v1041.x, v1041.x, v1096) : v1096;
            float v1106 = v1100 ? (1.0f + v1101) : v1101;
            bool v1109 = abs((v1044.x - v256)) < v1024;
            float v1111 = v1100 ? mad(v1046.x, v1046.x, v1104) : v1104;
            float v1113 = v1109 ? (1.0f + v1106) : v1106;
            bool v1116 = abs((v1048.x - v256)) < v1024;
            float v1118 = v1109 ? mad(v1050.x, v1050.x, v1111) : v1111;
            float v1120 = v1116 ? (1.0f + v1113) : v1113;
            bool v1123 = abs((v1052.x - v256)) < v1024;
            float v1125 = v1116 ? mad(v1054.x, v1054.x, v1118) : v1118;
            float v1127 = v1123 ? (1.0f + v1120) : v1120;
            bool v1130 = abs((v1056.x - v256)) < v1024;
            float v1132 = v1123 ? mad(v1058.x, v1058.x, v1125) : v1125;
            float v1134 = v1130 ? (1.0f + v1127) : v1127;
            bool v1137 = abs((v1060.x - v256)) < v1024;
            float v1139 = v1130 ? mad(v1062.x, v1062.x, v1132) : v1132;
            float v1142 = v1137 ? (1.0f + v1134) : v1134;
            bool v1145 = abs((v1064.x - v256)) < v1024;
            float v1147 = v1137 ? mad(v1066.x, v1066.x, v1139) : v1139;
            bool v1149 = abs((v1068.x - v256)) < v1024;
            float v1150 = v1145 ? (1.0f + v1142) : v1142;
            float v1153 = v1145 ? mad(v1070.x, v1070.x, v1147) : v1147;
            float v1157 = v1149 ? mad(v1072.x, v1072.x, v1153) : v1153;
            v1162 = ((v1157 == 0.0f) ? 0.0f : (v1157 * (1.0f / (v1149 ? (1.0f + v1150) : v1150))));
        } else {
            v1162 = v1009;
        }
        v1165 = v1162;
    }
    uint v1172 = descriptors.Load((((v10.y >> 5u) << 2u) + 44u));
    bool v1174 = asint(v1172) < 0;
    uint v1178 = v1174 ? (v1172 << 4u) : 0u;
    ByteAddressBuffer v1181 = ResourceDescriptorHeap[min((v1174 ? 606783u : (v1172 & 0xfffffffu)), 999999u)];
    float4 v1183 = asfloat(v1181.Load4((v1178 + 0x210u)));
    float4 v1189 = asfloat(v1181.Load4((v1178 + 0x220u)));
    float4 v1195 = asfloat(v1181.Load4((v1178 + 0x230u)));
    uint v1203 = viewShifts >> 2u;
    float2 v1206 = asfloat(t1_130.Load2((0x244u + (v1203 & 12u))));
    float v1215 = v1183.w + mad(v1183.z, v262, mad(v1183.y, v557, (v1183.x * v556)));
    float v1216 = v1189.w + mad(v1189.z, v262, mad(v1189.y, v557, (v1189.x * v556)));
    float v1217 = v1195.w + mad(v1195.z, v262, mad(v1195.y, v557, (v1195.x * v556)));
    float v1218 = mad(v1215, 2.0f, -1.0f);
    float v1219 = mad(v1216, 2.0f, -1.0f);
    float v1244, v1245, v1246, v1247;
    if ((abs(v1219) > 1.0f) || (abs(v1218) > 1.0f)) {
        v1244 = 1.0f;
        v1245 = 0.0f;
        v1246 = 0.0f;
        v1247 = 0.0f;
    } else {
        float4 v1232 = t2_37.SampleLevel(smp0, float2(v1215, v1216), 1.0f);
        float v1238 = max(asfloat((0x7fffffffu & asuint(v1218))), asfloat((0x7fffffffu & asuint(v1219))));
        v1244 = saturate((1e+01f * (-0.9f + v1238)));
        v1245 = v1232.x;
        v1246 = v1232.y;
        v1247 = v1232.z;
    }
    float4 v1249 = asfloat(cb129[(12u + rootOffset)]);
    float v1265 = v556 - v1249.x;
    float v1266 = v557 - v1249.y;
    float v1267 = v262 - v1249.z;
    float4 v1272 = t2_47.Load(int3(pixelX, pixelY, 0u));
    float2 v1276 = asfloat(v975.Load2((v972 + 0x1d8u)));
    float v1281 = saturate((exp2((-1.442695f * min(v1247, max(0.0f, mad(v1246, v1217, (-v1245)))))) + v1206.y));
    bool v1283 = 0.0f == v324;
    float v1285 = mad((v1206.x - v1281), v1244, v1281);
#ifdef SCATTER_LAYER
    float v1287 = max(((1u == ((v31847.y >> 3u) & 1u)) ? 1.0f : 0.0f), v1272.x);
#else
    float v1287 = max(((1u == ((v58 >> 3u) & 1u)) ? 1.0f : 0.0f), v1272.x);
#endif
    float v2318, v2222, v2223, v2224, v2225, v2226, v2227;
    uint v2319;
    if (v1276.x > 0.0f) {
        if (v1283) {
            float4 v1763 = t2_26.GatherRed(smp0, float2((v32.z * (1.0f + v17)), (v32.w * (1.0f + v16))));
            uint v1765 = asuint(v1763.x);
            uint v1767 = asuint(v1763.y);
            uint v1769 = asuint(v1763.z);
            uint v1771 = asuint(v1763.w);
            float v1777 = saturate((0.032258064f * float(((v1765 >> 6u) & 31u))));
            float v1780 = saturate((0.032258064f * float(((v1767 >> 6u) & 31u))));
            uint v1781 = (v1771 >> 11u) & 31u;
            float v1786 = saturate((0.032258064f * float(((v1769 >> 6u) & 31u))));
            float v1791 = saturate((0.032258064f * float(((v1771 >> 6u) & 31u))));
            float v1796 = saturate((0.032258064f * float(((v1765 >> 11u) & 31u))));
            float v1800 = saturate((0.032258064f * float(((v1767 >> 11u) & 31u))));
            float v1804 = saturate((0.032258064f * float(((v1769 >> 11u) & 31u))));
            float v1805 = float(v1781);
            float v1807 = saturate((0.032258064f * v1805));
            bool v1810 = (0.0f < v1791) || ((0.0f < v1786) || ((0.0f < v1780) || (0.0f < v1777)));
#ifdef SCATTER_LAYER
            float v2058, v2059, v2060, v2064, v2065, v2066, v2067, v2068;
#else
            float v2058, v2059, v2060, v2064, v2065, v2066, v2067, v2068, v2069;
#endif
            uint v2061, v2062, v2063, v2070, v2071, v2072, v2073;
            if (v1810) {
                uint v1815 = 0xfffffffeu & pixelY;
                uint v1816 = 0xfffffffeu & pixelX;
                uint v1818 = uint((v32.y + -1.0f));
                uint v1819 = uint((v32.x + -1.0f));
                float v1822 = 0.125f * max(1e-05f, v261);
                uint v1824 = min(v1819, v1816);
                uint v1825 = min(v1818, (2u + v1815));
                uint v1826 = min(v1819, (2u + v1816));
                uint v1827 = min(v1818, v1815);
                float4 v1832 = t2_17.Load(int3(v1826, v1825, 0u));
                float4 v1834 = t2_17.Load(int3(v1824, v1827, 0u));
                float4 v1836 = t2_17.Load(int3(v1824, v1825, 0u));
                float4 v1838 = t2_17.Load(int3(v1826, v1827, 0u));
                float3 v1840 = asfloat(view.Load3(v250));
#ifdef SCATTER_LAYER
                float v31871 = saturate((0.015873017f * float((63u & v1767))));
#else
                float v1845 = float((63u & v1771));
#endif
                float v1846 = frac((0.5f * v17));
                float v1848 = (v1846 >= 1.0f) ? 0.99999994f : v1846;
                float v1849 = frac((0.5f * v16));
                float v1851 = (v1849 >= 1.0f) ? 0.99999994f : v1849;
#ifdef SCATTER_LAYER
                float v31872 = saturate((0.015873017f * float((63u & v1765))));
                float v1853 = saturate((0.015873017f * float((63u & v1771))));
#else
                float v1853 = saturate((0.015873017f * float((63u & v1765))));
#endif
                float v1854 = 1.0f - v1848;
                float v1855 = 1.0f - v1851;
                float v1857 = v1854 * v1851;
                float v1859 = v1855 * v1848;
                float2 v1861 = asfloat(v975.Load2((v972 + 0x1e4u)));
                float v1871 = -v261;
#ifdef SCATTER_LAYER
                float v1883 = (abs(mad(v255, (1.0f / mad(v254, v1832.x, v1840.z)), v1871)) < v1822) ? 1.0f : 0.0f;
                float v1884 = (v1851 * v1848) * v1883;
                float v1887 = (abs(mad(v255, (1.0f / mad(v254, v1834.x, v1840.z)), v1871)) < v1822) ? 1.0f : 0.0f;
                float v1888 = (v1855 * v1854) * v1887;
                float v1891 = (abs(mad(v255, (1.0f / mad(v254, v1836.x, v1840.z)), v1871)) < v1822) ? 1.0f : 0.0f;
                float v1892 = v1857 * v1891;
                float v1898 = (abs(mad(v255, (1.0f / mad(v254, v1838.x, v1840.z)), v1871)) < v1822) ? 1.0f : 0.0f;
                float v31873 = saturate((0.015873017f * float((63u & v1769))));
                float v1900 = v1859 * v1898;
                float v1911 = mad(v31873, v1900, mad(v1853, v1888, mad(v31872, v1892, (v31871 * v1884))));
                float v1909 = 1.0f / (mad(v1857, v1891, v1884) + mad(v1859, v1898, v1888));
                float v31874 = mad(v1786, v1900, mad(v1791, v1888, mad(v1777, v1892, (v1780 * v1884))));
                float v1914 = mad(v1804, v1900, mad(v1807, v1888, mad(v1796, v1892, (v1800 * v1884))));
                float v1918 = saturate(((v1911 == 0.0f) ? 0.0f : (v1911 * v1909)));
                float v1920 = -v1911;
                float v1925 = saturate((((v1920 == 0.0f) ? 0.0f : (v1920 * v1909)) + 1.0f));
                float v1930 = 0.2f + v1918;
                float v1937 = v1925 * saturate(((v1914 == 0.0f) ? 0.0f : (v1914 * v1909)));
                float v1936 = v1930 * v1930;
                float v1938 = 1.0f / v1936;
                float v1941 = mad(v1861.y, (mad(v1938, 0.04f, -0.0286f) - v1925), v1925);
                float v1942 = (v1276.x * saturate(((v31874 == 0.0f) ? 0.0f : (v31874 * v1909)))) * v1941;
#else
                float v1883 = (abs(mad(v255, (1.0f / mad(v254, v1834.x, v1840.z)), v1871)) < v1822) ? 1.0f : 0.0f;
                float v1884 = (v1855 * v1854) * v1883;
                float v1887 = (abs(mad(v255, (1.0f / mad(v254, v1832.x, v1840.z)), v1871)) < v1822) ? 1.0f : 0.0f;
                float v1888 = (v1851 * v1848) * v1887;
                float v1890 = saturate((0.015873017f * float((63u & v1767))));
                float v1891 = (abs(mad(v255, (1.0f / mad(v254, v1836.x, v1840.z)), v1871)) < v1822) ? 1.0f : 0.0f;
                float v1892 = v1857 * v1891;
                float v1897 = saturate((0.015873017f * v1845));
                float v1898 = (abs(mad(v255, (1.0f / mad(v254, v1838.x, v1840.z)), v1871)) < v1822) ? 1.0f : 0.0f;
                float v1900 = v1859 * v1898;
                float v1907 = mad(v1897, v1884, mad(v1853, v1892, (v1890 * v1888)));
                float v1909 = 1.0f / (mad(v1857, v1891, v1888) + mad(v1859, v1898, v1884));
                float v1911 = mad(saturate((0.015873017f * float((63u & v1769)))), v1900, v1907);
                float v1914 = mad(v1786, v1900, mad(v1791, v1884, mad(v1777, v1892, (v1780 * v1888))));
                float v1918 = saturate(((v1911 == 0.0f) ? 0.0f : (v1911 * v1909)));
                float v1919 = mad(v1804, v1900, mad(v1807, v1884, mad(v1796, v1892, (v1800 * v1888))));
                float v1920 = -v1911;
                float v1925 = saturate((((v1920 == 0.0f) ? 0.0f : (v1920 * v1909)) + 1.0f));
                float v1930 = 0.2f + v1918;
                float v1936 = v1930 * v1930;
                float v1937 = v1925 * saturate(((v1919 == 0.0f) ? 0.0f : (v1919 * v1909)));
                float v1938 = 1.0f / v1936;
                float v1941 = mad(v1861.y, (mad(v1938, 0.04f, -0.0286f) - v1925), v1925);
                float v1942 = (v1276.x * saturate(((v1914 == 0.0f) ? 0.0f : (v1914 * v1909)))) * v1941;
#endif
                float v1943 = v1276.y * v1937;
                float v2043, v2044, v2045, v2049, v2050, v2051, v2052;
                uint v2046, v2047, v2048;
                if ((0.0f < v1943) || (0.0f < v1942)) {
                    float v1961 = (v1267 == 0.0f) ? 0.0f : (exp2(mad((-v1861.x), v1918, -0.5f)) * v1267);
                    uint v1963 = (viewShifts & 3u) << 2u;
                    uint v1965 = scene.Load((0x5f0u + v1963));
                    float v1968 = asfloat(scene.Load((0x608u + v1963)));
                    float v1972 = 5.588238f * float((v1965 & 63u));
                    float v1978 = saturate(((abs(v170) + -0.5f) * 2.0f));
                    float4 v1989 = asfloat(cb128[(118u + rootOffset)]);
                    float v1992 = frac(mad(0.06711056f, (v1972 + v17), (0.00583715f * (v1972 + v16))));
                    float v1995 = v1978 + (saturate(((abs(v169) + -0.5f) * 2.0f)));
                    float v1998 = frac((52.982918f * ((v1992 >= 1.0f) ? 0.99999994f : v1992)));
                    float v2001 = (v1995 + (saturate(((abs(v168) + -0.5f) * 2.0f)))) * ((v1998 >= 1.0f) ? 0.99999994f : v1998);
                    float v2002 = 0.023873242f * v1968;
                    bool v2004 = v2001 < v1978;
                    float v2009 = (v2004 || (v2001 < v1995)) ? v1961 : v1266;
                    float v2011 = v2004 ? v1266 : v1265;
                    float v2013 = mad(v1989.y, v2011, 0.5f);
                    float v2015 = mad(v1989.y, v2009, 0.5f);
                    float v2017 = 0.075f * (v1989.y * v2011);
                    float v2018 = v2013 - v2002;
                    float4 v2019 = t2_21.SampleLevel(smp2, float2(v2017, (0.075f * mad(v1989.y, v2009, v2002))), 0.0f);
                    float v2025 = max(0.0f, log2(mad((asfloat(cb128[(172u + rootOffset)]).w * v1918), v1989.w, 1.0f)));
                    uint v2026 = asuint(v2025);
                    float v2027 = mad(v1989.y, v2009, v2019.z);
                    uint v2028 = asuint(v2027);
                    float v2029 = mad(v1989.y, v2011, v2002) + v2019.y;
                    float4 v2032 = t2_11.SampleLevel(smp2, float2((v2018 - v2019.y), (v2015 - v2019.z)), v2025);
                    float4 v2034 = t2_11.SampleLevel(smp2, float2(v2029, v2027), v2025);
                    float v2038 = asfloat(cb128[(117u + rootOffset)]).w * ((v2032.z + v2034.z) * 0.5f);
                    uint v2041 = asuint((v2038 * v1942));
                    v2043 = (v2038 * v1943);
                    v2044 = v2038;
                    v2045 = v2034.z;
                    v2046 = v2026;
                    v2047 = v2028;
                    v2048 = v2041;
                    v2049 = v2029;
                    v2050 = v2018;
                    v2051 = v2013;
                    v2052 = v2015;
                } else {
                    uint v1948 = asuint(v1918);
                    uint v1949 = asuint(v1937);
                    uint v1950 = asuint(v1942);
                    v2043 = v1943;
                    v2044 = v17;
                    v2045 = v16;
                    v2046 = v1948;
                    v2047 = v1949;
                    v2048 = v1950;
                    v2049 = v1941;
                    v2050 = v1938;
                    v2051 = v1791;
#ifdef SCATTER_LAYER
                    v2052 = v1796;
                }
                uint v2053 = asuint(v1853);
                uint v2054 = asuint(v1911);
                uint v2055 = asuint(v1909);
#else
                    v2052 = v1804;
                }
                uint v2053 = asuint(v1845);
                uint v2054 = asuint(v1892);
                uint v2055 = asuint(v1897);
#endif
                uint v2056 = asuint(v1936);
                v2058 = v2043;
                v2059 = v2044;
                v2060 = v2045;
                v2061 = v2046;
                v2062 = v2047;
                v2063 = v2048;
                v2064 = v2049;
                v2065 = v2050;
                v2066 = v2051;
                v2067 = v2052;
#ifdef SCATTER_LAYER
                v2068 = v31874;
#else
                v2068 = v1914;
                v2069 = v1919;
#endif
                v2070 = v2056;
                v2071 = v2054;
                v2072 = v2055;
                v2073 = v2053;
            } else {
                v2058 = v1805;
                v2059 = v17;
                v2060 = v16;
#ifdef SCATTER_LAYER
                v2061 = pixelX;
                v2062 = pixelY;
#else
                v2061 = pixelY;
                v2062 = pixelX;
#endif
                v2063 = v1781;
                v2064 = v1786;
                v2065 = v1777;
                v2066 = v1791;
#ifdef SCATTER_LAYER
                v2067 = v1796;
                v2068 = v1780;
#else
                v2067 = v1804;
                v2068 = v1780;
                v2069 = v1800;
#endif
                v2070 = v1765;
                v2071 = v1767;
                v2072 = v1769;
                v2073 = v1771;
            }
            if (v1810) {
                v2318 = v2058;
                v2319 = v2063;
                evaluateLobe = false;
            } else {
#ifdef SCATTER_LAYER
                if ((0.0f < v1807) || ((0.0f < v1804) || ((0.0f < v2067) || (0.0f < v1800)))) {
                    uint v2086 = 0xfffffffeu & v2062;
                    uint v2087 = 0xfffffffeu & v2061;
#else
                if ((0.0f < v1807) || ((0.0f < v2067) || ((0.0f < v1796) || (0.0f < v2069)))) {
                    uint v2086 = 0xfffffffeu & v2061;
                    uint v2087 = 0xfffffffeu & v2062;
#endif
                    uint v2089 = uint((v32.y + -1.0f));
                    uint v2090 = uint((v32.x + -1.0f));
                    float v2093 = 0.125f * max(1e-05f, v261);
                    uint v2095 = min(v2090, v2087);
                    uint v2096 = min(v2089, (2u + v2086));
                    uint v2097 = min(v2090, (2u + v2087));
                    uint v2098 = min(v2089, v2086);
                    float4 v2103 = t2_17.Load(int3(v2097, v2096, 0u));
                    float4 v2105 = t2_17.Load(int3(v2095, v2098, 0u));
                    float4 v2107 = t2_17.Load(int3(v2095, v2096, 0u));
                    float4 v2109 = t2_17.Load(int3(v2097, v2098, 0u));
                    float3 v2111 = asfloat(view.Load3(v250));
                    float v2117 = frac((0.5f * v2059));
                    float v2119 = (v2117 >= 1.0f) ? 0.99999994f : v2117;
                    float v2120 = frac((0.5f * v2060));
                    float v2122 = (v2120 >= 1.0f) ? 0.99999994f : v2120;
                    float v2123 = 1.0f - v2119;
                    float2 v2126 = asfloat(v975.Load2((v972 + 0x1e4u)));
                    float v2134 = 1.0f - v2122;
                    float v2135 = v2123 * v2122;
                    float v2137 = v2134 * v2119;
                    float v2140 = -v261;
                    float v2150 = (abs(mad(v255, (1.0f / mad(v254, v2103.x, v2111.z)), v2140)) < v2093) ? 1.0f : 0.0f;
                    float v2151 = (v2122 * v2119) * v2150;
                    float v2155 = saturate((0.015873017f * float((63u & v2071))));
                    float v2157 = (abs(mad(v255, (1.0f / mad(v254, v2105.x, v2111.z)), v2140)) < v2093) ? 1.0f : 0.0f;
                    float v2158 = (v2134 * v2123) * v2157;
                    float v2162 = saturate((0.015873017f * float((63u & v2070))));
                    float v2163 = (abs(mad(v255, (1.0f / mad(v254, v2107.x, v2111.z)), v2140)) < v2093) ? 1.0f : 0.0f;
                    float v2164 = v2135 * v2163;
                    float v2169 = saturate((0.015873017f * float((63u & v2073))));
                    float v2170 = (abs(mad(v255, (1.0f / mad(v254, v2109.x, v2111.z)), v2140)) < v2093) ? 1.0f : 0.0f;
                    float v2172 = v2137 * v2170;
                    float v2179 = mad(v2169, v2158, mad(v2162, v2164, (v2155 * v2151)));
                    float v2181 = 1.0f / (mad(v2135, v2163, v2151) + mad(v2137, v2170, v2158));
                    float v2183 = mad(saturate((0.015873017f * float((63u & v2072)))), v2172, v2179);
                    float v2185 = mad(v2064, v2172, mad(v2066, v2158, mad(v2065, v2164, (v2068 * v2151))));
#ifdef SCATTER_LAYER
                    float v2186 = mad(v1804, v2172, mad(v1807, v2158, mad(v2067, v2164, (v1800 * v2151))));
#else
                    float v2186 = mad(v2067, v2172, mad(v1807, v2158, mad(v1796, v2164, (v2069 * v2151))));
#endif
                    float v2190 = saturate(((v2183 == 0.0f) ? 0.0f : (v2183 * v2181)));
                    float v2191 = -v2183;
                    float v2196 = saturate((((v2191 == 0.0f) ? 0.0f : (v2191 * v2181)) + 1.0f));
                    float v2205 = 0.2f + v2190;
                    float v2206 = v1276.x * saturate(((v2185 == 0.0f) ? 0.0f : (v2185 * v2181)));
                    float v2213 = v2206 * mad(v2126.y, (mad((1.0f / (v2205 * v2205)), 0.04f, -0.0286f) - v2196), v2196);
                    float v2214 = v1276.y * (v2196 * saturate(((v2186 == 0.0f) ? 0.0f : (v2186 * v2181))));
                    if ((0.0f < v2214) || (0.0f < v2213)) {
                        v2222 = v2126.x;
                        v2223 = v2214;
                        v2224 = v2059;
                        v2225 = v2060;
                        v2226 = v2190;
                        v2227 = v2213;
                        evaluateLobe = true;
                    } else {
                        uint v2219 = asuint(v2213);
                        v2318 = v2214;
                        v2319 = v2219;
                        evaluateLobe = false;
                    }
                } else {
                    v2318 = 0.0f;
                    v2319 = 0u;
                    evaluateLobe = false;
                }
            }
        } else {
            v2318 = 0.0f;
            v2319 = 0u;
            evaluateLobe = false;
        }
    } else {
        if ((v1276.y > 0.0f) && v1283) {
            float4 v1297 = t2_26.GatherRed(smp0, float2((v32.z * (1.0f + v17)), (v32.w * (1.0f + v16))));
            uint v1299 = asuint(v1297.x);
            uint v1301 = asuint(v1297.y);
            uint v1303 = asuint(v1297.z);
            uint v1305 = asuint(v1297.w);
            float v1311 = saturate((0.032258064f * float(((v1299 >> 6u) & 31u))));
            float v1314 = saturate((0.032258064f * float(((v1301 >> 6u) & 31u))));
            uint v1315 = (v1305 >> 11u) & 31u;
            float v1320 = saturate((0.032258064f * float(((v1303 >> 6u) & 31u))));
            float v1325 = saturate((0.032258064f * float(((v1305 >> 6u) & 31u))));
            float v1330 = saturate((0.032258064f * float(((v1299 >> 11u) & 31u))));
            float v1334 = saturate((0.032258064f * float(((v1301 >> 11u) & 31u))));
            float v1338 = saturate((0.032258064f * float(((v1303 >> 11u) & 31u))));
            float v1339 = float(v1315);
            float v1341 = saturate((0.032258064f * v1339));
            bool v1344 = (0.0f < v1325) || ((0.0f < v1320) || ((0.0f < v1314) || (0.0f < v1311)));
#ifdef SCATTER_LAYER
            float v1592, v1593, v1594, v1598, v1599, v1600, v1601, v1602;
#else
            float v1592, v1593, v1594, v1598, v1599, v1600, v1601, v1602, v1603;
#endif
            uint v1595, v1596, v1597, v1604, v1605, v1606, v1607;
            if (v1344) {
                uint v1349 = 0xfffffffeu & pixelY;
                uint v1350 = 0xfffffffeu & pixelX;
                uint v1352 = uint((v32.y + -1.0f));
                uint v1353 = uint((v32.x + -1.0f));
                float v1356 = 0.125f * max(1e-05f, v261);
                uint v1358 = min(v1353, v1350);
                uint v1359 = min(v1352, (2u + v1349));
                uint v1360 = min(v1353, (2u + v1350));
                uint v1361 = min(v1352, v1349);
                float4 v1366 = t2_17.Load(int3(v1360, v1359, 0u));
                float4 v1368 = t2_17.Load(int3(v1358, v1361, 0u));
                float4 v1370 = t2_17.Load(int3(v1358, v1359, 0u));
                float4 v1372 = t2_17.Load(int3(v1360, v1361, 0u));
                float3 v1374 = asfloat(view.Load3(v250));
#ifdef SCATTER_LAYER
                float v31875 = saturate((0.015873017f * float((63u & v1301))));
#else
                float v1379 = float((63u & v1305));
#endif
                float v1380 = frac((0.5f * v17));
                float v1382 = (v1380 >= 1.0f) ? 0.99999994f : v1380;
                float v1383 = frac((0.5f * v16));
                float v1385 = (v1383 >= 1.0f) ? 0.99999994f : v1383;
#ifdef SCATTER_LAYER
                float v31876 = saturate((0.015873017f * float((63u & v1299))));
                float v1387 = saturate((0.015873017f * float((63u & v1305))));
#else
                float v1387 = saturate((0.015873017f * float((63u & v1299))));
#endif
                float v1388 = 1.0f - v1382;
                float v1389 = 1.0f - v1385;
                float v1391 = v1388 * v1385;
                float v1393 = v1389 * v1382;
                float2 v1395 = asfloat(v975.Load2((v972 + 0x1e4u)));
                float v1405 = -v261;
#ifdef SCATTER_LAYER
                float v1417 = (abs(mad(v255, (1.0f / mad(v254, v1366.x, v1374.z)), v1405)) < v1356) ? 1.0f : 0.0f;
                float v1418 = (v1385 * v1382) * v1417;
                float v1421 = (abs(mad(v255, (1.0f / mad(v254, v1368.x, v1374.z)), v1405)) < v1356) ? 1.0f : 0.0f;
                float v1422 = (v1389 * v1388) * v1421;
                float v1425 = (abs(mad(v255, (1.0f / mad(v254, v1370.x, v1374.z)), v1405)) < v1356) ? 1.0f : 0.0f;
                float v1426 = v1391 * v1425;
                float v1432 = (abs(mad(v255, (1.0f / mad(v254, v1372.x, v1374.z)), v1405)) < v1356) ? 1.0f : 0.0f;
                float v31877 = saturate((0.015873017f * float((63u & v1303))));
                float v1434 = v1393 * v1432;
                float v1445 = mad(v31877, v1434, mad(v1387, v1422, mad(v31876, v1426, (v31875 * v1418))));
                float v1443 = 1.0f / (mad(v1391, v1425, v1418) + mad(v1393, v1432, v1422));
                float v31878 = mad(v1320, v1434, mad(v1325, v1422, mad(v1311, v1426, (v1314 * v1418))));
                float v1448 = mad(v1338, v1434, mad(v1341, v1422, mad(v1330, v1426, (v1334 * v1418))));
                float v1452 = saturate(((v1445 == 0.0f) ? 0.0f : (v1445 * v1443)));
                float v1454 = -v1445;
                float v1459 = saturate((((v1454 == 0.0f) ? 0.0f : (v1454 * v1443)) + 1.0f));
                float v1464 = 0.2f + v1452;
                float v1471 = v1459 * saturate(((v1448 == 0.0f) ? 0.0f : (v1448 * v1443)));
                float v1470 = v1464 * v1464;
                float v1472 = 1.0f / v1470;
                float v1475 = mad(v1395.y, (mad(v1472, 0.04f, -0.0286f) - v1459), v1459);
                float v1476 = (v1276.x * saturate(((v31878 == 0.0f) ? 0.0f : (v31878 * v1443)))) * v1475;
#else
                float v1417 = (abs(mad(v255, (1.0f / mad(v254, v1368.x, v1374.z)), v1405)) < v1356) ? 1.0f : 0.0f;
                float v1418 = (v1389 * v1388) * v1417;
                float v1421 = (abs(mad(v255, (1.0f / mad(v254, v1366.x, v1374.z)), v1405)) < v1356) ? 1.0f : 0.0f;
                float v1422 = (v1385 * v1382) * v1421;
                float v1424 = saturate((0.015873017f * float((63u & v1301))));
                float v1425 = (abs(mad(v255, (1.0f / mad(v254, v1370.x, v1374.z)), v1405)) < v1356) ? 1.0f : 0.0f;
                float v1426 = v1391 * v1425;
                float v1431 = saturate((0.015873017f * v1379));
                float v1432 = (abs(mad(v255, (1.0f / mad(v254, v1372.x, v1374.z)), v1405)) < v1356) ? 1.0f : 0.0f;
                float v1434 = v1393 * v1432;
                float v1441 = mad(v1431, v1418, mad(v1387, v1426, (v1424 * v1422)));
                float v1443 = 1.0f / (mad(v1391, v1425, v1422) + mad(v1393, v1432, v1418));
                float v1445 = mad(saturate((0.015873017f * float((63u & v1303)))), v1434, v1441);
                float v1448 = mad(v1320, v1434, mad(v1325, v1418, mad(v1311, v1426, (v1314 * v1422))));
                float v1452 = saturate(((v1445 == 0.0f) ? 0.0f : (v1445 * v1443)));
                float v1453 = mad(v1338, v1434, mad(v1341, v1418, mad(v1330, v1426, (v1334 * v1422))));
                float v1454 = -v1445;
                float v1459 = saturate((((v1454 == 0.0f) ? 0.0f : (v1454 * v1443)) + 1.0f));
                float v1464 = 0.2f + v1452;
                float v1470 = v1464 * v1464;
                float v1471 = v1459 * saturate(((v1453 == 0.0f) ? 0.0f : (v1453 * v1443)));
                float v1472 = 1.0f / v1470;
                float v1475 = mad(v1395.y, (mad(v1472, 0.04f, -0.0286f) - v1459), v1459);
                float v1476 = (v1276.x * saturate(((v1448 == 0.0f) ? 0.0f : (v1448 * v1443)))) * v1475;
#endif
                float v1477 = v1276.y * v1471;
                float v1577, v1578, v1579, v1583, v1584, v1585, v1586;
                uint v1580, v1581, v1582;
                if ((0.0f < v1477) || (0.0f < v1476)) {
                    float v1495 = (v1267 == 0.0f) ? 0.0f : (exp2(mad((-v1395.x), v1452, -0.5f)) * v1267);
                    uint v1497 = (viewShifts & 3u) << 2u;
                    uint v1499 = scene.Load((0x5f0u + v1497));
                    float v1502 = asfloat(scene.Load((0x608u + v1497)));
                    float v1506 = 5.588238f * float((v1499 & 63u));
                    float v1512 = saturate(((abs(v170) + -0.5f) * 2.0f));
                    float4 v1523 = asfloat(cb128[(118u + rootOffset)]);
                    float v1526 = frac(mad(0.06711056f, (v1506 + v17), (0.00583715f * (v1506 + v16))));
                    float v1529 = v1512 + (saturate(((abs(v169) + -0.5f) * 2.0f)));
                    float v1532 = frac((52.982918f * ((v1526 >= 1.0f) ? 0.99999994f : v1526)));
                    float v1535 = (v1529 + (saturate(((abs(v168) + -0.5f) * 2.0f)))) * ((v1532 >= 1.0f) ? 0.99999994f : v1532);
                    float v1536 = 0.023873242f * v1502;
                    bool v1538 = v1535 < v1512;
                    float v1543 = (v1538 || (v1535 < v1529)) ? v1495 : v1266;
                    float v1545 = v1538 ? v1266 : v1265;
                    float v1547 = mad(v1523.y, v1545, 0.5f);
                    float v1549 = mad(v1523.y, v1543, 0.5f);
                    float v1551 = 0.075f * (v1523.y * v1545);
                    float v1552 = v1547 - v1536;
                    float4 v1553 = t2_21.SampleLevel(smp2, float2(v1551, (0.075f * mad(v1523.y, v1543, v1536))), 0.0f);
                    float v1559 = max(0.0f, log2(mad((asfloat(cb128[(172u + rootOffset)]).w * v1452), v1523.w, 1.0f)));
                    uint v1560 = asuint(v1559);
                    float v1561 = mad(v1523.y, v1543, v1553.z);
                    uint v1562 = asuint(v1561);
                    float v1563 = mad(v1523.y, v1545, v1536) + v1553.y;
                    float4 v1566 = t2_11.SampleLevel(smp2, float2((v1552 - v1553.y), (v1549 - v1553.z)), v1559);
                    float4 v1568 = t2_11.SampleLevel(smp2, float2(v1563, v1561), v1559);
                    float v1572 = asfloat(cb128[(117u + rootOffset)]).w * ((v1566.z + v1568.z) * 0.5f);
                    uint v1575 = asuint((v1572 * v1476));
                    v1577 = (v1572 * v1477);
                    v1578 = v1572;
                    v1579 = v1568.z;
                    v1580 = v1560;
                    v1581 = v1562;
                    v1582 = v1575;
                    v1583 = v1563;
                    v1584 = v1552;
                    v1585 = v1547;
                    v1586 = v1549;
                } else {
                    uint v1482 = asuint(v1452);
                    uint v1483 = asuint(v1471);
                    uint v1484 = asuint(v1476);
                    v1577 = v1477;
                    v1578 = v17;
                    v1579 = v16;
                    v1580 = v1482;
                    v1581 = v1483;
                    v1582 = v1484;
                    v1583 = v1475;
                    v1584 = v1472;
                    v1585 = v1325;
#ifdef SCATTER_LAYER
                    v1586 = v1330;
                }
                uint v1587 = asuint(v1387);
                uint v1588 = asuint(v1445);
                uint v1589 = asuint(v1443);
#else
                    v1586 = v1338;
                }
                uint v1587 = asuint(v1379);
                uint v1588 = asuint(v1426);
                uint v1589 = asuint(v1431);
#endif
                uint v1590 = asuint(v1470);
                v1592 = v1577;
                v1593 = v1578;
                v1594 = v1579;
                v1595 = v1580;
                v1596 = v1581;
                v1597 = v1582;
                v1598 = v1583;
                v1599 = v1584;
                v1600 = v1585;
                v1601 = v1586;
#ifdef SCATTER_LAYER
                v1602 = v31878;
#else
                v1602 = v1448;
                v1603 = v1453;
#endif
                v1604 = v1590;
                v1605 = v1588;
                v1606 = v1589;
                v1607 = v1587;
            } else {
                v1592 = v1339;
                v1593 = v17;
                v1594 = v16;
#ifdef SCATTER_LAYER
                v1595 = pixelX;
                v1596 = pixelY;
#else
                v1595 = pixelY;
                v1596 = pixelX;
#endif
                v1597 = v1315;
                v1598 = v1320;
                v1599 = v1311;
                v1600 = v1325;
#ifdef SCATTER_LAYER
                v1601 = v1330;
                v1602 = v1314;
#else
                v1601 = v1338;
                v1602 = v1314;
                v1603 = v1334;
#endif
                v1604 = v1299;
                v1605 = v1301;
                v1606 = v1303;
                v1607 = v1305;
            }
            if (v1344) {
                v2318 = v1592;
                v2319 = v1597;
                evaluateLobe = false;
            } else {
#ifdef SCATTER_LAYER
                if ((0.0f < v1341) || ((0.0f < v1338) || ((0.0f < v1601) || (0.0f < v1334)))) {
                    uint v1620 = 0xfffffffeu & v1596;
                    uint v1621 = 0xfffffffeu & v1595;
#else
                if ((0.0f < v1341) || ((0.0f < v1601) || ((0.0f < v1330) || (0.0f < v1603)))) {
                    uint v1620 = 0xfffffffeu & v1595;
                    uint v1621 = 0xfffffffeu & v1596;
#endif
                    uint v1623 = uint((v32.y + -1.0f));
                    uint v1624 = uint((v32.x + -1.0f));
                    float v1627 = 0.125f * max(1e-05f, v261);
                    uint v1629 = min(v1624, v1621);
                    uint v1630 = min(v1623, (2u + v1620));
                    uint v1631 = min(v1624, (2u + v1621));
                    uint v1632 = min(v1623, v1620);
                    float4 v1637 = t2_17.Load(int3(v1631, v1630, 0u));
                    float4 v1639 = t2_17.Load(int3(v1629, v1632, 0u));
                    float4 v1641 = t2_17.Load(int3(v1629, v1630, 0u));
                    float4 v1643 = t2_17.Load(int3(v1631, v1632, 0u));
                    float3 v1645 = asfloat(view.Load3(v250));
                    float v1651 = frac((0.5f * v1593));
                    float v1653 = (v1651 >= 1.0f) ? 0.99999994f : v1651;
                    float v1654 = frac((0.5f * v1594));
                    float v1656 = (v1654 >= 1.0f) ? 0.99999994f : v1654;
                    float v1657 = 1.0f - v1653;
                    float2 v1660 = asfloat(v975.Load2((v972 + 0x1e4u)));
                    float v1668 = 1.0f - v1656;
                    float v1669 = v1657 * v1656;
                    float v1671 = v1668 * v1653;
                    float v1674 = -v261;
                    float v1684 = (abs(mad(v255, (1.0f / mad(v254, v1637.x, v1645.z)), v1674)) < v1627) ? 1.0f : 0.0f;
                    float v1685 = (v1656 * v1653) * v1684;
                    float v1689 = saturate((0.015873017f * float((63u & v1605))));
                    float v1691 = (abs(mad(v255, (1.0f / mad(v254, v1639.x, v1645.z)), v1674)) < v1627) ? 1.0f : 0.0f;
                    float v1692 = (v1668 * v1657) * v1691;
                    float v1696 = saturate((0.015873017f * float((63u & v1604))));
                    float v1697 = (abs(mad(v255, (1.0f / mad(v254, v1641.x, v1645.z)), v1674)) < v1627) ? 1.0f : 0.0f;
                    float v1698 = v1669 * v1697;
                    float v1703 = saturate((0.015873017f * float((63u & v1607))));
                    float v1704 = (abs(mad(v255, (1.0f / mad(v254, v1643.x, v1645.z)), v1674)) < v1627) ? 1.0f : 0.0f;
                    float v1706 = v1671 * v1704;
                    float v1713 = mad(v1703, v1692, mad(v1696, v1698, (v1689 * v1685)));
                    float v1715 = 1.0f / (mad(v1669, v1697, v1685) + mad(v1671, v1704, v1692));
                    float v1717 = mad(saturate((0.015873017f * float((63u & v1606)))), v1706, v1713);
                    float v1719 = mad(v1598, v1706, mad(v1600, v1692, mad(v1599, v1698, (v1602 * v1685))));
#ifdef SCATTER_LAYER
                    float v1720 = mad(v1338, v1706, mad(v1341, v1692, mad(v1601, v1698, (v1334 * v1685))));
#else
                    float v1720 = mad(v1601, v1706, mad(v1341, v1692, mad(v1330, v1698, (v1603 * v1685))));
#endif
                    float v1724 = saturate(((v1717 == 0.0f) ? 0.0f : (v1717 * v1715)));
                    float v1725 = -v1717;
                    float v1730 = saturate((((v1725 == 0.0f) ? 0.0f : (v1725 * v1715)) + 1.0f));
                    float v1739 = 0.2f + v1724;
                    float v1740 = v1276.x * saturate(((v1719 == 0.0f) ? 0.0f : (v1719 * v1715)));
                    float v1747 = v1740 * mad(v1660.y, (mad((1.0f / (v1739 * v1739)), 0.04f, -0.0286f) - v1730), v1730);
                    float v1748 = v1276.y * (v1730 * saturate(((v1720 == 0.0f) ? 0.0f : (v1720 * v1715))));
                    if ((0.0f < v1748) || (0.0f < v1747)) {
                        v2222 = v1660.x;
                        v2223 = v1748;
                        v2224 = v1593;
                        v2225 = v1594;
                        v2226 = v1724;
                        v2227 = v1747;
                        evaluateLobe = true;
                    } else {
                        uint v1753 = asuint(v1747);
                        v2318 = v1748;
                        v2319 = v1753;
                        evaluateLobe = false;
                    }
                } else {
                    v2318 = 0.0f;
                    v2319 = 0u;
                    evaluateLobe = false;
                }
            }
        } else {
            v2318 = 0.0f;
            v2319 = 0u;
            evaluateLobe = false;
        }
    }
    // Both contributing paths feed the same lobe evaluation.
    if (evaluateLobe) {
        uint v2239 = (viewShifts & 3u) << 2u;
        uint v2241 = scene.Load((0x5f0u + v2239));
        float v2244 = asfloat(scene.Load((0x608u + v2239)));
        float v2248 = 5.588238f * float((v2241 & 63u));
        float v2254 = saturate(((abs(v170) + -0.5f) * 2.0f));
        float4 v2265 = asfloat(cb128[(118u + rootOffset)]);
        float v2268 = frac(mad(0.06711056f, (v2248 + v2224), (0.00583715f * (v2248 + v2225))));
        float v2271 = v2254 + (saturate(((abs(v169) + -0.5f) * 2.0f)));
        float v2274 = frac((52.982918f * ((v2268 >= 1.0f) ? 0.99999994f : v2268)));
        float v2277 = (v2271 + (saturate(((abs(v168) + -0.5f) * 2.0f)))) * ((v2274 >= 1.0f) ? 0.99999994f : v2274);
        float v2278 = 0.023873242f * v2244;
        bool v2280 = v2277 < v2254;
        bool v2281 = v2280 || (v2277 < v2271);
        float v2285 = v2281 ? ((v1267 == 0.0f) ? 0.0f : (exp2(mad((-v2222), v2226, -0.5f)) * v1267)) : v1266;
        float v2287 = v2280 ? v1266 : v1265;
        float v2293 = 0.075f * (v2265.y * v2287);
        float4 v2295 = t2_21.SampleLevel(smp2, float2(v2293, (0.075f * mad(v2265.y, v2285, v2278))), 0.0f);
        float v2301 = max(0.0f, log2(mad((asfloat(cb128[(172u + rootOffset)]).w * v2226), v2265.w, 1.0f)));
        float v2303 = mad(v2265.y, v2287, v2278) + v2295.y;
        float v2305 = (mad(v2265.y, v2287, 0.5f) - v2278) - v2295.y;
        float4 v2306 = t2_11.SampleLevel(smp2, float2(v2305, (mad(v2265.y, v2285, 0.5f) - v2295.z)), v2301);
        float4 v2308 = t2_11.SampleLevel(smp2, float2(v2303, mad(v2265.y, v2285, v2295.z)), v2301);
        float v2312 = asfloat(cb128[(117u + rootOffset)]).w * ((v2306.z + v2308.z) * 0.5f);
        uint v2315 = asuint((v2312 * v2227));
        v2318 = (v2312 * v2223);
        v2319 = v2315;
    }
#ifdef SCATTER_LAYER
    float v31879 = saturate(((v31861 + -0.5f) * 2.0f));
    float v2343 = saturate(v843);
    float v31880 = mad(-0.6f, v31863, 1.0f);
    float v31881 = 0.9f * v31879;
    float v2344 = sqrt(v31868);
#else
    float v2321 = max(0.0001f, abs(v862));
    float v2323 = v2321 * v2321;
    float v2325 = mad((-v866), v866, 1.0f);
    float v2343 = saturate(v843);
    float v2344 = sqrt(mad(v2323, v2325, (v866 * v866)));
#endif
    float v3092, v3093, v3094, v3095, v3096, v3097;
    if (0.0f < v1165) {
        uint v2354 = v1203 & 12u;
        float4 v2356 = asfloat(t1_130.Load4((0x108u + v2354)));
        float3 v2362 = asfloat(t1_130.Load3((0x7ccu + v2354)));
        float3 v2367 = asfloat(t1_130.Load3((236u + v2354)));
        float v2371 = mad(v2362.z, v556, v2362.x);
        float v2372 = mad(v2362.z, v557, v2362.y);
#ifdef SCATTER_LAYER
        float v2394 = 1.0233277f * v2367.z;
        float v2373 = 1.0233277f * v2367.y;
        float4 v2375 = t2_20.SampleLevel(smp0, float3(v2371, v2372, 0.0f), 0.0f);
        float4 v2380 = t2_20.SampleLevel(smp0, float3(v2371, v2372, 2.0f), 0.0f);
        float4 v2388 = t2_20.SampleLevel(smp0, float3(v2371, v2372, 1.0f), 0.0f);
        float v2374 = 0.8580852f * v2367.y;
        float v2385 = 1.0233277f * v2367.x;
        float v2399 = asfloat(t2_8.Load((84u + ((viewShifts >> 12u) & 12u))));
        float v2387 = v2367.z * v2374;
#else
        float v2373 = 1.0233277f * v2367.y;
        float v2374 = 0.8580852f * v2367.y;
        float4 v2375 = t2_20.SampleLevel(smp0, float3(v2371, v2372, 0.0f), 0.0f);
        float4 v2380 = t2_20.SampleLevel(smp0, float3(v2371, v2372, 2.0f), 0.0f);
        float v2385 = 1.0233277f * v2367.x;
        float v2387 = v2367.z * v2374;
        float4 v2388 = t2_20.SampleLevel(smp0, float3(v2371, v2372, 1.0f), 0.0f);
        float v2394 = 1.0233277f * v2367.z;
        float v2399 = asfloat(t2_8.Load((84u + ((viewShifts >> 12u) & 12u))));
#endif
        float v2407 = asfloat(t2_7.Load((8u + ((viewShifts >> 14u) & 12u))));
        float4 v2417 = t2_24.SampleLevel(smp0, exp2((0.25f * log2((0.000125f * v1267)))), 0.0f);
        float4 v2421 = t2_20.SampleLevel(smp0, float3(v2371, v2372, 3.0f), 0.0f);
        float4 v2426 = t2_20.SampleLevel(smp0, float3(v2371, v2372, 4.0f), 0.0f);
        float4 v2431 = t2_20.SampleLevel(smp0, float3(v2371, v2372, 6.0f), 0.0f);
        float4 v2435 = t2_20.SampleLevel(smp0, float3(v2371, v2372, 5.0f), 0.0f);
        float4 v2440 = t2_34.SampleLevel(smp1, float2((v32.z * v135), (v32.w * v140)), 0.0f);
#ifdef SCATTER_LAYER
        float v2448 = mad(v2385, v2375.w, mad(v2373, v2388.x, mad(v2394, v2380.x, (0.88622755f * v2375.x))));
        float v2447 = v2367.z * (0.8580852f * v2367.x);
        float v2449 = mad(v2385, v2388.w, mad(v2373, v2388.y, mad(v2394, v2380.y, (0.88622755f * v2375.y))));
        float v2450 = mad(v2385, v2380.w, mad(v2373, v2388.z, mad(v2394, v2380.z, (0.88622755f * v2375.z))));
        float v2451 = v2367.x * v2374;
        uint v2455 = (viewShifts >> 4u) & 12u;
        float3 v2457 = asfloat(t1_131.Load3((0x110u + v2455)));
        float3 v2462 = asfloat(t1_131.Load3((0x12cu + v2455)));
        float v2453 = mad(0.7431249f, (v2367.z * v2367.z), -0.24770829f);
#else
        float v2447 = v2367.z * (0.8580852f * v2367.x);
        float v2448 = mad(v2385, v2375.w, mad(v2373, v2388.x, mad(v2394, v2380.x, (0.88622755f * v2375.x))));
        float v2449 = mad(v2385, v2388.w, mad(v2373, v2388.y, mad(v2394, v2380.y, (0.88622755f * v2375.y))));
        float v2450 = mad(v2385, v2380.w, mad(v2373, v2388.z, mad(v2394, v2380.z, (0.88622755f * v2375.z))));
        float v2451 = v2367.x * v2374;
        float v2453 = mad(0.7431249f, (v2367.z * v2367.z), -0.24770829f);
        uint v2455 = (viewShifts >> 4u) & 12u;
        float3 v2457 = asfloat(t1_131.Load3((0x110u + v2455)));
        float3 v2462 = asfloat(t1_131.Load3((0x12cu + v2455)));
#endif
        float3 v2467 = asfloat(t1_131.Load3((0x148u + v2455)));
        float v2478 = 0.4290426f * ((v2367.x * v2367.x) - (v2367.y * v2367.y));
        float v2482 = v2399 * v2462.x;
        float v2483 = mad(v2453, v2431.x, mad(v2451, v2435.x, mad(v2447, v2421.x, mad(v2387, v2426.x, v2448))));
        float v2484 = mad(v2453, v2431.y, mad(v2451, v2435.y, mad(v2447, v2421.y, mad(v2387, v2426.y, v2449))));
        float v2485 = mad(v2453, v2431.z, mad(v2451, v2435.z, mad(v2447, v2421.z, mad(v2387, v2426.z, v2450))));
        float v2486 = v2399 * v2462.y;
        float v2487 = v2399 * v2462.z;
        float v2496 = 1.0f / max(0.001f, v1285);
        float v2507 = v2356.w * (1.0f - v1285);
        float v2510 = mad((-v2482), v2417.x, ((v2356.z * max(0.0f, (v2407 * mad(v2478, v2421.w, v2483)))) * v2496));
        float v2512 = mad((-v2486), v2417.y, ((v2356.z * max(0.0f, (v2407 * mad(v2478, v2426.w, v2484)))) * v2496));
        float v2514 = mad((-v2487), v2417.z, ((v2356.z * max(0.0f, (v2407 * mad(v2478, v2435.w, v2485)))) * v2496));
#ifdef SCATTER_LAYER
        float v2529 = (mad(v2507, v2510, (v2482 * v2417.x)) * v1165) * v2440.x;
        float v2530 = (mad(v2507, v2514, (v2487 * v2417.z)) * v1165) * v2440.z;
        float v2527 = (mad(v2507, v2512, (v2486 * v2417.y)) * v1165) * v2440.y;
        float v2531 = mad((v2356.x - v2356.y), v1285, v2356.y);
        float v2533 = 0.0f - v2457.y;
#else
        float v2527 = (mad(v2507, v2512, (v2486 * v2417.y)) * v1165) * v2440.y;
        float v2529 = (mad(v2507, v2510, (v2482 * v2417.x)) * v1165) * v2440.x;
        float v2530 = (mad(v2507, v2514, (v2487 * v2417.z)) * v1165) * v2440.z;
        float v2531 = mad((v2356.x - v2356.y), v1285, v2356.y);
        float v2532 = 0.0f - v2457.x;
        float v2533 = 0.0f - v2457.y;
        float v2534 = 0.0f - v2457.z;
#endif
        float v2535 = v2530 * mad((v2467.z + -1.0f), v1287, 1.0f);
        float v2536 = v2527 * mad((v2467.y + -1.0f), v1287, 1.0f);
        float v2537 = v2529 * mad((v2467.x + -1.0f), v1287, 1.0f);
        float v2875, v2876, v2877, v2878;
        if (v841) {
            if ((0.0f < v2535) || ((0.0f < v2536) || (0.0f < v2537))) {
                float4 v2556 = asfloat(cb128[(120u + rootOffset)]);
#ifdef SCATTER_LAYER
                float v2560 = max(0.0f, ((1.0f / max(0.0001f, (0.0f - v2457.z))) * v324));
                float v2561 = (-1.442695f * asfloat(v793)) * v2560;
                float v2562 = (-1.442695f * asfloat(v791)) * v2560;
                float v2563 = (-1.442695f * asfloat(v792)) * v2560;
#else
                float v2560 = max(0.0f, ((1.0f / max(0.0001f, v2534)) * v324));
                float v2561 = (-1.442695f * v796) * v2560;
                float v2562 = (-1.442695f * asfloat(v794)) * v2560;
                float v2563 = (-1.442695f * asfloat(v795)) * v2560;
#endif
                float v2564 = v1266 - v2556.y;
                float v2565 = v1265 - v2556.x;
                float v2568 = v2556.z * v2564;
                float v2571 = max(abs(mad(v2565, v2556.z, -0.5f)), abs(mad(v2564, v2556.z, -0.5f)));
                float v2573 = v2556.z * v2565;
                float v2575 = saturate((19.999996f * (-0.45f + v2571)));
                float v2591, v2592, v2593;
                if (!(1.0f > v2575)) {
                    v2591 = 1.0f;
                    v2592 = 0.0f;
                    v2593 = 0.0f;
                } else {
                    float4 v2578 = t2_14.SampleLevel(smp1, float2(v2573, v2568), 0.0f);
                    float v2581 = mad(v2578.y, 2.0f, -1.0f);
                    float v2582 = mad(v2578.x, 2.0f, -1.0f);
                    v2591 = sqrt(max(0.0001f, mad((-v2582), v2582, mad((-v2581), v2581, 1.0f))));
                    v2592 = v2582;
                    v2593 = v2581;
                }
                float v2597 = mad((-v2592), v2575, v2592);
                float v2599 = mad((-v2593), v2575, v2593);
                float v2600 = mad((1.0f - v2591), v2575, v2591);
                float4 v2602 = asfloat(cb128[(118u + rootOffset)]);
                float4 v2605 = asfloat(cb128[(119u + rootOffset)]);
                float v2607 = v2602.z * v2560;
                float v2615 = mad(5e+02f, saturate(((0.1f * v831) * asfloat(cb128[(171u + rootOffset)]).w)), 1.0f) * v2560;
                float v2623;
                if (v2605.z <= 0.0f) {
                    v2623 = v2607;
                } else {
                    v2623 = ((1.0f / max(0.0001f, (v2605.z * v2560))) + v2607);
                }
                uint4 v2625 = cb128[(120u + rootOffset)];
                float v2834, v2835, v2836;
                if ((0.0f < v2623) || (0.0f > v2623)) {
#ifdef SCATTER_LAYER
                    float v2632 = mad((0.0f - v2457.x), v2560, v1265);
#else
                    float v2632 = mad(v2532, v2560, v1265);
#endif
                    float v2633 = mad(v2533, v2560, v1266);
                    uint v2634 = viewShifts & 3u;
                    float3 v2637 = asfloat(scene.Load3((0x344u + (v2634 << 2u))));
                    float4 v2642 = asfloat(cb128[(172u + rootOffset)]);
                    float v2646 = v2632 - v2637.x;
                    float v2647 = v2633 - v2637.y;
                    float v2648 = 0.1f * v2642.y;
                    float v2649 = 1.0f / (v2637.z - v2637.x);
                    float v2652 = (v2647 == 0.0f) ? 0.0f : (v2647 * v2649);
                    float v2655 = (v2646 == 0.0f) ? 0.0f : (v2646 * v2649);
                    float v2656 = 0.1f * v2642.x;
                    float v2685, v2686, v2687;
                    if ((v2655 == saturate(v2655)) && (v2652 == saturate(v2652))) {
                        float4 v2671 = t2_13.SampleLevel(smp0, float2(v2655, v2652), 0.0f);
                        float v2677 = saturate((5.0f * (1.0f - max(abs(mad(v2655, 2.0f, -1.0f)), abs(mad(v2652, 2.0f, -1.0f))))));
                        float v2682 = mad(mad(v2671.y, 2.0f, (-1.0f - v2648)), v2677, v2648);
                        float v2683 = mad((-0.5f + v2671.z), v2677, 0.5f);
                        v2685 = mad(mad(v2671.x, 2.0f, (-1.0f - v2656)), v2677, v2656);
                        v2686 = v2682;
                        v2687 = v2683;
                    } else {
                        v2685 = v2656;
                        v2686 = v2648;
                        v2687 = 0.5f;
                    }
                    bool v2696 = (1u & v2625.w) == 1u;
                    float v2703 = saturate(mad(saturate((v2602.x * v2687)), (-1.0f + v2623), 1.0f));
                    float v2704 = v2602.y * v2686;
                    float v2705 = v2602.y * v2685;
                    float4 v2707 = asfloat(cb128[(121u + rootOffset)]);
                    float4 v2711 = asfloat(cb128[(117u + rootOffset)]);
                    float v2714 = v2696 ? v2599 : 0.0f;
                    float v2718 = asfloat(scene.Load((0x608u + (v2634 << 2u))));
                    float v2720 = v2696 ? v2597 : 0.0f;
                    uint v2723 = 1u + asuint(int((v2707.y * sqrt(mad(v262, v262, mad(v556, v556, (v557 * v557)))))));
                    float v2726 = max(log2(float(asint(v2723))), log2(mad(v2615, v2602.w, 1.0f)));
                    float v2727 = 0.09947184f * v2718;
                    float v2730 = 0.013333334f * (v2727 + mad(v2707.x, v2720, v2632));
                    float v2731 = 0.013333334f * (v2727 + mad(v2707.x, v2714, v2633));
                    float4 v2732 = t2_12.SampleLevel(smp2, float2(v2730, v2731), 0.0f);
                    float v2735 = mad(v2732.y, 0.6f, -0.3f);
                    float v2736 = mad(v2718, 0.15915494f, mad(v2732.y, 2.0f, -1.0f));
                    uint v2739 = uint(v2736);
                    float v2740 = mad(v2707.x, v2720, (v2735 + v2632));
                    float v2741 = mad(v2707.x, v2714, (v2735 + v2633));
                    float v2742 = frac(v2736);
                    float v2744 = (v2742 >= 1.0f) ? 0.99999994f : v2742;
                    uint v2747 = 0xc083c5u * ((1u + v2739) & 0xffffffu) + 0x3c6ef35fu;
                    uint v2749 = 0xc083c5u * (v2739 & 0xffffffu) + 0x3c6ef35fu;
                    uint v2751 = 0xc083c5u * (v2747 & 0xffffffu) + 0x3c6ef35fu;
                    uint v2753 = 0xc083c5u * (v2749 & 0xffffffu) + 0x3c6ef35fu;
                    uint v2755 = 0xc083c5u * (v2751 & 0xffffffu) + v2747;
                    uint v2757 = 0xc083c5u * (v2753 & 0xffffffu) + v2749;
                    uint v2759 = 0xc083c5u * (v2755 & 0xffffffu) + v2751;
                    uint v2761 = 0xc083c5u * (v2757 & 0xffffffu) + v2753;
                    uint v2766 = (v2761 >> 12u) ^ v2761;
                    uint v2768 = 0xc083c5u * (v2766 & 0xffffffu) + ((v2757 >> 12u) ^ v2757);
                    uint v2770 = v2768 & 0xffffffu;
                    uint v2771 = 0xc083c5u * v2770 + v2766;
                    float v2780 = mad(5.9604645e-08f, float((v2770 ^ (v2768 >> 12u))), (-(v2744 * v2705)));
                    float v2782 = mad(5.9604645e-08f, float(((0xffffffu & v2771) ^ (v2771 >> 12u))), (-(v2744 * v2704)));
                    float v2785 = mad(v2602.y, v2741, v2782);
                    float4 v2788 = t2_11.SampleLevel(smp2, float2(mad(v2602.y, v2740, v2780), v2785), v2726);
                    uint v2792 = (v2759 >> 12u) ^ v2759;
                    float v2793 = -1.0f + v2744;
                    uint v2795 = 0xc083c5u * (v2792 & 0xffffffu) + ((v2755 >> 12u) ^ v2755);
                    uint v2798 = v2795 & 0xffffffu;
                    uint v2799 = 0xc083c5u * v2798 + v2792;
                    float v2805 = mad(5.9604645e-08f, float(((0xffffffu & v2799) ^ (v2799 >> 12u))), (-(v2793 * v2704)));
                    float v2811 = mad(5.9604645e-08f, float((v2798 ^ (v2795 >> 12u))), (-(v2793 * v2705)));
                    float v2812 = mad(v2602.y, v2740, v2811);
                    float4 v2813 = t2_11.SampleLevel(smp2, float2(v2812, mad(v2602.y, v2741, v2805)), v2726);
                    float v2819 = mad((v2813.x - v2788.x), v2744, v2788.x);
                    float v2821 = mad((v2813.y - v2788.y), v2744, v2788.y);
                    float v2823 = -v2711.w;
                    float v2825 = mad((v2813.z - v2788.z), v2744, v2788.z);
                    float v2827 = mad(mad(v2823, v2819, 1.0f), v2703, (v2711.w * v2819));
                    float v2830 = mad(mad(v2823, v2821, 1.0f), v2703, (v2711.w * v2821));
                    v2834 = mad(mad(v2823, v2825, 1.0f), v2703, (v2711.w * v2825));
                    v2835 = v2830;
                    v2836 = v2827;
                } else {
                    v2834 = 1.0f;
                    v2835 = 1.0f;
                    v2836 = 1.0f;
                }
                bool v2841 = ((v2625.w >> 1u) & 1u) == 1u;
#ifdef SCATTER_LAYER
                float v31882 = mad((0.0f - v2457.x), (v2841 ? v2597 : 0.0f), (v2533 * (v2841 ? v2599 : 0.0f)));
                float v2859 = 1.0f - min(max(mad((0.0f - v2457.z), (v2841 ? v2600 : 1.0f), v31882), 0.0001f), 1.0f);
#else
                float v2854 = mad(v2532, (v2841 ? v2597 : 0.0f), (v2533 * (v2841 ? v2599 : 0.0f)));
                float v2859 = 1.0f - min(max(mad(v2534, (v2841 ? v2600 : 1.0f), v2854), 0.0001f), 1.0f);
#endif
                float v2860 = v2859 * v2859;
                float v2863 = mad(((v2860 * v2860) * v2859), -0.98f, 0.98f);
                float v2864 = ((v2836 == 0.0f) ? 0.0f : (v2836 * exp2(v2562))) * v2863;
                float v2865 = ((v2835 == 0.0f) ? 0.0f : (v2835 * exp2(v2563))) * v2863;
                float v2866 = ((v2834 == 0.0f) ? 0.0f : (v2834 * exp2(v2561))) * v2863;
#ifdef SCATTER_LAYER
                float v2867 = v2865 * v2536;
                float v2868 = v2866 * v2535;
                float v2871 = max(v2531, mad(max(max(v2864, v2865), v2866), -0.5f, 0.5f));
                v2875 = (v2864 * v2537);
#else
                float v2867 = v2864 * v2537;
                float v2868 = v2865 * v2536;
                float v2871 = v2866 * v2535;
                v2875 = max(v2531, mad(max(max(v2864, v2865), v2866), -0.5f, 0.5f));
#endif
                v2876 = v2871;
                v2877 = v2867;
                v2878 = v2868;
            } else {
#ifdef SCATTER_LAYER
                v2875 = v2537;
                v2876 = v2531;
                v2877 = v2536;
                v2878 = v2535;
            }
        } else {
            v2875 = v2537;
            v2876 = v2531;
            v2877 = v2536;
            v2878 = v2535;
        }
        float v2532 = 0.0f - v2457.x;
        float v2534 = 0.0f - v2457.z;
#else
                v2875 = v2531;
                v2876 = v2535;
                v2877 = v2537;
                v2878 = v2536;
            }
        } else {
            v2875 = v2531;
            v2876 = v2535;
            v2877 = v2537;
            v2878 = v2536;
        }
#endif
        float v2882 = mad(v2534, v168, mad(v2532, v170, (v2533 * v169)));
        uint v2886 = asuint(sqrt(abs(v2882)));
        float v2889 = saturate(mad(v2534, v874, mad(v2532, v870, (v2533 * v872))));
        float2 v2891 = asfloat(t1_130.Load2((0x118u + v2354)));
        uint v2895 = (0.0f > v2882) ? (v2886 ^ 0x80000000u) : v2886;
        float4 v2898 = t2_10.SampleLevel(smp0, float2(mad(asfloat(v2895), 0.5f, 0.5f), 1.0f), 0.0f);
        float v2928, v2929, v2930;
        if (v2891.y > v2889) {
            float v2903 = mad(v2457.y, v2889, v872);
            float v2904 = mad(v2457.x, v2889, v870);
            float v2905 = mad(v2457.z, v2889, v874);
            float v2911 = rsqrt(mad(v2905, v2905, mad(v2904, v2904, (v2903 * v2903))));
            float v2913 = mad((v2891.x * v2903), v2911, (-v2457.y));
            float v2916 = mad((v2891.x * v2904), v2911, (-v2457.x));
            float v2919 = mad((v2891.x * v2905), v2911, (-v2457.z));
            float v2923 = rsqrt(max(mad(v2919, v2919, mad(v2916, v2916, (v2913 * v2913))), 1.1754944e-38f));
            float v2925 = v2913 * v2923;
            float v2926 = v2919 * v2923;
            v2928 = (v2916 * v2923);
            v2929 = v2926;
            v2930 = v2925;
        } else {
            v2928 = v870;
            v2929 = v874;
            v2930 = v872;
        }
#ifdef SCATTER_LAYER
        float v31883 = 0.0f - v2457.x;
        float v31884 = 0.0f - v2457.z;
#else
        float v2934 = mad(0.0721f, v2876, mad(0.2125f, v2877, (0.7154f * v2878)));
        float v2938 = mad((v2934 - v2878), v960, v2878);
        float v2939 = mad((v2934 - v2876), v960, v2876);
        float v2940 = mad((v2934 - v2877), v960, v2877);
#endif
        float v2941 = v2930 - v845;
        float v2942 = v2928 - v847;
        float v2943 = v2929 - v851;
        float v2948 = rsqrt(max(mad(v2943, v2943, mad(v2942, v2942, (v2941 * v2941))), 1.1754944e-38f));
        float v2949 = v2948 * v2941;
        float v2950 = v2533 - v845;
        float v2951 = v2948 * v2942;
#ifdef SCATTER_LAYER
        float v31885 = v2948 * v2943;
        float v2952 = v31883 - v847;
        float v2954 = v31884 - v851;
        float v2959 = rsqrt(max(mad(v2954, v2954, mad(v2952, v2952, (v2950 * v2950))), 1.1754944e-38f));
        float v2968 = mad(v31883, (v2959 * v2952), (v2533 * (v2959 * v2950)));
        float v31886 = mad(v2929, v31885, mad(v2928, v2951, (v2930 * v2949)));
        float v2974 = saturate(mad(v31884, (v2959 * v2954), v2968));
        float v31887 = mad(v851, v2457.z, (mad(v847, v2457.x, ((-v845) * v2533))));
        float v31888 = mad(v168, v2929, mad(v170, v2928, (v169 * v2930)));
        float v31889 = mad(v168, v31885, mad(v170, v2951, (v169 * v2949)));
        bool v2980 = 0.0f < v2876;
        float v2982 = mad(v2876, (1.0f - v858), v858);
        float v2985 = v2980 ? max(0.001f, (v2982 * v2982)) : v866;
        float v2989 = mad((-v2985), v2985, 1.0f);
        float v31890 = v2980 ? sqrt(mad(v2323, v2989, (v2985 * v2985))) : v2344;
#else
        float v2952 = v2532 - v847;
        float v2953 = v2948 * v2943;
        float v2954 = v2534 - v851;
        float v2959 = rsqrt(max(mad(v2954, v2954, mad(v2952, v2952, (v2950 * v2950))), 1.1754944e-38f));
        float v2968 = mad(v2532, (v2959 * v2952), (v2533 * (v2959 * v2950)));
        float v2972 = saturate(mad(v168, v2953, mad(v170, v2951, (v169 * v2949))));
        float v2974 = saturate(mad(v2534, (v2959 * v2954), v2968));
        float v2977 = saturate(mad(v2929, v2953, mad(v2928, v2951, (v2930 * v2949))));
        float v2979 = saturate(mad(v168, v2929, mad(v170, v2928, (v169 * v2930))));
        bool v2980 = 0.0f < v2875;
        float v2982 = mad(v2875, (1.0f - v858), v858);
        float v2984 = max(0.001f, (v2982 * v2982));
        float v2985 = v2980 ? v2984 : v866;
        float v2986 = v2984 * v2984;
        float v2987 = v2980 ? v2986 : (v866 * v866);
        float v2989 = mad((-v2984), v2984, 1.0f);
#endif
        float v2994 = 1.0f - saturate(v2882);
        float v2995 = 1.0f - v2321;
        float v2998 = v2994 * v2994;
        float v2999 = v2995 * v2995;
#ifdef SCATTER_LAYER
        float v3007 = mad(v2974, v2974, (v2974 * v2974));
        float v3001 = v2998 * v2998;
        float v3003 = v3001 * v2994;
        float v3004 = (v2999 * v2999) * v2995;
        float v31891 = (0.0f == v31865) ? mad(v2985, 0.5f, -1.0f) : -0.5f;
        float v3011 = mad((v3003 * v3004), mad(v3007, v2985, -1.0f), mad(v3001, v2994, v3004));
        float v31892 = mad(v31891, v3003, 1.0f) * mad(v31891, v3004, 1.0f);
        float v31893 = mad(-0.10750864f, v2985, 0.31830987f) * mad(v3011, (v3007 * v2985), v31892);
        float v31894, v31895;
        if (0.0f < v31865) {
            float v31896 = v31893 * v31880;
            float v31897 = 1.0f / exp2((1.5f * log2(mad((1.8f * v31879), v31887, mad(v31881, v31881, 1.0f)))));
            float v31898 = mad(mad((-v31881), v31881, 1.0f), v31897, 2.0f);
            v31894 = ((((0.31830987f * v31865) * mad(-0.8283803f, v31879, 1.0f)) * v31892) * v31898);
            v31895 = v31896;
        } else {
            v31894 = 0.0f;
            v31895 = v31893;
        }
        float v31899 = v2985 * v2985;
        float v31900 = mad(0.0721f, v2878, mad(0.2125f, v2875, (0.7154f * v2877)));
        float v2977 = saturate(v31886);
        float v2979 = saturate(v31888);
        float v31901 = saturate(v31889);
        float v3016 = 1.0f - v2977;
        float v31902 = v31899 * (0.001f + v2977);
        float v31903 = v31894 * v2898.y;
        float v3020 = v2985 * v31901;
        float v31904 = 1.0f / mad((0.25f * v2891.x), mad(3.0f, v2985, v2891.x), v31902);
        float v31905 = v2985 * (1.0f / mad(v3020, v3020, mad((-v31901), v31901, 1.0f)));
        float v31906 = (v31905 * v31905) * (0.31830987f * v2979);
        float v31907 = (1.0f / mad(sqrt(mad((v2979 * v2979), v2989, v31899)), v2321, (v31890 * v2979))) * 0.5f;
        float v3025 = v3016 * v3016;
        float v31908 = (v31906 * v31907) * ((v31902 == 0.0f) ? 0.0f : (v31902 * v31904));
        float v3028 = (v3025 * v3025) * v3016;
        float v3030 = mad(v3028, (v2343 - v916), v916);
        float v3058 = mad(mad(v2985, 0.73343f, -2.61748f), v2985, 2.77203f);
        float v3059 = mad(mad(v2979, 4.51786f, -13.70343f), v2979, 15.88844f);
        float v3068 = (-1.4594f * v2979) * mad(mad(v3059, v2979, -9.11368f), v2979, 3.09507f);
        float v31909 = mad(v3028, (v2343 - v917), v917);
        float v3072 = -1.0f + (1.0f / mad((v3068 * v2985), mad(v3058, v2985, -0.20276f), 1.0f));
        float v3082 = mad((v31900 - v2875), v960, v2875) * ((v3030 * v31908) * mad(v3072, v916, 1.0f));
        float v3087 = mad((v31900 - v2877), v960, v2877) * ((v31909 * v31908) * mad(v3072, v917, 1.0f));
        float v31910 = mad(v3028, (v2343 - v918), v918);
        float v3088 = (mad(((1.0f - v31909) * v31895), v2898.x, v31903)) * v2877;
        float v3090 = mad((v31900 - v2878), v960, v2878) * ((v31910 * v31908) * mad(v3072, v918, 1.0f));
        float v3089 = (mad(((1.0f - v31910) * v31895), v2898.x, v31903)) * v2878;
        v3092 = ((mad(((1.0f - v3030) * v31895), v2898.x, v31903)) * v2875);
#else
        float v3001 = v2998 * v2998;
        float v3003 = v3001 * v2994;
        float v3004 = (v2999 * v2999) * v2995;
        float v3007 = mad(v2974, v2974, (v2974 * v2974));
        float v3011 = mad((v3003 * v3004), mad(v3007, v2985, -1.0f), mad(v3001, v2994, v3004));
        float v3012 = mad(v2985, 0.5f, -1.0f);
        float v3016 = 1.0f - v2977;
        float v3018 = mad(mad(v3012, v3003, 1.0f), mad(v3012, v3004, 1.0f), (v3011 * (v3007 * v2985)));
        float v3020 = v3016 * v3016;
        float v3024 = 0.31830987f * (mad(-0.33774835f, v2985, 1.0f) * v3018);
        float v3025 = v2985 * v2972;
        float v3028 = (v3020 * v3020) * v3016;
        float v3030 = mad(v3028, (v2343 - v916), v916);
        float v3032 = (v2980 ? sqrt(mad(v2323, v2989, v2986)) : v2344) * v2979;
        float v3034 = mad((v2979 * v2979), (v2980 ? v2989 : v2325), v2987);
        float v3036 = v2987 * (0.001f + v2977);
        float v3038 = v2985 * (1.0f / mad(v3025, v3025, mad((-v2972), v2972, 1.0f)));
        float v3040 = mad(v3028, (v2343 - v917), v917);
        float v3046 = mad(v3028, (v2343 - v918), v918);
        float v3049 = 1.0f / mad((0.25f * v2891.x), mad(3.0f, v2985, v2891.x), v3036);
        float v3052 = (v3036 == 0.0f) ? 0.0f : (v3036 * v3049);
        float v3054 = (v3038 * v3038) * (0.31830987f * v2979);
        float v3058 = mad(mad(v2985, 0.73343f, -2.61748f), v2985, 2.77203f);
        float v3059 = mad(mad(v2979, 4.51786f, -13.70343f), v2979, 15.88844f);
        float v3060 = (v3054 * ((1.0f / mad(sqrt(v3034), v2321, v3032)) * 0.5f)) * v3052;
        float v3068 = (-1.4594f * v2979) * mad(mad(v3059, v2979, -9.11368f), v2979, 3.09507f);
        float v3072 = -1.0f + (1.0f / mad((v3068 * v2985), mad(v3058, v2985, -0.20276f), 1.0f));
        float v3082 = v2938 * ((v3040 * v3060) * mad(v3072, v917, 1.0f));
        float v3087 = v2940 * ((v3046 * v3060) * mad(v3072, v918, 1.0f));
        float v3088 = (v2898.x * v2877) * ((1.0f - v3046) * v3024);
        float v3089 = (v2898.x * v2878) * ((1.0f - v3040) * v3024);
        float v3090 = (v2898.x * v2876) * ((1.0f - v3030) * v3024);
        v3092 = (v2939 * ((v3030 * v3060) * mad(v3072, v916, 1.0f)));
#endif
        v3093 = v3082;
        v3094 = v3087;
        v3095 = v3090;
        v3096 = v3088;
        v3097 = v3089;
    } else {
        v3092 = 0.0f;
        v3093 = 0.0f;
        v3094 = 0.0f;
        v3095 = 0.0f;
        v3096 = 0.0f;
        v3097 = 0.0f;
    }
    float v3098 = asfloat(v2319);
    float v3155, v3156, v3157;
    if (0.0f < v3098) {
        uint v3108 = (viewShifts >> 4u) & 12u;
        float3 v3110 = asfloat(t1_131.Load3((0x12cu + v3108)));
#ifdef SCATTER_LAYER
        float4 v3119 = t2_24.SampleLevel(smp0, exp2((0.25f * log2((0.000125f * v1267)))), 0.0f);
        float v3117 = asfloat(t2_8.Load((84u + ((viewShifts >> 12u) & 12u))));
#else
        float v3117 = asfloat(t2_8.Load((84u + ((viewShifts >> 12u) & 12u))));
        float4 v3119 = t2_24.SampleLevel(smp0, exp2((0.25f * log2((0.000125f * v1267)))), 0.0f);
#endif
        float3 v3124 = asfloat(t1_131.Load3((0x110u + v3108)));
        float v3134 = v3124.z - (v3124.z + v3124.z);
        float v3136 = mad((-v3124.x), v170, ((-v3124.y) * v169));
        float v3141 = 1.0f - abs(v3134);
        float v3143 = v3141 * v3141;
        float v3146 = mad((0.98f * v3141), (v3143 * v3143), 0.02f);
        float v3147 = v3146 * ((0.31830987f * v3098) * saturate(mad((-v3134), v168, v3136)));
#ifdef SCATTER_LAYER
        float v3152 = mad(((v3117 * v3110.y) * v3119.y), v3147, v3096);
        float v31911 = mad(((v3117 * v3110.z) * v3119.z), v3147, v3097);
        v3155 = mad(((v3117 * v3110.x) * v3119.x), v3147, v3092);
        v3156 = v3152;
        v3157 = v31911;
    } else {
        v3155 = v3092;
#else
        float v3151 = mad(((v3117 * v3110.x) * v3119.x), v3147, v3096);
        float v3152 = mad(((v3117 * v3110.y) * v3119.y), v3147, v3097);
        v3155 = mad(((v3117 * v3110.z) * v3119.z), v3147, v3095);
        v3156 = v3151;
        v3157 = v3152;
    } else {
        v3155 = v3095;
#endif
        v3156 = v3096;
        v3157 = v3097;
    }
    uint v3162 = uint((0.125f * v135));
    uint v3163 = uint((0.125f * v140));
    uint4 v3164 = t2_19.Load(int4(v3162, v3163, 0u, 0u));
#ifdef SCATTER_LAYER
    float v5896, v5897, v5898, v31912, v5899, v5901, v5900, v5902, v5904;
#else
    float v5896, v5897, v5898, v5899, v5900, v5901, v5902, v5903, v5904;
#endif
    if (0xffffffffu != v3164.x) {
        uint v3171 = WaveActiveMin((0xffffu & v3164.x));
        uint v3172 = WaveActiveMax((v3164.x >> 16u));
        if (v3171 > v3172) {
#ifdef SCATTER_LAYER
            v5896 = v3155;
            v5897 = v3093;
            v5898 = v3094;
            v31912 = v3095;
            v5899 = 0.0f;
            v5901 = v3156;
            v5900 = v3157;
            v5902 = 0.0f;
            v5904 = 0.0f;
        } else {
            uint v3176 = 0u;
            float v31913 = v3155;
            float v3177 = v3093;
            float v3178 = v3094;
            float v3179 = v3095;
            float v3180 = 0.0f;
            float v3181 = v3156;
            float v3182 = v3157;
            float v3183 = 0.0f;
#else
            v5896 = v3092;
            v5897 = v3093;
            v5898 = v3094;
            v5899 = 0.0f;
            v5900 = v3155;
            v5901 = v3156;
            v5902 = 0.0f;
            v5903 = v3157;
            v5904 = 0.0f;
        } else {
            uint v3176 = 0u;
            float v3177 = v3092;
            float v3178 = v3093;
            float v3179 = v3094;
            float v3180 = 0.0f;
            float v3181 = v3155;
            float v3182 = v3156;
            float v3183 = 0.0f;
            float v3184 = v3157;
#endif
            float v3185 = 0.0f;
            uint v3186 = v3171;
            float v5879, v5880, v5881, v5882, v5883, v5884, v5885, v5886, v5887;
            [loop] while (true) {
                uint v3187 = v3186 + 1u;
                uint4 v3188 = t2_19.Load(int4(v3162, v3163, v3187, 0u));
                uint v3190 = WaveActiveBitOr(v3188.x);
                if (v3190 == 0u) {
#ifdef SCATTER_LAYER
                    v5879 = v31913;
                    v5880 = v3177;
                    v5881 = v3178;
                    v5882 = v3179;
                    v5883 = v3180;
                    v5884 = v3181;
                    v5885 = v3182;
                    v5886 = v3183;
                    v5887 = v3185;
                } else {
                    uint v3194 = 0u;
                    float v3195 = v31913;
                    float v3196 = v3177;
                    float v3197 = v3178;
                    float v3198 = v3179;
                    float v3199 = v3180;
                    float v3200 = v3181;
                    float v3201 = v3182;
                    float v3202 = v3183;
#else
                    v5879 = v3177;
                    v5880 = v3178;
                    v5881 = v3179;
                    v5882 = v3180;
                    v5883 = v3181;
                    v5884 = v3182;
                    v5885 = v3183;
                    v5886 = v3184;
                    v5887 = v3185;
                } else {
                    uint v3194 = 0u;
                    float v3195 = v3177;
                    float v3196 = v3178;
                    float v3197 = v3179;
                    float v3198 = v3180;
                    float v3199 = v3181;
                    float v3200 = v3182;
                    float v3201 = v3183;
                    float v3202 = v3184;
#endif
                    float v3203 = v3185;
                    uint v3204 = v3190;
                    float v5862, v5863, v5864, v5865, v5866, v5867, v5868, v5869, v5870;
                    [loop] while (true) {
                        uint v3205 = firstbitlow(v3204);
                        uint v3207 = 1u << (v3205 & 31u);
                        if (0u != (v3207 & v3188.x)) {
                            uint v3213 = v3205 + (v3186 << 5u);
                            uint v3214 = v3213 << 9u;
                            uint v3216 = viewShifts >> 28u;
                            uint v3217 = v3216 & 12u;
                            uint4 v3221 = lights.Load4((min((v3214 | 64u), (0x7fffffc0u - v3217)) + v3217));
                            float v3228 = 0.003921569f * float((v3221.w >> 24u));
                            float v3245, v3246, v3247, v3248;
                            if (0.0f >= v3228) {
                                v3245 = v866;
                                v3246 = v2344;
                                v3247 = v885;
                                v3248 = v858;
                            } else {
                                float v3232 = mad(v3228, (1.0f - v858), v858);
                                float v3234 = max(0.001f, (v3232 * v3232));
                                float v3240 = sqrt(mad(v2323, mad((-v3234), v3234, 1.0f), (v3234 * v3234)));
                                float v3242 = saturate((1.0869565f * (-0.08f + v3232)));
                                v3245 = v3234;
                                v3246 = v3240;
                                v3247 = v3242;
                                v3248 = v3232;
                            }
                            uint v3250 = v3216 & 12u;
                            // Address saturation collapses every later scalar to the first dword.
                            uint lightBase = v3214 + v3250;
                            uint4 positionRow = lights.Load4(min(lightBase, 0x7fffffc0u));
                            float3 lightPosition = asfloat(positionRow.xyz);
                            uint4 lightParams = lights.Load4(min(lightBase + 16u, 0x7fffffc0u));
                            uint3 v3260 = lightParams.xyz;
                            uint lightFlags = lightBase < 0x7fffffc0u ? lightParams.z : lightParams.x;
                            uint4 v3265 = lights.Load4(min(((v3214 + 32u) + v3250), 0x7fffffc0u));
                            float v3270 = f16tof32(v3260.y);
                            float v3272 = f16tof32((v3260.y >> 16u));
                            float v3273 = f16tof32(v3260.z);
                            float v3274 = lightPosition.y - v557;
                            float v3281 = f16tof32(v3265.x);
                            float v3282 = f16tof32((v3265.x >> 16u));
                            float v3283 = f16tof32(v3265.y);
                            float v3285 = rsqrt(max(mad(v3273, v3273, mad(v3272, v3272, (v3270 * v3270))), 1.1754944e-38f));
                            bool v3287 = (0x20000u & v3260.z) == 0u;
                            float v3289 = lightPosition.x - v556;
                            float v3290 = v3270 * v3285;
                            float v3291 = v3272 * v3285;
                            float v3292 = v3273 * v3285;
                            float v3295 = lightPosition.z - v262;
                            float v3296 = mad(v3289, v3289, (v3274 * v3274));
#ifdef SCATTER_LAYER
                            bool v3297 = 1u == (3u & v31847.y);
#else
                            bool v3297 = 1u == (3u & v58);
#endif
                            float v3299 = rsqrt(max(mad(v3283, v3283, mad(v3282, v3282, (v3281 * v3281))), 1.1754944e-38f));
                            float v3300 = v3283 * v3299;
                            float v3301 = v3282 * v3299;
                            float v3302 = v3281 * v3299;
                            float v3309 = (v3300 * v3291) - (v3301 * v3292);
                            float v3310 = (v3302 * v3292) - (v3300 * v3290);
                            float v3311 = (v3301 * v3290) - (v3302 * v3291);
#ifdef SCATTER_LAYER
                            float v3432;
                            if (v3287 || v3297) {
                                bool v3321 = 1u == ((lightFlags >> 26u) & 1u);
                                if (v3321 && (v3287 ? v3297 : true)) {
                                    v3432 = 0.0f;
                                } else {
                                    float v31914;
                                    if (v3321 ? (v3287 && (v3297 ? false : v99)) : v99) {
                                        v31914 = 1.0f;
                                    } else {
                                        bool v3340 = v3321 ? (v3287 && (!v3297)) : true;
                                        bool v31915 = (1u == ((lightFlags >> 23u) & 1u)) && v3340;
                                        v31914 = (v31915 ? (1.0f - v234) : (((1u == ((lightFlags >> 22u) & 1u)) && v3340) ? v234 : 1.0f));
                                    }
                                    bool v3362 = v3321 ? (v3287 && (!v3297)) : true;
                                    float v31916 = ((1u == ((lightFlags >> 20u) & 1u)) && v3362) ? (v31914 * v1287) : v31914;
                                    float v3371 = ((1u == ((lightFlags >> 21u) & 1u)) && v3362) ? (v31916 * (1.0f - v1287)) : v31916;
                                    if (((0x1000000u & lightFlags) == 0u) && v3362) {
                                        v3432 = v3371;
#else
                            uint v3431;
                            if (v3287 || v3297) {
                                bool v3321 = 1u == ((lightFlags >> 26u) & 1u);
                                if (v3321 && (v3287 ? v3297 : true)) {
                                    v3431 = 0u;
                                } else {
                                    uint v3348;
                                    if (v3321 ? (v3287 && (v3297 ? false : v99)) : v99) {
                                        v3348 = 0x3f800000u;
                                    } else {
                                        bool v3340 = v3321 ? (v3287 && (!v3297)) : true;
                                        uint v3342 = ((1u == ((lightFlags >> 22u) & 1u)) && v3340) ? v234 : 0x3f800000u;
                                        v3348 = (((1u == ((lightFlags >> 23u) & 1u)) && v3340) ? asuint((1.0f - asfloat(v234))) : v3342);
                                    }
                                    bool v3362 = v3321 ? (v3287 && (!v3297)) : true;
                                    uint v3364 = ((1u == ((lightFlags >> 20u) & 1u)) && v3362) ? asuint((asfloat(v3348) * v1287)) : v3348;
                                    uint v3371 = ((1u == ((lightFlags >> 21u) & 1u)) && v3362) ? asuint((asfloat(v3364) * (1.0f - v1287))) : v3364;
                                    if (((0x1000000u & lightFlags) == 0u) && v3362) {
                                        v3431 = v3371;
#endif
                                    } else {
                                        uint v3377 = lights.Load(min(((v3214 + 60u) + v3250), 0x7fffffc0u));
                                        float v3416;
                                        if (v3377 < 0x1000000u) {
                                            v3416 = 1.0f;
                                        } else {
                                            uint v3382 = 0u;
                                            uint v3383 = 0u;
                                            float v3384 = 1.0f;
                                            float v3409;
                                            [loop] while (true) {
                                                uint v3386 = v3383 + 1u;
                                                uint v3389 = v3214 + (((v3383 << 5u) | 16u) + 144u);
                                                float4 v3393 = asfloat(lights.Load4((min(v3389, (0x7fffffc0u - v3250)) + v3250)));
                                                float v3407 = saturate((mad((-v3295), v3393.z, (mad((-v3289), v3393.x, ((-v3274) * v3393.y)))) + v3393.w));
                                                v3409 = (v3407 * v3407) * v3384;
                                                uint v3410 = v3382 + 1u;
                                                if ((v3386 >= (v3377 >> 24u)) || (v3410 >= 128u)) {
                                                    break;
                                                } else {
                                                    v3382 = v3410;
                                                    v3383 = v3386;
                                                    v3384 = v3409;
                                                }
                                                continue;
                                            }
                                            v3416 = v3409;
                                        }
#ifdef SCATTER_LAYER
                                        v3432 = ((((1u == ((lightFlags >> 27u) & 1u)) && v3362) ? (1.0f - v3416) : v3416) * v3371);
                                    }
                                }
                            } else {
                                v3432 = 0.0f;
                            }
                            float v5733, v5734, v5735, v5736, v5737, v5738, v5739, v5740, v5741, v5742;
                            float v31917, v5744, v5743, v5746, v5747, v5748, v31918, v31919;
#else
                                        float v3426 = (((1u == ((lightFlags >> 27u) & 1u)) && v3362) ? (1.0f - v3416) : v3416) * asfloat(v3371);
                                        v3431 = asuint(v3426);
                                    }
                                }
                            } else {
                                v3431 = 0u;
                            }
                            float v3432 = asfloat(v3431);
                            float v5733, v5734, v5735, v5736, v5737, v5738, v5739, v5740, v5741, v5742;
                            float v5743, v5744, v5745, v5746, v5747, v5748;
#endif
                            if ((0.0f < v3432) || (0.0f > v3432)) {
                                float4 v3441 = asfloat(lights.Load4(min(((v3214 + 80u) + v3250), 0x7fffffc0u)));
                                uint v3444 = asuint(v3441.y);
                                uint v3447 = v3444 & 0x1ffu;
                                float v3637;
                                if (v3447 == 0x1ffu) {
                                    v3637 = 1.0f;
                                } else {
                                    v3637 = readShadow(v3447, uint2(int(v135), int(v140)), viewShifts, v975, v972);
                                }
                                float2 v3643 = asfloat(lights.Load2(min(((v3214 + 96u) + v3250), 0x7fffffc0u)));
                                float v3650 = mad((0.003921569f * (-1.0f + v3637)), float((asuint(v3643.x) >> 24u)), 1.0f) * v3432;
                                if (abs(v3650) > 0.0f) {
                                    float v3655 = f16tof32(v3265.w);
                                    uint v3656 = v3260.z >> 30u;
                                    float4 v3661 = asfloat(lights.Load4(min(((v3214 + 48u) + v3250), 0x7fffffc0u)));
                                    uint3 v3673 = lights.Load3(min(((v3214 + 112u) + v3250), 0x7fffffc0u));
                                    float v3693;
                                    if (1u != v3656) {
                                        v3693 = v3247;
                                    } else {
                                        uint v3681 = scene.Load((0x7fcu + ((viewShifts & 3u) << 2u)));
                                        float v3686 = mad(v3655, f16tof32((v3681 >> 16u)), f16tof32(v3681));
                                        float v3687 = sqrt(v3247);
                                        v3693 = mad(saturate(v3686), (v3247 - v3687), v3687);
                                    }
                                    float v3694 = mad(v3295, v3295, v3296);
                                    uint v3696 = asuint(v3441.x);
                                    uint v3698 = asuint(v3661.x);
                                    float v3699 = rsqrt(max(v3694, 1.1754944e-38f));
                                    uint v3701 = v3698 & 0xffffffu;
                                    uint v3702 = v3221.w & 0xffffffu;
                                    float v3706 = v3699 * v3289;
                                    float v3707 = v3699 * v3274;
                                    float v3708 = v3699 * v3295;
                                    float v3709 = f16tof32(v3696);
                                    float v3710 = mad(v3292, v3295, mad(v3290, v3289, (v3291 * v3274)));
#ifdef SCATTER_LAYER
                                    uint v31920 = asuint(v3661.w);
#endif
                                    bool v3712 = v3701 != 0u;
                                    bool v3713 = v3702 != 0u;
                                    float v3714 = f16tof32((v3673.y >> 16u));
                                    float v3715 = f16tof32(v3673.z);
                                    float v3716 = f16tof32(v3673.y);
                                    float v3717 = f16tof32((v3673.z >> 16u));
                                    float v3719 = float(((lightParams.x >> 18u) & 15u));
                                    uint v3724 = (lightBase < 0x7fffffc0u ? positionRow.w : positionRow.x);
                                    float v3726 = v3719 * v3693;
#ifdef SCATTER_LAYER
                                    float v3727 = f16tof32(v31920);
                                    float v3729 = mad(v168, v3708, mad(v170, v3706, (v169 * v3707)));
                                    float v3730 = f16tof32(v3724);
                                    float v5200, v5201, v5202, v5203, v5204, v5205, v5206, v31921, v5208, v31922;
                                    float v5210, v5207, v31923, v5209, v31924, v5211, v5212, v5213, v5214, v5215;
                                    float v5216, v5217, v5218, v5219;
#else
                                    float v3727 = f16tof32(asuint(v3661.w));
                                    float v3729 = mad(v168, v3708, mad(v170, v3706, (v169 * v3707)));
                                    float v3730 = f16tof32(v3724);
                                    float v5200, v5201, v5202, v5203, v5204, v5205, v5206, v5207, v5208, v5209;
                                    float v5210, v5211, v5212, v5213, v5214, v5215, v5216, v5217, v5218, v5219;
#endif
                                    if (1u == v3656) {
                                        float v4935 = v3655 * v3655;
                                        uint v4936 = asuint(v3441.w);
                                        float3 v4941 = lightPosition;
#ifdef SCATTER_LAYER
                                        float v4957 = 0.003921569f * float((v3221.x >> 24u));
                                        uint v4954 = asuint(sqrt(abs(v3729)));
                                        float v4961 = -v3710;
                                        float v5040 = v4961 - v4957;
#else
                                        uint v4954 = asuint(sqrt(abs(v3729)));
                                        float v4957 = 0.003921569f * float((v3221.x >> 24u));
                                        uint v4959 = (0.0f > v3729) ? (v4954 ^ 0x80000000u) : v4954;
                                        float v4961 = -v3710;
#endif
                                        float v4963 = mad(v3291, v3710, (-v3274));
                                        float v4965 = mad(v3290, v3710, (-v3289));
                                        float v4968 = mad(v3292, v3710, (-v3295));
                                        float v4971 = mad(v3291, v4957, v4941.y);
                                        float v4972 = v4971 - v557;
                                        float v4973 = mad(v3290, v4957, v4941.x);
                                        float v4974 = mad(v3292, v4957, v4941.z);
                                        float v4975 = v4973 - v556;
                                        float v4977 = v4974 - v262;
#ifdef SCATTER_LAYER
                                        uint v4959 = (0.0f > v3729) ? (v4954 ^ 0x80000000u) : v4954;
                                        float v31925 = v557 - v4971;
                                        float v31926 = v556 - v4973;
                                        float v4983 = mad(v4977, v4977, mad(v4975, v4975, (v4972 * v4972)));
                                        float v4986 = v3291 * v3707;
                                        float v31927 = v262 - v4974;
                                        float v31928 = mad((-v3292), v3708, mad(v3290, (-v3706), (-v4986)));
                                        float v31929 = sqrt(mad(v4968, v4968, mad(v4965, v4965, (v4963 * v4963))));
                                        float v5011 = (v4935 == 0.0f) ? 0.0f : (v4935 * (1.0f / (v4935 + v4983)));
                                        float v5019 = sqrt(saturate(mad(rsqrt(v5011), 0.01010101f, -0.01010101f)));
                                        float4 v5020 = t2_10.SampleLevel(smp0, float2(mad(asfloat(v4959), 0.5f, 0.5f), v5019), 0.0f);
                                        uint v31930 = (viewShifts >> 26u) & 12u;
                                        float v31931 = asfloat(t2_1.Load((min((v3213 << 3u), (0x7fffffc0u - v31930)) + v31930)));
                                        float v31932 = -(0.001f + saturate(mad(mad(v3292, v851, mad(v3290, v847, (v3291 * v845))), 1.1f, 0.2f)));
                                        float v31933 = mad(v3291, v31932, v845);
                                        float v31934 = mad(v3290, v31932, v847);
                                        float v31935 = mad(v3292, v31932, v851);
                                        float v31936 = v3730 * v3694;
                                        float v31937 = f16tof32((v3221.y >> 16u));
                                        float v31938 = saturate((max(0.0f, (v4961 - f16tof32((v4936 >> 16u)))) * f16tof32(v4936)));
                                        float v31939 = saturate(mad(saturate(v31928), f16tof32(lightParams.w), f16tof32((lightParams.w >> 16u))));
                                        float v31940 = (f16tof32(v3221.y) - v31937) * (v31938 * v31938);
                                        float v31941 = 1.0f / mad(v3292, v31935, mad(v3290, v31934, (v3291 * v31933)));
                                        float v31942 = -v31939;
                                        float v31943 = v31939 * v31939;
                                        float v31944 = saturate((mad(v31940, mad(v31938, -2.0f, 3.0f), v31937) * v31929));
                                        float v31945 = (v5040 == 0.0f) ? 0.0f : (v5040 * v31941);
                                        float v31946 = mad(v31933, v31945, v31925);
                                        float v31947 = mad(v31934, v31945, v31926);
                                        float v31948 = mad(v31935, v31945, v31927);
                                        float v31949 = saturate(mad((-v31936), v31936, 1.0f));
                                        float v31950 = mad((v31943 * v31943), mad(v31942, v31939, mad(v31942, v31939, 3.0f)), mad(v31939, v31942, v31939));
                                        float v31951 = (v31949 * v31949) * (((v4961 <= v31931) ? 1.0f : 0.0f) * v3650);
                                        float v31952 = v31951 * saturate(mad(v3727, v3694, v3661.z));
                                        float v31953 = rsqrt(mad(v31948, v31948, mad(v31947, v31947, (v31946 * v31946))));
                                        bool v31954 = v3655 == 0.0f;
                                        float v31955 = saturate((v31954 ? 0.0f : (v3655 * v31953)));
                                        float v5095 = ((v31952 * v31939) * v31950) * mad((-(v31944 * v31944)), mad(v31944, -2.0f, 3.0f), 1.0f);
                                        float v31956 = mad(v31946, v31955, v4972);
                                        float v31957 = mad(v31947, v31955, v4975);
                                        float v31958 = mad(v31948, v31955, v4977);
                                        float v5098 = (v3441.z * v5011) * v5095;
                                        float v31959 = mad(v31958, v31958, mad(v31957, v31957, (v31956 * v31956)));
                                        bool v31960 = 0.0001f < v31959;
                                        float v31961 = rsqrt(max(v31959, 1.1754944e-38f));
                                        float v31962 = v31960 ? (v31961 * v31957) : v3706;
                                        float v31963 = v31960 ? (v31961 * v31956) : v3707;
                                        float v31964 = v31960 ? (v31961 * v31958) : v3708;
                                        float v4989 = mad(v3292, v4977, mad(v3290, v4975, (v3291 * v4972)));
#else
                                        float v4983 = mad(v4977, v4977, mad(v4975, v4975, (v4972 * v4972)));
                                        float v4986 = v3291 * v3707;
                                        float v4989 = mad(v3292, v4977, mad(v3290, v4975, (v3291 * v4972)));
                                        uint v4998 = (viewShifts >> 26u) & 12u;
                                        float v5002 = asfloat(t2_1.Load((min((v3213 << 3u), (0x7fffffc0u - v4998)) + v4998)));
                                        float v5006 = saturate(mad((-v3292), v3708, mad(v3290, (-v3706), (-v4986))));
                                        float v5007 = f16tof32((v3221.y >> 16u));
                                        float v5011 = (v4935 == 0.0f) ? 0.0f : (v4935 * (1.0f / (v4935 + v4983)));
                                        float v5019 = sqrt(saturate(mad(rsqrt(v5011), 0.01010101f, -0.01010101f)));
                                        float4 v5020 = t2_10.SampleLevel(smp0, float2(mad(asfloat(v4959), 0.5f, 0.5f), v5019), 0.0f);
#endif
                                        float v5027 = -(0.001f + saturate(mad(v874, v3292, mad(v3290, v870, (v3291 * v872)))));
                                        float v5028 = mad(v3291, v5027, v872);
                                        float v5029 = mad(v3290, v5027, v870);
                                        float v5030 = mad(v3292, v5027, v874);
                                        float v5034 = 1.0f / mad(v3292, v5030, mad(v3290, v5029, (v3291 * v5028)));
                                        float v5037 = (v4989 == 0.0f) ? 0.0f : (v4989 * v5034);
#ifdef SCATTER_LAYER
                                        float v5080 = mad(v5028, v5037, v31925);
                                        float v5081 = mad(v5030, v5037, v31927);
                                        float v5082 = mad(v5029, v5037, v31926);
                                        float v31965 = rsqrt(mad(v5081, v5081, mad(v5082, v5082, (v5080 * v5080))));
                                        float v31966 = saturate((v31954 ? 0.0f : (v3655 * v31965)));
                                        float v31967 = mad(v31966, v5080, v4972);
                                        float v31968 = mad(v31966, v5082, v4975);
                                        float v31969 = mad(v31966, v5081, v4977);
                                        float v5097 = rsqrt((1e-06f + mad(v31969, v31969, mad(v31968, v31968, (v31967 * v31967)))));
                                        float v5102 = (v31968 == 0.0f) ? 0.0f : (v31968 * v5097);
                                        float v5105 = (v31969 == 0.0f) ? 0.0f : (v31969 * v5097);
                                        float v5108 = (v31967 == 0.0f) ? 0.0f : (v31967 * v5097);
#else
                                        float v5040 = v4961 - v4957;
                                        float v5041 = mad(v5028, v5037, (v557 - v4971));
                                        float v5042 = mad(v5029, v5037, (v556 - v4973));
                                        float v5043 = mad(v5030, v5037, (v262 - v4974));
                                        float v5045 = v3730 * v3694;
                                        float v5048 = saturate((max(0.0f, (v4961 - f16tof32((v4936 >> 16u)))) * f16tof32(v4936)));
                                        float v5051 = saturate(mad((-v5045), v5045, 1.0f));
                                        float v5056 = saturate(mad(v5006, f16tof32(lightParams.w), f16tof32((lightParams.w >> 16u))));
                                        float v5063 = rsqrt(mad(v5043, v5043, mad(v5042, v5042, (v5041 * v5041))));
                                        float v5064 = -v5056;
                                        float v5068 = (v5051 * v5051) * (((v4961 <= v5002) ? 1.0f : 0.0f) * v3650);
                                        float v5069 = mad(((f16tof32(v3221.y) - v5007) * (v5048 * v5048)), mad(v5048, -2.0f, 3.0f), v5007);
                                        float v5070 = v5056 * v5056;
                                        float v5073 = saturate((v5069 * sqrt(mad(v4968, v4968, mad(v4965, v4965, (v4963 * v4963))))));
                                        float v5077 = saturate(((v3655 == 0.0f) ? 0.0f : (v3655 * v5063)));
                                        float v5080 = mad(v5077, v5041, v4972);
                                        float v5081 = mad(v5077, v5042, v4975);
                                        float v5082 = mad(v5077, v5043, v4977);
                                        float v5086 = mad((v5070 * v5070), mad(v5064, v5056, mad(v5064, v5056, 3.0f)), mad(v5056, v5064, v5056));
                                        float v5093 = mad((-(v5073 * v5073)), mad(v5073, -2.0f, 3.0f), 1.0f);
                                        float v5095 = (((v5068 * saturate(mad(v3727, v3694, v3661.z))) * v5056) * v5086) * v5093;
                                        float v5097 = rsqrt((1e-06f + mad(v5082, v5082, mad(v5081, v5081, (v5080 * v5080)))));
                                        float v5098 = (v3441.z * v5011) * v5095;
                                        float v5102 = (v5082 == 0.0f) ? 0.0f : (v5082 * v5097);
                                        float v5105 = (v5080 == 0.0f) ? 0.0f : (v5080 * v5097);
                                        float v5108 = (v5081 == 0.0f) ? 0.0f : (v5081 * v5097);
#endif
                                        float v5109 = (v5097 * v5097) * v5095;
                                        float v5148, v5149, v5150;
                                        if (v3712) {
                                            float v5123 = f16tof32(v3265.z);
#ifdef SCATTER_LAYER
                                            float v5125 = v5123 * mad(v3311, v3708, mad(v3309, v3706, (v3310 * v3707)));
                                            float v5124 = 1.0f / (f16tof32((v3265.z >> 16u)) * mad(v3292, v3708, mad(v3290, v3706, v4986)));
#else
                                            float v5124 = 1.0f / (f16tof32((v3265.z >> 16u)) * mad(v3292, v3708, mad(v3290, v3706, v4986)));
                                            float v5125 = v5123 * mad(v3311, v3708, mad(v3309, v3706, (v3310 * v3707)));
#endif
                                            float v5126 = v5123 * mad(v3300, v3708, mad(v3302, v3706, (v3301 * v3707)));
                                            float v5136 = (v5126 == 0.0f) ? 0.0f : (v5126 * v5124);
                                            float v5137 = mad((0.5f * f16tof32(v3673.x)), ((v5125 == 0.0f) ? 0.0f : (v5125 * v5124)), 0.5f);
                                            float v5138 = mad(-0.5f, f16tof32((v3673.x >> 16u)), -0.0f);
                                            Texture2D<float4> v5142 = ResourceDescriptorHeap[min(v3701, 606782u)];
                                            float4 v5143 = v5142.SampleLevel(smp3, float2(v5137, mad(v5138, v5136, 0.5f)), 0.0f);
                                            v5148 = v5143.x;
                                            v5149 = v5143.y;
                                            v5150 = v5143.z;
                                        } else {
                                            v5148 = 1.0f;
                                            v5149 = 1.0f;
                                            v5150 = 1.0f;
                                        }
                                        float v5152 = rsqrt(max(v4983, 1.1754944e-38f));
#ifdef SCATTER_LAYER
                                        float v5153 = v4977 * v5152;
                                        float v5154 = v4972 * v5152;
                                        float v5155 = v4975 * v5152;
                                        float v31970 = v5098 * v5020.y;
#else
                                        float v5153 = v4972 * v5152;
                                        float v5154 = v4977 * v5152;
                                        float v5155 = v4975 * v5152;
#endif
                                        float v5156 = v5098 * v5020.x;
                                        if (v3713) {
                                            float v5162 = -v4975;
                                            float v5169 = 1.0f / (1.0f + v5040);
                                            float v5170 = -v4977;
                                            float v5176 = mad((v3716 * mad(v5170, v3311, mad(v5162, v3309, (-(v3310 * v4972))))), v5169, v3715);
                                            float v5178 = mad((-(v3714 * mad(v5170, v3300, mad(v5162, v3302, (-(v3301 * v4972)))))), v5169, v3717);
                                            Texture2D<float4> v5181 = ResourceDescriptorHeap[min(v3702, 606782u)];
                                            float4 v5182 = v5181.SampleLevel(smp1, float2(v5176, v5178), (v3719 * saturate((v5040 * v3709))));
#ifdef SCATTER_LAYER
                                            float v5192 = mad(mad(v3311, v5081, mad(v3309, v5082, (v3310 * v5080))), v3716, v3715);
                                            float v5193 = -mad(v3300, v5081, mad(v3302, v5082, (v3301 * v5080)));
                                            float4 v5195 = v5181.SampleLevel(smp1, float2(v5192, mad(v5193, v3714, v3717)), v3726);
                                            v5200 = v3694;
                                            v5201 = v5156;
                                            v5202 = v5109;
                                            v5203 = v5155;
                                            v5204 = v5154;
                                            v5205 = v5098;
                                            v5206 = v5153;
                                            v31921 = v31970;
                                            v5208 = v31963;
                                            v31922 = v31962;
                                            v5210 = v31964;
                                            v5207 = v5097;
                                            v31923 = v5105;
                                            v5209 = v5102;
                                            v31924 = v5108;
#else
                                            float v5192 = mad(mad(v3311, v5043, mad(v3309, v5042, (v3310 * v5041))), v3716, v3715);
                                            float v5193 = -mad(v3300, v5043, mad(v3302, v5042, (v3301 * v5041)));
                                            float4 v5195 = v5181.SampleLevel(smp1, float2(v5192, mad(v5193, v3714, v3717)), v3726);
                                            v5200 = v3694;
                                            v5201 = v5109;
                                            v5202 = v5155;
                                            v5203 = v5156;
                                            v5204 = v5154;
                                            v5205 = v5153;
                                            v5206 = v5098;
                                            v5207 = v5097;
                                            v5208 = v5102;
                                            v5209 = v5105;
                                            v5210 = v5108;
#endif
                                            v5211 = v5195.x;
                                            v5212 = v5195.y;
                                            v5213 = v5195.z;
                                            v5214 = v5148;
                                            v5215 = v5149;
                                            v5216 = v5150;
                                            v5217 = v5182.x;
                                            v5218 = v5182.y;
                                            v5219 = v5182.z;
                                        } else {
                                            v5200 = v3694;
#ifdef SCATTER_LAYER
                                            v5201 = v5156;
                                            v5202 = v5109;
                                            v5203 = v5155;
                                            v5204 = v5154;
                                            v5205 = v5098;
                                            v5206 = v5153;
                                            v31921 = v31970;
                                            v5208 = v31963;
                                            v31922 = v31962;
                                            v5210 = v31964;
                                            v5207 = v5097;
                                            v31923 = v5105;
                                            v5209 = v5102;
                                            v31924 = v5108;
#else
                                            v5201 = v5109;
                                            v5202 = v5155;
                                            v5203 = v5156;
                                            v5204 = v5154;
                                            v5205 = v5153;
                                            v5206 = v5098;
                                            v5207 = v5097;
                                            v5208 = v5102;
                                            v5209 = v5105;
                                            v5210 = v5108;
#endif
                                            v5211 = 1.0f;
                                            v5212 = 1.0f;
                                            v5213 = 1.0f;
                                            v5214 = v5148;
                                            v5215 = v5149;
                                            v5216 = v5150;
                                            v5217 = 1.0f;
                                            v5218 = 1.0f;
                                            v5219 = 1.0f;
                                        }
                                    } else {
#ifdef SCATTER_LAYER
                                        float v4918, v4919, v4920, v4921, v4922, v4923, v4924, v31971, v31972, v31973;
                                        float v31974, v4925, v4926, v4927, v4928, v4929, v4930, v4931, v4932, v4933;
                                        if (0u != v3656) {
                                            float v4034 = f16tof32((v3265.w >> 16u));
                                            if (2u != v3656) {
                                                float v4901, v4902, v4903, v4904, v4905, v4906, v4907, v31975, v31976, v31977;
                                                float v31978, v4908, v4909, v4910, v4911, v4912, v4913, v4914, v4915, v4916;
                                                if (-0.0f > v3710) {
                                                    float v4458 = f16tof32((v3696 >> 16u));
                                                    float3 v4465 = lightPosition;
                                                    float v4480 = 0.0f - v4034;
                                                    float v4474 = v3730 * v3694;
                                                    float v31979 = saturate(mad(v3727, v3694, v3661.z)) * v3650;
                                                    float v31980 = f16tof32(v3265.z);
                                                    float v31981 = saturate(mad((-v4474), v4474, 1.0f));
                                                    float v31982 = v4034 * v3310;
                                                    float v31983 = v556 - v4465.x;
                                                    float v31984 = v557 - v4465.y;
                                                    float v31985 = v262 - v4465.z;
                                                    float v31986 = f16tof32(lightParams.w);
                                                    float v31987 = f16tof32((lightParams.w >> 16u));
                                                    float v31988 = saturate(mad(v874, v3292, mad(v3290, v870, (v3291 * v872))));
                                                    float v31989 = -(0.001f + saturate(mad(mad(v3292, v851, mad(v3290, v847, (v3291 * v845))), 1.1f, 0.2f)));
                                                    float v31990 = mad(v3291, v31989, v845);
                                                    float v31991 = mad(v3290, v31989, v847);
                                                    float v31992 = mad(v3292, v31989, v851);
                                                    bool v31993 = v3710 == 0.0f;
                                                    float v31994 = v31993 ? 0.0f : (v3710 * (1.0f / mad(v3292, v31992, mad(v3290, v31991, (v3291 * v31990)))));
                                                    float v31995 = mad(v31990, v31994, v31984);
                                                    float v31996 = mad(v31991, v31994, v31983);
                                                    float v31997 = mad(v31992, v31994, v31985);
                                                    float v4475 = -v3289;
                                                    float v31998 = mad(v3300, v31997, mad(v3302, v31996, (v3301 * v31995)));
                                                    float v31999 = mad(v3311, v31997, mad(v3309, v31996, (v3310 * v31995)));
                                                    float v4482 = -v3295;
                                                    float v4483 = mad(v4482, v3311, mad(v4475, v3309, (-(v3310 * v3274))));
                                                    float v32000 = max(min(v31999, v4480), min(max(v31999, v4480), v4034));
                                                    bool v4486 = 0.0f <= v4483;
                                                    float v4487 = -v4483;
                                                    float v4488 = -v3274;
                                                    float v4484 = mad(v4482, v3300, mad(v4475, v3302, (-(v3301 * v3274))));
                                                    float v32001 = -v4484;
                                                    bool v4490 = 0.0f <= v4484;
                                                    float v4498 = -(v4486 ? v4034 : v4480);
                                                    float v4499 = mad(v4498, v3310, mad(v32001, v3301, v4488));
                                                    float v4500 = mad(v4498, v3309, mad(v32001, v3302, v4475));
                                                    float v4501 = mad(v4498, v3311, mad(v32001, v3300, v4482));
                                                    float v32002 = rsqrt(max(mad(v4501, v4501, mad(v4500, v4500, (v4499 * v4499))), 1.1754944e-38f));
                                                    float v32003 = v3311 * v4034;
                                                    float v4481 = 0.0f - v3655;
                                                    uint v32004 = asuint(mad(v3311, (v32002 * v4501), mad(v3309, (v32002 * v4500), (v3310 * (v32002 * v4499)))));
                                                    float v32005 = mad(asfloat((v4486 ? (v32004 ^ 0x80000000u) : v32004)), v31980, f16tof32((v3265.z >> 16u)));
                                                    float v32006 = saturate(v32005);
                                                    float v32007 = max(min(v31998, v4481), min(max(v31998, v4481), v3655));
                                                    float v4503 = -(v4490 ? v3655 : v4481);
                                                    float v4504 = mad(v4503, v3301, mad(v4487, v3310, v4488));
                                                    float v4505 = mad(v4503, v3302, mad(v4487, v3309, v4475));
                                                    float v4507 = mad(v4503, v3300, mad(v4487, v3311, v4482));
                                                    float v32008 = rsqrt(max(mad(v4507, v4507, mad(v4505, v4505, (v4504 * v4504))), 1.1754944e-38f));
                                                    float v32009 = v3300 * v3655;
                                                    float v32010 = v32009 - v32003;
                                                    float v32011 = v3309 * v4034;
                                                    uint v32012 = asuint(mad(v3300, (v32008 * v4507), mad(v3302, (v32008 * v4505), (v3301 * (v32008 * v4504)))));
                                                    float v32013 = v3301 * v3655;
                                                    float v32014 = v32013 - v31982;
                                                    float v32015 = saturate(mad(asfloat((v4490 ? (v32012 ^ 0x80000000u) : v32012)), v31986, v31987));
                                                    float v32016 = (v31981 * v32015) * v32006;
                                                    float v32017 = v3302 * v3655;
                                                    float v32018 = v32017 - v32011;
                                                    float v32019 = ((v31979 * mad(-2.0f, v32015, 3.0f)) * mad(v32006, -2.0f, 3.0f)) * (v32016 * v32016);
                                                    float v32020 = (v3289 - v32017) - v32011;
                                                    float v32021 = (v3274 - v32013) - v31982;
                                                    float v32022 = v32011 + (v32017 + v3289);
                                                    float v32023 = (v3295 - v32009) - v32003;
                                                    float v32024 = v31982 + (v32013 + v3274);
                                                    float v32025 = v32010 + v3295;
                                                    float v32026 = v3295 - v32010;
                                                    float v32027 = v32003 + (v32009 + v3295);
                                                    float v32028 = v32014 + v3274;
                                                    float v32029 = v3274 - v32014;
                                                    float v32030 = rsqrt(max(mad(v32027, v32027, mad(v32022, v32022, (v32024 * v32024))), 1.1754944e-38f));
                                                    float v32031 = v32030 * v32027;
                                                    float v32032 = v32030 * v32022;
                                                    float v32033 = v32030 * v32024;
                                                    float v32034 = v32018 + v3289;
                                                    float v32035 = v3289 - v32018;
                                                    float v32036 = rsqrt(max(mad(v32025, v32025, mad(v32034, v32034, (v32028 * v32028))), 1.1754944e-38f));
                                                    float v32037 = rsqrt(max(mad(v32026, v32026, mad(v32035, v32035, (v32029 * v32029))), 1.1754944e-38f));
                                                    float v32038 = v32036 * v32025;
                                                    float v32039 = v32036 * v32034;
                                                    float v32040 = v32036 * v32028;
                                                    float v32041 = v32037 * v32035;
                                                    float v32042 = v32037 * v32026;
                                                    float v32043 = v32037 * v32029;
                                                    float v32044 = mad(v32033, v32039, (-(v32032 * v32040)));
                                                    float v32045 = mad(v32032, v32038, (-(v32031 * v32039)));
                                                    float v32046 = mad(v32041, v32031, (-(v32042 * v32032)));
                                                    float v32047 = mad(v32043, v32032, (-(v32041 * v32033)));
                                                    float v32048 = mad(v32031, v32040, (-(v32033 * v32038)));
                                                    float v32049 = mad(v32042, v32033, (-(v32043 * v32031)));
                                                    float v32050 = mad(v168, v32031, mad(v170, v32032, (v169 * v32033)));
                                                    float v32051 = rsqrt(max(mad(v32023, v32023, mad(v32020, v32020, (v32021 * v32021))), 1.1754944e-38f));
                                                    float v32052 = v32051 * v32020;
                                                    float v32053 = v32051 * v32023;
                                                    float v32054 = v32051 * v32021;
                                                    float v32055 = mad(v32042, v32052, (-(v32041 * v32053)));
                                                    float v32056 = mad(v32039, v32053, (-(v32038 * v32052)));
                                                    float v32057 = mad(v32041, v32054, (-(v32043 * v32052)));
                                                    float v4522 = mad(v32043, v32053, (-(v32042 * v32054)));
                                                    float v32058 = 0.001f + v31988;
                                                    float v32059 = mad(v168, v32042, mad(v170, v32041, (v169 * v32043)));
                                                    float v32060 = mad(v32040, v32052, (-(v32039 * v32054)));
                                                    float v32061 = mad(v32038, v32054, (-(v32040 * v32053)));
                                                    float v32062 = mad(v168, v32038, mad(v170, v32039, (v169 * v32040)));
                                                    float v32063 = mad(v168, v32053, mad(v170, v32052, (v169 * v32054)));
                                                    float v32064 = ((saturate(v32062) + saturate(v32063)) + saturate(v32050)) + saturate(v32059);
                                                    float v32065 = ((saturate((-v32062)) + saturate((-v32063))) + saturate((-v32050))) + saturate((-v32059));
                                                    float v32066 = rsqrt(max(mad(v32060, v32060, mad(v32061, v32061, (v32056 * v32056))), 1.1754944e-38f));
                                                    float v32067 = rsqrt(max(mad(v32047, v32047, mad(v32049, v32049, (v32046 * v32046))), 1.1754944e-38f));
                                                    float v32068 = v32066 * v32056;
                                                    float v32069 = v32066 * v32061;
                                                    float v4576 = rsqrt(max(mad(v32057, v32057, mad(v4522, v4522, (v32055 * v32055))), 1.1754944e-38f));
                                                    float v32070 = v32066 * v32060;
                                                    float v32071 = v32067 * v32046;
                                                    float v4508 = v32067 * v32049;
                                                    float v4512 = v32067 * v32047;
                                                    float v4517 = v4576 * v32055;
                                                    float v4519 = rsqrt(max(mad(v32044, v32044, mad(v32048, v32048, (v32045 * v32045))), 1.1754944e-38f));
                                                    float v4520 = v4519 * v32045;
                                                    float v4521 = v4519 * v32048;
                                                    float v4523 = v4519 * v32044;
                                                    float v4586 = v4576 * v4522;
                                                    float v32072 = v4576 * v32057;
                                                    float v32073 = mad(v32070, v4523, mad(v32069, v4521, (v32068 * v4520)));
                                                    float v32074 = mad(v4523, v4512, mad(v4521, v4508, (v4520 * v32071)));
                                                    float v32075 = mad(v4512, v32072, mad(v4508, v4586, (v32071 * v4517)));
                                                    float v32076 = mad(v32072, v32070, mad(v4586, v32069, (v4517 * v32068)));
                                                    float v32077 = abs(v32073);
                                                    float v32078 = abs(v32074);
                                                    float v32079 = abs(v32075);
                                                    float v32080 = abs(v32076);
                                                    float v32081 = mad(mad(-0.0043601324f, v32077, 0.019467467f), v32077, -0.045130268f);
                                                    float v32082 = mad(mad(-0.0043601324f, v32078, 0.019467467f), v32078, -0.045130268f);
                                                    float v32083 = mad(mad(-0.0043601324f, v32080, 0.019467467f), v32080, -0.045130268f);
                                                    float v32084 = sqrt((1.0f - v32080));
                                                    float v32085 = mad(mad(-0.0043601324f, v32079, 0.019467467f), v32079, -0.045130268f);
                                                    float v32086 = mad(mad(mad(v32081, v32077, 0.08797309f), v32077, -0.21453293f), v32077, 1.5707964f);
                                                    float v32087 = mad(mad(mad(v32082, v32078, 0.08797309f), v32078, -0.21453293f), v32078, 1.5707964f);
                                                    float v32088 = mad(mad(mad(v32083, v32080, 0.08797309f), v32080, -0.21453293f), v32080, 1.5707964f);
                                                    float v32089 = mad(mad(mad(v32085, v32079, 0.08797309f), v32079, -0.21453293f), v32079, 1.5707964f);
                                                    float v32090 = sqrt((1.0f - v32077));
                                                    float v4563 = mad(v3309, v32000, mad(v3302, v32007, v3289));
                                                    float v32091 = sqrt((1.0f - v32078));
                                                    float v32092 = (-0.0f > v32073) ? (v32086 * v32090) : mad((-v32086), v32090, 3.1415927f);
                                                    float v32093 = (-0.0f > v32074) ? (v32087 * v32091) : mad((-v32087), v32091, 3.1415927f);
                                                    float v32094 = sqrt((1.0f - v32079));
                                                    float v32095 = (-0.0f > v32075) ? (v32089 * v32094) : mad((-v32089), v32094, 3.1415927f);
                                                    float v32096 = -v32058;
                                                    float v32097 = mad(v3290, v32096, v870);
                                                    float v32098 = (-0.0f > v32076) ? (v32088 * v32084) : mad((-v32088), v32084, 3.1415927f);
                                                    float v4834 = (v3441.z * v32019) * max(0.0f, ((((-6.2831855f + v32092) + v32093) + v32095) + v32098));
                                                    float v32099 = mad(v3292, v32096, v874);
                                                    float v4812 = (0.07957747f * v4834) * v32065;
                                                    float v32100 = mad(v3291, v32096, v872);
                                                    float v32101 = v31993 ? 0.0f : (v3710 * (1.0f / mad(v3292, v32099, mad(v3290, v32097, (v3291 * v32100)))));
                                                    float v32102 = mad(v32100, v32101, v31984);
                                                    float v32103 = mad(v32097, v32101, v31983);
                                                    float v32104 = mad(v32099, v32101, v31985);
                                                    float v4561 = mad(v3310, v32000, mad(v3301, v32007, v3274));
                                                    float v4564 = mad(v3311, v32000, mad(v3300, v32007, v3295));
                                                    float v4760 = mad(v3300, v32104, mad(v3302, v32103, (v3301 * v32102)));
                                                    float v4761 = mad(v3311, v32104, mad(v3309, v32103, (v3310 * v32102)));
                                                    float v32105 = max(min(v4760, v4481), min(max(v4760, v4481), v3655));
                                                    float v32106 = max(min(v4761, v4480), min(max(v4761, v4480), v4034));
                                                    float v32107 = mad(v3310, v32106, mad(v3301, v32105, v3274));
                                                    float v32108 = mad(v3309, v32106, mad(v3302, v32105, v3289));
                                                    float v32109 = mad(v3311, v32106, mad(v3300, v32105, v3295));
                                                    float v32110 = rsqrt((1e-06f + mad(v32109, v32109, mad(v32108, v32108, (v32107 * v32107)))));
                                                    float v4828 = (v32107 == 0.0f) ? 0.0f : (v32107 * v32110);
                                                    float v4823 = (v32108 == 0.0f) ? 0.0f : (v32108 * v32110);
                                                    float v4831 = (v32109 == 0.0f) ? 0.0f : (v32109 * v32110);
                                                    float v32111 = mad(v3292, (-v4831), (-mad(v3290, v4823, (v3291 * v4828))));
                                                    float v4844 = ((v32110 * v32110) * v32019) * saturate(v32111);
                                                    float v4588 = rsqrt(max(mad(v4564, v4564, mad(v4563, v4563, (v4561 * v4561))), 1.1754944e-38f));
                                                    float v4589 = v4561 * v4588;
                                                    float v4590 = v4563 * v4588;
                                                    float v4591 = v4564 * v4588;
                                                    float v4845 = (0.039788734f * v4834) * mad(4.0f, saturate(v3729), v32064);
#else
                                        float v4918, v4919, v4920, v4921, v4922, v4923, v4924, v4925, v4926, v4927;
                                        float v4928, v4929, v4930, v4931, v4932, v4933;
                                        if (0u != v3656) {
                                            float v4034 = f16tof32((v3265.w >> 16u));
                                            if (2u != v3656) {
                                                float v4901, v4902, v4903, v4904, v4905, v4906, v4907, v4908, v4909, v4910;
                                                float v4911, v4912, v4913, v4914, v4915, v4916;
                                                if (-0.0f > v3710) {
                                                    float v4458 = f16tof32((v3696 >> 16u));
                                                    float3 v4465 = lightPosition;
                                                    float v4474 = v3301 * v3655;
                                                    float v4475 = -v3289;
                                                    float v4480 = 0.0f - v3655;
                                                    float v4481 = 0.0f - v4034;
                                                    float v4482 = -v3295;
                                                    float v4483 = mad(v4482, v3300, mad(v4475, v3302, (-(v3301 * v3274))));
                                                    float v4484 = mad(v4482, v3311, mad(v4475, v3309, (-(v3310 * v3274))));
                                                    bool v4486 = 0.0f <= v4483;
                                                    float v4487 = -v4484;
                                                    float v4488 = -v3274;
                                                    bool v4490 = 0.0f <= v4484;
                                                    float v4493 = -v4483;
                                                    float v4498 = -(v4486 ? v3655 : v4480);
                                                    float v4499 = mad(v4498, v3301, mad(v4487, v3310, v4488));
                                                    float v4500 = mad(v4498, v3302, mad(v4487, v3309, v4475));
                                                    float v4501 = mad(v4498, v3300, mad(v4487, v3311, v4482));
                                                    float v4503 = -(v4490 ? v4034 : v4481);
                                                    float v4504 = mad(v4503, v3310, mad(v4493, v3301, v4488));
                                                    float v4505 = mad(v4503, v3309, mad(v4493, v3302, v4475));
                                                    float v4507 = mad(v4503, v3311, mad(v4493, v3300, v4482));
                                                    float v4508 = v3310 * v4034;
                                                    float v4512 = v3302 * v3655;
                                                    float v4517 = v3309 * v4034;
                                                    float v4519 = rsqrt(max(mad(v4501, v4501, mad(v4500, v4500, (v4499 * v4499))), 1.1754944e-38f));
                                                    float v4520 = v3730 * v3694;
                                                    float v4521 = v3300 * v3655;
                                                    float v4522 = (v3289 - v4512) - v4517;
                                                    float v4523 = v3311 * v4034;
                                                    float v4525 = rsqrt(max(mad(v4507, v4507, mad(v4505, v4505, (v4504 * v4504))), 1.1754944e-38f));
                                                    float v4526 = v4512 - v4517;
                                                    float v4538 = v4474 - v4508;
                                                    uint v4541 = asuint(mad(v3300, (v4519 * v4501), mad(v3302, (v4519 * v4500), (v3301 * (v4519 * v4499)))));
                                                    float v4542 = v4526 + v3289;
                                                    float v4544 = v4521 - v4523;
                                                    uint v4549 = asuint(mad(v3311, (v4525 * v4507), mad(v3309, (v4525 * v4505), (v3310 * (v4525 * v4504)))));
                                                    float v4550 = (v3295 - v4521) - v4523;
                                                    float v4551 = v4544 + v3295;
                                                    float v4552 = asfloat((v4486 ? (v4541 ^ 0x80000000u) : v4541));
                                                    float v4554 = saturate(mad(v4552, f16tof32(lightParams.w), f16tof32((lightParams.w >> 16u))));
                                                    float v4555 = (v3274 - v4474) - v4508;
                                                    float v4557 = v4538 + v3274;
                                                    float v4559 = v3274 - v4538;
                                                    float v4561 = v4508 + (v4474 + v3274);
                                                    float v4563 = v4517 + (v4512 + v3289);
                                                    float v4564 = v4523 + (v4521 + v3295);
                                                    float v4568 = v3289 - v4526;
                                                    float v4573 = v3295 - v4544;
                                                    float v4576 = rsqrt(max(mad(v4550, v4550, mad(v4522, v4522, (v4555 * v4555))), 1.1754944e-38f));
                                                    float v4583 = rsqrt(max(mad(v4551, v4551, mad(v4542, v4542, (v4557 * v4557))), 1.1754944e-38f));
                                                    float v4586 = v4576 * v4522;
                                                    float v4588 = rsqrt(max(mad(v4564, v4564, mad(v4563, v4563, (v4561 * v4561))), 1.1754944e-38f));
                                                    float v4589 = v4576 * v4550;
                                                    float v4590 = v4576 * v4555;
                                                    float v4591 = v4583 * v4551;
                                                    float v4592 = v4583 * v4542;
                                                    float v4594 = rsqrt(max(mad(v4573, v4573, mad(v4568, v4568, (v4559 * v4559))), 1.1754944e-38f));
                                                    float v4595 = v4583 * v4557;
                                                    float v4596 = asfloat((v4490 ? (v4549 ^ 0x80000000u) : v4549));
                                                    float v4598 = saturate(mad(v4596, f16tof32(v3265.z), f16tof32((v3265.z >> 16u))));
                                                    float v4600 = v4588 * v4564;
                                                    float v4601 = v4588 * v4563;
                                                    float v4603 = v4588 * v4561;
                                                    float v4605 = mad(v4592, v4589, (-(v4591 * v4586)));
                                                    float v4607 = v4594 * v4568;
                                                    float v4611 = mad(v4591, v4590, (-(v4595 * v4589)));
                                                    float v4613 = v4594 * v4573;
                                                    float v4615 = mad(v4601, v4591, (-(v4600 * v4592)));
                                                    float v4617 = v4594 * v4559;
                                                    float v4622 = mad(v4595, v4586, (-(v4592 * v4590)));
                                                    float v4625 = mad(v4600, v4595, (-(v4603 * v4591)));
                                                    float v4632 = mad(v4603, v4592, (-(v4601 * v4595)));
                                                    float v4635 = mad(v4607, v4600, (-(v4613 * v4601)));
                                                    float v4638 = rsqrt(max(mad(v4622, v4622, mad(v4611, v4611, (v4605 * v4605))), 1.1754944e-38f));
                                                    float v4644 = mad(v4613, v4603, (-(v4617 * v4600)));
                                                    float v4646 = (saturate(mad((-v4520), v4520, 1.0f)) * v4554) * v4598;
                                                    float v4649 = mad(v4598, -2.0f, 3.0f);
                                                    float v4651 = rsqrt(max(mad(v4632, v4632, mad(v4625, v4625, (v4615 * v4615))), 1.1754944e-38f));
                                                    float v4653 = mad(v4617, v4601, (-(v4607 * v4603)));
                                                    float v4656 = mad(v4613, v4586, (-(v4607 * v4589)));
                                                    float v4657 = v4638 * v4611;
                                                    float v4658 = v4638 * v4605;
                                                    float v4659 = v4638 * v4622;
                                                    float v4664 = v4651 * v4615;
                                                    float v4666 = mad(v4617, v4589, (-(v4613 * v4590)));
                                                    float v4668 = rsqrt(max(mad(v4653, v4653, mad(v4644, v4644, (v4635 * v4635))), 1.1754944e-38f));
                                                    float v4670 = v4651 * v4625;
                                                    float v4671 = v4651 * v4632;
                                                    float v4675 = mad(v4607, v4590, (-(v4617 * v4586)));
                                                    float v4677 = (saturate(mad(v3727, v3694, v3661.z)) * v3650) * mad(-2.0f, v4554, 3.0f);
                                                    float v4678 = v4668 * v4635;
                                                    float v4681 = v4668 * v4644;
                                                    float v4682 = v4668 * v4653;
                                                    float v4685 = rsqrt(max(mad(v4675, v4675, mad(v4666, v4666, (v4656 * v4656))), 1.1754944e-38f));
                                                    float v4688 = mad(v4659, v4671, mad(v4657, v4670, (v4658 * v4664)));
                                                    float v4689 = v169 * v4590;
                                                    float v4693 = abs(v4688);
                                                    float v4696 = mad(v4671, v4682, mad(v4670, v4681, (v4664 * v4678)));
                                                    float v4697 = v4685 * v4666;
                                                    float v4698 = -(0.001f + saturate(mad(v874, v3292, mad(v3290, v870, (v3291 * v872)))));
                                                    float v4699 = mad(v3291, v4698, v872);
                                                    float v4700 = mad(mad(-0.0043601324f, v4693, 0.019467467f), v4693, -0.045130268f);
                                                    float v4701 = mad(v3290, v4698, v870);
                                                    float v4702 = abs(v4696);
                                                    float v4707 = mad(v3292, v4698, v874);
                                                    float v4708 = mad(mad(-0.0043601324f, v4702, 0.019467467f), v4702, -0.045130268f);
                                                    float v4712 = v4685 * v4656;
                                                    float v4714 = sqrt((1.0f - v4693));
                                                    float v4716 = mad(mad(mad(v4700, v4693, 0.08797309f), v4693, -0.21453293f), v4693, 1.5707964f);
                                                    float v4719 = sqrt((1.0f - v4702));
                                                    float v4720 = v4685 * v4675;
                                                    float v4724 = 1.0f / mad(v3292, v4707, mad(v3290, v4701, (v3291 * v4699)));
                                                    float v4727 = mad((-v4716), v4714, 3.1415927f);
                                                    float v4728 = mad(mad(mad(v4708, v4702, 0.08797309f), v4702, -0.21453293f), v4702, 1.5707964f);
                                                    float v4729 = mad(v4682, v4720, mad(v4681, v4697, (v4678 * v4712)));
                                                    float v4737 = (v3710 == 0.0f) ? 0.0f : (v3710 * v4724);
                                                    float v4739 = abs(v4729);
                                                    float v4741 = mad(v4720, v4659, mad(v4697, v4657, (v4712 * v4658)));
                                                    float v4743 = mad(v4699, v4737, (v557 - v4465.y));
                                                    float v4745 = mad(mad(-0.0043601324f, v4739, 0.019467467f), v4739, -0.045130268f);
                                                    float v4746 = mad(v4707, v4737, (v262 - v4465.z));
                                                    float v4749 = mad(v4701, v4737, (v556 - v4465.x));
                                                    float v4750 = abs(v4741);
                                                    float v4753 = sqrt((1.0f - v4739));
                                                    float v4757 = mad(mad(-0.0043601324f, v4750, 0.019467467f), v4750, -0.045130268f);
                                                    float v4760 = mad(v3300, v4746, mad(v3302, v4749, (v3301 * v4743)));
                                                    float v4761 = mad(v3311, v4746, mad(v3309, v4749, (v3310 * v4743)));
                                                    float v4763 = mad(mad(mad(v4745, v4739, 0.08797309f), v4739, -0.21453293f), v4739, 1.5707964f);
                                                    float v4764 = sqrt((1.0f - v4750));
                                                    float v4768 = max(min(v4760, v4480), min(max(v4760, v4480), v3655));
                                                    float v4772 = max(min(v4761, v4481), min(max(v4761, v4481), v4034));
                                                    float v4780 = mad(mad(mad(v4757, v4750, 0.08797309f), v4750, -0.21453293f), v4750, 1.5707964f);
                                                    float v4781 = mad(v3310, v4772, mad(v3301, v4768, v3274));
                                                    float v4782 = mad(v3309, v4772, mad(v3302, v4768, v3289));
                                                    float v4783 = mad(v3311, v4772, mad(v3300, v4768, v3295));
                                                    float v4794 = -6.2831855f + ((-0.0f > v4688) ? (v4716 * v4714) : v4727);
                                                    float v4801 = v4794 + ((-0.0f > v4696) ? (v4728 * v4719) : mad((-v4728), v4719, 3.1415927f));
                                                    float v4803 = saturate(mad(v168, v4591, mad(v170, v4592, (v169 * v4595))));
                                                    float v4807 = (-0.0f > v4729) ? (v4763 * v4753) : mad((-v4763), v4753, 3.1415927f);
                                                    float v4811 = saturate(mad(v168, v4600, mad(v170, v4601, (v169 * v4603))));
                                                    float v4812 = rsqrt((1e-06f + mad(v4783, v4783, mad(v4782, v4782, (v4781 * v4781)))));
                                                    float v4813 = v4803 + saturate(mad(v168, v4589, mad(v170, v4586, v4689)));
                                                    float v4814 = (-0.0f > v4741) ? (v4780 * v4764) : mad((-v4780), v4764, 3.1415927f);
                                                    float v4816 = (v4677 * v4649) * (v4646 * v4646);
                                                    float v4818 = saturate(mad(v168, v4613, mad(v170, v4607, (v169 * v4617))));
                                                    float v4823 = (v4781 == 0.0f) ? 0.0f : (v4781 * v4812);
                                                    float v4828 = (v4782 == 0.0f) ? 0.0f : (v4782 * v4812);
                                                    float v4831 = (v4783 == 0.0f) ? 0.0f : (v4783 * v4812);
                                                    float v4834 = (v3441.z * v4816) * max(0.0f, ((v4801 + v4807) + v4814));
                                                    float v4842 = mad(v3292, (-v4831), (-mad(v3290, v4828, (v3291 * v4823))));
                                                    float v4844 = (0.039788734f * v4834) * (mad(4.0f, saturate(v3729), ((v4813 + v4811) + v4818)));
                                                    float v4845 = ((v4812 * v4812) * v4816) * saturate(v4842);
#endif
                                                    float v4869, v4870, v4871;
                                                    float projectionScale = 1.0f / (1.0f - v3710);
                                                    if (v3712) {
                                                        float v4855 = (projectionScale) * 0.5f;
#ifdef SCATTER_LAYER
                                                        float v4857 = f16tof32(v3673.x) * (v4458 * v4483);
                                                        float v4856 = f16tof32((v3673.x >> 16u)) * (v3709 * v4484);
#else
                                                        float v4856 = f16tof32((v3673.x >> 16u)) * (v3709 * v4483);
                                                        float v4857 = f16tof32(v3673.x) * (v4458 * v4484);
#endif
                                                        Texture2D<float4> v4863 = ResourceDescriptorHeap[min(v3701, 606782u)];
                                                        float4 v4864 = v4863.SampleLevel(smp0, float2(mad(v4857, v4855, 0.5f), mad((-v4856), v4855, 0.5f)), 0.0f);
                                                        v4869 = v4864.x;
                                                        v4870 = v4864.y;
                                                        v4871 = v4864.z;
                                                    } else {
                                                        v4869 = 1.0f;
                                                        v4870 = 1.0f;
                                                        v4871 = 1.0f;
                                                    }
                                                    if (v3713) {
                                                        float v4878 = projectionScale;
                                                        float v4881 = (-0.5f * v3710) * (v4458 + v3709);
                                                        float v4884 = mad((-v4760), v3714, v3717);
#ifdef SCATTER_LAYER
                                                        float v4886 = mad((v3716 * v4483), v4878, v3715);
                                                        float v4887 = -(v3714 * v4484);
#else
                                                        float v4886 = mad((v3716 * v4484), v4878, v3715);
                                                        float v4887 = -(v3714 * v4483);
#endif
                                                        Texture2D<float4> v4891 = ResourceDescriptorHeap[min(v3702, 606782u)];
                                                        float4 v4892 = v4891.SampleLevel(smp1, float2(v4886, mad(v4887, v4878, v3717)), (v3719 * saturate(v4881)));
                                                        float4 v4896 = v4891.SampleLevel(smp1, float2(mad(v4761, v3716, v3715), v4884), v3726);
                                                        v4901 = v4845;
                                                        v4902 = v4844;
                                                        v4903 = v4834;
                                                        v4904 = v4812;
#ifdef SCATTER_LAYER
                                                        v4905 = v4589;
                                                        v4906 = v4590;
                                                        v4907 = v4591;
                                                        v31975 = v32110;
                                                        v31976 = v4831;
                                                        v31977 = v4823;
                                                        v31978 = v4828;
#else
                                                        v4905 = v4831;
                                                        v4906 = v4823;
                                                        v4907 = v4828;
#endif
                                                        v4908 = v4896.x;
                                                        v4909 = v4896.y;
                                                        v4910 = v4896.z;
                                                        v4911 = v4869;
                                                        v4912 = v4870;
                                                        v4913 = v4871;
                                                        v4914 = v4892.x;
                                                        v4915 = v4892.y;
                                                        v4916 = v4892.z;
                                                    } else {
                                                        v4901 = v4845;
                                                        v4902 = v4844;
                                                        v4903 = v4834;
                                                        v4904 = v4812;
#ifdef SCATTER_LAYER
                                                        v4905 = v4589;
                                                        v4906 = v4590;
                                                        v4907 = v4591;
                                                        v31975 = v32110;
                                                        v31976 = v4831;
                                                        v31977 = v4823;
                                                        v31978 = v4828;
#else
                                                        v4905 = v4831;
                                                        v4906 = v4823;
                                                        v4907 = v4828;
#endif
                                                        v4908 = 1.0f;
                                                        v4909 = 1.0f;
                                                        v4910 = 1.0f;
                                                        v4911 = v4869;
                                                        v4912 = v4870;
                                                        v4913 = v4871;
                                                        v4914 = 1.0f;
                                                        v4915 = 1.0f;
                                                        v4916 = 1.0f;
                                                    }
                                                } else {
                                                    v4901 = 0.0f;
                                                    v4902 = 0.0f;
                                                    v4903 = 0.0f;
#ifdef SCATTER_LAYER
                                                    v4904 = 0.0f;
                                                    v4905 = v3707;
                                                    v4906 = v3706;
                                                    v4907 = v3708;
                                                    v31975 = 1.0f;
                                                    v31976 = v3708;
                                                    v31977 = v3706;
                                                    v31978 = v3707;
#else
                                                    v4904 = 1.0f;
                                                    v4905 = v3708;
                                                    v4906 = v3707;
                                                    v4907 = v3706;
#endif
                                                    v4908 = 1.0f;
                                                    v4909 = 1.0f;
                                                    v4910 = 1.0f;
                                                    v4911 = 1.0f;
                                                    v4912 = 1.0f;
                                                    v4913 = 1.0f;
                                                    v4914 = 1.0f;
                                                    v4915 = 1.0f;
                                                    v4916 = 1.0f;
                                                }
                                                v4918 = v4901;
                                                v4919 = v4902;
                                                v4920 = v4903;
                                                v4921 = v4904;
                                                v4922 = v4905;
                                                v4923 = v4906;
                                                v4924 = v4907;
#ifdef SCATTER_LAYER
                                                v31971 = v31975;
                                                v31972 = v31976;
                                                v31973 = v31977;
                                                v31974 = v31978;
#endif
                                                v4925 = v4908;
                                                v4926 = v4909;
                                                v4927 = v4910;
                                                v4928 = v4911;
                                                v4929 = v4912;
                                                v4930 = v4913;
                                                v4931 = v4914;
                                                v4932 = v4915;
                                                v4933 = v4916;
                                                v5200 = v3694;
                                                v5201 = v4918;
#ifdef SCATTER_LAYER
                                                v5202 = v4919;
                                                v5203 = v3706;
                                                v5204 = v3707;
                                                v5205 = v4920;
                                                v5206 = v3708;
                                                v31921 = v4921;
                                                v5208 = v4922;
                                                v31922 = v4923;
                                                v5210 = v4924;
                                                v5207 = v31971;
                                                v31923 = v31972;
                                                v5209 = v31973;
                                                v31924 = v31974;
#else
                                                v5202 = v3706;
                                                v5203 = v4919;
                                                v5204 = v3708;
                                                v5205 = v3707;
                                                v5206 = v4920;
                                                v5207 = v4921;
                                                v5208 = v4922;
                                                v5209 = v4923;
                                                v5210 = v4924;
#endif
                                                v5211 = v4925;
                                                v5212 = v4926;
                                                v5213 = v4927;
                                                v5214 = v4928;
                                                v5215 = v4929;
                                                v5216 = v4930;
                                                v5217 = v4931;
                                                v5218 = v4932;
                                                v5219 = v4933;
                                            } else {
#ifdef SCATTER_LAYER
                                                float v32112 = -v847;
                                                float v4124 = -v851;
                                                float v4037 = v3655 * v3655;
                                                float v4044 = 0.5f * v4034;
                                                float v4045 = v3290 * v4034;
                                                float v4046 = v3291 * v4034;
                                                float v4050 = v3292 * v4034;
                                                float v4053 = lightPosition.y - (v3291 * v4044);
                                                float v4054 = lightPosition.x - (v3290 * v4044);
                                                float v4056 = lightPosition.z - (v3292 * v4044);
                                                float v4061 = v4053 - v557;
                                                float v4064 = 1.0f / mad(v4050, v4050, mad(v4046, v4046, (v4045 * v4045)));
                                                float v32113 = v4034 * v4034;
#else
                                                float v4037 = v3655 * v3655;
                                                float v4044 = v4034 * 0.5f;
                                                float v4045 = v4034 * v3290;
                                                float v4046 = v4034 * v3291;
                                                float v4050 = v4034 * v3292;
                                                float v4053 = lightPosition.y - (v3291 * v4044);
                                                float v4054 = lightPosition.x - (v3290 * v4044);
                                                float v4056 = lightPosition.z - (v3292 * v4044);
                                                float v4061 = v4054 - v556;
                                                float v4064 = 1.0f / mad(v4050, v4050, mad(v4046, v4046, (v4045 * v4045)));
#endif
                                                float v4065 = mad(v4050, (v262 - v4056), mad(v4045, (v556 - v4054), (v4046 * (v557 - v4053))));
                                                float v4069 = saturate(((v4065 == 0.0f) ? 0.0f : (v4065 * v4064)));
                                                float v4070 = mad(v4069, v4046, v4053);
                                                float v4071 = mad(v4069, v4045, v4054);
                                                float v4072 = mad(v4069, v4050, v4056);
#ifdef SCATTER_LAYER
                                                float v32114 = v4054 - v556;
                                                float v32115 = v4070 - v557;
                                                float v4073 = v4071 - v556;
                                                float v4074 = v4072 - v262;
                                                float v4075 = v4056 - v262;
                                                float v4081 = mad(v4074, v4074, mad(v4073, v4073, (v32115 * v32115)));
                                                float v4082 = rsqrt(v4081);
                                                float v4086 = (v32115 == 0.0f) ? 0.0f : (v32115 * v4082);
                                                float v4089 = (v4073 == 0.0f) ? 0.0f : (v4073 * v4082);
                                                float v4095 = (v4037 == 0.0f) ? 0.0f : (v4037 * (1.0f / v4081));
                                                float v4098 = (v4074 == 0.0f) ? 0.0f : (v4074 * v4082);
#else
                                                float v4073 = v4070 - v557;
                                                float v4074 = v4071 - v556;
                                                float v4075 = v4072 - v262;
                                                float v4081 = mad(v4075, v4075, mad(v4074, v4074, (v4073 * v4073)));
                                                float v4082 = rsqrt(v4081);
                                                float v4086 = (v4073 == 0.0f) ? 0.0f : (v4073 * v4082);
                                                float v4089 = (v4074 == 0.0f) ? 0.0f : (v4074 * v4082);
                                                float v4095 = (v4037 == 0.0f) ? 0.0f : (v4037 * (1.0f / v4081));
                                                float v4098 = (v4075 == 0.0f) ? 0.0f : (v4075 * v4082);
#endif
                                                float v4101 = mad(v168, v4098, mad(v170, v4089, (v169 * v4086)));
                                                uint v4104 = asuint(sqrt(abs(v4101)));
                                                float v4108 = sqrt(saturate(mad(rsqrt(v4095), 0.01010101f, -0.01010101f)));
                                                uint v4110 = (0.0f > v4101) ? (v4104 ^ 0x80000000u) : v4104;
#ifdef SCATTER_LAYER
                                                float4 v4115 = t2_10.SampleLevel(smp0, float2(mad(asfloat(v4110), 0.5f, 0.5f), v4108), 0.0f);
                                                float v4111 = v3245 * v3245;
                                                float v4122 = -v845;
                                                float v4114 = mad(mad(v32115, v4082, (-v872)), v4111, v872);
                                                float v4121 = mad(mad(v4073, v4082, (-v870)), v4111, v870);
                                                float v4123 = mad(mad(v4074, v4082, (-v874)), v4111, v874);
                                                float v32116 = mad(v4124, v4050, mad(v32112, v4045, (v4122 * v4046)));
                                                float v4131 = mad(v4050, v4123, mad(v4045, v4121, (v4046 * v4114)));
                                                float v4136 = -mad(v4050, v4075, mad(v4045, v32114, (v4046 * v4061)));
                                                float v4137 = mad(v32116, mad(v4075, v4124, mad(v32114, v32112, (v4061 * v4122))), v4136);
                                                float v32117 = mad(v4131, mad(v4123, v4075, mad(v4121, v32114, (v4114 * v4061))), v4136);
                                                float v32118 = saturate(((v4137 == 0.0f) ? 0.0f : (v4137 * (1.0f / mad((-v32116), v32116, v32113)))));
                                                float v32119 = mad(v4046, v32118, v4061);
                                                float v32120 = mad(v4045, v32118, v32114);
                                                float v4142 = saturate(((v32117 == 0.0f) ? 0.0f : (v32117 * (1.0f / mad(v4131, (-v4131), v32113)))));
                                                float v4143 = mad(v4046, v4142, v4061);
                                                float v4144 = mad(v4045, v4142, v32114);
                                                float v4145 = mad(v4050, v32118, v4075);
                                                float v32121 = mad(v4050, v4142, v4075);
                                                float v32122 = v3730 * v4081;
                                                float v32123 = mad(v4124, v4145, mad(v32112, v32120, (v4122 * v32119)));
                                                float v4150 = mad(v32121, v4123, mad(v4144, v4121, (v4143 * v4114)));
                                                float v4152 = mad(v32123, v32112, (-v32120));
                                                float v4154 = mad(v4150, v4114, (-v4143));
                                                float v4156 = mad(v32123, v4122, (-v32119));
                                                float v32124 = mad(v4150, v4121, (-v4144));
                                                float v32125 = mad(v4150, v4123, (-v32121));
                                                float v32126 = mad(v32123, v4124, (-v4145));
                                                float v4160 = 0.003921569f * float((v3698 >> 24u));
                                                float v32127 = mad(v4160, (lightPosition.x - v4071), v4073);
                                                float v32128 = mad(v4160, (lightPosition.y - v4070), v32115);
                                                float v4161 = mad(v4160, (lightPosition.z - v4072), v4074);
                                                float v4170 = 0.0001f + mad(v32125, v32125, mad(v32124, v32124, (v4154 * v4154)));
                                                float v32129 = rsqrt(mad(v32126, v32126, mad(v4152, v4152, (v4156 * v4156))));
                                                bool v32130 = v3655 == 0.0f;
                                                float v4180 = saturate((v32130 ? 0.0f : (v32129 * v3655)));
                                                float v32131 = saturate(mad((-v32122), v32122, 1.0f));
                                                float v32132 = saturate((v32130 ? 0.0f : (rsqrt(v4170) * v3655)));
                                                float v4182 = mad(v4180, v4156, v32119);
                                                float v4183 = mad(v4180, v4152, v32120);
                                                float v4184 = mad(v4180, v32126, v4145);
                                                float v32133 = mad(v32132, v4154, v4143);
                                                float v32134 = mad(v32132, v32124, v4144);
                                                float v32135 = mad(v32132, v32125, v32121);
                                                float v4197 = ((v32131 * v32131) * v3650) * saturate(mad(v4081, v3727, v3661.z));
                                                float v32136 = rsqrt(max(mad(v4184, v4184, mad(v4183, v4183, (v4182 * v4182))), 1.1754944e-38f));
                                                float v4176 = mad(v3292, v4161, mad(v3290, v32127, (v3291 * v32128)));
                                                float v4201 = mad(v3311, v4161, mad(v3309, v32127, (v3310 * v32128)));
                                                float v4174 = mad((-v3300), v4161, (-mad(v3302, v32127, (v3301 * v32128))));
                                                float v4188 = v32132 * v32124;
                                                float v4190 = v32132 * v4154;
                                                float v4191 = v32132 * v32125;
                                                float v4202 = rsqrt((0.0001f + mad(v32135, v32135, mad(v32134, v32134, (v32133 * v32133)))));
                                                float v4200 = (v3441.z * v4095) * v4197;
                                                float v32137 = v4182 * v32136;
                                                float v32138 = v4183 * v32136;
                                                float v32139 = v4184 * v32136;
                                                float v4206 = (v32134 == 0.0f) ? 0.0f : (v32134 * v4202);
                                                float v4209 = (v32133 == 0.0f) ? 0.0f : (v32133 * v4202);
                                                float v4212 = (v32135 == 0.0f) ? 0.0f : (v32135 * v4202);
#else
                                                float v4111 = v3245 * v3245;
                                                float v4114 = mad(mad(v4074, v4082, (-v870)), v4111, v870);
                                                float4 v4115 = t2_10.SampleLevel(smp0, float2(mad(asfloat(v4110), 0.5f, 0.5f), v4108), 0.0f);
                                                float v4121 = mad(mad(v4073, v4082, (-v872)), v4111, v872);
                                                float v4122 = v4053 - v557;
                                                float v4123 = mad(mad(v4075, v4082, (-v874)), v4111, v874);
                                                float v4124 = v4056 - v262;
                                                float v4131 = mad(v4050, v4123, mad(v4045, v4114, (v4046 * v4121)));
                                                float v4136 = -mad(v4050, v4124, mad(v4045, v4061, (v4046 * v4122)));
                                                float v4137 = mad(v4131, mad(v4123, v4124, mad(v4114, v4061, (v4121 * v4122))), v4136);
                                                float v4142 = saturate(((v4137 == 0.0f) ? 0.0f : (v4137 * (1.0f / mad((-v4131), v4131, (v4034 * v4034))))));
                                                float v4143 = mad(v4046, v4142, v4122);
                                                float v4144 = mad(v4045, v4142, v4061);
                                                float v4145 = mad(v4050, v4142, v4124);
                                                float v4150 = mad(v4145, v4123, mad(v4144, v4114, (v4143 * v4121)));
                                                float v4152 = mad(v4150, v4121, (-v4143));
                                                float v4154 = mad(v4150, v4114, (-v4144));
                                                float v4156 = mad(v4150, v4123, (-v4145));
                                                float v4160 = 0.003921569f * float((v3698 >> 24u));
                                                float v4161 = mad(v4160, (lightPosition.z - v4072), v4075);
                                                float v4162 = mad(v4160, (lightPosition.y - v4070), v4073);
                                                float v4164 = mad(v4160, (lightPosition.x - v4071), v4074);
                                                float v4170 = 0.0001f + mad(v4156, v4156, mad(v4154, v4154, (v4152 * v4152)));
                                                float v4174 = mad((-v3300), v4161, (-mad(v3302, v4164, (v3301 * v4162))));
                                                float v4176 = mad(v3292, v4161, mad(v3290, v4164, (v3291 * v4162)));
                                                float v4180 = saturate(((v3655 == 0.0f) ? 0.0f : (rsqrt(v4170) * v3655)));
                                                float v4181 = v3730 * v4081;
                                                float v4182 = mad(v4180, v4152, v4143);
                                                float v4183 = mad(v4180, v4154, v4144);
                                                float v4184 = mad(v4180, v4156, v4145);
                                                float v4187 = saturate(mad((-v4181), v4181, 1.0f));
                                                float v4188 = v4180 * v4154;
                                                float v4190 = v4180 * v4152;
                                                float v4191 = v4180 * v4156;
                                                float v4197 = ((v4187 * v4187) * v3650) * saturate(mad(v4081, v3727, v3661.z));
                                                float v4200 = (v3441.z * v4095) * v4197;
                                                float v4201 = mad(v3311, v4161, mad(v3309, v4164, (v3310 * v4162)));
                                                float v4202 = rsqrt((0.0001f + mad(v4184, v4184, mad(v4183, v4183, (v4182 * v4182)))));
                                                float v4206 = (v4183 == 0.0f) ? 0.0f : (v4183 * v4202);
                                                float v4209 = (v4182 == 0.0f) ? 0.0f : (v4182 * v4202);
                                                float v4212 = (v4184 == 0.0f) ? 0.0f : (v4184 * v4202);
#endif
                                                float v4213 = (v4202 * v4202) * v4197;
                                                float v4279, v4280, v4281;
                                                // Both maps use the same projected direction and face tie breaks.
                                                float3 cubeDirection = 0.0f;
                                                if (v3712 || v3713) cubeDirection = lightCubeDirection(v4201, v4174, v4176);
                                                if (v3712) {
                                                    TextureCube<float4> v4252 = ResourceDescriptorHeap[min(v3701, 606782u)];
                                                    float4 v4274 = v4252.SampleLevel(smp0, cubeDirection, 0.0f);
                                                    v4279 = v4274.x;
                                                    v4280 = v4274.y;
                                                    v4281 = v4274.z;
                                                } else {
                                                    v4279 = 1.0f;
                                                    v4280 = 1.0f;
                                                    v4281 = 1.0f;
                                                }
                                                float v4282 = v4200 * v4115.x;
#ifdef SCATTER_LAYER
                                                float v32140 = v4200 * v4115.y;
                                                if (v3713) {
                                                    float v4315 = mad((-v4190), v3248, v32133);
                                                    float v4320 = mad((-v4188), v3248, v32134);
                                                    float v4322 = mad((-v4191), v3248, v32135);
                                                    float v4334 = (v4322 == 0.0f) ? 0.0f : (v4322 * v4202);
                                                    TextureCube<float4> v4340 = ResourceDescriptorHeap[min(v3702, 606782u)];
                                                    float4 v4362 = v4340.SampleLevel(smp2, cubeDirection, (4e+01f * v3655));
                                                    float v32141 = (v4315 == 0.0f) ? 0.0f : (v4315 * v4202);
                                                    float v4369 = (v4320 == 0.0f) ? 0.0f : (v4320 * v4202);
                                                    float v4375 = (v3655 * v3655) - mad(v32121, v32121, mad(v4144, v4144, (v4143 * v4143)));
                                                    float v4376 = mad(v4334, v32121, mad(v4369, v4144, (v32141 * v4143)));
                                                    float v4379 = v4376 - sqrt(mad(v4376, v4376, v4375));
                                                    float v4381 = mad(v4379, v4369, (v556 - lightPosition.x));
                                                    float v4382 = mad(v4379, v32141, (v557 - lightPosition.y));
                                                    float v4384 = mad(v4379, v4334, (v262 - lightPosition.z));
#else
                                                if (v3713) {
                                                    float v4315 = mad((-v4190), v3248, v4182);
                                                    float v4320 = mad((-v4188), v3248, v4183);
                                                    float v4322 = mad((-v4191), v3248, v4184);
                                                    float v4334 = (v4320 == 0.0f) ? 0.0f : (v4320 * v4202);
                                                    float v4337 = (v4322 == 0.0f) ? 0.0f : (v4322 * v4202);
                                                    TextureCube<float4> v4340 = ResourceDescriptorHeap[min(v3702, 606782u)];
                                                    float4 v4362 = v4340.SampleLevel(smp2, cubeDirection, (4e+01f * v3655));
                                                    float v4369 = (v4315 == 0.0f) ? 0.0f : (v4315 * v4202);
                                                    float v4375 = (v3655 * v3655) - mad(v4145, v4145, mad(v4144, v4144, (v4143 * v4143)));
                                                    float v4376 = mad(v4337, v4145, mad(v4334, v4144, (v4369 * v4143)));
                                                    float v4379 = v4376 - sqrt(mad(v4376, v4376, v4375));
                                                    float v4381 = mad(v4379, v4334, (v556 - lightPosition.x));
                                                    float v4382 = mad(v4379, v4369, (v557 - lightPosition.y));
                                                    float v4384 = mad(v4379, v4337, (v262 - lightPosition.z));
#endif
                                                    float v4391 = mad(v3311, v4384, mad(v3309, v4381, (v3310 * v4382)));
                                                    float v4392 = mad(v3300, v4384, mad(v3302, v4381, (v3301 * v4382)));
                                                    float v4393 = mad(v3292, v4384, mad(v3290, v4381, (v3291 * v4382)));
                                                    float v4394 = -v4391;
                                                    float v4395 = -v4393;
                                                    float4 v4449 = v4340.SampleLevel(smp2, lightCubeDirection(v4394, v4392, v4395), v3726);
                                                    v5200 = v4081;
#ifdef SCATTER_LAYER
                                                    v5201 = v4282;
                                                    v5202 = v4213;
                                                    v5203 = v4089;
                                                    v5204 = v4086;
                                                    v5205 = v4200;
                                                    v5206 = v4098;
                                                    v31921 = v32140;
                                                    v5208 = v32137;
                                                    v31922 = v32138;
                                                    v5210 = v32139;
                                                    v5207 = v4202;
                                                    v31923 = v4212;
                                                    v5209 = v4206;
                                                    v31924 = v4209;
#else
                                                    v5201 = v4213;
                                                    v5202 = v4089;
                                                    v5203 = v4282;
                                                    v5204 = v4098;
                                                    v5205 = v4086;
                                                    v5206 = v4200;
                                                    v5207 = v4202;
                                                    v5208 = v4212;
                                                    v5209 = v4209;
                                                    v5210 = v4206;
#endif
                                                    v5211 = v4449.x;
                                                    v5212 = v4449.y;
                                                    v5213 = v4449.z;
                                                    v5214 = v4279;
                                                    v5215 = v4280;
                                                    v5216 = v4281;
                                                    v5217 = v4362.x;
                                                    v5218 = v4362.y;
                                                    v5219 = v4362.z;
                                                } else {
                                                    v5200 = v4081;
#ifdef SCATTER_LAYER
                                                    v5201 = v4282;
                                                    v5202 = v4213;
                                                    v5203 = v4089;
                                                    v5204 = v4086;
                                                    v5205 = v4200;
                                                    v5206 = v4098;
                                                    v31921 = v32140;
                                                    v5208 = v32137;
                                                    v31922 = v32138;
                                                    v5210 = v32139;
                                                    v5207 = v4202;
                                                    v31923 = v4212;
                                                    v5209 = v4206;
                                                    v31924 = v4209;
#else
                                                    v5201 = v4213;
                                                    v5202 = v4089;
                                                    v5203 = v4282;
                                                    v5204 = v4098;
                                                    v5205 = v4086;
                                                    v5206 = v4200;
                                                    v5207 = v4202;
                                                    v5208 = v4212;
                                                    v5209 = v4209;
                                                    v5210 = v4206;
#endif
                                                    v5211 = 1.0f;
                                                    v5212 = 1.0f;
                                                    v5213 = 1.0f;
                                                    v5214 = v4279;
                                                    v5215 = v4280;
                                                    v5216 = v4281;
                                                    v5217 = 1.0f;
                                                    v5218 = 1.0f;
                                                    v5219 = 1.0f;
                                                }
                                            }
                                        } else {
#ifdef SCATTER_LAYER
                                            float v32142 = -v847;
                                            float v32143 = -v851;
                                            float v3734 = v3655 * v3655;
                                            uint v3739 = asuint(sqrt(abs(v3729)));
                                            float v32144 = v3730 * v3694;
                                            float v3744 = (v3734 == 0.0f) ? 0.0f : (v3734 * (1.0f / v3694));
                                            float v3783 = saturate(mad((-v32144), v32144, 1.0f));
#else
                                            float v3734 = v3655 * v3655;
                                            uint v3739 = asuint(sqrt(abs(v3729)));
                                            float v3744 = (v3734 == 0.0f) ? 0.0f : (v3734 * (1.0f / v3694));
#endif
                                            uint v3748 = (0.0f > v3729) ? (v3739 ^ 0x80000000u) : v3739;
                                            float v3753 = mad(v3292, v3708, mad(v3290, v3706, (v3291 * v3707)));
                                            float v3756 = sqrt(saturate(mad(rsqrt(v3744), 0.01010101f, -0.01010101f)));
                                            float4 v3757 = t2_10.SampleLevel(smp0, float2(mad(asfloat(v3748), 0.5f, 0.5f), v3756), 0.0f);
#ifdef SCATTER_LAYER
                                            float v3767 = -v845;
                                            float v3761 = mad(v3295, v874, mad(v3289, v870, (v3274 * v872)));
                                            float v3775 = mad(v32143, v3295, mad(v32142, v3289, (v3767 * v3274)));
                                            float v32145 = -v3274;
                                            float v3778 = mad(v3761, v872, v32145);
                                            float v3779 = mad(v3775, v3767, v32145);
                                            float v32146 = -v3289;
                                            float v32147 = mad(v3761, v870, v32146);
                                            float v32148 = mad(v3775, v32142, v32146);
                                            float v32149 = -v3295;
                                            float v32150 = mad(v3761, v874, v32149);
                                            float v32151 = mad(v3775, v32143, v32149);
                                            float v3789 = rsqrt(mad(v32150, v32150, mad(v32147, v32147, (v3778 * v3778))));
                                            float v32152 = rsqrt(mad(v32151, v32151, mad(v32148, v32148, (v3779 * v3779))));
                                            bool v32153 = v3655 == 0.0f;
                                            float v32154 = saturate((v32153 ? 0.0f : (v3789 * v3655)));
                                            float v32155 = saturate((v32153 ? 0.0f : (v32152 * v3655)));
                                            float v3776 = mad(v32154, v3778, v3274);
                                            float v32156 = mad(v32154, v32147, v3289);
                                            float v32157 = mad(v32154, v32150, v3295);
                                            float v32158 = mad(v32155, v3779, v3274);
                                            float v32159 = mad(v32155, v32148, v3289);
                                            float v32160 = mad(v32155, v32151, v3295);
                                            float v3791 = ((v3783 * v3783) * v3650) * saturate(mad(v3727, v3694, v3661.z));
                                            float v32161 = rsqrt(mad(v32157, v32157, mad(v32156, v32156, (v3776 * v3776))));
                                            float v3794 = (v3441.z * v3744) * v3791;
                                            float v3799 = mad((-v3300), v3708, (-mad(v3302, v3706, (v3301 * v3707))));
                                            float v32162 = rsqrt(max(mad(v32160, v32160, mad(v32159, v32159, (v32158 * v32158))), 1.1754944e-38f));
                                            float v3795 = mad(v3311, v3708, mad(v3309, v3706, (v3310 * v3707)));
                                            float v3802 = (v32157 == 0.0f) ? 0.0f : (v32157 * v32161);
                                            float v3805 = (v3776 == 0.0f) ? 0.0f : (v3776 * v32161);
                                            float v3808 = (v32156 == 0.0f) ? 0.0f : (v32156 * v32161);
                                            float v3809 = (v32161 * v32161) * v3791;
                                            float v32163 = v32160 * v32162;
                                            float v32164 = v32158 * v32162;
                                            float v32165 = v32159 * v32162;
#else
                                            float v3761 = mad(v3295, v874, mad(v3289, v870, (v3274 * v872)));
                                            float v3763 = mad(v3761, v872, (-v3274));
                                            float v3765 = mad(v3761, v870, (-v3289));
                                            float v3767 = mad(v3761, v874, (-v3295));
                                            float v3771 = rsqrt(mad(v3767, v3767, mad(v3765, v3765, (v3763 * v3763))));
                                            float v3775 = saturate(((v3655 == 0.0f) ? 0.0f : (v3771 * v3655)));
                                            float v3776 = mad(v3775, v3763, v3274);
                                            float v3777 = v3730 * v3694;
                                            float v3778 = mad(v3775, v3765, v3289);
                                            float v3779 = mad(v3775, v3767, v3295);
                                            float v3783 = saturate(mad((-v3777), v3777, 1.0f));
                                            float v3789 = rsqrt(mad(v3779, v3779, mad(v3778, v3778, (v3776 * v3776))));
                                            float v3791 = ((v3783 * v3783) * v3650) * saturate(mad(v3727, v3694, v3661.z));
                                            float v3794 = (v3441.z * v3744) * v3791;
                                            float v3795 = mad(v3311, v3708, mad(v3309, v3706, (v3310 * v3707)));
                                            float v3799 = mad((-v3300), v3708, (-mad(v3302, v3706, (v3301 * v3707))));
                                            float v3802 = (v3779 == 0.0f) ? 0.0f : (v3779 * v3789);
                                            float v3805 = (v3776 == 0.0f) ? 0.0f : (v3776 * v3789);
                                            float v3808 = (v3778 == 0.0f) ? 0.0f : (v3778 * v3789);
                                            float v3809 = (v3789 * v3789) * v3791;
#endif
                                            float v3875, v3876, v3877;
                                            // Both maps use the same projected direction and face tie breaks.
                                            float3 cubeDirection = 0.0f;
                                            if (v3712 || v3713) cubeDirection = lightCubeDirection(v3795, v3799, v3753);
                                            if (v3712) {
                                                TextureCube<float4> v3848 = ResourceDescriptorHeap[min(v3701, 606782u)];
                                                float4 v3870 = v3848.SampleLevel(smp0, cubeDirection, 0.0f);
                                                v3875 = v3870.x;
                                                v3876 = v3870.y;
                                                v3877 = v3870.z;
                                            } else {
                                                v3875 = 1.0f;
                                                v3876 = 1.0f;
                                                v3877 = 1.0f;
                                            }
#ifdef SCATTER_LAYER
                                            float v32166 = v3794 * v3757.y;
#endif
                                            float v3878 = v3794 * v3757.x;
                                            if (v3713) {
                                                TextureCube<float4> v3924 = ResourceDescriptorHeap[min(v3702, 606782u)];
                                                float4 v3946 = v3924.SampleLevel(smp2, cubeDirection, (4e+01f * v3655));
                                                float v3952 = mad((v3707 - v3805), v3248, v3805);
                                                float v3953 = mad((v3706 - v3808), v3248, v3808);
                                                float v3954 = mad((v3708 - v3802), v3248, v3802);
                                                float v3957 = mad(v3954, v3295, mad(v3953, v3289, (v3952 * v3274)));
                                                float v3960 = v3957 - (sqrt(mad(v3957, v3957, ((v3655 * v3655) - v3694))));
                                                float v3961 = mad(v3960, v3952, (-v3274));
                                                float v3962 = mad(v3960, v3954, (-v3295));
                                                float v3963 = mad(v3960, v3953, (-v3289));
                                                float v3970 = mad(v3300, v3962, mad(v3302, v3963, (v3301 * v3961)));
                                                float v3971 = mad(v3311, v3962, mad(v3309, v3963, (v3310 * v3961)));
                                                float v3972 = mad(v3292, v3962, mad(v3290, v3963, (v3291 * v3961)));
                                                float v3973 = -v3971;
                                                float v3974 = -v3972;
                                                float4 v4028 = v3924.SampleLevel(smp2, lightCubeDirection(v3973, v3970, v3974), v3726);
#ifdef SCATTER_LAYER
                                                v4918 = v3878;
                                                v4919 = v3809;
                                                v4920 = v3794;
                                                v4921 = v32166;
                                                v4922 = v32164;
                                                v4923 = v32165;
                                                v4924 = v32163;
                                                v31971 = v32161;
                                                v31972 = v3802;
                                                v31973 = v3808;
                                                v31974 = v3805;
#else
                                                v4918 = v3809;
                                                v4919 = v3878;
                                                v4920 = v3794;
                                                v4921 = v3789;
                                                v4922 = v3802;
                                                v4923 = v3805;
                                                v4924 = v3808;
#endif
                                                v4925 = v4028.x;
                                                v4926 = v4028.y;
                                                v4927 = v4028.z;
                                                v4928 = v3875;
                                                v4929 = v3876;
                                                v4930 = v3877;
                                                v4931 = v3946.x;
                                                v4932 = v3946.y;
                                                v4933 = v3946.z;
                                            } else {
#ifdef SCATTER_LAYER
                                                v4918 = v3878;
                                                v4919 = v3809;
                                                v4920 = v3794;
                                                v4921 = v32166;
                                                v4922 = v32164;
                                                v4923 = v32165;
                                                v4924 = v32163;
                                                v31971 = v32161;
                                                v31972 = v3802;
                                                v31973 = v3808;
                                                v31974 = v3805;
#else
                                                v4918 = v3809;
                                                v4919 = v3878;
                                                v4920 = v3794;
                                                v4921 = v3789;
                                                v4922 = v3802;
                                                v4923 = v3805;
                                                v4924 = v3808;
#endif
                                                v4925 = 1.0f;
                                                v4926 = 1.0f;
                                                v4927 = 1.0f;
                                                v4928 = v3875;
                                                v4929 = v3876;
                                                v4930 = v3877;
                                                v4931 = 1.0f;
                                                v4932 = 1.0f;
                                                v4933 = 1.0f;
                                            }
                                            v5200 = v3694;
                                            v5201 = v4918;
#ifdef SCATTER_LAYER
                                            v5202 = v4919;
                                            v5203 = v3706;
                                            v5204 = v3707;
                                            v5205 = v4920;
                                            v5206 = v3708;
                                            v31921 = v4921;
                                            v5208 = v4922;
                                            v31922 = v4923;
                                            v5210 = v4924;
                                            v5207 = v31971;
                                            v31923 = v31972;
                                            v5209 = v31973;
                                            v31924 = v31974;
#else
                                            v5202 = v3706;
                                            v5203 = v4919;
                                            v5204 = v3708;
                                            v5205 = v3707;
                                            v5206 = v4920;
                                            v5207 = v4921;
                                            v5208 = v4922;
                                            v5209 = v4923;
                                            v5210 = v4924;
#endif
                                            v5211 = v4925;
                                            v5212 = v4926;
                                            v5213 = v4927;
                                            v5214 = v4928;
                                            v5215 = v4929;
                                            v5216 = v4930;
                                            v5217 = v4931;
                                            v5218 = v4932;
                                            v5219 = v4933;
                                        }
                                    }
                                    float v5232 = 0.003921569f * float(((v3444 >> 9u) & 255u));
                                    float v5235 = f16tof32((0x7fe0u & (v3221.z << 5u)));
#ifdef SCATTER_LAYER
                                    float v5236 = mad(v5232, (-1.0f + v5219), 1.0f);
                                    float v5237 = mad(v5232, (-1.0f + v5218), 1.0f);
#else
                                    float v5236 = mad(v5232, (-1.0f + v5218), 1.0f);
                                    float v5237 = mad(v5232, (-1.0f + v5219), 1.0f);
#endif
                                    float v5238 = mad(v5232, (-1.0f + v5217), 1.0f);
                                    float4 v5244 = asfloat(t2_2.Load4((((0x1ffu & lightParams.x) << 4u) + ((viewShifts >> 24u) & 12u))));
                                    float v5249 = v5244.x * v5244.w;
                                    float v5250 = v5244.y * v5244.w;
                                    float v5251 = v5244.z * v5244.w;
                                    float v5296, v5297, v5298, v5299;
                                    if (v3712) {
                                        uint v5254 = v3221.x & 0xffffffu;
                                        float v5275, v5276, v5277;
                                        if (v5254 == 0u) {
                                            v5275 = v5214;
                                            v5276 = v5215;
                                            v5277 = v5216;
                                        } else {
                                            float v5263 = 1.0f - v5215;
                                            float v5271 = saturate(mad(0.003921569f, float(((v5254 >> 8u) & 255u)), v5263)) * v5214;
                                            float v5272 = saturate(mad(0.003921569f, float((v5254 >> 16u)), v5263)) * v5214;
                                            v5275 = (saturate(mad(0.003921569f, float((v3221.x & 255u)), v5263)) * v5214);
                                            v5276 = v5271;
                                            v5277 = v5272;
                                        }
                                        float v5283 = saturate(mad(f16tof32(asuint(v3661.y)), v5200, v3643.y));
                                        float v5285 = mad(v5283, (1.0f - v5275), v5275);
                                        float v5286 = mad(v5283, (1.0f - v5276), v5276);
                                        float v5287 = mad(v5283, (1.0f - v5277), v5277);
                                        float v5289 = v5249 * v5285;
                                        float v5291 = v5250 * v5286;
                                        float v5292 = v5251 * v5287;
                                        v5296 = ((0.33333334f * v5235) * ((v5285 + v5286) + v5287));
#ifdef SCATTER_LAYER
                                        v5297 = v5289;
                                        v5298 = v5291;
                                        v5299 = v5292;
                                    } else {
                                        v5296 = v5235;
                                        v5297 = v5249;
                                        v5298 = v5250;
                                        v5299 = v5251;
#else
                                        v5297 = v5292;
                                        v5298 = v5291;
                                        v5299 = v5289;
                                    } else {
                                        v5296 = v5235;
                                        v5297 = v5251;
                                        v5298 = v5250;
                                        v5299 = v5249;
#endif
                                    }
                                    float v5300 = sqrt(v3694);
                                    bool v5307 = 1u == ((lightFlags >> 18u) & 1u);
                                    float v5313 = v841 ? min((max(0.1f, ((1.0f / max(0.0001f, v3708)) * v324))), v5300) : v5300;
                                    bool v5314 = v5307 || v841;
#ifdef SCATTER_LAYER
                                    float v5324 = v5314 ? (exp2(((-1.442695f * asfloat(v791)) * v5313))) : 1.0f;
                                    float v5326 = v5314 ? (exp2(((-1.442695f * asfloat(v792)) * v5313))) : 1.0f;
                                    float v5328 = v5314 ? (exp2(((-1.442695f * asfloat(v793)) * v5313))) : 1.0f;
#else
                                    float v5324 = v5314 ? (exp2(((-1.442695f * asfloat(v794)) * v5313))) : 1.0f;
                                    float v5326 = v5314 ? (exp2(((-1.442695f * asfloat(v795)) * v5313))) : 1.0f;
                                    float v5328 = v5314 ? exp2(((-1.442695f * v796) * v5313)) : 1.0f;
#endif
                                    bool v5329 = !v841;
                                    float v5655, v5656, v5657;
                                    if (v5307 ? v841 : v5329) {
                                        v5655 = v5328;
                                        v5656 = v5326;
                                        v5657 = v5324;
                                    } else {
                                        float v5628, v5629, v5630, v5631, v5632, v5633;
                                        if (v5307 || v5329) {
                                            float v5626 = v5307 ? -1.0f : 1.0f;
                                            v5628 = v5328;
                                            v5629 = v5326;
                                            v5630 = v5324;
                                            v5631 = v5626;
                                            v5632 = 0.0f;
                                            v5633 = 0.0f;
                                        } else {
                                            float4 v5335 = asfloat(cb128[(120u + rootOffset)]);
                                            float v5339 = v1265 - v5335.x;
                                            float v5340 = v1266 - v5335.y;
                                            float v5341 = v5335.z * v5339;
                                            float v5344 = v5335.z * v5340;
                                            float v5347 = max(abs(mad(v5339, v5335.z, -0.5f)), abs(mad(v5340, v5335.z, -0.5f)));
                                            float v5350 = saturate((19.999996f * (-0.45f + v5347)));
                                            float v5366, v5367, v5368;
                                            if (1.0f > v5350) {
                                                float4 v5354 = t2_14.SampleLevel(smp1, float2(v5341, v5344), 0.0f);
                                                float v5357 = mad(v5354.y, 2.0f, -1.0f);
                                                float v5358 = mad(v5354.x, 2.0f, -1.0f);
                                                v5366 = sqrt(max(0.0001f, mad((-v5358), v5358, mad((-v5357), v5357, 1.0f))));
                                                v5367 = v5358;
                                                v5368 = v5357;
                                            } else {
                                                v5366 = 1.0f;
                                                v5367 = 0.0f;
                                                v5368 = 0.0f;
                                            }
                                            float v5372 = mad((-v5367), v5350, v5367);
                                            float v5374 = mad((-v5368), v5350, v5368);
                                            float4 v5377 = asfloat(cb128[(118u + rootOffset)]);
                                            float4 v5380 = asfloat(cb128[(119u + rootOffset)]);
                                            uint4 v5383 = cb128[(120u + rootOffset)];
                                            float v5388 = v5377.z * v5313;
                                            bool v5394 = ((v5383.w >> 1u) & 1u) == 1u;
                                            float v5395 = mad(5e+02f, saturate(((0.1f * v831) * asfloat(cb128[(171u + rootOffset)]).w)), 1.0f) * v5313;
                                            float v5396 = v5394 ? mad((1.0f - v5366), v5350, v5366) : 1.0f;
                                            float v5397 = v5394 ? v5372 : 0.0f;
                                            float v5398 = v5394 ? v5374 : 0.0f;
                                            float v5406;
                                            if (v5380.z <= 0.0f) {
                                                v5406 = v5388;
                                            } else {
                                                v5406 = ((1.0f / max(0.0001f, (v5380.z * v5313))) + v5388);
                                            }
                                            float v5613, v5614, v5615;
                                            if ((0.0f < v5406) || (0.0f > v5406)) {
                                                float v5412 = mad(v5313, v3706, v1265);
                                                float v5413 = mad(v5313, v3707, v1266);
                                                uint v5415 = (viewShifts & 3u) << 2u;
                                                float3 v5417 = asfloat(scene.Load3((0x344u + v5415)));
                                                float4 v5422 = asfloat(cb128[(172u + rootOffset)]);
#ifdef SCATTER_LAYER
                                                float v5430 = 1.0f / (v5417.z - v5417.x);
                                                float v5427 = v5413 - v5417.y;
                                                float v5426 = v5412 - v5417.x;
                                                float v5428 = 0.1f * v5422.x;
                                                float v5433 = (v5426 == 0.0f) ? 0.0f : (v5426 * v5430);
                                                float v5436 = (v5427 == 0.0f) ? 0.0f : (v5427 * v5430);
                                                float v5429 = 0.1f * v5422.y;
#else
                                                float v5426 = v5412 - v5417.x;
                                                float v5427 = v5413 - v5417.y;
                                                float v5428 = 0.1f * v5422.x;
                                                float v5429 = 0.1f * v5422.y;
                                                float v5430 = 1.0f / (v5417.z - v5417.x);
                                                float v5433 = (v5426 == 0.0f) ? 0.0f : (v5426 * v5430);
                                                float v5436 = (v5427 == 0.0f) ? 0.0f : (v5427 * v5430);
#endif
                                                float v5465, v5466, v5467;
                                                if ((v5436 == saturate(v5436)) && (v5433 == saturate(v5433))) {
                                                    float4 v5450 = t2_13.SampleLevel(smp0, float2(v5433, v5436), 0.0f);
                                                    float v5457 = saturate((5.0f * (1.0f - max(abs(mad(v5433, 2.0f, -1.0f)), abs(mad(v5436, 2.0f, -1.0f))))));
                                                    float v5462 = mad(mad(v5450.y, 2.0f, (-1.0f - v5429)), v5457, v5429);
                                                    float v5463 = mad((-0.5f + v5450.z), v5457, 0.5f);
                                                    v5465 = mad(mad(v5450.x, 2.0f, (-1.0f - v5428)), v5457, v5428);
                                                    v5466 = v5462;
                                                    v5467 = v5463;
                                                } else {
                                                    v5465 = v5428;
                                                    v5466 = v5429;
                                                    v5467 = 0.5f;
                                                }
                                                bool v5476 = (1u & v5383.w) == 1u;
                                                float v5483 = saturate(mad(saturate((v5377.x * v5467)), (-1.0f + v5406), 1.0f));
                                                float v5484 = v5377.y * v5466;
                                                float v5485 = v5377.y * v5465;
                                                float4 v5487 = asfloat(cb128[(121u + rootOffset)]);
                                                float4 v5491 = asfloat(cb128[(117u + rootOffset)]);
                                                float v5494 = v5476 ? v5374 : 0.0f;
                                                float v5497 = asfloat(scene.Load((0x608u + v5415)));
                                                float v5499 = v5476 ? v5372 : 0.0f;
                                                uint v5502 = 1u + asuint(int((v5487.y * sqrt(mad(v262, v262, mad(v556, v556, (v557 * v557)))))));
#ifdef SCATTER_LAYER
                                                float v5506 = 0.09947184f * v5497;
                                                float v5509 = 0.013333334f * (v5506 + mad(v5487.x, v5494, v5413));
                                                float v5505 = max(log2(float(asint(v5502))), log2(mad(v5395, v5377.w, 1.0f)));
#else
                                                float v5505 = max(log2(float(asint(v5502))), log2(mad(v5395, v5377.w, 1.0f)));
                                                float v5506 = 0.09947184f * v5497;
                                                float v5509 = 0.013333334f * (v5506 + mad(v5487.x, v5494, v5413));
#endif
                                                float v5510 = 0.013333334f * (v5506 + mad(v5487.x, v5499, v5412));
                                                float4 v5511 = t2_12.SampleLevel(smp2, float2(v5510, v5509), 0.0f);
                                                float v5514 = mad(v5511.y, 0.6f, -0.3f);
                                                float v5515 = mad(v5497, 0.15915494f, mad(v5511.y, 2.0f, -1.0f));
                                                uint v5518 = uint(v5515);
                                                float v5519 = mad(v5487.x, v5499, (v5514 + v5412));
                                                float v5520 = mad(v5487.x, v5494, (v5514 + v5413));
                                                float v5521 = frac(v5515);
                                                float v5523 = (v5521 >= 1.0f) ? 0.99999994f : v5521;
                                                uint v5526 = 0xc083c5u * ((1u + v5518) & 0xffffffu) + 0x3c6ef35fu;
                                                uint v5528 = 0xc083c5u * (v5518 & 0xffffffu) + 0x3c6ef35fu;
                                                uint v5530 = 0xc083c5u * (v5526 & 0xffffffu) + 0x3c6ef35fu;
                                                uint v5532 = 0xc083c5u * (v5528 & 0xffffffu) + 0x3c6ef35fu;
                                                uint v5534 = 0xc083c5u * (v5530 & 0xffffffu) + v5526;
                                                uint v5536 = 0xc083c5u * (v5532 & 0xffffffu) + v5528;
                                                uint v5538 = 0xc083c5u * (v5534 & 0xffffffu) + v5530;
                                                uint v5540 = 0xc083c5u * (v5536 & 0xffffffu) + v5532;
                                                uint v5545 = (v5540 >> 12u) ^ v5540;
                                                uint v5547 = 0xc083c5u * (v5545 & 0xffffffu) + ((v5536 >> 12u) ^ v5536);
                                                uint v5549 = v5547 & 0xffffffu;
                                                uint v5550 = 0xc083c5u * v5549 + v5545;
                                                float v5559 = mad(5.9604645e-08f, float((v5549 ^ (v5547 >> 12u))), (-(v5523 * v5485)));
                                                float v5561 = mad(5.9604645e-08f, float(((0xffffffu & v5550) ^ (v5550 >> 12u))), (-(v5523 * v5484)));
                                                float v5564 = mad(v5377.y, v5520, v5561);
                                                float4 v5567 = t2_11.SampleLevel(smp2, float2(mad(v5377.y, v5519, v5559), v5564), v5505);
                                                uint v5571 = (v5538 >> 12u) ^ v5538;
                                                float v5572 = -1.0f + v5523;
                                                uint v5574 = 0xc083c5u * (v5571 & 0xffffffu) + ((v5534 >> 12u) ^ v5534);
                                                uint v5577 = v5574 & 0xffffffu;
                                                uint v5578 = 0xc083c5u * v5577 + v5571;
                                                float v5584 = mad(5.9604645e-08f, float(((0xffffffu & v5578) ^ (v5578 >> 12u))), (-(v5572 * v5484)));
                                                float v5590 = mad(5.9604645e-08f, float((v5577 ^ (v5574 >> 12u))), (-(v5572 * v5485)));
                                                float v5591 = mad(v5377.y, v5519, v5590);
                                                float4 v5592 = t2_11.SampleLevel(smp2, float2(v5591, mad(v5377.y, v5520, v5584)), v5505);
                                                float v5598 = mad((v5592.y - v5567.y), v5523, v5567.y);
                                                float v5600 = mad((v5592.x - v5567.x), v5523, v5567.x);
                                                float v5602 = mad((v5592.z - v5567.z), v5523, v5567.z);
                                                float v5604 = -v5491.w;
                                                float v5609 = mad(mad(v5604, v5598, 1.0f), v5483, (v5491.w * v5598));
                                                float v5611 = mad(mad(v5604, v5602, 1.0f), v5483, (v5491.w * v5602));
                                                v5613 = mad(mad(v5604, v5600, 1.0f), v5483, (v5491.w * v5600));
                                                v5614 = v5611;
                                                v5615 = v5609;
                                            } else {
                                                v5613 = 1.0f;
                                                v5614 = 1.0f;
                                                v5615 = 1.0f;
                                            }
                                            float v5618 = (v5613 == 0.0f) ? 0.0f : (v5613 * v5324);
                                            float v5621 = (v5615 == 0.0f) ? 0.0f : (v5615 * v5326);
                                            v5628 = ((v5614 == 0.0f) ? 0.0f : (v5614 * v5328));
                                            v5629 = v5621;
                                            v5630 = v5618;
                                            v5631 = v5396;
                                            v5632 = v5397;
                                            v5633 = v5398;
                                        }
                                        float v5637 = max(0.0f, mad(v5631, v3708, mad(v5632, v3706, (v5633 * v3707))));
                                        float v5649;
                                        if (v5307 ? false : v841) {
                                            float v5643 = 1.0f - v5637;
                                            float v5644 = v5643 * v5643;
                                            v5649 = mad(((v5644 * v5644) * v5643), -0.98f, 0.98f);
                                        } else {
                                            v5649 = ((v5637 * v5637) * v5637);
                                        }
                                        float v5650 = v5649 * v5630;
                                        float v5651 = v5649 * v5629;
                                        v5655 = (v5649 * v5628);
                                        v5656 = v5651;
                                        v5657 = v5650;
                                    }
#ifdef SCATTER_LAYER
                                    float v5658 = v31924 - v845;
                                    float v5659 = v5209 - v847;
                                    float v5660 = v31923 - v851;
                                    float v32167 = v5657 * v5297;
                                    float v5681 = v5655 * v5299;
                                    float v5665 = v5204 - v845;
                                    float v5666 = v5656 * v5298;
                                    float v32168 = v5206 - v851;
                                    float v5679 = rsqrt(max(mad(v5660, v5660, mad(v5659, v5659, (v5658 * v5658))), 1.1754944e-38f));
                                    float v32169 = mad((-v851), v5210, (mad((-v847), v31922, ((-v845) * v5208))));
                                    float v5686 = mad(v168, v5206, mad(v170, v5203, (v169 * v5204)));
                                    float v5689 = v5679 * v5658;
                                    float v5691 = v5679 * v5659;
                                    float v5692 = v5679 * v5660;
                                    float v32170 = v5203 - v847;
                                    float v32171 = mad(v168, v5692, mad(v170, v5691, (v169 * v5689)));
                                    float v32172 = rsqrt(max(mad(v32168, v32168, mad(v32170, v32170, (v5665 * v5665))), 1.1754944e-38f));
                                    float v5700 = mad(v31923, v5692, mad(v5209, v5691, (v31924 * v5689)));
                                    float v32173 = mad(v5206, (v32172 * v32168), mad(v5203, (v32172 * v32170), (v5204 * (v32172 * v5665))));
                                    float v5697 = f16tof32((v3221.z >> 16u)) * v5207;
                                    float v32174 = float(((v31920 >> 16u) & 255u)) * (0.003921569f * v31921);
                                    float v5701 = mad(v168, v31923, mad(v170, v5209, (v169 * v31924)));
                                    float v32175 = (v5244.w * v5201) * v5296;
                                    float v5712, v5713, v5714, v5715, v5716, v5717;
                                    if (v3713) {
                                        float v5706 = v5666 * v5237;
                                        float v5707 = v5681 * v5236;
                                        float v5708 = v32167 * v5211;
                                        float v5709 = v5666 * v5212;
                                        float v5710 = v5681 * v5213;
                                        v5712 = (v32167 * v5238);
#else
                                    float v5658 = v5205 - v845;
                                    float v5659 = v5209 - v845;
                                    float v5660 = v5210 - v847;
                                    float v5661 = v5202 - v847;
                                    float v5662 = v5208 - v851;
                                    float v5665 = v5204 - v851;
                                    float v5666 = v5657 * v5299;
                                    float v5667 = v5656 * v5298;
                                    float v5679 = rsqrt(max(mad(v5665, v5665, mad(v5661, v5661, (v5658 * v5658))), 1.1754944e-38f));
                                    float v5681 = v5655 * v5297;
                                    float v5682 = (v5244.w * v5203) * v5296;
                                    float v5683 = mad(v168, v5204, mad(v170, v5202, (v169 * v5205)));
                                    float v5685 = rsqrt(max(mad(v5662, v5662, mad(v5660, v5660, (v5659 * v5659))), 1.1754944e-38f));
                                    float v5686 = mad(v168, v5208, mad(v170, v5210, (v169 * v5209)));
                                    float v5689 = v5685 * v5659;
                                    float v5691 = v5685 * v5660;
                                    float v5692 = v5685 * v5662;
                                    float v5697 = f16tof32((v3221.z >> 16u)) * v5207;
                                    float v5700 = mad(v5204, (v5679 * v5665), mad(v5202, (v5679 * v5661), (v5205 * (v5679 * v5658))));
                                    float v5701 = mad(v168, v5692, mad(v170, v5691, (v169 * v5689)));
                                    float v5702 = mad(v5208, v5692, mad(v5210, v5691, (v5209 * v5689)));
                                    float v5712, v5713, v5714, v5715, v5716, v5717;
                                    if (v3713) {
                                        float v5706 = v5667 * v5236;
                                        float v5707 = v5681 * v5237;
                                        float v5708 = v5666 * v5211;
                                        float v5709 = v5667 * v5212;
                                        float v5710 = v5681 * v5213;
                                        v5712 = (v5666 * v5238);
#endif
                                        v5713 = v5706;
                                        v5714 = v5707;
                                        v5715 = v5708;
                                        v5716 = v5709;
                                        v5717 = v5710;
                                    } else {
#ifdef SCATTER_LAYER
                                        v5712 = v32167;
                                        v5713 = v5666;
                                        v5714 = v5681;
                                        v5715 = v32167;
                                        v5716 = v5666;
                                        v5717 = v5681;
                                    }
                                    float v5718 = saturate(v5686);
                                    float v5719 = saturate(v32171);
                                    float v5720 = saturate(v5700);
                                    float v5721 = saturate(v32173);
                                    float v5722 = saturate(v5701);
#else
                                        v5712 = v5666;
                                        v5713 = v5667;
                                        v5714 = v5681;
                                        v5715 = v5666;
                                        v5716 = v5667;
                                        v5717 = v5681;
                                    }
                                    float v5718 = saturate(v5683);
                                    float v5719 = saturate(v5686);
                                    float v5720 = saturate(v5700);
                                    float v5721 = saturate(v5701);
                                    float v5722 = saturate(v5702);
#endif
                                    float v5725 = mad(0.0721f, v5717, mad(0.2125f, v5715, (0.7154f * v5716)));
                                    float v5729 = mad((v5725 - v5715), v960, v5715);
                                    float v5730 = mad((v5725 - v5716), v960, v5716);
                                    float v5731 = mad((v5725 - v5717), v960, v5717);
                                    v5733 = v5201;
#ifdef SCATTER_LAYER
                                    v5734 = v5202;
                                    v5735 = v5205;
                                    v5736 = v32175;
                                    v5737 = v32174;
                                    v5738 = v5712;
                                    v5739 = v5713;
                                    v5740 = v5714;
                                    v5741 = v5697;
                                    v5742 = v5729;
                                    v31917 = v5730;
                                    v5744 = v5731;
                                    v5743 = v5722;
                                    v5746 = v5720;
                                    v5747 = v5719;
                                    v5748 = v32169;
                                    v31918 = v5721;
                                    v31919 = v5718;
#else
                                    v5734 = v5203;
                                    v5735 = v5206;
                                    v5736 = v5712;
                                    v5737 = v5713;
                                    v5738 = v5714;
                                    v5739 = v5682;
                                    v5740 = v5729;
                                    v5741 = v5730;
                                    v5742 = v5731;
                                    v5743 = v5719;
                                    v5744 = v5697;
                                    v5745 = v5722;
                                    v5746 = v5720;
                                    v5747 = v5718;
                                    v5748 = v5721;
#endif
                                } else {
                                    v5733 = 0.0f;
                                    v5734 = 0.0f;
                                    v5735 = 0.0f;
                                    v5736 = 0.0f;
                                    v5737 = 0.0f;
                                    v5738 = 0.0f;
                                    v5739 = 0.0f;
                                    v5740 = 0.0f;
                                    v5741 = 0.0f;
                                    v5742 = 0.0f;
#ifdef SCATTER_LAYER
                                    v31917 = 0.0f;
                                    v5744 = 0.0f;
                                    v5743 = 0.0f;
                                    v5746 = 0.0f;
                                    v5747 = 0.0f;
                                    v5748 = 0.0f;
                                    v31918 = 0.0f;
                                    v31919 = 0.0f;
#else
                                    v5743 = 0.0f;
                                    v5744 = 0.0f;
                                    v5745 = 0.0f;
                                    v5746 = 0.0f;
                                    v5747 = 0.0f;
                                    v5748 = 0.0f;
#endif
                                }
                            } else {
                                v5733 = 0.0f;
                                v5734 = 0.0f;
                                v5735 = 0.0f;
                                v5736 = 0.0f;
                                v5737 = 0.0f;
                                v5738 = 0.0f;
                                v5739 = 0.0f;
                                v5740 = 0.0f;
                                v5741 = 0.0f;
                                v5742 = 0.0f;
#ifdef SCATTER_LAYER
                                v31917 = 0.0f;
                                v5744 = 0.0f;
                                v5743 = 0.0f;
                                v5746 = 0.0f;
                                v5747 = 0.0f;
                                v5748 = 0.0f;
                                v31918 = 0.0f;
                                v31919 = 0.0f;
                            }
                            if (0.0f < v5735) {
                                float v5752 = 1.0f - v2321;
                                float v5753 = 1.0f - v31919;
                                float v5755 = v31918 * v31918;
                                float v5756 = v5752 * v5752;
                                float v5757 = v5753 * v5753;
                                float v5758 = v5757 * v5757;
                                float v32176 = (v5756 * v5756) * v5752;
                                float v32177 = v3245 + v3245;
                                float v32178 = v5758 * v5753;
                                float v32179 = mad((mad(v5755, v32177, -1.0f) * v32176), v32178, mad(v5758, v5753, v32176));
                                float v32180 = (0.0f == v31865) ? mad(v3245, 0.5f, -1.0f) : -0.5f;
                                float v32181 = mad(v32178, v32180, 1.0f) * mad(v32180, v32176, 1.0f);
                                float v32182 = mad(-0.10750864f, v3245, 0.31830987f) * mad(v32179, (v5755 * v32177), v32181);
                                float v32183, v32184, v32185, v32186, v32187;
                                if (0.0f < v31865) {
                                    float v32188 = v31880 * v881;
                                    float v32189 = 1.0f / exp2((1.5f * log2(mad((1.8f * v31879), v5748, mad(v31881, v31881, 1.0f)))));
                                    float v32190 = mad(mad((-v31881), v31881, 1.0f), v32189, 2.0f);
                                    float v32191 = v31880 * v882;
                                    float v32192 = (((0.31830987f * v31865) * mad(-0.8283803f, v31879, 1.0f)) * v32181) * v32190;
                                    float v32193 = v31880 * v883;
                                    v32183 = (v32182 * v31880);
                                    v32184 = v32191;
                                    v32185 = v32188;
                                    v32186 = v32193;
                                    v32187 = v32192;
                                } else {
                                    v32183 = v32182;
                                    v32184 = v882;
                                    v32185 = v881;
                                    v32186 = v883;
                                    v32187 = 0.0f;
                                }
                                float v5763 = v5747 * v3245;
                                float v5765 = v3245 * v3245;
                                float v32194 = (0.001f + v5746) * v5765;
                                float v5790 = mad(mad(v5743, 4.51786f, -13.70343f), v5743, 15.88844f);
                                float v5783 = v3245 * (1.0f / mad(v5763, v5763, mad((-v5747), v5747, 1.0f)));
                                float v5789 = mad(mad(mad(v3245, 0.73343f, -2.61748f), v3245, 2.77203f), v3245, -0.20276f);
                                float v32195 = mad((0.25f * v5741), mad(3.0f, v3245, v5741), v32194);
                                float v5797 = mad(sqrt(mad((v5743 * v5743), mad((-v3245), v3245, 1.0f), v5765)), v2321, (v5743 * v3246));
                                float v5799 = 1.0f - v5746;
                                float v5801 = mad(mad(v5790, v5743, -9.11368f), v5743, 3.09507f);
                                float v5805 = v5799 * v5799;
                                float v32196 = v32187 * v5737;
                                float v5820 = (v32194 == 0.0f) ? 0.0f : (v32194 * (1.0f / v32195));
                                float v5815 = (v5805 * v5805) * v5799;
                                float v5824 = mad(v5815, (v2343 - v916), v916);
                                float v5825 = (((v5783 * v5783) * (0.31830987f * v5743)) * ((1.0f / v5797) * 0.5f)) * v5820;
                                float v5826 = -1.0f + (1.0f / (mad((((-1.4594f * v3245) * v5789) * v5743), v5801, 1.0f)));
                                float v5822 = mad(v5815, (v2343 - v917), v917);
                                float v32197 = mad(v5815, (v2343 - v918), v918);
                                float v5835 = 1.0f - v5822;
                                float v5836 = 1.0f - v32197;
                                float v5840 = 1.0f - v5824;
                                float v5853 = mad(mad((v5835 * v32183), v5733, v32196), v5739, v3200);
                                float v32198 = mad(mad((v5836 * v32183), v5733, v32196), v5740, v3201);
                                float v5855 = mad((v5840 * v32185), v5736, v3203);
                                float v5856 = mad((v5835 * v32184), v5736, v3202);
                                float v5857 = mad((v5836 * v32186), v5736, v3199);
                                float v5858 = mad((v5742 * ((v5824 * v5825) * mad(v5826, v916, 1.0f))), v5734, v3196);
                                float v5859 = mad((v31917 * ((v5822 * v5825) * mad(v5826, v917, 1.0f))), v5734, v3197);
                                float v32199 = mad((v5744 * ((v32197 * v5825) * mad(v5826, v918, 1.0f))), v5734, v3198);
                                v5862 = mad(mad((v5840 * v32183), v5733, v32196), v5738, v3195);
                                v5863 = v5858;
                                v5864 = v5859;
                                v5865 = v32199;
                                v5866 = v5857;
                                v5867 = v5853;
                                v5868 = v32198;
                                v5869 = v5856;
#else
                                v5743 = 0.0f;
                                v5744 = 0.0f;
                                v5745 = 0.0f;
                                v5746 = 0.0f;
                                v5747 = 0.0f;
                                v5748 = 0.0f;
                            }
                            if (0.0f < v5735) {
                                float v5752 = 1.0f - v2321;
                                float v5753 = 1.0f - v5747;
                                float v5754 = v3245 + v3245;
                                float v5755 = v5746 * v5746;
                                float v5756 = v5748 * v3245;
                                float v5757 = v5752 * v5752;
                                float v5758 = v5753 * v5753;
                                float v5761 = mad(v3245, 0.5f, -1.0f);
                                float v5763 = v5758 * v5758;
                                float v5765 = v3245 * v3245;
                                float v5768 = (v5757 * v5757) * v5752;
                                float v5770 = v5763 * v5753;
                                float v5779 = mad((mad(v5755, v5754, -1.0f) * v5768), v5770, mad(v5763, v5753, v5768));
                                float v5782 = mad(v5770, v5761, 1.0f) * mad(v5761, v5768, 1.0f);
                                float v5783 = v3245 * (1.0f / mad(v5756, v5756, mad((-v5748), v5748, 1.0f)));
                                float v5786 = (0.001f + v5745) * v5765;
                                float v5789 = mad(mad(mad(v3245, 0.73343f, -2.61748f), v3245, 2.77203f), v3245, -0.20276f);
                                float v5790 = mad(mad(v5743, 4.51786f, -13.70343f), v5743, 15.88844f);
                                float v5797 = mad(sqrt(mad((v5743 * v5743), mad((-v3245), v3245, 1.0f), v5765)), v2321, (v5743 * v3246));
                                float v5798 = mad((0.25f * v5744), mad(3.0f, v3245, v5744), v5786);
                                float v5799 = 1.0f - v5745;
                                float v5801 = mad(mad(v5790, v5743, -9.11368f), v5743, 3.09507f);
                                float v5805 = v5799 * v5799;
                                float v5815 = (v5805 * v5805) * v5799;
                                float v5820 = (v5786 == 0.0f) ? 0.0f : (v5786 * (1.0f / v5798));
                                float v5822 = mad(v5815, (v2343 - v918), v918);
                                float v5823 = mad(v5815, (v2343 - v917), v917);
                                float v5824 = mad(v5815, (v2343 - v916), v916);
                                float v5825 = (((v5783 * v5783) * (0.31830987f * v5743)) * ((1.0f / v5797) * 0.5f)) * v5820;
                                float v5826 = -1.0f + (1.0f / (mad((((-1.4594f * v3245) * v5789) * v5743), v5801, 1.0f)));
                                float v5827 = 0.31830987f * (mad(-0.33774835f, v3245, 1.0f) * mad(v5779, (v5755 * v5754), v5782));
                                float v5835 = 1.0f - v5822;
                                float v5836 = 1.0f - v5824;
                                float v5840 = 1.0f - v5823;
                                float v5852 = mad((v5737 * v5734), (v5827 * v5840), v3202);
                                float v5853 = mad((v5736 * v5734), (v5827 * v5835), v3200);
                                float v5854 = mad((v5738 * v5734), (v5827 * v5836), v3199);
                                float v5855 = mad((v881 * v5835), v5739, v3203);
                                float v5856 = mad((v882 * v5840), v5739, v3201);
                                float v5857 = mad((v883 * v5836), v5739, v3198);
                                float v5858 = mad((v5740 * ((v5822 * v5825) * mad(v5826, v918, 1.0f))), v5733, v3197);
                                float v5859 = mad((v5741 * ((v5823 * v5825) * mad(v5826, v917, 1.0f))), v5733, v3196);
                                v5862 = mad((v5742 * ((v5824 * v5825) * mad(v5826, v916, 1.0f))), v5733, v3195);
                                v5863 = v5859;
                                v5864 = v5858;
                                v5865 = v5857;
                                v5866 = v5854;
                                v5867 = v5853;
                                v5868 = v5856;
                                v5869 = v5852;
#endif
                                v5870 = v5855;
                            } else {
                                v5862 = v3195;
                                v5863 = v3196;
                                v5864 = v3197;
                                v5865 = v3198;
                                v5866 = v3199;
                                v5867 = v3200;
                                v5868 = v3201;
                                v5869 = v3202;
                                v5870 = v3203;
                            }
                        } else {
                            v5862 = v3195;
                            v5863 = v3196;
                            v5864 = v3197;
                            v5865 = v3198;
                            v5866 = v3199;
                            v5867 = v3200;
                            v5868 = v3201;
                            v5869 = v3202;
                            v5870 = v3203;
                        }
                        if (v3204 == v3207) {
                            break;
                        }
                        uint v5873 = v3207 ^ v3204;
                        uint v5874 = v3194 + 1u;
                        if (v5874 < 128u) {
                            v3194 = v5874;
                            v3195 = v5862;
                            v3196 = v5863;
                            v3197 = v5864;
                            v3198 = v5865;
                            v3199 = v5866;
                            v3200 = v5867;
                            v3201 = v5868;
                            v3202 = v5869;
                            v3203 = v5870;
                            v3204 = v5873;
                            continue;
                        }
                        discard;
                        return output;
                    }
                    v5879 = v5862;
                    v5880 = v5863;
                    v5881 = v5864;
                    v5882 = v5865;
                    v5883 = v5866;
                    v5884 = v5867;
                    v5885 = v5868;
                    v5886 = v5869;
                    v5887 = v5870;
                }
                if (v3187 > v3172) {
                    break;
                }
                uint v5890 = v3176 + 1u;
                if (v5890 < 128u) {
                    v3176 = v5890;
#ifdef SCATTER_LAYER
                    v31913 = v5879;
                    v3177 = v5880;
                    v3178 = v5881;
                    v3179 = v5882;
                    v3180 = v5883;
                    v3181 = v5884;
                    v3182 = v5885;
                    v3183 = v5886;
#else
                    v3177 = v5879;
                    v3178 = v5880;
                    v3179 = v5881;
                    v3180 = v5882;
                    v3181 = v5883;
                    v3182 = v5884;
                    v3183 = v5885;
                    v3184 = v5886;
#endif
                    v3185 = v5887;
                    v3186 = v3187;
                    continue;
                }
                discard;
                return output;
            }
            v5896 = v5879;
            v5897 = v5880;
            v5898 = v5881;
#ifdef SCATTER_LAYER
            v31912 = v5882;
            v5899 = v5883;
            v5901 = v5884;
            v5900 = v5885;
            v5902 = v5886;
            v5904 = v5887;
        }
    } else {
        v5896 = v3155;
        v5897 = v3093;
        v5898 = v3094;
        v31912 = v3095;
        v5899 = 0.0f;
        v5901 = v3156;
        v5900 = v3157;
        v5902 = 0.0f;
        v5904 = 0.0f;
    }
    bool v5913 = 0xffffu == materialID;
    float v5914 = v2343 - v918;
    float v5915 = v2343 - v917;
    float v5916 = v2343 - v916;
#else
            v5899 = v5882;
            v5900 = v5883;
            v5901 = v5884;
            v5902 = v5885;
            v5903 = v5886;
            v5904 = v5887;
        }
    } else {
        v5896 = v3092;
        v5897 = v3093;
        v5898 = v3094;
        v5899 = 0.0f;
        v5900 = v3155;
        v5901 = v3156;
        v5902 = 0.0f;
        v5903 = v3157;
        v5904 = 0.0f;
    }
    bool v5913 = 0xffffu == materialID;
    float v5914 = v2343 - v916;
    float v5915 = v2343 - v917;
    float v5916 = v2343 - v918;
#endif
    float2 v5919 = asfloat(t2_7.Load2(((viewShifts >> 14u) & 12u)));
    float2 v5924 = asfloat(view.Load2((76u + (viewShifts & 12u))));
    float v5927 = v5924.x * v135;
    float v5928 = v5924.y * v140;
    float4 v5929 = t2_42.SampleLevel(smp1, float2(v2321, v858), 0.0f);
    float4 v5933 = t2_29.SampleLevel(smp4, float2(v5927, v5928), 0.0f);
    float4 v5937 = t2_40.SampleLevel(smp0, float2(v5927, v5928), 0.0f);
    float v5942 = v5919.x * v5933.y;
    float v5943 = v5919.x * v5933.x;
    float v5944 = -v5929.y;
    float v5949 = v5919.x * v5933.z;
    float v5954 = -1.0f + (1.0f / v5929.y);
    float v5955 = -v5929.x;
    float v5959 = mad(0.0721f, v5949, mad(0.2125f, v5943, (0.7154f * v5942)));
    float v5964 = -v5919.x;
#ifdef SCATTER_LAYER
    float v5978 = mad(v5954, v918, 1.0f) * mad(v5929.x, v5914, (v5929.y * v918));
    float v5980 = mad(v5954, v916, 1.0f) * mad(v5929.x, v5916, (v5929.y * v916));
    float v5983 = mad(v5954, v917, 1.0f) * mad(v5929.x, v5915, (v5929.y * v917));
    float v5984 = v5919.x * ((mad(v5955, v5914, mad(v5944, v918, 1.0f)) * v5929.z) * v5937.z);
    float v5985 = v5919.x * ((mad(v5955, v5915, mad(v5944, v917, 1.0f)) * v5929.z) * v5937.y);
    float v5986 = v5919.x * ((mad(v5955, v5916, mad(v5944, v916, 1.0f)) * v5929.z) * v5937.x);
    uint v5987 = (1u == (3u & v31847.y)) ? 1u : 0u;
#else
    float v5978 = mad(v5954, v916, 1.0f) * mad(v5929.x, v5914, (v5929.y * v916));
    float v5980 = mad(v5954, v918, 1.0f) * mad(v5929.x, v5916, (v5929.y * v918));
    float v5983 = mad(v5954, v917, 1.0f) * mad(v5929.x, v5915, (v5929.y * v917));
    float v5984 = v5919.x * ((mad(v5955, v5914, mad(v5944, v916, 1.0f)) * v5929.z) * v5937.z);
    float v5985 = v5919.x * ((mad(v5955, v5915, mad(v5944, v917, 1.0f)) * v5929.z) * v5937.y);
    float v5986 = v5919.x * ((mad(v5955, v5916, mad(v5944, v918, 1.0f)) * v5929.z) * v5937.x);
    uint v5987 = (1u == (3u & v58)) ? 1u : 0u;
#endif
    float v5988 = v5978 * mad(mad(v5964, v5933.z, v5959), v960, v5949);
    float v5989 = v5983 * mad(mad(v5933.y, v5964, v5959), v960, v5942);
    float v5990 = v5980 * mad(mad(v5933.x, v5964, v5959), v960, v5943);
    uint v6013;
    if (v5913) {
        v6013 = v5987;
    } else {
        v6013 = (((materialMeta >> 1u) & 1u) | v5987);
    }
    float v6070, v6071, v6072, v6073, v6074, v6075;
    if (0u != v6013) {
        uint v6024 = (viewShifts >> 6u) & 12u;
        float4 v6026 = asfloat(t1_132.Load4((144u + v6024)));
        float3 v6032 = asfloat(t1_132.Load3((164u + v6024)));
        float v6037 = asfloat(t1_132.Load((24u + v6024)));
        float3 v6039 = asfloat(t1_132.Load3(v6024));
        float v6051 = exp2(((v6026.w == 0.0f) ? 0.0f : (v6026.w * log2(saturate((1.0f - v2321))))));
        float v6054 = saturate(((v261 == 0.0f) ? 0.0f : (v261 * (1.0f / v6026.x))));
        float v6057 = saturate((v6032.z + v168)) * mad((v6026.z - v6026.y), v6054, v6026.y);
        float v6059 = v6037 * (v6057 * mad((v6032.y - v6032.x), v6051, v6032.x));
        float v6060 = v6039.x * v6059;
        float v6061 = v6039.y * v6059;
        float v6062 = v6039.z * v6059;
#ifdef SCATTER_LAYER
        float v6063 = mad(v6061, v5985, v5985);
        float v6064 = mad(v6062, v5984, v5984);
        float v6066 = mad(v6060, v5990, v5990);
        float v6067 = mad(v6061, v5989, v5989);
        float v6068 = mad(v6062, v5988, v5988);
        v6070 = mad(v6060, v5986, v5986);
        v6071 = v6067;
        v6072 = v6063;
        v6073 = v6064;
        v6074 = v6066;
        v6075 = v6068;
    } else {
        v6070 = v5986;
        v6071 = v5989;
        v6072 = v5985;
        v6073 = v5984;
        v6074 = v5990;
        v6075 = v5988;
    }
    float v6083 = (v1283 ? mad(v6070, v2318, v6070) : v6070) + v5896;
    float v6084 = (v1283 ? mad(v6072, v2318, v6072) : v6072) + v5901;
    float v6085 = (v1283 ? mad(v6073, v2318, v6073) : v6073) + v5900;
    float v6086 = v6074 + v5897;
    float v6088 = v6071 + v5898;
    float v6089 = v6075 + v31912;
    float v6093 = asfloat(t1_130.Load((0x228u + ((viewShifts >> 2u) & 12u))));
    float v6198, v6199, v6200;
    if ((v6093 <= 0.0f) || (6u == (7u & v31847.y))) {
        v6198 = v6089;
        v6199 = v6088;
        v6200 = v6086;
#else
        float v6063 = mad(v6060, v5986, v5986);
        float v6064 = mad(v6061, v5985, v5985);
        float v6066 = mad(v6060, v5990, v5990);
        float v6067 = mad(v6061, v5989, v5989);
        float v6068 = mad(v6062, v5988, v5988);
        v6070 = mad(v6062, v5984, v5984);
        v6071 = v6068;
        v6072 = v6067;
        v6073 = v6066;
        v6074 = v6064;
        v6075 = v6063;
    } else {
        v6070 = v5984;
        v6071 = v5988;
        v6072 = v5989;
        v6073 = v5990;
        v6074 = v5985;
        v6075 = v5986;
    }
    float v6083 = (v1283 ? mad(v6075, v2318, v6075) : v6075) + v5901;
    float v6084 = (v1283 ? mad(v6074, v2318, v6074) : v6074) + v5903;
    float v6085 = (v1283 ? mad(v6070, v2318, v6070) : v6070) + v5900;
    float v6086 = v6073 + v5898;
    float v6088 = v6072 + v5897;
    float v6089 = v6071 + v5896;
    float v6093 = asfloat(t1_130.Load((0x228u + ((viewShifts >> 2u) & 12u))));
    float v6198, v6199, v6200;
    if ((v6093 <= 0.0f) || (6u == (7u & v58))) {
        v6198 = v6088;
        v6199 = v6086;
        v6200 = v6089;
#endif
    } else {
        uint2 v6101 = v975.Load2((v972 + 0x210u));
        float4 v6110 = t2_43.Load(int3((uint((float(v6101.x) * v5927))), (uint((float(v6101.y) * v5928))), 0u));
        float v6114 = mad(v6110.y, 2.0f, -1.0f);
        float v6115 = mad(v6110.x, 2.0f, -1.0f);
        float v6116 = mad(v6110.z, 2.0f, -1.0f);
        float v6119 = mad(v6116, v6116, mad(v6115, v6115, (v6114 * v6114)));
        float v6121 = saturate(sqrt(v6119));
        if (1.0f > v6121) {
            float v6125 = rsqrt(v6119);
            float v6129 = -v6125;
            float v6136 = mad(mad(v6129, v6114, v169), v6121, ((v6114 == 0.0f) ? 0.0f : (v6125 * v6114)));
            float v6140 = mad(mad(v6129, v6115, v170), v6121, ((v6115 == 0.0f) ? 0.0f : (v6125 * v6115)));
            float3 v6142 = asfloat(v975.Load3((v972 + 68u)));
            float v6148 = mad(mad(v6129, v6116, v168), v6121, ((v6116 == 0.0f) ? 0.0f : (v6125 * v6116)));
            float v6153 = rsqrt(max(mad(v6148, v6148, mad(v6140, v6140, (v6136 * v6136))), 1.1754944e-38f));
            float v6157 = max(0.1f, v858);
#ifdef SCATTER_LAYER
            float v6165 = 1.0f / (v6142.z - v6142.y);
            uint v6166 = asuint(v6165);
            float v6163 = abs((v6157 - v6121));
            float v6164 = mad((v6148 * v6153), v874, (mad((v6140 * v6153), v870, ((v6136 * v6153) * v872))));
#else
            float v6163 = abs((v6157 - v6121));
            float v6164 = mad((v6148 * v6153), v874, (mad((v6140 * v6153), v870, ((v6136 * v6153) * v872))));
            float v6165 = 1.0f / (v6142.z - v6142.y);
            uint v6166 = asuint(v6165);
#endif
            float v6168 = mad(3.1415927f, (v6157 + v6121), mad(-3.1415927f, v6163, -0.0f));
            float v6169 = v6164 * (1.0f / max(0.0001f, v6121));
            float v6173 = mad((v6169 * v6169), -0.698131f, -0.872664f);
            float v6178 = -mad(v6173, v6169, mad(v6163, -3.1415927f, 1.5707964f));
            float v6186 = saturate((((v6178 == 0.0f) ? 0.0f : (v6178 * (1.0f / v6168))) + 1.0f)) - v6142.y;
            float v6191 = -1.0f + saturate((asfloat((isinf(v6165) ? (v6166 & 0x7fffffffu) : v6166)) * v6186));
            float v6192 = mad(max(0.0f, mad((-v6142.x), v858, v6093)), v6191, 1.0f);
            float v6193 = v6192 * v6086;
#ifdef SCATTER_LAYER
            float v6195 = v6192 * v6088;
            v6198 = (v6192 * v6089);
            v6199 = v6195;
            v6200 = v6193;
        } else {
            v6198 = v6089;
            v6199 = v6088;
            v6200 = v6086;
        }
    }
    float v6201 = v6200 + v5904;
    float v6202 = v6199 + v5902;
    float v6203 = v6198 + v5899;
#else
            float v6195 = v6192 * v6089;
            v6198 = (v6192 * v6088);
            v6199 = v6193;
            v6200 = v6195;
        } else {
            v6198 = v6088;
            v6199 = v6086;
            v6200 = v6089;
        }
    }
    float v6201 = v6199 + v5904;
    float v6202 = v6198 + v5902;
    float v6203 = v6200 + v5899;
#endif
    float v6303, v6304, v6305;
    if (v5913) {
        v6303 = v6201;
        v6304 = v6202;
        v6305 = v6203;
    } else {
        float v6215 = asfloat(v975.Load((v972 + 0x1ecu)));
        uint v6219 = (materialMeta >> 1u) & 0x1fffe0u;
        uint v6222 = (viewShifts >> 20u) & 12u;
        float v6229 = (1.0f - v6215) * (0.003921569f * float((materialMeta >> 24u)));
        if (0u != asuint(v6229)) {
            float v6236 = asfloat(materials.Load(((v6219 + 20u) + v6222)));
            float3 v6243 = asfloat(v975.Load3((v972 + ((14u + (14u & (materialMeta >> 2u))) << 4u))));
            float v6250 = asfloat(scene.Load((0x608u + ((viewShifts & 3u) << 2u))));
            float4 v6253 = asfloat(v975.Load4((v972 + 176u)));
            float3 v6257 = asfloat(v975.Load3((v972 + 208u)));
            float v6261 = mad(v6257.x, v261, v6257.y);
#ifndef SCATTER_LAYER
            float v6265 = saturate(((v6261 * v6261) * mad(-2.0f, v6261, 3.0f)));
#endif
            float v6267 = mad(v6253.x, v6250, (v6236 + v1265));
            float v6274 = mad(v6267, 0.15915494f, (-trunc((0.15915494f * v6267))));
            float v6280 = abs((sin(((v6274 - round(v6274)) * 6.2831855f))));
            float v6284 = v6280 * (1.0f / max(0.01f, mad(v6280, (1.0f - v6257.z), v6257.z)));
#ifdef SCATTER_LAYER
            float v6265 = saturate(((v6261 * v6261) * mad(-2.0f, v6261, 3.0f)));
#endif
            float v6295 = max(0.2f, mad(0.0721f, v6085, mad(0.2125f, v6083, (0.7154f * v6084))));
            float v6299 = mad((v6253.w * (((v6243.y * v6229) * v6284) * v6265)), v6295, v6202);
            float v6300 = mad((v6253.w * (((v6243.z * v6229) * v6284) * v6265)), v6295, v6203);
            v6303 = mad((v6253.w * (((v6243.x * v6229) * v6284) * v6265)), v6295, v6201);
            v6304 = v6299;
            v6305 = v6300;
        } else {
            v6303 = v6201;
            v6304 = v6202;
            v6305 = v6203;
        }
    }
    float v6308 = v5919.y * v6305;
    float v6309 = v5919.y * v6304;
    float v6310 = v5919.y * v6303;
    float v6312 = mad(0.0721f, v6085, mad(0.2125f, v6083, (0.7154f * v6084)));
    float v6317 = asfloat(v975.Load((v972 + 64u)));
    float v6322 = v5919.y * mad((v6312 - v6083), v960, v6083);
    float v6323 = v5919.y * mad((v6312 - v6084), v960, v6084);
    float v6324 = v5919.y * mad((v6312 - v6085), v960, v6085);
    float v6327 = min(65504.0f, v6323);
    float v6329 = min(65504.0f, v6324);
    uint v6335 = (asuint(v78.z) & 0xffff0000u) | f32tof16(min(65504.0f, v6322));
    uint v6339 = f32tof16(v6329);
    uint v6348 = ((asuint(v6329) & 0xffff0000u) | v6339) & 0xffff0000u;
    uint v6353 = 0x3ff000u & (((asuint(v6327) & 0xffff0000u) | f32tof16(v6327)) << 7u);
    float v6355 = mad(0.2125f, mad(v6317, v6322, v6310), (0.7154f * mad(v6317, v6323, v6309)));
    uint v6358 = (v6353 | (0xffc00000u & (v6335 << 17u))) | ((v6348 | ((v6339 & 0xffffu) >> 3u)) & 0xffcu);
    output.rt0.x = mad(v6322, v78.x, v6310);
    output.rt0.y = mad(v6323, v78.y, v6309);
    output.rt0.z = mad(v6324, v78.z, v6308);
    output.rt0.w = mad(0.0721f, mad(v6317, v6324, v6308), v6355);
    output.rt1.x = v6358;
    return output;
}
