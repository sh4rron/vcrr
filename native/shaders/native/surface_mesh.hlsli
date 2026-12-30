// The direct variant reads its vertex buffers from promoted views.
// The two table-driven variants also decode the shared deformation data.
// The group covers up to 128 vertices and primitives independently of wave width.
#include "gbuffer_words.hlsli"

#ifdef DIRECT_VIEWS
cbuffer CB0 : register(b0, space0) { uint4 cb0[5]; };
cbuffer CB128 : register(b128, space1) { uint4 cb128[4096]; };
ByteAddressBuffer t1_252 : register(t252, space1);
ByteAddressBuffer t1_3 : register(t3, space1);
ByteAddressBuffer t2_0 : register(t0, space2);
ByteAddressBuffer t2_2 : register(t2, space2);
ByteAddressBuffer t2_1 : register(t1, space2);
#else
cbuffer CB0 : register(b0, space0) { uint4 cb0[4]; };
SamplerState smp0 : register(s0, space0);
ByteAddressBuffer t1_252 : register(t252, space1);
ByteAddressBuffer t1_3 : register(t3, space1);
ByteAddressBuffer t1_255 : register(t255, space1);
ByteAddressBuffer t1_253 : register(t253, space1);

static const uint coefficients[] = {
    0x3e633333u, 0x3eaa4a8cu, 0x3ebfc7c5u, 0x3ebac92au, 0x3e99999au, 0x3e6147aeu, 0x3df5c28fu, 0u,
    0x3f41080bu, 0x3ecc3fc4u, 0x3e0488c6u, 0x3cc955b4u, 0u, 0xbc23d70au, 0xbca3d70au, 0u,
    0x3ee33333u, 0x3f2a4a8cu, 0x3f3fc7c5u, 0x3f3ac92au, 0x3f19999au, 0x3ee147aeu, 0x3e75c28fu, 0u,
    0x4041080bu, 0x3fcc3fc4u, 0x3f0488c6u, 0x3dc955b4u, 0u, 0xbd23d70au, 0x3da3d70au, 0u,
    0xbf810000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u,
    0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u,
    0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u,
    0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u,
#ifdef EXTENDED_VARYINGS
    0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u,
    0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u,
};
#else
    0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u,
};
#endif
#endif

struct Output {
    noperspective float4 position : SV_Position;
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
};

[numthreads(128, 1, 1)]
[outputtopology("triangle")]
void main(uint tid : SV_GroupIndex, uint3 group : SV_GroupID,
          out vertices Output verts[128], out indices uint3 tris[128])
{
    uint4 v5 = cb0[3u];
    uint4 v8 = cb0[(2u + v5.w)];
    uint groupIndex = group.x & 0x1ffffffu;
    uint4 v13 = cb0[(3u + v5.w)];
    uint groupShift = v13.y >> 29u;
#ifdef DIRECT_VIEWS
    uint4 v40545 = cb0[(4u + v5.w)];
    uint v40546 = v40545.x >> 28u;
    uint2 header = t2_0.Load2(v40546 & 12u);
    uint v18 = v8.y >> 5u;
    uint v40547 = t1_252.Load(((v18 << 2u) + 4u));
    bool v40548 = asint(v40547) < 0;
    ByteAddressBuffer v40549 = ResourceDescriptorHeap[min((v40548 ? 606783u : (v40547 & 0xfffffffu)), 999999u)];
    uint v49 = v40549.Load((20u + (v40548 ? (v40547 << 4u) : ((v40547 >> 26u) & 12u))));
    bool singleGroup = groupShift == 0u;
    uint v56 = (v8.x >> 5u) << 2u;
    uint v58 = t1_252.Load((v56 + 0x164u));
#else
    uint v18 = v8.y >> 5u;
    uint3 v23 = t1_252.Load3(((v18 << 2u) + 4u));
    bool v25 = asint(v23.z) < 0;
    ByteAddressBuffer v31 = ResourceDescriptorHeap[min((v25 ? 606783u : (v23.z & 0xfffffffu)), 999999u)];
    uint2 header = v31.Load2((v25 ? (v23.z << 4u) : ((v23.z >> 26u) & 12u)));
    bool v38 = asint(v23.x) < 0;
    ByteAddressBuffer v44 = ResourceDescriptorHeap[min((v38 ? 606783u : (v23.x & 0xfffffffu)), 999999u)];
    uint v49 = v44.Load((20u + (v38 ? (v23.x << 4u) : ((v23.x >> 26u) & 12u))));
    bool singleGroup = groupShift == 0u;
#ifdef EXTENDED_VARYINGS
    uint v30752 = v8.x >> 5u;
    uint v58 = t1_252.Load(((v30752 << 2u) + 0x164u));
#else
    uint v56 = (v8.x >> 5u) << 2u;
    uint v58 = t1_252.Load((v56 + 0x164u));
#endif
#endif
    bool v60 = asint(v58) < 0;
    ByteAddressBuffer v66 = ResourceDescriptorHeap[min((v60 ? 606783u : (v58 & 0xfffffffu)), 999999u)];
    uint v69 = v60 ? (v58 << 4u) : ((v58 >> 26u) & 12u);
    uint v73 = v66.Load((min(((v49 * 48u) | 8u), (0x7fffffc0u - v69)) + v69));
    uint v151, v152, v153, v154;
    if (singleGroup) {
        v151 = groupIndex;
        v152 = groupIndex;
        v153 = 0u;
        v154 = 0u;
    } else {
#ifdef DIRECT_VIEWS
        uint v99 = t2_0.Load((12u + (v40546 & 12u)));
#else
        bool v88 = asint(v23.z) < 0;
        ByteAddressBuffer v94 = ResourceDescriptorHeap[min((v88 ? 606783u : (v23.z & 0xfffffffu)), 999999u)];
        uint v99 = v94.Load((12u + (v88 ? (v23.z << 4u) : ((v23.z >> 26u) & 12u))));
#endif
        uint v101 = groupIndex << groupShift;
        uint v102 = v99 & 127u;
        uint v103 = (v99 >> 7u) & 127u;
        uint verticesPerGroup = v102 + 1u;
        uint trianglesPerGroup = v103 + 1u;
        // Both encoded counts are in [1, 128]. There is no zero-divisor case.
        uint v127 = tid / verticesPerGroup;
        uint v147 = tid / trianglesPerGroup;
        uint v148 = v101 + v127;
        v151 = v101;
        v152 = v148;
        v153 = v127;
        v154 = v147;
    }
    uint v155 = v73 >> 16u;
    uint columnCount = header.x & 0x1ffffu;
    uint rowIndex = v152 / max(columnCount, 1u);
    // At zero width the source's saturated reciprocal and two corrections
    // give max(n, 1) + 1. The remainder is still the original numerator.
    if (columnCount == 0u) rowIndex = max(v152, 1u) + 1u;
    uint columnIndex = v152 - rowIndex * columnCount;
    uint v206;
    if (((v13.y & 0x8000000u) == 0u) || singleGroup) {
        v206 = 0u;
    } else {
#ifdef EXTENDED_VARYINGS
        uint v187 = t1_252.Load(((v30752 << 2u) + 0x158u));
#else
        uint v187 = t1_252.Load((v56 + 0x158u));
#endif
        bool v189 = asint(v187) < 0;
        ByteAddressBuffer v195 = ResourceDescriptorHeap[min((v189 ? 606783u : (v187 & 0xfffffffu)), 999999u)];
        uint v198 = v189 ? (v187 << 4u) : ((v187 >> 26u) & 12u);
        uint v201 = v195.Load(min((((v13.y << 2u) & 0x1ffffffcu) + v198), 0x7fffffc0u));
        v206 = (v201 >> 15u);
    }
#ifdef DIRECT_VIEWS
    uint v40550 = v40546 & 12u;
    uint2 v229 = t2_0.Load2((min((12u + (columnIndex << 4u)), (0x7fffffc0u - v40550)) + v40550));
    uint v235 = ((header.x << 4u) & 0x1ffff0u) | 12u;
    uint v40551 = v229.x << 2u;
    uint v239 = 127u & v229.x;
    uint v40552 = (v229.x >> 7u) & 127u;
    uint v242 = (v40551 & 0x10000u) | (0xffffu & v229.y);
    uint v243 = 1u + v239;
    uint v244 = 1u + v40552;
#else
    uint v208 = v18 << 2u;
    bool v212 = asint(v23.z) < 0;
    ByteAddressBuffer v218 = ResourceDescriptorHeap[min((v212 ? 606783u : (v23.z & 0xfffffffu)), 999999u)];
    uint v221 = v212 ? (v23.z << 4u) : ((v23.z >> 26u) & 12u);
    uint2 v229 = v218.Load2((min((12u + (columnIndex << 4u)), (0x7fffffc0u - v221)) + v221));
    uint v235 = ((header.x << 4u) & 0x1ffff0u) | 12u;
    uint v239 = 127u & v229.x;
    uint v242 = ((v229.x << 2u) & 0x10000u) | (0xffffu & v229.y);
    uint v243 = 1u + v239;
    uint v244 = 1u + ((v229.x >> 7u) & 127u);
#endif
    uint v246 = (v242 << 1u) + (v235 + (header.y << 2u));
    uint v262, v263, v264, v265, v266, v267;
    if (singleGroup) {
        v262 = 0u;
        v263 = v244;
#ifdef EXTENDED_VARYINGS
        v264 = v154;
        v265 = tid;
#elif defined(DIRECT_VIEWS)
        v264 = tid;
        v265 = v242;
#else
        v264 = v239;
        v265 = tid;
#endif
        v266 = v243;
        v267 = tid;
    } else {
        uint v251 = v151 + (1u << groupShift);
#ifdef EXTENDED_VARYINGS
        uint v30753 = v244 * v154;
        uint v254 = ((v251 < v206) ? v251 : v206) - v151;
        uint v256 = v254 * v243;
        uint v257 = v254 * v244;
        uint v255 = tid - (v243 * v153);
        uint v259 = tid - v30753;
        v262 = (v243 * v154);
        v263 = v257;
        v264 = v30753;
        v265 = v259;
        v266 = v256;
#elif defined(DIRECT_VIEWS)
        uint v254 = ((v251 < v206) ? v251 : v206) - v151;
        uint v255 = tid - (v243 * v153);
        uint v256 = v244 * v154;
        uint v257 = v254 * v243;
        uint v258 = v254 * v244;
        uint v259 = tid - v256;
        v262 = (v243 * v154);
        v263 = v258;
        v264 = v259;
        v265 = v256;
        v266 = v257;
#else
        uint v254 = ((v251 < v206) ? v251 : v206) - v151;
        uint v255 = tid - (v243 * v153);
        uint v256 = v244 * v154;
        uint v257 = v254 * v243;
        uint v258 = v254 * v244;
        uint v259 = tid - v256;
        v262 = (v243 * v154);
        v263 = v258;
        v264 = v256;
        v265 = v259;
        v266 = v257;
#endif
        v267 = v255;
    }
    uint vertexCount = WaveReadLaneFirst(v266);
    uint triangleCount = WaveReadLaneFirst(v263);
#ifdef DIRECT_VIEWS
    float v2399, v2401, v2402, v2403, v2407, v2408, v2409, v2410, v2411, v40553;
    float v2412, v2414, v2415, v2416, v2417, v2418, v2419, v2420, v2421, v2422;
    float v2423, v2424, v2425, v2426, v2427, v2428, v2429, v2431, v2432;
    uint v2398, v2394, v2395, v2396, v2397, v40554, v2404, v2405, v2406, v2430;
    if (tid < v266) {
        uint v273 = t1_3.Load(0u);
        uint v275 = (v267 << 1u) + v246;
        uint v40555 = t1_252.Load(((v18 << 2u) + 20u));
        bool v40556 = asint(v40555) < 0;
        ByteAddressBuffer v286 = ResourceDescriptorHeap[min((v40556 ? 606783u : (v40555 & 0xfffffffu)), 999999u)];
        uint v291 = v40556 ? (v40555 << 4u) : ((v40555 >> 26u) & 12u);
        uint v323 = rowIndex << 4u;
        uint v309 = t2_0.Load(min(((0x7ffffffcu & v275) + v40550), 0x7fffffc0u));
        uint v319 = (1u == ((v275 >> 1u) & 1u)) ? (v309 >> 16u) : (0xffffu & v309);
        float2 v40557 = asfloat(t1_3.Load2((4u + (((v273 >> 3u) & 60u) * v319 + ((v273 >> 7u) & 0x1fffffcu)))));
        uint v1427 = asuint(v40557.x);
        uint v1424 = asuint(v40557.y);
        uint v324 = (v319 >> 2u) + v323;
        uint v350;
        if (((max(dimensions(v286).x, v291) - v291) >> 2u) > v324) {
            uint v345 = v286.Load((min((v324 << 2u), (0x7fffffc0u - v291)) + v291));
#else
#ifdef EXTENDED_VARYINGS
    float v2399, v2400, v2401, v2402, v2403, v2407, v2408, v2409, v2410, v2411;
    float v2412, v2413, v2414, v2415, v2416, v2417, v2418, v2419, v2420, v2421;
    float v2422, v2423, v2424, v2425, v2426, v2427, v2428, v2429, v30754, v30755;
    float v2431, v2432;
#else
    float v2399, v2400, v2401, v2402, v2403, v2407, v2408, v2409, v2410, v2411;
    float v2412, v2413, v2414, v2415, v2416, v2417, v2418, v2419, v2420, v2421;
    float v2422, v2423, v2424, v2425, v2426, v2427, v2428, v2429, v2431, v2432;
#endif
    uint v2394, v2395, v2396, v2397, v2398, v2404, v2405, v2406, v2430;
    if (tid < v266) {
        uint v273 = t1_3.Load(0u);
        uint v275 = (v267 << 1u) + v246;
        uint3 v278 = uint3(v23.z, t1_252.Load2(v208 + 16u));
        bool v280 = asint(v278.z) < 0;
        ByteAddressBuffer v286 = ResourceDescriptorHeap[min((v280 ? 606783u : (v278.z & 0xfffffffu)), 999999u)];
        uint v291 = v280 ? (v278.z << 4u) : ((v278.z >> 26u) & 12u);
        bool v299 = asint(v278.x) < 0;
        uint v303 = v299 ? (v278.x << 4u) : ((v278.x >> 26u) & 12u);
        ByteAddressBuffer v307 = ResourceDescriptorHeap[min((v299 ? 606783u : (v278.x & 0xfffffffu)), 999999u)];
        uint v309 = v307.Load(min(((0x7ffffffcu & v275) + v303), 0x7fffffc0u));
        uint v319 = (1u == ((v275 >> 1u) & 1u)) ? (v309 >> 16u) : (0xffffu & v309);
        uint v322 = 4u + (((v273 >> 3u) & 60u) * v319 + ((v273 >> 7u) & 0x1fffffcu));
        uint v323 = rowIndex << 4u;
        uint v324 = (v319 >> 2u) + v323;
        uint v350;
        if (((max(dimensions(v286).x, v291) - v291) >> 2u) > v324) {
            bool v334 = asint(v278.z) < 0;
            uint v338 = v334 ? (v278.z << 4u) : ((v278.z >> 26u) & 12u);
            ByteAddressBuffer v343 = ResourceDescriptorHeap[min((v334 ? 606783u : (v278.z & 0xfffffffu)), 999999u)];
            uint v345 = v343.Load((min((v324 << 2u), (0x7fffffc0u - v338)) + v338));
#endif
            v350 = ((0xcdffffu != v345) ? 0xffffffffu : 0u);
        } else {
            v350 = 0u;
        }
        bool v351 = 0xffffffffu == v350;
#ifdef DIRECT_VIEWS
        uint v389 = v155 << 6u;
        uint v387 = v286.Load((min(((v351 ? v324 : v323) << 2u), (0x7fffffc0u - v291)) + v291));
#else
        bool v356 = asint(v23.x) < 0;
        ByteAddressBuffer v362 = ResourceDescriptorHeap[min((v356 ? 606783u : (v23.x & 0xfffffffu)), 999999u)];
        uint2 v367 = v362.Load2((40u + (v356 ? (v23.x << 4u) : ((v23.x >> 26u) & 12u))));
        uint3 v372 = uint3(v278.z, t1_252.Load2(v208 + 24u));
        bool v376 = asint(v372.x) < 0;
        uint v380 = v376 ? (v372.x << 4u) : ((v372.x >> 26u) & 12u);
        ByteAddressBuffer v385 = ResourceDescriptorHeap[min((v376 ? 606783u : (v372.x & 0xfffffffu)), 999999u)];
        uint v387 = v385.Load((min(((v351 ? v324 : v323) << 2u), (0x7fffffc0u - v380)) + v380));
        uint v389 = v155 << 6u;
        bool v393 = asint(v372.z) < 0;
        uint v397 = v393 ? (v372.z << 4u) : 0u;
        ByteAddressBuffer v400 = ResourceDescriptorHeap[min((v393 ? 606783u : (v372.z & 0xfffffffu)), 999999u)];
        float3 v402 = asfloat(v400.Load3((v397 + 192u)));
        float4 v407 = asfloat(v400.Load4((v397 + 208u)));
        uint v412 = asuint(v407.w);
#ifdef EXTENDED_VARYINGS
        uint v56 = v30752 << 2u;
#endif
#endif
        uint v415 = t1_252.Load((v56 + 116u));
        bool v417 = asint(v415) < 0;
        ByteAddressBuffer v423 = ResourceDescriptorHeap[min((v417 ? 606783u : (v415 & 0xfffffffu)), 999999u)];
        uint v426 = v417 ? (v415 << 4u) : ((v415 >> 26u) & 12u);
        float2 v429 = asfloat(v423.Load2(min(((v389 | 28u) + v426), 0x7fffffc0u)));
        float3 v434 = asfloat(v423.Load3(min(((v389 | 12u) + v426), 0x7fffffc0u)));
        float3 v440 = asfloat(v423.Load3(min((v389 + v426), 0x7fffffc0u)));
#ifdef DIRECT_VIEWS
        float4 v402 = asfloat(cb128[(12u + v5.w)]);
        uint4 v40558 = cb128[(13u + v5.w)];
        uint v451 = (v387 >> 16u) & 255u;
        uint4 v10466 = t2_2.Load4((((0xffffu & v387) << 4u) + ((v40545.x >> 24u) & 12u)));
        uint v489 = (v10466.w >> 8u) & 255u;
        float v495 = mad(0.007843138f, float(((v10466.y >> 16u) & 255u)), -1.0f);
        float v499 = mad(0.007843138f, float((v10466.y >> 24u)), -1.0f);
        uint v507 = v489 / 72u;
        float v40559 = ((1.5259022e-05f * float((v10466.y & 0xffffu))) * v434.z) + v440.z;
        float v509 = (1.0f - abs(v495)) - abs(v499);
        uint v513 = asuint(saturate((-v509)));
#else
        bool v446 = (1u & v367.x) == 1u;
        float v447 = float(asint(asuint(asint(v412) >> 16u)));
        float v448 = v429.y - v429.x;
        float v449 = float(asint(asuint(asint(v412 << 16u) >> 16)));
        uint v451 = (v387 >> 16u) & 255u;
        bool v456 = asint(v23.y) < 0;
        ByteAddressBuffer v464 = ResourceDescriptorHeap[min((v456 ? 606783u : (v23.y & 0xfffffffu)), 999999u)];
        uint4 v10466 = read4(v464, 0u, ((0xffffu & v387) << 4u) + (v456 ? (v23.y << 4u) : ((v23.y >> 26u) & 12u)));
        uint v489 = (v10466.w >> 8u) & 255u;
        uint v490 = v10466.w >> 16u;
        float v495 = mad(0.007843138f, float(((v10466.y >> 16u) & 255u)), -1.0f);
        float v499 = mad(0.007843138f, float((v10466.y >> 24u)), -1.0f);
#ifdef EXTENDED_VARYINGS
        uint v507 = v489 / 72u;
        float v509 = (1.0f - abs(v495)) - abs(v499);
        float v505 = ((1.5259022e-05f * float((v10466.x & 0xffffu))) * v434.x) + v440.x;
        uint v513 = asuint(saturate((-v509)));
        uint v516 = v513 ^ 0x80000000u;
        float v521 = asfloat(((0.0f <= v499) ? v516 : v513)) + v499;
#else
        float v505 = ((1.5259022e-05f * float((v10466.x & 0xffffu))) * v434.x) + v440.x;
        uint v507 = v489 / 72u;
        float v509 = (1.0f - abs(v495)) - abs(v499);
        uint v513 = asuint(saturate((-v509)));
        uint v516 = v513 ^ 0x80000000u;
        float v521 = asfloat(((0.0f <= v499) ? v516 : v513)) + v499;
#endif
#endif
        uint v527 = t1_252.Load((v56 + 32u));
        bool v531 = asint(v527) < 0;
        uint v535 = v531 ? (v527 << 4u) : ((v527 >> 26u) & 12u);
        uint v537 = min(((v489 - ((v507 << 6u) + (v507 << 3u))) * 48u), (0x7fffffc0u - v535));
        ByteAddressBuffer v540 = ResourceDescriptorHeap[min((v531 ? 606783u : (v527 & 0xfffffffu)), 999999u)];
        float3 v542 = asfloat(v540.Load3((v537 + v535)));
#ifdef DIRECT_VIEWS
        uint v490 = v10466.w >> 16u;
        float v40560 = float(asint(asuint(asint(v40558.w) >> 16u)));
        uint v1471 = asuint(v40560);
        uint v547 = v490 << 6u;
        uint v40561 = (v40545.x >> 26u) & 12u;
        uint v40562 = v547 + v40561;
        float3 v40563 = asfloat(t2_1.Load3(v40562));
        uint v516 = v513 ^ 0x80000000u;
        float v571 = asfloat(((0.0f <= v499) ? v516 : v513)) + v499;
        float v1188 = asfloat(((0.0f <= v495) ? v516 : v513)) + v495;
        float v1194 = rsqrt(mad(v509, v509, mad(v1188, v1188, (v571 * v571))));
        float v1197 = (v1188 == 0.0f) ? 0.0f : (v1188 * v1194);
        uint v1198 = asuint(v1197);
        float v1201 = (v509 == 0.0f) ? 0.0f : (v1194 * v509);
        uint v1202 = asuint(v1201);
        float v1205 = (v571 == 0.0f) ? 0.0f : (v571 * v1194);
        uint v1206 = asuint(v1205);
        float v1210 = mad(v1201, v542.x, (-(v1197 * v542.z)));
        float v1214 = mad(v1205, v542.z, (-(v1201 * v542.y)));
        float v1218 = mad(v1197, v542.y, (-(v1205 * v542.x)));
#else
        uint v546 = t1_252.Load(v56);
        uint v547 = v490 << 6u;
        bool v551 = asint(v546) < 0;
        uint v555 = v551 ? (v546 << 4u) : ((v546 >> 26u) & 12u);
        ByteAddressBuffer v559 = ResourceDescriptorHeap[min((v551 ? 606783u : (v546 & 0xfffffffu)), 999999u)];
        float3 v561 = asfloat(v559.Load3(min((v547 + v555), 0x7fffffc0u)));
        float v568 = asfloat(v559.Load(min(((v547 + 12u) + v555), 0x7fffffc0u)));
        float v571 = asfloat(((0.0f <= v495) ? v516 : v513)) + v495;
        float v575 = rsqrt(mad(v509, v509, mad(v571, v571, (v521 * v521))));
        float v578 = (v571 == 0.0f) ? 0.0f : (v571 * v575);
        float v581 = (v509 == 0.0f) ? 0.0f : (v575 * v509);
        float v584 = (v521 == 0.0f) ? 0.0f : (v521 * v575);
        float v588 = mad(v581, v542.x, (-(v578 * v542.z)));
        float v591 = mad(v584, v542.z, (-(v581 * v542.y)));
        float v594 = mad(v578, v542.y, (-(v584 * v542.x)));
        float v597 = rsqrt(mad(v594, v594, mad(v591, v591, (v588 * v588))));
        float v603 = (v588 == 0.0f) ? 0.0f : (v588 * v597);
        float v606 = (v591 == 0.0f) ? 0.0f : (v591 * v597);
        float v609 = (v594 == 0.0f) ? 0.0f : (v594 * v597);
        float v610 = mad((0.003921569f * float((v10466.z >> 24u))), v448, v429.x);
        float v615 = ((1.5259022e-05f * float((v10466.x >> 16u))) * v434.y) + v440.y;
        float v619 = mad(v606, v584, (-(v603 * v578)));
        float v621 = mad(v609, v578, (-(v606 * v581)));
        float v624 = mad(v603, v581, (-(v609 * v584)));
        float v625 = mad((0.003921569f * float((v10466.w & 255u))), v448, v429.x);
        float v628 = ((1.5259022e-05f * float((v10466.y & 0xffffu))) * v434.z) + v440.z;
        float v639 = mad(v561.x, (v606 * v610), mad(v561.y, (v603 * v610), mad(v561.z, (v609 * v610), v615)));
#ifdef EXTENDED_VARYINGS
        float v641 = mad(v561.x, (v624 * v610), mad(v561.y, (v621 * v610), mad(v561.z, (v619 * v610), v505)));
        uint v640 = (v10466.z >> 8u) & 255u;
        float v647 = mad(v561.y, (v584 * v625), mad(v561.z, (v581 * v625), v628));
        float v648 = trunc((0.03125f * v639));
        uint v645 = (v10466.z >> 16u) & 255u;
#else
        uint v640 = (v10466.z >> 8u) & 255u;
        float v641 = mad(v561.x, (v624 * v610), mad(v561.y, (v621 * v610), mad(v561.z, (v619 * v610), v505)));
        uint v645 = (v10466.z >> 16u) & 255u;
        float v647 = mad(v561.y, (v584 * v625), mad(v561.z, (v581 * v625), v628));
        float v648 = trunc((0.03125f * v639));
#endif
        float v650 = trunc((0.03125f * v641));
        float v656 = mad(v561.x, (v578 * v625), v647) - v407.z;
        float v657 = mad(32.0f, (v648 - v447), mad(-32.0f, v648, (v639 - v407.y)));
        float v658 = mad(32.0f, (v650 - v449), mad(-32.0f, v650, (v641 - v407.x)));
        uint v688;
        if (v446) {
            v688 = v367.y;
        } else {
            uint v669 = 0x3c6ef35fu + (asuint(int((1e+01f * v615))) * 0x915f77f5u);
            uint v670 = 0x3c6ef35fu + (asuint(int((1e+01f * v628))) * 0x915f77f5u);
            uint v673 = ((v669 * v670) + (asuint(int((1e+01f * v505))) * 0x915f77f5u)) + 0x3c6ef35fu;
            uint v675 = (v673 * v670) + v669;
            uint v679 = (v673 * v675) + v670;
            v688 = (((v673 >> 16u) ^ v673) + (((v675 >> 16u) ^ v675) * ((v679 >> 16u) ^ v679)));
        }
        uint v691 = (v688 & 0xffffffu) * 0xc083c5u + 0x3c6ef35fu;
        uint v694 = v691 & 0xffffffu;
        uint v695 = 0xc083c5u * v694 + 0x3c6ef35fu;
        float v701 = mad(v578, v578, mad(v624, v624, (v606 * v606)));
#ifdef EXTENDED_VARYINGS
        float v744 = mad(v584, v584, mad(v621, v621, (v603 * v603)));
        float v745 = mad(v581, v581, mad(v619, v619, (v609 * v609)));
#endif
        uint v704 = t1_252.Load((v56 + 60u));
        bool v708 = asint(v704) < 0;
        uint v712 = v708 ? (v704 << 4u) : ((v704 >> 26u) & 12u);
        ByteAddressBuffer v716 = ResourceDescriptorHeap[min((v708 ? 606783u : (v704 & 0xfffffffu)), 999999u)];
        uint v718 = v716.Load((min((((v490 * 5u + 3u) << 2u) + v712), 0x7fffffc0u)));
        uint v722 = t1_252.Load((v56 + 112u));
        bool v724 = asint(v722) < 0;
        ByteAddressBuffer v730 = ResourceDescriptorHeap[min((v724 ? 606783u : (v722 & 0xfffffffu)), 999999u)];
        uint v733 = v724 ? (v722 << 4u) : ((v722 >> 26u) & 12u);
        float4 v735 = asfloat(v730.Load4((160u + v733)));
        float2 v741 = asfloat(v730.Load2((176u + v733)));
#ifdef EXTENDED_VARYINGS
        bool v748 = 0.0f < v701;
        uint v747 = 0xc083c5u * ((v694 * 0xc083c5u + 0x4cdf5a75u) & 0xffffffu) + 0x3c6ef35fu;
        float v753 = v568 + v568;
        uint v751 = v747 & 0xffffffu;
        uint v752 = (v695 & 0xffffffu) * v751 + v691;
#else
        float v744 = mad(v584, v584, mad(v621, v621, (v603 * v603)));
        float v745 = mad(v581, v581, mad(v619, v619, (v609 * v609)));
        uint v747 = 0xc083c5u * ((v694 * 0xc083c5u + 0x4cdf5a75u) & 0xffffffu) + 0x3c6ef35fu;
        bool v748 = 0.0f < v701;
        uint v751 = v747 & 0xffffffu;
        uint v752 = (v695 & 0xffffffu) * v751 + v691;
        float v753 = v568 + v568;
#endif
        uint v754 = v752 & 0xffffffu;
        uint v755 = v754 * v751 + v695;
        uint v758 = v754 * (v755 & 0xffffffu) + v747;
        uint v765 = (v755 >> 12u) ^ v755;
        float v767 = mad((v741.y - v741.x), saturate((v735.w * (v656 - v402.z))), v741.x);
        uint v768 = (v758 >> 12u) ^ v758;
        float v770 = v735.x * v767;
        uint v771 = v768 & 0xffffffu;
        float v773 = v735.y * v767;
        float v774 = v735.z * v767;
        uint v776 = (v765 * v771 + ((v752 >> 12u) ^ v752)) & 0xffffffu;
        uint v780 = (v776 * v771 + v765) & 0xffffffu;
#ifdef EXTENDED_VARYINGS
        float v30756 = mad(v584, v774, mad(v603, v773, (v770 * v621)));
        float v784 = float(v780);
        float v788 = float(v776);
        float v789 = mad(v581, v774, mad(v609, v773, (v770 * v619)));
        float v791 = mad(v578, v774, mad(v606, v773, (v770 * v624)));
        uint v796 = asuint((5.9604645e-08f * float((0xffffffu & (v776 * v780 + v768)))));
        float v794 = (v791 == 0.0f) ? 0.0f : (rsqrt(v701) * v791);
        float v799 = (v30756 == 0.0f) ? 0.0f : (rsqrt(v744) * v30756);
#else
        float v784 = float(v776);
        float v787 = mad(v584, v774, mad(v603, v773, (v770 * v621)));
        float v788 = float(v780);
        float v789 = mad(v581, v774, mad(v609, v773, (v770 * v619)));
        float v791 = mad(v578, v774, mad(v606, v773, (v770 * v624)));
        float v794 = (v787 == 0.0f) ? 0.0f : (rsqrt(v744) * v787);
        uint v796 = asuint((5.9604645e-08f * float((0xffffffu & (v776 * v780 + v768)))));
        float v799 = (v791 == 0.0f) ? 0.0f : (rsqrt(v701) * v791);
#endif
        float v802 = (v789 == 0.0f) ? 0.0f : (rsqrt(v745) * v789);
        bool v803 = 0.0f < v744;
        bool v806 = 0.0f < v745;
        uint v807 = 0xffffffffu + (v718 >> 20u);
        uint v808 = min((0xfffffu & v718), 606782u);
        uint v809 = v808 << 2u;
        uint v810 = t1_255.Load(v809);
        uint v813 = v807 * (v810 & 0x3fffffffu);
        uint v814 = t1_253.Load(v809);
        uint v816 = 0x7fffffc0u - v814;
        ByteAddressBuffer v819 = ResourceDescriptorHeap[NonUniformResourceIndex(v808)];
        uint v821 = v819.Load((min(v813, v816) + v814));
        uint4 v10826 = read4(v819, v814, v813 + 12u);
        float v846 = asfloat(v819.Load((min((v813 + 28u), v816) + v814)));
        float3 v851 = asfloat(v819.Load3((min((v813 + 32u), v816) + v814)));
        float3 v858 = asfloat(v819.Load3((min((v813 + 44u), v816) + v814)));
        float3 v865 = asfloat(v819.Load3((min((v813 + 56u), v816) + v814)));
        float3 v872 = asfloat(v819.Load3((min((v813 + 68u), v816) + v814)));
        uint v878 = t1_252.Load((v56 + 220u));
        bool v880 = asint(v878) < 0;
        ByteAddressBuffer v886 = ResourceDescriptorHeap[min((v880 ? 606783u : (v878 & 0xfffffffu)), 999999u)];
        float v891 = asfloat(v886.Load((0x608u + (v880 ? (v878 << 4u) : ((v878 >> 26u) & 12u)))));
        uint v894 = 0xc083c5u * ((v796 + v807) & 0xffffffu) + 0x3c6ef35fu;
        uint v896 = 0xc083c5u * (v894 & 0xffffffu) + 0x3c6ef35fu;
#ifdef EXTENDED_VARYINGS
        float v903 = mad((-v865.x), v872.x, (-(v865.y * v872.y)));
        uint v908 = 0xc083c5u * (v896 & 0xffffffu) + v894;
        float v911 = saturate(mad(mad(v568, 2.0f, (-v865.z)), v872.z, v903));
        uint v30757 = 0xc083c5u * (v908 & 0xffffffu) + v896;
        float v915 = sqrt(mad(v657, v657, mad(v658, v658, (v656 * v656))));
        uint v916 = (v30757 >> 12u) ^ v30757;
        uint v918 = 0xc083c5u * (v916 & 0xffffffu) + ((v908 >> 12u) ^ v908);
#else
        uint v900 = 0xc083c5u * (v896 & 0xffffffu) + v894;
        float v903 = mad((-v865.x), v872.x, (-(v865.y * v872.y)));
        uint v908 = 0xc083c5u * (v900 & 0xffffffu) + v896;
        float v911 = saturate(mad(mad(v568, 2.0f, (-v865.z)), v872.z, v903));
        float v915 = sqrt(mad(v657, v657, mad(v658, v658, (v656 * v656))));
        uint v916 = (v908 >> 12u) ^ v908;
        uint v918 = 0xc083c5u * (v916 & 0xffffffu) + ((v900 >> 12u) ^ v900);
#endif
        uint v922 = 0xc083c5u * (v918 & 0xffffffu) + v916;
        uint v923 = ((v918 >> 12u) ^ v918) & 0xffffffu;
        uint v924 = 0xc083c5u * v923 + 0x3c6ef35fu;
        uint v926 = 0xc083c5u * (v924 & 0xffffffu) + 0x3c6ef35fu;
        uint v929 = 0xc083c5u * (v926 & 0xffffffu) + v924;
        uint v932 = 0xc083c5u * (v929 & 0xffffffu) + v926;
        uint v936 = (v932 >> 12u) ^ v932;
        uint v938 = 0xc083c5u * (v936 & 0xffffffu) + ((v929 >> 12u) ^ v929);
        uint v939 = v938 & 0xffffffu;
        uint v940 = 0xc083c5u * v939 + v936;
        float v945 = v891 * 0.15915494f;
        float v949 = mad(1.1920929e-07f, float((v939 ^ (v938 >> 12u))), -1.0f);
        float v950 = mad(1.1920929e-07f, float(((0xffffffu & v940) ^ (v940 >> 12u))), -1.0f);
        float v957 = rsqrt(mad(v949, v949, (v950 * v950)));
        float v967 = (f16tof32((v10826.z >> 16u)) * 0.01f) * v945;
        float v968 = (f16tof32(v10826.z) * 0.01f) * v945;
#ifdef EXTENDED_VARYINGS
        float v969 = 5.9604645e-08f * (float(v923) + v788);
        float v970 = 5.9604645e-08f * (float(((0xffffffu & v922) ^ (v922 >> 12u))) + v784);
#else
        float v969 = 5.9604645e-08f * (float(v923) + v784);
        float v970 = 5.9604645e-08f * (float(((0xffffffu & v922) ^ (v922 >> 12u))) + v788);
#endif
        float v973 = (v950 == 0.0f) ? 0.0f : (v950 * v957);
        float v976 = (v949 == 0.0f) ? 0.0f : (v949 * v957);
        uint v977 = 28u & (v821 >> 6u);
        uint v984 = t1_252.Load((v56 + 0x1e0u));
        Texture2D<float4> v989 = ResourceDescriptorHeap[min((v984 & 0xfffffffu), 999999u)];
        float4 v990 = v989.SampleLevel(smp0, float2(mad(v967, v976, v969), mad(v967, v973, v970)), 0.0f);
        float4 v993 = v989.SampleLevel(smp0, float2(mad(v968, v976, v969), mad(v968, v973, v970)), 0.0f);
        uint v1003 = coefficients[((v977 + 64u) >> 2u)];
#ifdef EXTENDED_VARYINGS
        float v1004 = v748 ? v794 : 0.0f;
#else
        float v1004 = v748 ? v799 : 0.0f;
#endif
        uint v1008 = t1_252.Load((v56 + 0x2f8u));
        bool v1010 = asint(v1008) < 0;
        uint v1014 = v1010 ? (v1008 << 4u) : 0u;
        ByteAddressBuffer v1017 = ResourceDescriptorHeap[min((v1010 ? 606783u : (v1008 & 0xfffffffu)), 999999u)];
        float v1019 = asfloat(v1017.Load((v1014 + 12u)));
        float2 v1022 = asfloat(v1017.Load2((v1014 + 56u)));
#ifdef EXTENDED_VARYINGS
        float v1032 = v803 ? v799 : 0.0f;
#else
        float v1032 = v803 ? v794 : 0.0f;
#endif
        float v1036 = f16tof32(v10826.y);
        float v1038 = v806 ? v802 : 0.0f;
        float v1039 = mad(v1038, v1038, mad(v1032, v1032, (v1004 * v1004)));
        float v1041 = rsqrt(v1039);
        float v1042 = sqrt(v1039);
        bool v1055 = 0.0001f < v1042;
        float v1056 = v1042 - v1036;
        float v1059 = f16tof32(v10826.w);
        float v1062 = mad((-v1019), saturate(((v915 - v1022.x) * v1022.y)), v1019);
        float v1065 = (v1056 == 0.0f) ? 0.0f : (v1056 * (1.0f / (f16tof32((v10826.y >> 16u)) - v1036)));
        float v1067 = v911 * v911;
        float v1070 = f16tof32((v10826.x >> 16u)) * saturate(v1065);
        float v1071 = v1055 ? ((v1032 == 0.0f) ? 0.0f : (v1032 * v1041)) : 0.0f;
        float v1074 = mad(v1070, (f16tof32((v10826.w >> 16u)) - v1059), v1059);
        float v1075 = v1055 ? ((v1004 == 0.0f) ? 0.0f : (v1004 * v1041)) : 0.0f;
        float v1078 = v1070 * v846;
        float v1079 = v1055 ? ((v1038 == 0.0f) ? 0.0f : (v1038 * v1041)) : 0.0f;
        float v1090 = mad(((v990.x - v993.x) * 2.0f), v1070, mad(v993.x, 2.0f, -1.0f));
        float v1092 = mad(v1067, asfloat((coefficients[((v977 + 96u) >> 2u)])), asfloat(v1003)) * v911;
        float v1093 = mad(((v990.y - v993.y) * 2.0f), v1070, mad(v993.y, 2.0f, -1.0f));
        float v1097 = (v1092 == 0.0f) ? 0.0f : (v1092 * (1.0f / max(0.0001f, f16tof32((v821 >> 16u)))));
        float v1101 = mad(mad(v851.z, v1079, mad(v851.x, v1075, (v851.y * v1071))), v1078, (v1090 * v1074));
        float v1102 = mad(mad(v858.z, v1079, mad(v858.x, v1075, (v858.y * v1071))), v1078, (v1093 * v1074));
        float v1103 = v1097 * v1101;
        float v1105 = v1097 * v1102;
        float v1106 = mad(v1103, v1103, 1.0f);
        float v1107 = asfloat((coefficients[((v977 + 32u) >> 2u)]));
        float v1108 = mad(v1107, (v1067 * v1067), (v1067 * asfloat((coefficients[(v977 >> 2u)]))));
        float v1112 = mad(v1105, v1105, 1.0f);
        float v1113 = v1108 * v1101;
        float v1115 = v1108 * v1102;
        float v1121 = -1.0f + sqrt(v1106);
        float v1128 = mad(v858.z, v851.y, (-(v858.y * v851.z)));
        float v1129 = rsqrt(v1106);
        bool v1134 = 0.001f < abs(v1105);
        float v1136 = mad(v858.x, v851.z, (-(v858.z * v851.x)));
        float v1140 = (0.001f < abs(v1103)) ? (((v1113 == 0.0f) ? 0.0f : (v1113 * (1.0f / v1103))) * v1121) : 0.0f;
        float v1142 = mad(v1140, v1128, (-(v1113 * v851.x)));
        float v1143 = rsqrt(v1112);
        float v1146 = mad(v858.y, v851.x, (-(v858.x * v851.y)));
        float v1149 = mad(v1140, v1136, (-(v1113 * v851.y)));
        float v1151 = v1134 ? (((v1115 == 0.0f) ? 0.0f : (v1115 * (1.0f / v1105))) * (-1.0f + sqrt(v1112))) : 0.0f;
        float v1156 = (v1142 == 0.0f) ? 0.0f : (v1142 * v1129);
        float v1161 = mad(v1140, v1146, (-(v1113 * v851.z)));
        float v1164 = (v1149 == 0.0f) ? 0.0f : (v1149 * v1129);
        float v1175 = (v1161 == 0.0f) ? 0.0f : (v1161 * v1129);
        float v1176 = v1062 * mad((-mad(v1151, v1128, (-(v1115 * v858.x)))), v1143, (-v1156));
        float v1177 = v1062 * mad((-mad(v1151, v1136, (-(v1115 * v858.y)))), v1143, (-v1164));
        float v1182 = mad(v1062, mad((-mad(v1151, v1146, (-(v1115 * v858.z)))), v1143, (-v1175)), v753);
        float v1185 = mad(v1182, v609, mad(v1177, v603, (v1176 * v606)));
        float v1188 = mad(v1182, v619, mad(v1177, v621, (v1176 * v624)));
        float v1191 = mad(v1182, v581, mad(v1177, v584, (v1176 * v578)));
        float v1194 = rsqrt(mad(v1191, v1191, mad(v1188, v1188, (v1185 * v1185))));
        float v1197 = (v1188 == 0.0f) ? 0.0f : (v1194 * v1188);
        uint v1198 = asuint(v1197);
        float v1201 = (v1191 == 0.0f) ? 0.0f : (v1194 * v1191);
        uint v1202 = asuint(v1201);
        float v1205 = (v1185 == 0.0f) ? 0.0f : (v1194 * v1185);
        uint v1206 = asuint(v1205);
        float v1210 = mad(v1201, v624, (-(v1197 * v578)));
        float v1214 = mad(v1205, v578, (-(v1201 * v606)));
        float v1218 = mad(v1197, v606, (-(v1205 * v624)));
#endif
        float v1221 = rsqrt(mad(v1218, v1218, mad(v1214, v1214, (v1210 * v1210))));
        float v1224 = (v1218 == 0.0f) ? 0.0f : (v1218 * v1221);
        uint v1225 = asuint(v1224);
        float v1228 = (v1210 == 0.0f) ? 0.0f : (v1210 * v1221);
        uint v1229 = asuint(v1228);
        float v1232 = (v1214 == 0.0f) ? 0.0f : (v1214 * v1221);
        uint v1233 = asuint(v1232);
#ifdef DIRECT_VIEWS
        float v40564 = v429.y - v429.x;
        float v1240 = mad(v1228, v1201, (-(v1224 * v1205)));
        uint v1241 = asuint(v1240);
        float v1246 = (v1232 == 0.0f) ? 0.0f : (v1232 * (1.0f / v1240));
        float v1248 = abs(v1246);
        bool v1251 = !(v1248 <= 1.0f);
        float v625 = mad((0.003921569f * float((v10466.w & 255u))), v40564, v429.x);
        uint v1512 = asuint(v625);
        float v40565 = ((1.5259022e-05f * float((v10466.x >> 16u))) * v434.y) + v440.y;
        float v40566 = mad((0.003921569f * float((v10466.z >> 24u))), v40564, v429.x);
        uint v1428 = asuint(v40566);
        float v40567 = ((1.5259022e-05f * float((v10466.x & 0xffffu))) * v434.x) + v440.x;
        float v1254 = asfloat((v1251 ? asuint((1.0f / v1248)) : (0x7fffffffu & asuint(v1246))));
        float v1255 = v1254 * v1254;
        float v1277 = mad(v1232, v1205, (-(v1228 * v1197)));
        uint v1278 = asuint(v1277);
        float v40568 = mad(mad(v1255, 0.0208351f, -0.085133f), v1255, 0.180141f);
        float v1287 = mad(v40563.x, (v1197 * v625), mad(v40563.y, (v1205 * v625), mad(v40563.z, (v1201 * v625), v40559)));
        uint v1463 = asuint(v1287);
        float v1237 = mad(v1224, v1197, (-(v1232 * v1201)));
        uint v40569 = asuint(v1237);
        float v40570 = mad(mad(v40568, v1255, -0.3302995f), v1255, 0.999866f);
        float v40571 = float(asint(asuint(asint(v40558.w << 16u) >> 16)));
        uint v40572 = asuint(v40571);
        float v1263 = v1254 * v40570;
        float v1262 = mad((-v1254), v40570, 1.5707964f);
        float v1271 = mad(v40563.x, (v1232 * v40566), mad(v40563.y, (v1228 * v40566), mad(v40563.z, (v1224 * v40566), v40565)));
        uint v1306 = asuint(v1271);
        float v1272 = mad(v40563.x, (v1240 * v40566), mad(v40563.y, (v1237 * v40566), mad(v40563.z, (v1277 * v40566), v40567)));
        uint v40573 = asuint(v1272);
        uint v640 = (v10466.z >> 8u) & 255u;
        float v40574 = asfloat(v40558.y);
        float v1282 = trunc((0.03125f * v1271));
        float v40575 = asfloat(v40558.x);
        float v1285 = trunc((0.03125f * v1272));
        uint v645 = (v10466.z >> 16u) & 255u;
        float v1292 = mad(32.0f, (v1282 - v40560), mad(-32.0f, v1282, (v1271 - v40574)));
        uint v1293 = asuint(v1292);
        float v1294 = mad(32.0f, (v1285 - v40571), mad(-32.0f, v1285, (v1272 - v40575)));
        uint v1295 = asuint(v1294);
        float v1296 = v1287 - asfloat(v40558.z);
        uint v1297 = asuint(v1296);
        float v2346, v2348, v2349, v2353, v2354, v2355, v2356, v2357, v2358, v2360;
        float v2359, v2361, v2362, v2363, v2364, v2365, v2366, v2367, v2368, v2369;
        float v2370, v2371, v2372, v2373, v2374, v2375, v2376, v2378, v2379;
        uint v40576, v2350, v2351, v2352, v2377;
        if (v351) {
            float4 v40577 = asfloat(t2_1.Load4((v40562 + 12u)));
            uint v1310 = asuint(v40577.w);
            uint v40578 = asuint(v40577.x);
            float2 v1544 = asfloat(t2_1.Load2(((v547 + 28u) + v40561)));
            uint v1506 = asuint(v1544.x);
            uint v1472 = asuint(v1544.y);
            float v1552 = asfloat(t2_1.Load(((v547 + 56u) + v40561)));
            uint v40579 = asuint(v1552);
#else
        float v1237 = mad(v1228, v1201, (-(v1224 * v1205)));
        uint v1238 = asuint(v1237);
        float v1240 = mad(v1224, v1197, (-(v1232 * v1201)));
        uint v1241 = asuint(v1240);
        float v1246 = (v1240 == 0.0f) ? 0.0f : (v1240 * (1.0f / v1237));
        float v1248 = abs(v1246);
        bool v1251 = !(v1248 <= 1.0f);
        float v1254 = asfloat((v1251 ? asuint((1.0f / v1248)) : (0x7fffffffu & asuint(v1246))));
        float v1255 = v1254 * v1254;
        float v1257 = mad(mad(v1255, 0.0208351f, -0.085133f), v1255, 0.180141f);
        float v1259 = mad(mad(v1257, v1255, -0.3302995f), v1255, 0.999866f);
        float v1262 = mad((-v1254), v1259, 1.5707964f);
        float v1263 = v1254 * v1259;
        float v1271 = mad(v561.x, (v1240 * v610), mad(v561.y, (v1228 * v610), mad(v561.z, (v1205 * v610), v615)));
        float v1272 = mad(v561.x, (v1237 * v610), mad(v561.y, (v1232 * v610), mad(v561.z, (v1197 * v610), v505)));
        float v1277 = mad(v1232, v1205, (-(v1228 * v1197)));
        uint v1278 = asuint(v1277);
        float v1282 = trunc((0.03125f * v1271));
        float v1285 = trunc((0.03125f * v1272));
        float v1287 = mad(v561.x, (v1277 * v625), mad(v561.y, (v1224 * v625), mad(v561.z, (v1201 * v625), v628)));
#ifdef EXTENDED_VARYINGS
        float v30758 = mad(32.0f, (v1285 - v449), mad(-32.0f, v1285, (v1272 - v407.x)));
        uint v30759 = asuint(v30758);
        float v1292 = v1287 - v407.z;
        uint v1295 = asuint(v1292);
        float v1296 = mad(32.0f, (v1282 - v447), mad(-32.0f, v1282, (v1271 - v407.y)));
        uint v1297 = asuint(v1296);
        float v2346, v2347, v2348, v2349, v2350, v2354, v2355, v2356, v2357, v2358;
        float v2359, v2360, v2361, v2362, v2363, v2364, v2365, v2366, v2367, v2368;
        float v2369, v2370, v2371, v2372, v2373, v2374, v2375, v2376, v30760, v2377;
        float v2378, v2379;
        uint v2351, v2352, v2353, v30761;
        if (v351) {
#else
        float v1292 = v1287 - v407.z;
        uint v1293 = asuint(v1292);
        float v1294 = mad(32.0f, (v1285 - v449), mad(-32.0f, v1285, (v1272 - v407.x)));
        uint v1295 = asuint(v1294);
        float v1296 = mad(32.0f, (v1282 - v447), mad(-32.0f, v1282, (v1271 - v407.y)));
        uint v1297 = asuint(v1296);
        float v2346, v2347, v2348, v2349, v2350, v2354, v2355, v2356, v2357, v2358;
        float v2359, v2360, v2361, v2362, v2363, v2364, v2365, v2366, v2367, v2368;
        float v2369, v2370, v2371, v2372, v2373, v2374, v2375, v2376, v2378, v2379;
        uint v2351, v2352, v2353, v2377;
        if (v351) {
#endif
#endif
            float v1300 = -v402.y;
            float v1301 = v1300 - v1271;
            float v1303 = (-v402.x) - v1272;
            float v1305 = (-v402.z) - v1287;
#ifndef DIRECT_VIEWS
            uint v1306 = asuint(v1305);
            uint v1310 = v559.Load(min(((v547 + 24u) + v555), 0x7fffffc0u));
#endif
            float v1314 = mad(v1305, v1305, mad(v1303, v1303, (v1301 * v1301)));
            float v1315 = rsqrt(v1314);
            float v1316 = sqrt(v1314);
            float v1319 = (v1303 == 0.0f) ? 0.0f : (v1315 * v1303);
            float v1322 = (v1301 == 0.0f) ? 0.0f : (v1315 * v1301);
            bool v1324 = v1305 == 0.0f;
            float v1325 = v1324 ? 0.0f : (v1315 * v1305);
#ifdef DIRECT_VIEWS
            float v1332 = mad(v1205, v1325, mad(v1228, v1322, (v1319 * v1237)));
            float v1333 = mad(v1197, v1325, mad(v1232, v1322, (v1319 * v1240)));
            float v1339 = saturate((0.93333334f * (0.071428575f + mad(v1201, v1325, mad(v1224, v1322, (v1319 * v1277))))));
            float v1341 = rsqrt(mad(v1339, v1339, mad(v1333, v1333, (v1332 * v1332))));
            float v1344 = (v1333 == 0.0f) ? 0.0f : (v1341 * v1333);
            float v1347 = (v1332 == 0.0f) ? 0.0f : (v1341 * v1332);
#else
            float v1332 = mad(v1277, v1325, mad(v1240, v1322, (v1319 * v1237)));
            float v1333 = mad(v1224, v1325, mad(v1228, v1322, (v1319 * v1232)));
            float v1336 = 0.071428575f + mad(v1201, v1325, mad(v1205, v1322, (v1319 * v1197)));
            float v1339 = saturate((0.93333334f * v1336));
            float v1341 = rsqrt(mad(v1339, v1339, mad(v1332, v1332, (v1333 * v1333))));
            float v1344 = (v1332 == 0.0f) ? 0.0f : (v1341 * v1332);
            float v1347 = (v1333 == 0.0f) ? 0.0f : (v1341 * v1333);
#endif
            float v1353 = 1.0f / mad(v1341, v1339, mad(v1344, ((0.0f > v1344) ? -1.0f : 1.0f), abs(v1347)));
            float v1359 = saturate((mad(v1347, v1353, mad(v1344, v1353, 1.0f)) * 0.5f));
            float v1362 = saturate((mad(v1347, v1353, mad((-v1344), v1353, 1.0f)) * 0.5f));
            float v1365 = floor((7.0f * v1359));
            uint v1366 = asuint(v1365);
            float v1367 = floor((7.0f * v1362));
            uint v1368 = asuint(v1367);
            float v1369 = 1.0f + v1365;
            uint v1370 = asuint(v1369);
            float v1371 = 1.0f + v1367;
            uint v1372 = asuint(v1371);
#ifdef DIRECT_VIEWS
            float v1398 = mad(7.0f, v1362, (-v1367));
            float v1389 = mad(7.0f, v1359, (-v1365));
#endif
            float v1373 = v1369 + v1365;
            float v1374 = v1371 + v1367;
            float v1376 = 0.5f * v1374;
            float v1377 = mad(-0.5f, v1373, v1369);
            float v1378 = mad(-0.5f, v1374, v1367);
            float v1385 = mad(v1378, mad(7.0f, v1362, (-v1376)), (-(v1377 * mad(7.0f, v1359, (-(0.5f * v1373))))));
            bool v1386 = 0.0f > v1385;
#ifdef DIRECT_VIEWS
            float v1400 = (0.0f <= v1385) ? 1.0f : 0.0f;
            float v1401 = mad(v1400, (v1398 - v1389), v1389);
            float v1405 = mad(v1400, (v1389 - v1398), v1398);
            float v40580 = v1386 ? -1.0f : 1.0f;
            uint v40581 = asuint(mad(v1378, v40580, v1376));
            float v1406 = v1386 ? 1.0f : 0.0f;
            float v1407 = mad(((v1401 * -2.0f) + 1.0f), v1406, v1401);
            uint v40582 = asuint(mad(v1373, 0.5f, (-(v40580 * v1377))));
            float v1410 = mad(((v1405 * -2.0f) + 1.0f), v1406, v1405);
            bool v1412 = v1410 < v1407;
            float v1413 = max(v1410, v1407);
            float v1415 = (1.0f - v1407) - v1410;
            float v40583 = min(v1410, v1407);
            uint v40584 = v1412 ? v1372 : v1368;
            uint v40585 = v1412 ? v1366 : v1370;
            bool v40586 = v1413 < v1415;
            float v40587 = min(v1413, v1415);
            uint v40588 = v1412 ? v1368 : v1372;
            uint v40589 = v1412 ? v1370 : v1366;
            float v40590 = max(v1413, v1415);
            uint v40591 = v40586 ? v40585 : v40582;
            bool v40592 = v40583 < v40587;
            uint v1416 = v40586 ? v40584 : v40581;
            uint v1417 = v40586 ? v40581 : v40584;
            uint v1418 = v40586 ? v40582 : v40585;
            uint v1419 = v40592 ? v1416 : v40588;
            float v1429 = asfloat(v1418);
            float v1430 = asfloat(v1417);
            float v40593 = asfloat((v40592 ? v40591 : v40589));
            float v40594 = asfloat(v1419);
            float v40595 = asfloat((v40592 ? v40589 : v40591));
            float v40596 = asfloat((v40592 ? v40588 : v1416));
            uint v40597 = t1_252.Load((v56 + 0x2f8u));
            bool v40598 = asint(v40597) < 0;
            ByteAddressBuffer v40599 = ResourceDescriptorHeap[min((v40598 ? 606783u : (v40597 & 0xfffffffu)), 999999u)];
            float4 v40600 = asfloat(v40599.Load4(((v40598 ? (v40597 << 4u) : 0u) + 16u)));
            float v40601 = 0.14285715f * (v40593 - v40594);
            float v1477 = 0.14285715f * (v40595 - v40596);
            float v1433 = 0.14285715f * (v1429 - v1430);
            float v1434 = mad(0.14285715f, (v40596 + v40595), -1.0f);
            float v40602 = mad(0.14285715f, (v40594 + v40593), -1.0f);
            float v1488 = mad(0.14285715f, (v1430 + v1429), -1.0f);
            float v1441 = mad(1.1428572f, ((1.0f - abs(v1477)) - abs(v1434)), -0.14285715f);
            float v1517 = mad(1.1428572f, ((1.0f - abs(v40601)) - abs(v40602)), -0.14285715f);
            float v1525 = mad(1.1428572f, ((1.0f - abs(v1433)) - abs(v1488)), -0.14285715f);
            uint v40603 = asuint(v1525);
            float v40604 = mad((v40600.w - v40600.z), saturate(mad(v1316, v40600.x, v40600.y)), v40600.z);
            float v40605 = rsqrt(mad(v1517, v1517, mad(v40601, v40601, (v40602 * v40602))));
            uint v40606 = asuint(v40605);
            float v1490 = rsqrt(mad(v1441, v1441, mad(v1477, v1477, (v1434 * v1434))));
            uint v40607 = asuint(v1490);
            float v40608 = max(abs(mad(7.0f, v1359, -3.5f)), abs(mad(7.0f, v1362, -3.5f)));
            float v40609 = (0.2857143f * v40604) * (-0.33333334f + v40590);
            float v1443 = rsqrt(mad(v1525, v1525, mad(v1433, v1433, (v1488 * v1488))));
            float v1446 = (v40601 == 0.0f) ? 0.0f : (v40605 * v40601);
            float v1449 = (v40602 == 0.0f) ? 0.0f : (v40605 * v40602);
            float v1460 = mad(v40609, v40608, v40590);
            uint v1461 = asuint(v1460);
            float v1493 = (v1477 == 0.0f) ? 0.0f : (v1490 * v1477);
            float v1496 = (v1433 == 0.0f) ? 0.0f : (v1443 * v1433);
            float v1499 = (v1488 == 0.0f) ? 0.0f : (v1443 * v1488);
            float v40610 = (v1434 == 0.0f) ? 0.0f : (v1490 * v1434);
            float v1580 = saturate(mad((v40609 * v40608), -0.5f, max(v40583, v40587)));
            float v1530 = (v1517 == 0.0f) ? 0.0f : (v1517 * v40605);
            float v1533 = (v1441 == 0.0f) ? 0.0f : (v1441 * v1490);
            uint v40611 = asuint(v1533);
            float v1536 = (v1525 == 0.0f) ? 0.0f : (v1525 * v1443);
            uint v1554 = asuint(v1536);
            float v1559 = mad(v1224, v1536, mad(v1228, v1499, (v1496 * v1232)));
            uint v1560 = asuint(v1559);
            float v1561 = mad(v1201, v1536, mad(v1205, v1499, (v1496 * v1197)));
            uint v1562 = asuint(v1561);
            float v1563 = mad(v1277, v1536, mad(v1237, v1499, (v1496 * v1240)));
            uint v1564 = asuint(v1563);
            float v1507 = mad(v1201, v1533, mad(v1205, v40610, (v1493 * v1197)));
            uint v40612 = asuint(v1507);
            float v1511 = mad(v1224, v1533, mad(v1228, v40610, (v1493 * v1232)));
            uint v1548 = asuint(v1511);
            float v1509 = mad(v1277, v1533, mad(v1237, v40610, (v1493 * v1240)));
            uint v40613 = asuint(v1509);
            float v1459 = mad(v1201, v1530, mad(v1205, v1449, (v1446 * v1197)));
            uint v40614 = asuint(v1459);
            float v1462 = mad(v1224, v1530, mad(v1228, v1449, (v1446 * v1232)));
            uint v40615 = asuint(v1462);
            float v40616 = mad(v1277, v1530, mad(v1237, v1449, (v1446 * v1240)));
            uint v1546 = asuint(v40616);
            uint v1571 = ((v1310 >> 16u) & 255u) << 2u;
            float v753 = v40577.x + v40577.x;
            uint v40617 = asuint(v753);
            float v40618 = v1544.x * v40566;
            uint v40619 = asuint(v40618);
            float v40620 = saturate((1.0f - v1460));
            uint v40621 = asuint(v40620);
            float v1587 = 1.0f / ((v1544.y * v625) * v753);
            uint v1508 = asuint(v1587);
            float v1575 = v40620 - v1580;
            float v1586 = 1.0f / (v40618 * v753);
            uint v1510 = asuint(v1586);
            uint v1589 = 0u;
            uint v1590 = v1310;
#else
            float v1389 = mad(7.0f, v1362, (-v1367));
            float v1390 = v1386 ? -1.0f : 1.0f;
            uint v1393 = asuint(mad(v1378, v1390, v1376));
            uint v1396 = asuint(mad(v1373, 0.5f, (-(v1390 * v1377))));
            float v1398 = mad(7.0f, v1359, (-v1365));
            float v1400 = (0.0f <= v1385) ? 1.0f : 0.0f;
            float v1401 = mad(v1400, (v1398 - v1389), v1389);
            float v1405 = mad(v1400, (v1389 - v1398), v1398);
            float v1406 = v1386 ? 1.0f : 0.0f;
            float v1407 = mad(((v1401 * -2.0f) + 1.0f), v1406, v1401);
            float v1410 = mad(((v1405 * -2.0f) + 1.0f), v1406, v1405);
#ifdef EXTENDED_VARYINGS
            float v1413 = max(v1407, v1410);
            uint v1414 = asuint(v1413);
            bool v1412 = v1407 < v1410;
            float v1415 = (1.0f - v1410) - v1407;
            uint v30762 = v1412 ? v1366 : v1370;
            float v30763 = min(v1407, v1410);
            float v30764 = min(v1413, v1415);
            float v1423 = max(v30763, v30764);
            bool v1420 = v1413 < v1415;
            bool v1426 = v30763 < v30764;
            uint v1416 = v1412 ? v1372 : v1368;
            uint v1417 = v1420 ? v1396 : v30762;
            uint v1418 = v1412 ? v1368 : v1372;
            uint v1419 = v1412 ? v1370 : v1366;
            uint v1424 = v1420 ? v30762 : v1396;
            uint v1427 = v1420 ? v1393 : v1416;
            uint v1428 = v1426 ? v1424 : v1419;
            float v1429 = asfloat(v1417);
            float v1430 = asfloat(v1427);
            uint v1506 = v1426 ? v1419 : v1424;
#else
            bool v1412 = v1407 < v1410;
            float v1413 = max(v1407, v1410);
            uint v1414 = asuint(v1413);
            float v1415 = (1.0f - v1410) - v1407;
            uint v1416 = v1412 ? v1372 : v1368;
            uint v1417 = v1412 ? v1366 : v1370;
            uint v1418 = v1412 ? v1368 : v1372;
            uint v1419 = v1412 ? v1370 : v1366;
            bool v1420 = v1413 < v1415;
            float v1421 = min(v1407, v1410);
            float v1422 = min(v1413, v1415);
            float v1423 = max(v1421, v1422);
            uint v1424 = v1420 ? v1393 : v1416;
            uint v1425 = v1420 ? v1417 : v1396;
            bool v1426 = v1421 < v1422;
            uint v1427 = v1420 ? v1396 : v1417;
            uint v1428 = v1426 ? v1425 : v1419;
            float v1429 = asfloat(v1427);
            float v1430 = asfloat(v1424);
#endif
            float v1433 = 0.14285715f * (v1429 - v1430);
            float v1434 = mad(0.14285715f, (v1430 + v1429), -1.0f);
            float v1441 = mad(1.1428572f, ((1.0f - abs(v1433)) - abs(v1434)), -0.14285715f);
            float v1443 = rsqrt(mad(v1441, v1441, mad(v1433, v1433, (v1434 * v1434))));
            float v1446 = (v1433 == 0.0f) ? 0.0f : (v1443 * v1433);
            float v1449 = (v1434 == 0.0f) ? 0.0f : (v1443 * v1434);
            float v1452 = (v1441 == 0.0f) ? 0.0f : (v1441 * v1443);
            float v1459 = mad(v1197, v1452, mad(v1232, v1449, (v1446 * v1237)));
            float v1460 = mad(v1205, v1452, mad(v1228, v1449, (v1446 * v1240)));
            uint v1461 = asuint(v1460);
            float v1462 = mad(v1201, v1452, mad(v1224, v1449, (v1446 * v1277)));
            uint v1463 = asuint(v1462);
            uint v1464 = v1420 ? v1416 : v1393;
            float4 v1466 = asfloat(v1017.Load4((v1014 + 16u)));
            uint v1471 = v1426 ? v1464 : v1418;
            uint v1472 = v1426 ? v1418 : v1464;
            float v1473 = asfloat(v1428);
            float v1474 = asfloat(v1471);
#ifdef EXTENDED_VARYINGS
            float v30765 = asfloat(v1506);
            float v30766 = asfloat(v1472);
            float v1477 = 0.14285715f * (v1473 - v1474);
            float v1478 = mad(0.14285715f, (v1474 + v1473), -1.0f);
            float v1517 = 0.14285715f * (v30765 - v30766);
            float v1518 = mad(0.14285715f, (v30766 + v30765), -1.0f);
            float v30767 = mad(1.1428572f, ((1.0f - abs(v1477)) - abs(v1478)), -0.14285715f);
            float v1488 = mad(1.1428572f, ((1.0f - abs(v1517)) - abs(v1518)), -0.14285715f);
            float v1490 = rsqrt(mad(v30767, v30767, mad(v1477, v1477, (v1478 * v1478))));
            float v1493 = (v1477 == 0.0f) ? 0.0f : (v1490 * v1477);
            float v1496 = (v1478 == 0.0f) ? 0.0f : (v1490 * v1478);
            float v1499 = (v30767 == 0.0f) ? 0.0f : (v30767 * v1490);
#else
            float v1477 = 0.14285715f * (v1473 - v1474);
            float v1478 = mad(0.14285715f, (v1474 + v1473), -1.0f);
            float v1488 = mad(1.1428572f, ((1.0f - abs(v1477)) - abs(v1478)), -0.14285715f);
            float v1490 = rsqrt(mad(v1488, v1488, mad(v1477, v1477, (v1478 * v1478))));
            float v1493 = (v1477 == 0.0f) ? 0.0f : (v1490 * v1477);
            float v1496 = (v1478 == 0.0f) ? 0.0f : (v1490 * v1478);
            float v1499 = (v1488 == 0.0f) ? 0.0f : (v1488 * v1490);
            uint v1506 = v1426 ? v1419 : v1425;
#endif
            float v1507 = mad(v1197, v1499, mad(v1232, v1496, (v1493 * v1237)));
            uint v1508 = asuint(v1507);
            float v1509 = mad(v1205, v1499, mad(v1228, v1496, (v1493 * v1240)));
            uint v1510 = asuint(v1509);
            float v1511 = mad(v1201, v1499, mad(v1224, v1496, (v1493 * v1277)));
            uint v1512 = asuint(v1511);
#ifdef EXTENDED_VARYINGS
            float v1527 = rsqrt(mad(v1488, v1488, mad(v1517, v1517, (v1518 * v1518))));
            float v1530 = (v1517 == 0.0f) ? 0.0f : (v1527 * v1517);
            float v1533 = (v1518 == 0.0f) ? 0.0f : (v1527 * v1518);
            float v1536 = (v1488 == 0.0f) ? 0.0f : (v1488 * v1527);
#else
            float v1513 = asfloat(v1506);
            float v1514 = asfloat(v1472);
            float v1517 = 0.14285715f * (v1513 - v1514);
            float v1518 = mad(0.14285715f, (v1514 + v1513), -1.0f);
            float v1525 = mad(1.1428572f, ((1.0f - abs(v1517)) - abs(v1518)), -0.14285715f);
            float v1527 = rsqrt(mad(v1525, v1525, mad(v1517, v1517, (v1518 * v1518))));
            float v1530 = (v1517 == 0.0f) ? 0.0f : (v1527 * v1517);
            float v1533 = (v1518 == 0.0f) ? 0.0f : (v1527 * v1518);
            float v1536 = (v1525 == 0.0f) ? 0.0f : (v1525 * v1527);
            float v1540 = max(v1413, v1415);
            float2 v1544 = asfloat(v559.Load2(min(((v547 + 28u) + v555), 0x7fffffc0u)));
            uint v1546 = asuint(v1544.x);
            uint v1548 = asuint(v1544.y);
            float v1552 = asfloat(v559.Load(min(((v547 + 56u) + v555), 0x7fffffc0u)));
            uint v1554 = asuint(v1552);
#endif
            float v1559 = mad(v1197, v1536, mad(v1232, v1533, (v1530 * v1237)));
            uint v1560 = asuint(v1559);
            float v1561 = mad(v1205, v1536, mad(v1228, v1533, (v1530 * v1240)));
            uint v1562 = asuint(v1561);
            float v1563 = mad(v1201, v1536, mad(v1224, v1533, (v1530 * v1277)));
            uint v1564 = asuint(v1563);
            float v1565 = mad((v1466.w - v1466.z), saturate(mad(v1316, v1466.x, v1466.y)), v1466.z);
#ifdef EXTENDED_VARYINGS
            float v1540 = max(v1413, v1415);
            float v1568 = (0.2857143f * v1565) * (-0.33333334f + v1540);
            float2 v1544 = asfloat(v559.Load2(min(((v547 + 28u) + v555), 0x7fffffc0u)));
            uint v1548 = asuint(v1544.x);
            uint v30768 = asuint(v1544.y);
            float v30769 = asfloat(v559.Load(min(((v547 + 56u) + v555), 0x7fffffc0u)));
            uint v30770 = asuint(v30769);
            float v1574 = max(abs(mad(7.0f, v1359, -3.5f)), abs(mad(7.0f, v1362, -3.5f)));
            uint v1571 = ((v1310 >> 16u) & 255u) << 2u;
#else
            float v1568 = (0.2857143f * v1565) * (-0.33333334f + v1540);
            uint v1571 = ((v1310 >> 16u) & 255u) << 2u;
            float v1574 = max(abs(mad(7.0f, v1359, -3.5f)), abs(mad(7.0f, v1362, -3.5f)));
#endif
            float v1575 = mad(v1568, v1574, v1540);
            float v1580 = saturate(mad((v1568 * v1574), -0.5f, v1423));
            float v1581 = saturate((1.0f - v1575)) - v1580;
            float v1586 = 1.0f / ((v1544.x * v610) * v753);
            float v1587 = 1.0f / ((v1544.y * v625) * v753);
            uint v1589 = 0u;
            uint v1590 = v1414;
#endif
            uint v1647;
            [loop] while (true) {
                uint v1591 = WaveReadLaneFirst(v1571);
                bool v1592 = v1591 == v1571;
                bool v1594 = (v1591 & 1u) != 0u;
                bool v1615 = ((v1591 >> 1u) & 1u) != 0u;
#ifdef EXTENDED_VARYINGS
                uint v1616 = v1615 ? (v1594 ? 0u : v1278) : (v1594 ? v1241 : v1238);
                uint v1617 = v1615 ? (v1594 ? 0u : v1225) : (v1594 ? v1229 : v1233);
                uint v1618 = v1615 ? (v1594 ? 0u : v1202) : (v1594 ? v1206 : v1198);
                uint v1619 = v1615 ? (v1594 ? 0x3f800000u : v1295) : (v1594 ? v1297 : v30759);
                uint v1620 = v1615 ? (v1594 ? v1463 : v30770) : (v1594 ? v1471 : v1427);
                uint v1621 = v1615 ? (v1594 ? v1510 : v1512) : (v1594 ? v1508 : v1461);
                uint v1622 = v1615 ? (v1594 ? v1417 : v1562) : (v1594 ? v1564 : v1560);
                uint v1623 = v1615 ? (v1594 ? v1506 : v1571) : (v1594 ? v1306 : v1428);
                uint v30771 = v1615 ? 0u : (v1594 ? v30768 : v1548);
#elif defined(DIRECT_VIEWS)
                uint v1616 = v1615 ? (v1594 ? 0u : v1198) : (v1594 ? v1233 : v1241);
                uint v1617 = v1615 ? (v1594 ? 0u : v1206) : (v1594 ? v1229 : v40569);
                uint v1618 = v1615 ? (v1594 ? 0u : v1202) : (v1594 ? v1225 : v1278);
                uint v1619 = v1615 ? (v1594 ? 0x3f800000u : v1297) : (v1594 ? v1293 : v1295);
                uint v1620 = v1615 ? (v1594 ? v40573 : v1463) : (v1594 ? v1424 : v1427);
                uint v1621 = v1615 ? (v1594 ? v1510 : v1512) : (v1594 ? v1508 : v1306);
                uint v1622 = v1615 ? (v1594 ? v40579 : v40572) : (v1594 ? v1471 : v1428);
                uint v1623 = v1615 ? (v1594 ? v1506 : v40614) : (v1594 ? v40578 : v40612);
                uint v40622 = v1615 ? (v1594 ? v1546 : v1562) : (v1594 ? v40613 : v1472);
                uint v40623 = v1615 ? (v1594 ? v1560 : v40615) : (v1594 ? v1564 : v1548);
                uint v40624 = v1615 ? (v1594 ? v1590 : v1417) : (v1594 ? v1418 : v1419);
                uint v40625 = v1615 ? (v1594 ? v40603 : v1571) : (v1594 ? v40611 : v1554);
                uint v40626 = v1615 ? (v1594 ? v40621 : v40606) : (v1594 ? v40607 : v1461);
#else
                uint v1616 = v1615 ? (v1594 ? 0u : v1278) : (v1594 ? v1241 : v1238);
                uint v1617 = v1615 ? (v1594 ? 0u : v1225) : (v1594 ? v1229 : v1233);
                uint v1618 = v1615 ? (v1594 ? 0u : v1202) : (v1594 ? v1206 : v1198);
                uint v1619 = v1615 ? (v1594 ? 0x3f800000u : v1293) : (v1594 ? v1297 : v1295);
                uint v1620 = v1615 ? (v1594 ? v1461 : v1463) : (v1594 ? v1424 : v1427);
                uint v1621 = v1615 ? (v1594 ? v1510 : v1512) : (v1594 ? v1508 : v1306);
                uint v1622 = v1615 ? (v1594 ? v1560 : v1554) : (v1594 ? v1471 : v1428);
                uint v1623 = v1615 ? (v1594 ? v1506 : v1590) : (v1594 ? v1562 : v1564);
                uint v1624 = v1615 ? (v1594 ? v1546 : 0u) : (v1594 ? 0u : v1472);
#endif
                bool v1627 = ((v1591 >> 2u) & 1u) != 0u;
                bool v1634 = ((v1591 >> 3u) & 1u) != 0u;
                uint v1635 = v1634 ? (v1627 ? v1619 : v1618) : (v1627 ? v1617 : v1616);
                uint v1636 = v1634 ? (v1627 ? v1623 : v1622) : (v1627 ? v1621 : v1620);
#ifdef EXTENDED_VARYINGS
                bool v1638 = ((v1591 >> 4u) & 1u) != 0u;
                uint v1641 = (v1638 || v1634) ? 0u : (v1627 ? v30771 : (v1594 ? 0u : (v1615 ? v1472 : v1590)));
                uint v1644 = (((v1591 >> 5u) & 1u) != 0u) ? v1641 : (v1638 ? v1636 : v1635);
#elif defined(DIRECT_VIEWS)
                uint v40627 = v1634 ? (v1627 ? v40625 : v40624) : (v1627 ? v40623 : v40622);
                uint v40628 = v1634 ? 0u : (v1627 ? (v1615 ? 0u : (v1594 ? v40617 : v40619)) : v40626);
                bool v1638 = ((v1591 >> 4u) & 1u) != 0u;
                uint v1644 = (((v1591 >> 5u) & 1u) != 0u) ? (v1638 ? v40628 : v40627) : (v1638 ? v1636 : v1635);
#else
                bool v1638 = ((v1591 >> 4u) & 1u) != 0u;
                uint v1641 = (v1638 || v1634) ? 0u : (v1627 ? (v1615 ? 0u : (v1594 ? v1571 : v1548)) : v1624);
                uint v1644 = (((v1591 >> 5u) & 1u) != 0u) ? v1641 : (v1638 ? v1636 : v1635);
#endif
                v1647 = v1592 ? ((v1591 < 64u) ? v1644 : 0u) : v1590;
                uint v1648 = v1589 + 1u;
                if (v1592 || (v1648 >= 0x100u)) {
                    break;
                } else {
                    v1589 = v1648;
                    v1590 = v1647;
                }
                continue;
            }
            uint v1653 = 0u;
#ifdef DIRECT_VIEWS
            uint v1654 = v1554;
#else
            uint v1654 = 0u;
#endif
            uint v1711;
            [loop] while (true) {
                uint v1655 = WaveReadLaneFirst(v1571);
                bool v1656 = v1655 == v1571;
                bool v1658 = (v1655 & 1u) != 0u;
                bool v1678 = ((v1655 >> 1u) & 1u) != 0u;
#ifdef EXTENDED_VARYINGS
                uint v1679 = v1678 ? (v1658 ? v1233 : 0u) : (v1658 ? v1278 : v1241);
                uint v1680 = v1678 ? (v1658 ? v1198 : 0u) : (v1658 ? v1225 : v1229);
                uint v1681 = v1678 ? (v1658 ? v30759 : 0u) : (v1658 ? v1202 : v1206);
                uint v1682 = v1678 ? (v1658 ? v1427 : 0x3f800000u) : (v1658 ? v1295 : v1297);
                uint v1683 = v1678 ? (v1658 ? v1461 : v1463) : (v1658 ? v30770 : v1471);
                uint v1684 = v1678 ? (v1658 ? v1560 : v1510) : (v1658 ? v1512 : v1508);
                uint v1685 = v1678 ? (v1658 ? v1428 : v1417) : (v1658 ? v1562 : v1564);
                uint v1686 = v1678 ? (v1658 ? v1647 : v1506) : (v1658 ? v1571 : v1306);
                uint v1687 = v1678 ? (v1658 ? v1548 : 0u) : (v1658 ? v1472 : v1654);
#elif defined(DIRECT_VIEWS)
                uint v1679 = v1678 ? (v1658 ? v40569 : 0u) : (v1658 ? v1198 : v1233);
                uint v1680 = v1678 ? (v1658 ? v1278 : 0u) : (v1658 ? v1206 : v1229);
                uint v1681 = v1678 ? (v1658 ? v1295 : 0u) : (v1658 ? v1202 : v1225);
                uint v1682 = v1678 ? (v1658 ? v1427 : 0x3f800000u) : (v1658 ? v1297 : v1293);
                uint v1683 = v1678 ? (v1658 ? v1306 : v40573) : (v1658 ? v1463 : v1424);
                uint v1684 = v1678 ? (v1658 ? v1428 : v1510) : (v1658 ? v1512 : v1508);
                uint v1685 = v1678 ? (v1658 ? v40612 : v40579) : (v1658 ? v40572 : v1471);
                uint v1686 = v1678 ? (v1658 ? v1472 : v1506) : (v1658 ? v40614 : v40578);
                uint v40629 = v1678 ? (v1658 ? v1548 : v1546) : (v1658 ? v1562 : v40613);
                uint v40630 = v1678 ? (v1658 ? v1419 : v1560) : (v1658 ? v40615 : v1564);
                uint v40631 = v1678 ? (v1658 ? v1654 : v1647) : (v1658 ? v1417 : v1418);
                uint v40632 = v1678 ? (v1658 ? v1461 : v40603) : (v1658 ? v1571 : v40611);
                uint v40633 = v1678 ? (v1658 ? v40619 : v40621) : (v1658 ? v40606 : v40607);
#else
                uint v1679 = v1678 ? (v1658 ? v1233 : 0u) : (v1658 ? v1278 : v1241);
                uint v1680 = v1678 ? (v1658 ? v1198 : 0u) : (v1658 ? v1225 : v1229);
                uint v1681 = v1678 ? (v1658 ? v1295 : 0u) : (v1658 ? v1202 : v1206);
                uint v1682 = v1678 ? (v1658 ? v1427 : 0x3f800000u) : (v1658 ? v1293 : v1297);
                uint v1683 = v1678 ? (v1658 ? v1306 : v1461) : (v1658 ? v1463 : v1424);
                uint v1684 = v1678 ? (v1658 ? v1428 : v1510) : (v1658 ? v1512 : v1508);
                uint v1685 = v1678 ? (v1658 ? v1564 : v1560) : (v1658 ? v1554 : v1471);
                uint v1686 = v1678 ? (v1658 ? v1472 : v1506) : (v1658 ? v1647 : v1562);
                uint v1687 = v1678 ? (v1658 ? v1548 : v1546) : (v1658 ? 0u : v1654);
#endif
                bool v1691 = ((v1655 >> 2u) & 1u) != 0u;
                bool v1698 = ((v1655 >> 3u) & 1u) != 0u;
                uint v1699 = v1698 ? (v1691 ? v1682 : v1681) : (v1691 ? v1680 : v1679);
                uint v1700 = v1698 ? (v1691 ? v1686 : v1685) : (v1691 ? v1684 : v1683);
#ifdef EXTENDED_VARYINGS
                bool v1702 = ((v1655 >> 4u) & 1u) != 0u;
                uint v1705 = (v1702 || v1698) ? 0u : (v1691 ? ((v1678 || v1658) ? 0u : v30768) : v1687);
                uint v1708 = (((v1655 >> 5u) & 1u) != 0u) ? v1705 : (v1702 ? v1700 : v1699);
#elif defined(DIRECT_VIEWS)
                uint v40634 = v1698 ? (v1691 ? v40632 : v40631) : (v1691 ? v40630 : v40629);
                uint v40635 = v1698 ? 0u : (v1691 ? ((v1678 || v1658) ? 0u : v40617) : v40633);
                bool v1702 = ((v1655 >> 4u) & 1u) != 0u;
                uint v1708 = (((v1655 >> 5u) & 1u) != 0u) ? (v1702 ? v40635 : v40634) : (v1702 ? v1700 : v1699);
#else
                bool v1702 = ((v1655 >> 4u) & 1u) != 0u;
                uint v1705 = (v1702 || v1698) ? 0u : (v1691 ? ((v1678 || v1658) ? 0u : v1571) : v1687);
                uint v1708 = (((v1655 >> 5u) & 1u) != 0u) ? v1705 : (v1702 ? v1700 : v1699);
#endif
                v1711 = v1656 ? ((v1655 < 64u) ? v1708 : 0u) : v1654;
                uint v1712 = v1653 + 1u;
                if (v1656 || (v1712 >= 0x100u)) {
                    break;
                } else {
                    v1653 = v1712;
                    v1654 = v1711;
                }
                continue;
            }
            uint v1717 = 0u;
#ifdef DIRECT_VIEWS
            uint v1718 = v40611;
#else
            uint v1718 = 0u;
#endif
            uint v1773;
            [loop] while (true) {
                uint v1719 = WaveReadLaneFirst(v1571);
                bool v1720 = v1719 == v1571;
                bool v1722 = (v1719 & 1u) != 0u;
                bool v1742 = ((v1719 >> 1u) & 1u) != 0u;
#ifdef EXTENDED_VARYINGS
                uint v1743 = v1742 ? (v1722 ? v1229 : v1233) : (v1722 ? 0u : v1278);
                uint v1744 = v1742 ? (v1722 ? v1206 : v1198) : (v1722 ? 0u : v1225);
                uint v1745 = v1742 ? (v1722 ? v1297 : v30759) : (v1722 ? 0u : v1202);
                uint v1746 = v1742 ? (v1722 ? v1471 : v1427) : (v1722 ? 0x3f800000u : v1295);
                uint v1747 = v1742 ? (v1722 ? v1508 : v1461) : (v1722 ? v1463 : v30770);
                uint v1748 = v1742 ? (v1722 ? v1564 : v1560) : (v1722 ? v1510 : v1512);
                uint v1749 = v1742 ? (v1722 ? v1306 : v1428) : (v1722 ? v1417 : v1562);
                uint v1750 = v1742 ? (v1722 ? v1711 : v1647) : (v1722 ? v1506 : v1571);
                uint v1751 = v1742 ? (v1722 ? v30768 : v1548) : (v1722 ? v1718 : v1472);
#elif defined(DIRECT_VIEWS)
                uint v1743 = v1742 ? (v1722 ? v1229 : v40569) : (v1722 ? 0u : v1198);
                uint v1744 = v1742 ? (v1722 ? v1225 : v1278) : (v1722 ? 0u : v1206);
                uint v1745 = v1742 ? (v1722 ? v1293 : v1295) : (v1722 ? 0u : v1202);
                uint v1746 = v1742 ? (v1722 ? v1424 : v1427) : (v1722 ? 0x3f800000u : v1297);
                uint v1747 = v1742 ? (v1722 ? v1508 : v1306) : (v1722 ? v40573 : v1463);
                uint v1748 = v1742 ? (v1722 ? v1471 : v1428) : (v1722 ? v1510 : v1512);
                uint v1749 = v1742 ? (v1722 ? v40578 : v40612) : (v1722 ? v40579 : v40572);
                uint v1750 = v1742 ? (v1722 ? v40613 : v1472) : (v1722 ? v1506 : v40614);
                uint v1751 = v1742 ? (v1722 ? v1564 : v1548) : (v1722 ? v1546 : v1562);
                uint v40636 = v1742 ? (v1722 ? v1418 : v1419) : (v1722 ? v1560 : v40615);
                uint v40637 = v1742 ? (v1722 ? v1718 : v1711) : (v1722 ? v1647 : v1417);
                uint v40638 = v1742 ? (v1722 ? v40607 : v1461) : (v1722 ? v40603 : v1571);
                uint v40639 = v1742 ? (v1722 ? v40617 : v40619) : (v1722 ? v40621 : v40606);
#else
                uint v1743 = v1742 ? (v1722 ? v1229 : v1233) : (v1722 ? 0u : v1278);
                uint v1744 = v1742 ? (v1722 ? v1206 : v1198) : (v1722 ? 0u : v1225);
                uint v1745 = v1742 ? (v1722 ? v1297 : v1295) : (v1722 ? 0u : v1202);
                uint v1746 = v1742 ? (v1722 ? v1424 : v1427) : (v1722 ? 0x3f800000u : v1293);
                uint v1747 = v1742 ? (v1722 ? v1508 : v1306) : (v1722 ? v1461 : v1463);
                uint v1748 = v1742 ? (v1722 ? v1471 : v1428) : (v1722 ? v1510 : v1512);
                uint v1749 = v1742 ? (v1722 ? v1562 : v1564) : (v1722 ? v1560 : v1554);
                uint v1750 = v1742 ? (v1722 ? v1711 : v1472) : (v1722 ? v1506 : v1647);
                uint v1751 = v1742 ? (v1722 ? v1571 : v1548) : (v1722 ? v1546 : v1718);
#endif
                bool v1753 = ((v1719 >> 2u) & 1u) != 0u;
                bool v1759 = ((v1719 >> 3u) & 1u) != 0u;
                uint v1760 = v1759 ? (v1753 ? v1746 : v1745) : (v1753 ? v1744 : v1743);
                uint v1761 = v1759 ? (v1753 ? v1750 : v1749) : (v1753 ? v1748 : v1747);
#ifdef DIRECT_VIEWS
                uint v40640 = v1759 ? (v1753 ? v40638 : v40637) : (v1753 ? v40636 : v1751);
                bool v1764 = ((v1719 >> 4u) & 1u) != 0u;
                uint v1767 = v1764 ? ((v1759 || v1753) ? 0u : v40639) : v40640;
#else
                bool v1764 = ((v1719 >> 4u) & 1u) != 0u;
                uint v1767 = (v1764 || (v1759 || v1753)) ? 0u : v1751;
#endif
                uint v1770 = (((v1719 >> 5u) & 1u) != 0u) ? v1767 : (v1764 ? v1761 : v1760);
                v1773 = v1720 ? ((v1719 < 64u) ? v1770 : 0u) : v1718;
                uint v1774 = v1717 + 1u;
                if (v1720 || (v1774 >= 0x100u)) {
                    break;
                } else {
                    v1717 = v1774;
                    v1718 = v1773;
                }
                continue;
            }
#ifdef DIRECT_VIEWS
            bool v1778 = 0.0f > v1232;
            bool v1779 = 0.0f > v1240;
            uint v1782 = v1251 ? asuint(v1262) : asuint(v1263);
            uint v1785 = (!(0.0f <= v1246)) ? (v1782 ^ 0x80000000u) : v1782;
            bool v1786 = 0.0f <= v1232;
            float v1787 = asfloat(v1785);
            uint v1791 = (v1786 && v1779) ? asuint((3.1415927f + v1787)) : v1785;
            uint v1796 = (v1779 && v1778) ? asuint((-3.1415927f + v1787)) : v1791;
            bool v1794 = 0.0f == v1240;
            uint v1800 = (v1794 && v1786) ? 0x3fc90fdbu : ((v1794 && v1778) ? 0xbfc90fdbu : v1796);
            float v1801 = saturate(v1575);
            float v1802 = saturate(v1460);
            uint v40641 = asuint(v1802);
            float v1806 = asfloat(v1647);
            float v1808 = asfloat(v1773);
            float v40642 = mad(v1808, v40616, (-(v1806 * v1459)));
            float v1810 = asfloat(v1711);
            float v1815 = mad(v1810, v1459, (-(v1808 * v1462)));
            float v1817 = mad(v1810, v1561, (-(v1808 * v1559)));
            float v1819 = mad(v1808, v1509, (-(v1806 * v1507)));
            float v1824 = mad(v1810, v1507, (-(v1808 * v1511)));
            float v1826 = mad(v1806, v1462, (-(v1810 * v40616)));
            float v1831 = mad(v1806, v1511, (-(v1810 * v1509)));
            float v40643 = v40577.x * v40566;
            float v1903 = v40577.x * v625;
            float v1844 = rsqrt(max(mad(v1826, v1826, mad(v1815, v1815, (v40642 * v40642))), 1.1754944e-38f));
            float v1852 = rsqrt(max(mad(v1831, v1831, mad(v1824, v1824, (v1819 * v1819))), 1.1754944e-38f));
            uint v1853 = asuint(int(mad(8.0f, v1430, v1429)));
            float v1854 = 15.0f * v1552;
            float v1855 = v1844 * v1815;
            float v1856 = v1844 * v1826;
            float v1999 = v1844 * v40642;
            uint v40644 = 5u + v5.w;
            float4 v1892 = asfloat(cb128[(10u + v5.w)]);
            float v1862 = v1852 * v1824;
            float v1863 = v1852 * v1819;
            float v1864 = v1852 * v1831;
            float v40645 = mad(v1856, v40616, (-(v1855 * v1459)));
            float v1908 = (v40557.y * (v1544.x + v1544.x)) * v40643;
            float v1909 = ((-2.0f * v40557.x) * v1544.y) * v1903;
            float v1961 = mad(v1999, v1459, (-(v1856 * v1462)));
            float v40646 = trunc((-0.03125f * v402.y));
            float4 v1914 = asfloat(cb128[(22u + v5.w)]);
            float4 v1920 = asfloat(cb128[(23u + v5.w)]);
            float4 v1926 = asfloat(cb128[(24u + v5.w)]);
            float4 v1932 = asfloat(cb128[(25u + v5.w)]);
            float v40647 = trunc((-0.03125f * v402.x));
            float v1858 = mad(v1808, v1563, (-(v1806 * v1561)));
            float v40648 = mad(v1806, v1559, (-(v1810 * v1563)));
            float v40649 = mad(32.0f, (v40646 - v40560), (mad(-32.0f, v40646, ((v1300 - v1292) - v40574))));
            float4 v1938 = asfloat(cb128[(26u + v5.w)]);
            float4 v1944 = asfloat(cb128[(27u + v5.w)]);
            float4 v1950 = asfloat(cb128[(28u + v5.w)]);
            float4 v1956 = asfloat(cb128[(29u + v5.w)]);
            float v40650 = v402.y + v1271;
            float v40651 = mad(v1864, v1509, (-(v1862 * v1507)));
            float v2000 = v402.x + v1272;
            float v40652 = mad(32.0f, (v40647 - v40571), mad(-32.0f, v40647, (((-v1294) - v402.x) - v40575)));
            float v1968 = v1892.y * v1892.y;
            uint v1868 = t1_252.Load((((v8.y >> 5u) << 2u) + 16u));
            bool v1870 = asint(v1868) < 0;
            ByteAddressBuffer v1877 = ResourceDescriptorHeap[min((v1870 ? 606783u : (v1868 & 0xfffffffu)), 999999u)];
            float2 v1983 = asfloat(v1877.Load2((68u + (v1870 ? (v1868 << 4u) : ((v1868 >> 26u) & 12u)))));
            float v40653 = v402.z + v1287;
            uint v1850 = asuint(int(mad(8.0f, v40594, v40593)));
            uint v40654 = asuint(int(mad(8.0f, v40596, v40595)));
            float v1834 = rsqrt(max(mad(v40648, v40648, mad(v1817, v1817, (v1858 * v1858))), 1.1754944e-38f));
            float v40655 = rsqrt(mad(v1305, v1305, mad(v40652, v40652, (v40649 * v40649))));
            float v1884 = v1858 * v1834;
            float v1885 = v1834 * v40648;
            float v1886 = v1817 * v1834;
            float v2004 = (v40652 == 0.0f) ? 0.0f : (v40652 * v40655);
            float v2006 = v1324 ? 0.0f : (v40655 * v1305);
            float v2009 = (v40649 == 0.0f) ? 0.0f : (v40649 * v40655);
            float v1992 = mad(v1886, v1559, (-(v1884 * v1563)));
            float v1994 = mad(v1884, v1561, (-(v1885 * v1559)));
            float v1997 = mad(v1885, v1563, (-(v1886 * v1561)));
            float v2013 = mad(v2006, v1806, (-(v1808 * v2004)));
            float v2016 = mad(v2009, v1808, (-(v1810 * v2006)));
            float v2019 = mad(v2004, v1810, (-(v2009 * v1806)));
            float v2022 = rsqrt(mad(v2019, v2019, mad(v2016, v2016, (v2013 * v2013))));
            float v2025 = (v2019 == 0.0f) ? 0.0f : (v2019 * v2022);
            float v2028 = (v2016 == 0.0f) ? 0.0f : (v2016 * v2022);
            float v2031 = (v2013 == 0.0f) ? 0.0f : (v2013 * v2022);
            float v2039 = mad(v1909, mad(v2031, v2006, (-(v2025 * v2009))), mad(v2028, v1908, v1294));
            float v2046 = mad(v1909, mad(v2025, v2004, (-(v2028 * v2006))), mad(v2031, v1908, v1292));
            float v2051 = mad(v1909, mad(v2028, v2009, (-(v2031 * v2004))), mad(v2025, v1908, v1296));
            float v2052 = rsqrt(mad(v1892.z, v1892.z, mad(v1892.x, v1892.x, v1968)));
            float v2053 = mad(v2051, v2051, mad(v2046, v2046, (v2039 * v2039)));
            float v2054 = rsqrt(v2053);
            float v2065 = -v2046;
            float v2068 = (v2065 == 0.0f) ? 0.0f : (v2065 * v2054);
            float v2069 = -v2039;
            float v2072 = (v2069 == 0.0f) ? 0.0f : (v2069 * v2054);
            float v2073 = -v2051;
            float v2076 = (v2073 == 0.0f) ? 0.0f : (v2073 * v2054);
            float v2079 = (v2039 == 0.0f) ? 0.0f : (v2039 * v2054);
            float v2082 = (v2046 == 0.0f) ? 0.0f : (v2046 * v2054);
            float v2083 = v2068 * ((v1892.y == 0.0f) ? 0.0f : (v1892.y * v2052));
            float v2086 = (v2051 == 0.0f) ? 0.0f : (v2051 * v2054);
            float v2087 = mad(v2072, ((v1892.x == 0.0f) ? 0.0f : (v1892.x * v2052)), v2083);
            float v2089 = mad(v2076, ((v1892.z == 0.0f) ? 0.0f : (v1892.z * v2052)), v2087);
            float v2095 = mad((v1892.z * v1892.z), v1903, mad((v1892.x * v1892.x), v40643, (v1968 * v40643)));
            uint v2096 = asuint(v2095);
            float v2064 = sqrt(v2053);
            float v2107 = (v2095 == 0.0f) ? 0.0f : (v2095 * (1.0f / v2089));
            float v2108 = mad(v2051, v1507, mad(v2039, v1509, (v2046 * v1511)));
            float v2110 = mad(v2051, v1561, mad(v2039, v1563, (v2046 * v1559)));
            float v2111 = mad(v2051, v1459, mad(v2039, v40616, (v2046 * v1462)));
            bool v2113 = abs(v2107) < v2064;
            float v40656 = mad(v1855, v1462, (-(v1999 * v40616)));
#else
#ifdef EXTENDED_VARYINGS
            float2 v30772 = asfloat(t1_3.Load2(v322));
            float v30773 = trunc((-0.03125f * v402.y));
            float v30774 = trunc((-0.03125f * v402.x));
            uint v30775 = (v8.y >> 5u) << 2u;
            uint v30776 = t1_252.Load((v30775 + 28u));
            bool v30777 = asint(v30776) < 0;
            uint v30778 = v30777 ? (v30776 << 4u) : 0u;
            ByteAddressBuffer v30779 = ResourceDescriptorHeap[min((v30777 ? 606783u : (v30776 & 0xfffffffu)), 999999u)];
            float3 v30780 = asfloat(v30779.Load3((v30778 + 160u)));
            float v30781 = mad(32.0f, (v30773 - v447), mad(-32.0f, v30773, ((v1300 - v1296) - v407.y)));
            float4 v1938 = asfloat(v30779.Load4((v30778 + 0x160u)));
            float4 v1944 = asfloat(v30779.Load4((v30778 + 0x170u)));
            float4 v1950 = asfloat(v30779.Load4((v30778 + 0x180u)));
            float4 v1956 = asfloat(v30779.Load4((v30778 + 0x190u)));
            float v30782 = mad(32.0f, (v30774 - v449), (mad(-32.0f, v30774, (((-v30758) - v402.x) - v407.x))));
            float v30783 = v568 * v625;
            float v30784 = v568 * v610;
            uint v30785 = (v8.x >> 5u) << 2u;
            uint v30786 = t1_252.Load((v30785 + 244u));
            bool v30787 = asint(v30786) < 0;
            ByteAddressBuffer v30788 = ResourceDescriptorHeap[min((v30787 ? 606783u : (v30786 & 0xfffffffu)), 999999u)];
            uint v30789 = v30787 ? (v30786 << 4u) : ((v30786 >> 26u) & 12u);
            float4 v30790 = asfloat(v30788.Load4((40u + v30789)));
            float v30791 = ((-2.0f * v30772.x) * v1544.y) * v30783;
            float3 v30792 = asfloat(v30788.Load3((56u + v30789)));
            float v30793 = (v30772.y * (v1544.x + v1544.x)) * v30784;
            float v30794 = asfloat(v30788.Load((72u + v30789)));
            uint v30795 = v30788.Load((128u + v30789));
            float v30796 = asfloat(v1711);
            float v30797 = mad(8.0f, v30766, v30765);
            float v30798 = mad(8.0f, v1474, v1473);
            float v30799 = mad(8.0f, v1430, v1429);
            float v30800 = v30780.z * v30780.z;
            float v30801 = rsqrt(mad(v1305, v1305, mad(v30782, v30782, (v30781 * v30781))));
            float v30802 = (v30782 == 0.0f) ? 0.0f : (v30782 * v30801);
            float v30803 = v1324 ? 0.0f : (v30801 * v1305);
            float v30804 = (v30781 == 0.0f) ? 0.0f : (v30781 * v30801);
            float v30805 = asfloat(v1773);
            float v30806 = asfloat(v1647);
            float v30807 = mad(v30803, v30806, (-(v30805 * v30802)));
            float v30808 = mad(v30802, v30796, (-(v30804 * v30806)));
            float v30809 = mad(v30804, v30805, (-(v30796 * v30803)));
            float v30810 = rsqrt(mad(v30808, v30808, mad(v30809, v30809, (v30807 * v30807))));
            float v30811 = (v30809 == 0.0f) ? 0.0f : (v30809 * v30810);
            float v30812 = (v30807 == 0.0f) ? 0.0f : (v30807 * v30810);
            float v30813 = (v30808 == 0.0f) ? 0.0f : (v30808 * v30810);
            float v30814 = mad(v30811, v30793, v30758);
            float v30815 = mad(v30812, v30793, v1296);
            float v30816 = mad(v30813, v30793, v1292);
            float v30817 = mad(v30793, v1237, mad(v30791, v1197, v30758));
            float v30818 = mad(v30805, v1559, (-(v30806 * v1563)));
            float v30819 = mad(v30793, v1240, mad(v30791, v1205, v1296));
            float v30820 = mad(v30793, v1277, mad(v30791, v1201, v1292));
            float v30821 = mad(v30796, v1563, (-(v30805 * v1561)));
            float v30822 = v1956.x + mad(v1950.x, v30820, mad(v1944.x, v30819, (v1938.x * v30817)));
            float v30823 = v1956.y + mad(v1950.y, v30820, mad(v1944.y, v30819, (v1938.y * v30817)));
            float v30824 = 1.0f / (v1956.w + mad(v1950.w, v30820, mad(v1944.w, v30819, (v1938.w * v30817))));
            float v30825 = mad(v30805, v1507, (-(v30806 * v1511)));
            float v30826 = mad(v30796, v1511, (-(v30805 * v1509)));
            float v30827 = mad(v30806, v1561, (-(v30796 * v1559)));
            float v30828 = log2(max(v30792.x, mad((-v30820), v30780.z, mad((-v30817), v30780.x, (-(v30780.y * v30819))))));
            float v30829 = mad(v30805, v1459, (-(v30806 * v1462)));
            float v30830 = mad(v30806, v1460, (-(v30796 * v1459)));
            float v30831 = mad(v30796, v1462, (-(v30805 * v1460)));
            float v30832 = mad(v30806, v1509, (-(v30796 * v1507)));
            float v30833 = v30790.y * saturate(mad(((v30823 == 0.0f) ? 0.0f : (v30823 * v30824)), -0.5f, 0.5f));
            float v30834 = v30790.x * saturate(mad(((v30822 == 0.0f) ? 0.0f : (v30822 * v30824)), 0.5f, 0.5f));
            float v30835 = mad(v30828, v30794, (-v30792.y));
            uint v30836 = asuint(int((v30790.z * v30834)));
            float v30837 = rsqrt(max(mad(v30827, v30827, mad(v30821, v30821, (v30818 * v30818))), 1.1754944e-38f));
            uint v30838 = t1_252.Load((v30785 + 44u));
            bool v30839 = asint(v30838) < 0;
            ByteAddressBuffer v30840 = ResourceDescriptorHeap[min((v30839 ? 606783u : (v30838 & 0xfffffffu)), 999999u)];
            uint v30841 = v30839 ? (v30838 << 4u) : ((v30838 >> 26u) & 12u);
            float v30842 = asfloat(v30840.Load(((min(((v30795 * 72u) + 20u), (0x7fffffc0u - v30841))) + v30841)));
            uint v30843 = (asuint(int((v30790.w * v30833))) << 10u) | v30836;
            float v30844 = v30780.y * v30780.y;
            float v30845 = rsqrt(max(mad(v30830, v30830, mad(v30831, v30831, (v30829 * v30829))), 1.1754944e-38f));
            float v30846 = v30780.x * v30780.x;
            uint v30847 = (asuint(int(max(min(v30835, 0.0f), min(max(v30835, 0.0f), v30792.z)))) << 20u) | v30843;
            float v30848 = rsqrt(max(mad(v30832, v30832, mad(v30826, v30826, (v30825 * v30825))), 1.1754944e-38f));
            float v30849 = v30837 * v30818;
            float v30850 = v30837 * v30821;
            float v30851 = v30837 * v30827;
            uint v30852 = WaveReadLaneFirst(v30847);
            float v1999 = v30848 * v30825;
            float v2199 = v30848 * v30826;
            float v2163 = v30848 * v30832;
            float v1900 = v30831 * v30845;
            float v1997 = v30829 * v30845;
            float v2101 = v30845 * v30830;
            float v2095 = mad(v30800, v30783, mad(v30846, v30784, (v30844 * v30784)));
            float v30853 = mad(v30850, v1561, (-(v30849 * v1559)));
            float v30854 = mad(v30851, v1559, (-(v30850 * v1563)));
            float v30855 = mad(v30849, v1563, (-(v30851 * v1561)));
            float v1886 = mad(v2199, v1509, (-(v1999 * v1507)));
            float v1885 = mad(v2163, v1507, (-(v2199 * v1511)));
            float v1884 = mad(v1999, v1511, (-(v2163 * v1509)));
            float v1882 = mad(v1900, v1460, (-(v1997 * v1459)));
            float v1994 = mad(v2101, v1459, (-(v1900 * v1462)));
            float v1992 = mad(v1997, v1462, (-(v2101 * v1460)));
            float v30856 = v30842 * 0.5f;
            float v2051 = mad(v30791, mad(v30811, v30804, (-(v30812 * v30802))), v30816);
            float v2039 = mad(v30791, mad(v30813, v30802, (-(v30811 * v30803))), v30815);
            float v2046 = mad(v30791, mad(v30812, v30803, (-(v30813 * v30804))), v30814);
            bool v30857 = WaveActiveAnyTrue((v30852 != v30847));
            float v30858, v30859;
            if (v30857) {
                uint v30860 = t1_252.Load((v30785 + 0x1d8u));
                Texture3D<uint4> v30861 = ResourceDescriptorHeap[min((v30860 & 0xfffffffu), 999999u)];
                uint4 v30862 = v30861.Load(int4((0x3ffu & v30836), ((v30843 >> 10u) & 0x3ffu), ((v30847 >> 20u) & 0x3ffu), 0u));
                uint v30863 = 0xfffffu & v30862.x;
                uint v30864 = v30862.x >> 20u;
                if (0u != v30864) {
                    uint v30865 = 0u;
                    float v30866 = 0.0f;
                    uint v30867 = 0u;
                    [loop] while (true) {
                        uint v30868 = t1_252.Load((v30785 + 0x170u));
                        bool v30869 = asint(v30868) < 0;
                        uint v30870 = v30869 ? (v30868 << 4u) : ((v30868 >> 26u) & 12u);
                        ByteAddressBuffer v30871 = ResourceDescriptorHeap[min((v30869 ? 606783u : (v30868 & 0xfffffffu)), 999999u)];
                        uint v30872 = v30871.Load((min(((v30867 + v30863) << 2u), (0x7fffffc0u - v30870)) + v30870));
                        uint v30873 = WaveActiveMin(v30872);
                        if (v30873 == 0xffffffffu) {
                            v30858 = v30866;
                            break;
                        } else {
                            bool v30874, v30875;
                            float v30876;
                            uint v30877, v30878;
                            if (v30873 == v30872) {
                                uint v30879 = v30873 * 48u;
                                uint v30880 = t1_252.Load((v30785 + 84u));
                                bool v30881 = asint(v30880) < 0;
                                ByteAddressBuffer v30882 = ResourceDescriptorHeap[min((v30881 ? 606783u : (v30880 & 0xfffffffu)), 999999u)];
                                uint v30883 = v30881 ? (v30880 << 4u) : ((v30880 >> 26u) & 12u);
                                uint v30884 = 0x7fffffc0u - v30883;
                                uint4 v30885 = v30882.Load4((min(v30879, v30884) + v30883));
                                uint3 v30886 = v30882.Load3((min((v30879 + 16u), v30884) + v30883));
                                float v30887 = v30817 - f16tof32(v30885.x);
                                float v30888 = v30819 - f16tof32((v30885.x >> 16u));
                                float v30889 = v30820 - f16tof32(v30885.y);
                                float v30890 = ((0.0f > v30887) ? f16tof32((v30885.w >> 16u)) : f16tof32(v30885.w)) * v30887;
                                float v30891 = ((0.0f > v30888) ? f16tof32((v30886.x >> 16u)) : f16tof32(v30886.x)) * v30888;
                                float v30892 = ((0.0f > v30889) ? f16tof32((v30886.y >> 16u)) : f16tof32(v30886.y)) * v30889;
                                float v30893 = (sqrt(mad(v30892, v30892, mad(v30891, v30891, (v30890 * v30890)))) + v30856) - f16tof32(v30886.z);
                                float v30894 = max(((f16tof32(v30885.z) * 1e+02f) * v30893), v30866);
                                if (1.0f <= v30894) {
                                    v30858 = v30894;
                                    break;
                                } else {
                                    uint v30895 = 1u + v30867;
                                    v30876 = v30894;
                                    v30877 = v30895;
                                    v30874 = v30877 >= v30864;
                                    if (v30874) {
                                        v30858 = v30876;
                                        break;
                                    } else {
                                        v30878 = v30865 + 1u;
                                        v30875 = v30878 < 0x100u;
                                        if (v30875) {
                                            v30865 = v30878;
                                            v30866 = v30876;
                                            v30867 = v30877;
                                            continue;
                                        }
                                        return;
                                    }
                                }
                            } else {
                                v30876 = v30866;
                                v30877 = v30867;
                                v30874 = v30877 >= v30864;
                                if (v30874) {
                                    v30858 = v30876;
                                    break;
                                } else {
                                    v30878 = v30865 + 1u;
                                    v30875 = v30878 < 0x100u;
                                    if (v30875) {
                                        v30865 = v30878;
                                        v30866 = v30876;
                                        v30867 = v30877;
                                        continue;
                                    }
                                    return;
                                }
                            }
                        }
                    }
                } else {
                    v30858 = 0.0f;
                }
                v30859 = v30858;
            } else {
                uint v30896 = t1_252.Load((v30785 + 0x1d8u));
                Texture3D<uint4> v30897 = ResourceDescriptorHeap[min((v30896 & 0xfffffffu), 999999u)];
                uint4 v30898 = v30897.Load(int4((v30852 & 0x3ffu), ((v30852 >> 10u) & 0x3ffu), ((v30852 >> 20u) & 0x3ffu), 0u));
                uint v30899 = WaveReadLaneFirst(v30898.x);
                uint v30900 = v30899 & 0xfffffu;
                uint v30901 = v30900 + (v30899 >> 20u);
                if (v30900 >= v30901) {
                    v30859 = 0.0f;
                } else {
                    uint v30902 = 0u;
                    uint v30903 = v30900;
                    float v30904 = 0.0f;
                    [loop] while (true) {
                        uint v30905 = t1_252.Load((v30785 + 0x170u));
                        bool v30906 = asint(v30905) < 0;
                        ByteAddressBuffer v30907 = ResourceDescriptorHeap[min((v30906 ? 606783u : (v30905 & 0xfffffffu)), 999999u)];
                        uint v30908 = v30906 ? (v30905 << 4u) : ((v30905 >> 26u) & 12u);
                        uint v30909 = v30907.Load((min((v30903 << 2u), (0x7fffffc0u - v30908)) + v30908));
                        uint v30910 = v30909 * 48u;
                        uint v30911 = t1_252.Load((v30785 + 84u));
                        bool v30912 = asint(v30911) < 0;
                        ByteAddressBuffer v30913 = ResourceDescriptorHeap[min((v30912 ? 606783u : (v30911 & 0xfffffffu)), 999999u)];
                        uint v30914 = v30912 ? (v30911 << 4u) : ((v30911 >> 26u) & 12u);
                        uint v30915 = 0x7fffffc0u - v30914;
                        uint4 v30916 = v30913.Load4((min(v30910, v30915) + v30914));
                        uint3 v30917 = v30913.Load3((min((v30910 + 16u), v30915) + v30914));
                        float v30918 = v30817 - f16tof32(v30916.x);
                        float v30919 = v30819 - f16tof32((v30916.x >> 16u));
                        float v30920 = v30820 - f16tof32(v30916.y);
                        float v30921 = ((0.0f > v30918) ? f16tof32((v30916.w >> 16u)) : f16tof32(v30916.w)) * v30918;
                        float v30922 = ((0.0f > v30919) ? f16tof32((v30917.x >> 16u)) : f16tof32(v30917.x)) * v30919;
                        float v30923 = ((0.0f > v30920) ? f16tof32((v30917.y >> 16u)) : f16tof32(v30917.y)) * v30920;
                        float v30924 = (sqrt(mad(v30923, v30923, mad(v30922, v30922, (v30921 * v30921)))) + v30856) - f16tof32(v30917.z);
                        float v30925 = max(((f16tof32(v30916.z) * 1e+02f) * v30924), v30904);
                        if (1.0f <= v30925) {
                            v30858 = v30925;
                            break;
                        } else {
                            uint v30926 = v30903 + 1u;
                            uint v30927 = v30902 + 1u;
                            if (!((v30926 >= v30901) || (v30927 >= 0x100u))) {
                                v30902 = v30927;
                                v30903 = v30926;
                                v30904 = v30925;
                                continue;
                            }
                            v30858 = v30925;
                            break;
                        }
                    }
                    v30859 = v30858;
                }
            }
#endif
            bool v1778 = 0.0f > v1240;
            bool v1779 = 0.0f > v1237;
            uint v1782 = v1251 ? asuint(v1262) : asuint(v1263);
            uint v1785 = (!(0.0f <= v1246)) ? (v1782 ^ 0x80000000u) : v1782;
            bool v1786 = 0.0f <= v1240;
            float v1787 = asfloat(v1785);
            uint v1791 = (v1786 && v1779) ? asuint((3.1415927f + v1787)) : v1785;
            bool v1794 = 0.0f == v1237;
            uint v1796 = (v1779 && v1778) ? asuint((-3.1415927f + v1787)) : v1791;
            uint v1800 = (v1794 && v1786) ? 0x3fc90fdbu : ((v1794 && v1778) ? 0xbfc90fdbu : v1796);
            float v1801 = saturate(v1575);
            float v1802 = saturate(v1581);
#ifdef EXTENDED_VARYINGS
            uint v1850 = asuint(int(v30797));
            uint v2344 = asuint(int(v30798));
            uint v30928 = asuint(int(v30799));
            uint v2096 = asuint(v2095);
            float v1965 = v402.y + v1271;
            float v1966 = v402.x + v1272;
            float v2000 = v402.z + v1287;
            float v1854 = 15.0f * v30769;
            float v30929 = mad(v2051, v2051, mad(v2039, v2039, (v2046 * v2046)));
            float v30930 = rsqrt(((v30846 + v30844) + v30800));
            float v2053 = mad(v2051, v1462, mad(v2046, v1459, (v2039 * v1460)));
            float v2054 = rsqrt(v30929);
            float v30931 = (v30780.x == 0.0f) ? 0.0f : (v30780.x * v30930);
            float v30932 = (v30780.z == 0.0f) ? 0.0f : (v30780.z * v30930);
            float v2064 = sqrt(v30929);
            float v2065 = -v2039;
            float v2068 = (v2065 == 0.0f) ? 0.0f : (v2065 * v2054);
            float v2069 = -v2046;
            float v2072 = (v2069 == 0.0f) ? 0.0f : (v2069 * v2054);
            float v2073 = -v2051;
            float v2076 = (v2073 == 0.0f) ? 0.0f : (v2073 * v2054);
            uint4 v30933 = t1_252.Load4((v30775 + 16u));
            bool v30934 = asint(v30933.w) < 0;
            uint v30935 = v30934 ? (v30933.w << 4u) : 0u;
            ByteAddressBuffer v30936 = ResourceDescriptorHeap[min((v30934 ? 606783u : (v30933.w & 0xfffffffu)), 999999u)];
            float v30937 = asfloat(v30936.Load((v30935 + 84u)));
            float v2086 = (v2051 == 0.0f) ? 0.0f : (v2051 * v2054);
            float v30938 = v2068 * ((v30780.y == 0.0f) ? 0.0f : (v30780.y * v30930));
            float4 v30939 = asfloat(v30936.Load4((v30935 + 0x1a0u)));
            float4 v30940 = asfloat(v30936.Load4((v30935 + 0x1b0u)));
            float4 v30941 = asfloat(v30936.Load4((v30935 + 0x1c0u)));
            float4 v30942 = asfloat(v30936.Load4((v30935 + 0x1d0u)));
            bool v30943 = asint(v30933.x) < 0;
            ByteAddressBuffer v30944 = ResourceDescriptorHeap[min((v30943 ? 606783u : (v30933.x & 0xfffffffu)), 999999u)];
            float2 v30945 = asfloat(v30944.Load2((68u + (v30943 ? (v30933.x << 4u) : ((v30933.x >> 26u) & 12u)))));
            float v30946 = (v2095 == 0.0f) ? 0.0f : (v2095 * (1.0f / mad(v2076, v30932, mad(v2072, v30931, v30938))));
            bool v30947 = abs(v30946) < v2064;
            float v2079 = (v2039 == 0.0f) ? 0.0f : (v2039 * v2054);
            float v2082 = (v2046 == 0.0f) ? 0.0f : (v2046 * v2054);
            float v2153 = (v30947 ? (v30946 * v2072) : 0.0f) + v2046;
            float v2155 = (v30947 ? (v30946 * v2068) : 0.0f) + v2039;
            float v2158 = (v30947 ? (v30946 * v2076) : 0.0f) + v2051;
#else
            float2 v1803 = asfloat(t1_3.Load2(v322));
            float v1806 = asfloat(v1647);
            float v1808 = asfloat(v1773);
            float v1810 = asfloat(v1711);
            float v1815 = mad(v1808, v1459, (-(v1806 * v1462)));
            float v1817 = mad(v1810, v1462, (-(v1808 * v1460)));
            float v1819 = mad(v1806, v1460, (-(v1810 * v1459)));
            float v1824 = mad(v1808, v1507, (-(v1806 * v1511)));
            float v1826 = mad(v1808, v1559, (-(v1806 * v1563)));
            float v1831 = mad(v1810, v1511, (-(v1808 * v1509)));
            float v1834 = mad(v1810, v1563, (-(v1808 * v1561)));
            float v1838 = mad(v1806, v1509, (-(v1810 * v1507)));
            float v1841 = mad(v1806, v1561, (-(v1810 * v1559)));
            float v1844 = rsqrt(max(mad(v1819, v1819, mad(v1817, v1817, (v1815 * v1815))), 1.1754944e-38f));
            uint v1850 = asuint(int(mad(8.0f, v1430, v1429)));
            float v1852 = rsqrt(max(mad(v1838, v1838, mad(v1831, v1831, (v1824 * v1824))), 1.1754944e-38f));
            uint v1853 = asuint(int(mad(8.0f, v1474, v1473)));
            float v1854 = 15.0f * v1552;
            float v1855 = v1815 * v1844;
            float v1856 = v1817 * v1844;
            float v1858 = rsqrt(max(mad(v1841, v1841, mad(v1834, v1834, (v1826 * v1826))), 1.1754944e-38f));
            uint v1859 = asuint(int(mad(8.0f, v1514, v1513)));
            float v1862 = v568 * v610;
            float v1863 = v1852 * v1838;
            float v1864 = v1852 * v1824;
            uint v1866 = (v8.y >> 5u) << 2u;
            uint v1868 = t1_252.Load((v1866 + 28u));
            bool v1870 = asint(v1868) < 0;
            uint v1874 = v1870 ? (v1868 << 4u) : 0u;
            ByteAddressBuffer v1877 = ResourceDescriptorHeap[min((v1870 ? 606783u : (v1868 & 0xfffffffu)), 999999u)];
            float v1879 = asfloat(v1877.Load((v1874 + 84u)));
            float v1882 = mad(v1856, v1460, (-(v1855 * v1459)));
            float v1884 = v1858 * v1834;
            float v1885 = v1858 * v1826;
            float v1886 = v1858 * v1841;
            float3 v1892 = asfloat(v1877.Load3((v1874 + 160u)));
            float v1896 = trunc((-0.03125f * v402.y));
            float v1900 = mad(v1864, v1511, (-(v1863 * v1509)));
            float v1903 = v568 * v625;
            float v1907 = trunc((-0.03125f * v402.x));
            float v1908 = (v1803.y * (v1544.x + v1544.x)) * v1862;
            float v1909 = ((-2.0f * v1803.x) * v1544.y) * v1903;
            float v1910 = mad(32.0f, (v1896 - v447), mad(-32.0f, v1896, ((v1300 - v1296) - v407.y)));
            float4 v1914 = asfloat(v1877.Load4((v1874 + 0x160u)));
            float4 v1920 = asfloat(v1877.Load4((v1874 + 0x170u)));
            float4 v1926 = asfloat(v1877.Load4((v1874 + 0x180u)));
            float4 v1932 = asfloat(v1877.Load4((v1874 + 0x190u)));
            float4 v1938 = asfloat(v1877.Load4((v1874 + 0x1a0u)));
            float4 v1944 = asfloat(v1877.Load4((v1874 + 0x1b0u)));
            float4 v1950 = asfloat(v1877.Load4((v1874 + 0x1c0u)));
            float4 v1956 = asfloat(v1877.Load4((v1874 + 0x1d0u)));
            float v1961 = v1852 * v1831;
            float v1964 = v1844 * v1819;
            float v1965 = v402.y + v1271;
            float v1966 = v402.x + v1272;
            float v1967 = mad(32.0f, (v1907 - v449), mad(-32.0f, v1907, (((-v1294) - v402.x) - v407.x)));
            float v1968 = v1892.y * v1892.y;
            uint v1970 = t1_252.Load((v1866 + 16u));
            bool v1972 = asint(v1970) < 0;
            ByteAddressBuffer v1978 = ResourceDescriptorHeap[min((v1972 ? 606783u : (v1970 & 0xfffffffu)), 999999u)];
            float2 v1983 = asfloat(v1978.Load2((68u + (v1972 ? (v1970 << 4u) : ((v1970 >> 26u) & 12u)))));
            float v1992 = mad(v1855, v1462, (-(v1964 * v1460)));
            float v1994 = mad(v1964, v1459, (-(v1856 * v1462)));
            float v1997 = mad(v1863, v1507, (-(v1961 * v1511)));
            float v1999 = mad(v1886, v1559, (-(v1884 * v1563)));
            float v2000 = v402.z + v1287;
            float v2001 = rsqrt(mad(v1305, v1305, mad(v1967, v1967, (v1910 * v1910))));
            float v2004 = (v1967 == 0.0f) ? 0.0f : (v1967 * v2001);
            float v2006 = v1324 ? 0.0f : (v2001 * v1305);
            float v2009 = (v1910 == 0.0f) ? 0.0f : (v1910 * v2001);
            float v2013 = mad(v2006, v1806, (-(v1808 * v2004)));
            float v2016 = mad(v2009, v1808, (-(v1810 * v2006)));
            float v2019 = mad(v2004, v1810, (-(v2009 * v1806)));
            float v2022 = rsqrt(mad(v2019, v2019, mad(v2016, v2016, (v2013 * v2013))));
            float v2025 = (v2019 == 0.0f) ? 0.0f : (v2019 * v2022);
            float v2028 = (v2016 == 0.0f) ? 0.0f : (v2016 * v2022);
            float v2031 = (v2013 == 0.0f) ? 0.0f : (v2013 * v2022);
            float v2039 = mad(v1909, mad(v2031, v2006, (-(v2025 * v2009))), mad(v2028, v1908, v1294));
            float v2046 = mad(v1909, mad(v2025, v2004, (-(v2028 * v2006))), mad(v2031, v1908, v1296));
            float v2051 = mad(v1909, mad(v2028, v2009, (-(v2031 * v2004))), mad(v2025, v1908, v1292));
            float v2052 = rsqrt(mad(v1892.z, v1892.z, mad(v1892.x, v1892.x, v1968)));
            float v2053 = mad(v2051, v2051, mad(v2046, v2046, (v2039 * v2039)));
            float v2054 = rsqrt(v2053);
            float v2064 = sqrt(v2053);
            float v2065 = -v2046;
            float v2068 = (v2065 == 0.0f) ? 0.0f : (v2065 * v2054);
            float v2069 = -v2039;
            float v2072 = (v2069 == 0.0f) ? 0.0f : (v2069 * v2054);
            float v2073 = -v2051;
            float v2076 = (v2073 == 0.0f) ? 0.0f : (v2073 * v2054);
            float v2079 = (v2039 == 0.0f) ? 0.0f : (v2039 * v2054);
            float v2082 = (v2046 == 0.0f) ? 0.0f : (v2046 * v2054);
            float v2083 = v2068 * ((v1892.y == 0.0f) ? 0.0f : (v1892.y * v2052));
            float v2086 = (v2051 == 0.0f) ? 0.0f : (v2051 * v2054);
            float v2087 = mad(v2072, ((v1892.x == 0.0f) ? 0.0f : (v1892.x * v2052)), v2083);
            float v2089 = mad(v2076, ((v1892.z == 0.0f) ? 0.0f : (v1892.z * v2052)), v2087);
            float v2095 = mad((v1892.z * v1892.z), v1903, mad((v1892.x * v1892.x), v1862, (v1968 * v1862)));
            uint v2096 = asuint(v2095);
            float v2101 = mad(v1961, v1509, (-(v1864 * v1507)));
            float v2107 = (v2095 == 0.0f) ? 0.0f : (v2095 * (1.0f / v2089));
            float v2108 = mad(v2051, v1563, mad(v2039, v1559, (v2046 * v1561)));
            float v2110 = mad(v2051, v1462, mad(v2039, v1459, (v2046 * v1460)));
            float v2111 = mad(v2051, v1511, mad(v2039, v1507, (v2046 * v1509)));
            bool v2113 = abs(v2107) < v2064;
            float v2117 = mad(v2086, v1511, mad(v2079, v1507, (v2082 * v1509)));
#endif
#endif
            uint v2119 = asuint((1.0f / v2095));
            uint v2121 = (v2096 & 0x7fffffu) | 0x800000u;
            float v2133 = (asfloat((v2119 & 0x7fffffffu)) * asfloat((v2096 & 0x7f800000u))) * 1.1920929e-07f;
            float v2134 = float(asint((v2121 * ((v2119 & 0x7fffffu) | 0x800000u))));
            uint v2138 = v2119 - asuint(int(round((v2134 * v2133))));
            uint v2142 = (v2121 * ((v2138 & 0x7fffffu) | 0x800000u)) << 1u;
            uint v2148 = (asint(v2142) < asint((0u - v2121))) ? 1u : 0u;
            uint v2149 = (v2138 - ((asint(v2142) > asint(v2121)) ? 1u : 0u)) + v2148;
#ifdef DIRECT_VIEWS
            float v2151 = asfloat((((((v2096 >> 23u) & 255u) - 1u) <= 250u) ? v2149 : v2119));
            float v2153 = (v2113 ? (v2107 * v2072) : 0.0f) + v2039;
            float v2155 = (v2113 ? (v2107 * v2068) : 0.0f) + v2046;
            float v2158 = (v2113 ? (v2107 * v2076) : 0.0f) + v2051;
            float v2163 = mad(v1862, v1511, (-(v1863 * v1509)));
            float v40657 = v1932.y + mad(v1926.y, v2158, mad(v1920.y, v2155, (v1914.y * v2153)));
            float v40658 = v1932.z + mad(v1926.z, v2158, mad(v1920.z, v2155, (v1914.z * v2153)));
            float v2117 = mad(v2086, v1561, mad(v2079, v1563, (v2082 * v1559)));
            float v2179 = v1932.x + mad(v1926.x, v2158, mad(v1920.x, v2155, (v1914.x * v2153)));
            float v40659 = mad(v2086, v1459, mad(v2079, v40616, (v2082 * v1462)));
            float v2190 = 1.0f / v2117;
            float v2191 = mad(v2086, v1507, mad(v2079, v1509, (v2082 * v1511)));
            float v40660 = mad(v1863, v1507, (-(v1864 * v1511)));
            float v2197 = 1.0f / v40659;
            float v2200 = v1956.z + mad(v1950.z, v2158, mad(v1944.z, v2155, (v1938.z * v2153)));
            float v2201 = v1956.w + mad(v1950.w, v2158, mad(v1944.w, v2155, (v1938.w * v2153)));
            float v40661 = v1983.y * (-0.5f * (v1956.y + mad(v1950.y, v2158, mad(v1944.y, v2155, (v1938.y * v2153)))));
            float v2202 = v1983.x * ((mad(v1950.x, v2158, mad(v1944.x, v2155, (v1938.x * v2153))) + v1956.x) * 0.5f);
            float v2214 = (v2110 == 0.0f) ? 0.0f : (v2110 * v2190);
            float v2215 = -v2095;
            float v2216 = mad(v2110, v2190, v2215);
            float v40662 = 1.0f / v2191;
            float v2204 = v2095 + v2095;
            float v40663 = mad(v2111, v2197, v2215);
            float v2229 = (v2111 == 0.0f) ? 0.0f : (v2111 * v2197);
            float v40664 = mad(v2190, (-v2110), v2064) * v2117;
            float v2224 = -v40650;
            float v2217 = mad(v2214, v2082, v2224);
            float v2220 = 1.0f / v2204;
            float v2337 = v1932.w + mad(v1926.w, v2158, mad(v1920.w, v2155, (v1914.w * v2153)));
            float v2239 = mad(v2197, (-v2111), v2064) * v40659;
            float v2242 = (v2108 == 0.0f) ? 0.0f : (v2108 * v40662);
            float v2243 = mad(v2108, v40662, v2215);
            float v2248 = -v2000;
            float v2249 = mad(v2214, v2079, v2248);
            float v40665 = -v40653;
            float v2250 = mad(v2214, v2086, v40665);
            float v40666 = mad((-v2108), v40662, v2064) * v2191;
            float v40667 = (v40664 == 0.0f) ? 0.0f : (v40664 * v2220);
            float v2333 = (v2239 == 0.0f) ? 0.0f : (v2239 * v2220);
            float v2251 = mad(v2216, v2082, v2224);
            float v40668 = (v40666 == 0.0f) ? 0.0f : (v40666 * v2220);
            float v2273 = mad(v2216, v2079, v2248);
            float v2274 = mad(v2216, v2086, v40665);
            float v2280 = mad(mad(v2250, v1885, mad(v2249, v1886, (v2217 * v1884))), v1586, 0.5f);
            float v2281 = mad(v2229, v2082, v2224);
            float v2283 = mad(mad(v2250, v1992, mad(v2249, v1994, (v2217 * v1997))), v1587, 0.5f);
            float v2284 = mad(v2229, v2079, v2248);
            float v40669 = v2337 + v2337;
            float v2266 = mad(v2229, v2086, v40665);
            float v2327 = mad(mad(v2274, v1885, mad(v2273, v1886, (v2251 * v1884))), v1586, 0.5f);
            float v2265 = (v40669 == 0.0f) ? 0.0f : ((1.0f / asfloat(cb128[v40644]).y) * v40669);
            float v2225 = mad(v2242, v2082, v2224);
            float v2332 = mad(mad(v2274, v1992, mad(v2273, v1994, (v2251 * v1997))), v1587, 0.5f);
            float v40670 = mad(v40663, v2082, v2224);
            float v40671 = mad(v40663, v2079, v2248);
            float v2231 = mad(v2242, v2079, v2248);
            float v2290 = mad(v2242, v2086, v40665);
            uint v2287 = 0xffffffffu + max(1u, uint(((v2265 == 0.0f) ? 0.0f : (v2265 * v2151))));
            float v2297 = mad(v40663, v2086, v40665);
            float v2301 = mad(mad(v2290, v2163, mad(v2231, v40660, (v2225 * v40651))), v1587, 0.5f);
            float v2303 = mad(v2243, v2082, v2224);
            float v2304 = mad(mad(v2266, v1856, mad(v2284, v1855, (v2281 * v1999))), v1586, 0.5f);
            float v2293 = mad(mad(v2266, v40656, mad(v2284, v1961, (v2281 * v40645))), v1587, 0.5f);
            float v2314 = mad(v2243, v2079, v2248);
            float v2315 = mad(mad(v2290, v1864, mad(v2231, v1862, (v2225 * v1863))), v1586, 0.5f);
            float v40672 = mad(v2243, v2086, v40665);
            float v2325 = 1.0f / float((2u << (firstbithigh(v2287) & 31u)));
            float v2320 = mad(mad(v2297, v1856, mad(v40671, v1855, (v40670 * v1999))), v1586, 0.5f);
            float v2330 = mad(v2315, v1801, mad(v2304, v1580, mad(v2280, v1802, -0.5f))) * v1854;
            float v2331 = mad(v2301, v1801, mad(v2293, v1580, mad(v2283, v1802, -0.5f))) * v1854;
            float v2334 = mad(mad(v2297, v40656, mad(v40671, v1961, (v40670 * v40645))), v1587, 0.5f);
            float v2335 = mad(mad(v40672, v1864, mad(v2314, v1862, (v2303 * v1863))), v1586, 0.5f);
            float v2336 = mad(mad(v40672, v2163, mad(v2314, v40660, (v2303 * v40651))), v1587, 0.5f);
            float v1859 = float(v490);
            float v2340 = (v2330 == 0.0f) ? 0.0f : (v2330 * v2325);
            float v2343 = (v2331 == 0.0f) ? 0.0f : (v2331 * v2325);
            v40576 = v40641;
            v2346 = v1580;
            v2348 = v1801;
            v2349 = v2204;
            v2350 = v1853;
            v2351 = v1850;
            v2352 = v40654;
            v2353 = v1859;
            v2354 = v40667;
            v2355 = v2333;
            v2356 = v40668;
            v2357 = v2280;
            v2358 = v2283;
            v2360 = v2327;
            v2359 = v2332;
            v2361 = v2202;
            v2362 = v40661;
            v2363 = v2200;
            v2364 = v2201;
            v2365 = v2304;
            v2366 = v2293;
            v2367 = v2320;
            v2368 = v2334;
            v2369 = v2315;
            v2370 = v2301;
            v2371 = v2335;
            v2372 = v2336;
            v2373 = v2179;
            v2374 = v40657;
            v2375 = v40658;
            v2376 = v2337;
            v2377 = v1800;
            v2378 = v2340;
            v2379 = v2343;
        } else {
            v40576 = 0u;
            v2346 = 0.0f;
            v2348 = 0.0f;
            v2349 = 0.0f;
            v2350 = 0u;
            v2351 = 0u;
            v2352 = 0u;
            v2353 = 0.0f;
#else
#ifdef EXTENDED_VARYINGS
            uint v30948 = ((((v2096 >> 23u) & 255u) - 1u) <= 250u) ? v2149 : v2119;
            float v2191 = mad(v2086, v1462, mad(v2082, v1459, (v2079 * v1460)));
            float v2192 = mad(v2086, v1511, mad(v2082, v1507, (v2079 * v1509)));
            float v2197 = 1.0f / v2191;
            float v30949 = mad(v2086, v1563, mad(v2082, v1559, (v2079 * v1561)));
            float v30950 = 1.0f / v2192;
            float v2207 = mad(v2051, v1511, mad(v2046, v1507, (v2039 * v1509)));
            float v2201 = v1956.w + mad(v1950.w, v2158, mad(v1944.w, v2155, (v1938.w * v2153)));
            float v2214 = (v2053 == 0.0f) ? 0.0f : (v2053 * v2197);
            float v2203 = 1.0f / v30949;
            float v2204 = v2201 + v2201;
            float v2226 = mad(v2051, v1563, mad(v2046, v1559, (v2039 * v1561)));
            float v2215 = -v1965;
            float v2216 = mad(v2214, v2079, v2215);
            float v30951 = (v2207 == 0.0f) ? 0.0f : (v2207 * v30950);
            float v30952 = (v2204 == 0.0f) ? 0.0f : ((1.0f / v30937) * v2204);
            float v2224 = -v1966;
            float v2225 = mad(v2214, v2082, v2224);
            float v2237 = (v2226 == 0.0f) ? 0.0f : (v2226 * v2203);
            float v2238 = mad(v30951, v2079, v2215);
            float v30953 = mad(v30951, v2082, v2224);
            uint v30954 = (((v691 >> 12u) ^ v691) & 0xffffffu) * 0xc083c5u + 0x4cdf5a75u;
            float v2243 = mad(v2237, v2079, v2215);
            float v2248 = -v2000;
            float v2249 = mad(v2214, v2086, v2248);
            float v2250 = mad(v30951, v2086, v2248);
            uint v2287 = 0xffffffffu + max(1u, uint(((v30952 == 0.0f) ? 0.0f : (v30952 * asfloat(v30948)))));
            float v2251 = mad(v2237, v2082, v2224);
            float v2230 = -v2095;
            float v2260 = mad(v2207, v30950, v2230);
            float v2273 = mad(v2237, v2086, v2248);
            float v2274 = mad(v2053, v2197, v2230);
            float v2280 = mad(mad(v2249, v2101, mad(v2225, v1900, (v2216 * v1997))), v1586, 0.5f);
            float v2281 = mad(v2226, v2203, v2230);
            float v2283 = mad(mad(v2249, v1882, mad(v2225, v1992, (v2216 * v1994))), v1587, 0.5f);
            float v2284 = mad(v2260, v2079, v2215);
            float v2313 = mad(v2281, v2079, v2215);
            float v2314 = mad(v2274, v2079, v2215);
            float v2315 = mad(mad(v2250, v1886, mad(v30953, v1884, (v2238 * v1885))), v1587, 0.5f);
            float v2320 = mad(mad(v2250, v2163, mad(v30953, v2199, (v2238 * v1999))), v1586, 0.5f);
            uint v30955 = (((v30954 >> 12u) ^ v30954) & 0xffffffu) * 0xc083c5u + 0x61c88639u;
            float v30956 = v2095 + v2095;
            float v30957 = mad(v2274, v2082, v2224);
            float v30958 = mad(v2260, v2082, v2224);
            float v30959 = mad(v2281, v2082, v2224);
            float v30960 = mad(mad(v2273, v30851, mad(v2251, v30850, (v2243 * v30849))), v1586, 0.5f);
            float v2293 = mad(mad(v2273, v30853, mad(v2251, v30855, (v2243 * v30854))), v1587, 0.5f);
            float v2303 = mad(v2281, v2086, v2248);
            float v2297 = mad(v2260, v2086, v2248);
            float v30961 = mad(v2274, v2086, v2248);
            float v2325 = 1.0f / float((2u << (firstbithigh(v2287) & 31u)));
            float v30962 = 1.0f / v30956;
            float v30963 = mad(v30950, (-v2207), v2064) * v2192;
            float v30964 = mad((-v2226), v2203, v2064) * v30949;
            float v2330 = mad(v2293, v1802, mad(v2315, v1580, mad(v2283, v1801, -0.5f))) * v1854;
            float v2331 = mad(v30960, v1802, mad(v2320, v1580, mad(v2280, v1801, -0.5f))) * v1854;
            float v30965 = mad(v2197, (-v2053), v2064) * v2191;
            float v30966 = v30942.w + mad(v30941.w, v2158, mad(v30940.w, v2155, (v30939.w * v2153)));
            float v30967 = v30942.z + mad(v30941.z, v2158, mad(v30940.z, v2155, (v30939.z * v2153)));
            float v30968 = v1956.x + mad(v1950.x, v2158, mad(v1944.x, v2155, (v1938.x * v2153)));
            float v30969 = float(v490);
            float v30970 = saturate(v30859);
            float v1853 = 5.9604645e-08f * float(((0xffffffu & v30955) ^ (v30955 >> 12u)));
            float v30971 = (v30963 == 0.0f) ? 0.0f : (v30963 * v30962);
            float v2304 = (v30965 == 0.0f) ? 0.0f : (v30965 * v30962);
            float v30972 = (v30964 == 0.0f) ? 0.0f : (v30964 * v30962);
            float v2334 = mad(mad(v2297, v1886, mad(v30958, v1884, (v2284 * v1885))), v1587, 0.5f);
            float v2335 = mad(mad(v2303, v30853, mad(v30959, v30855, (v2313 * v30854))), v1587, 0.5f);
            float v2336 = mad(mad(v2303, v30851, mad(v30959, v30850, (v2313 * v30849))), v1586, 0.5f);
            float v2337 = mad(mad(v2297, v2163, mad(v30958, v2199, (v2284 * v1999))), v1586, 0.5f);
            float v2200 = mad(mad(v30961, v1882, mad(v30957, v1992, (v2314 * v1994))), v1587, 0.5f);
            float v2333 = mad(mad(v30961, v2101, mad(v30957, v1900, (v2314 * v1997))), v1586, 0.5f);
            float v30973 = v30945.x * ((mad(v30941.x, v2158, mad(v30940.x, v2155, (v30939.x * v2153))) + v30942.x) * 0.5f);
            float v2327 = v1956.z + mad(v1950.z, v2158, mad(v1944.z, v2155, (v1938.z * v2153)));
            float v2179 = v1956.y + mad(v1950.y, v2158, mad(v1944.y, v2155, (v1938.y * v2153)));
            float v30974 = v30945.y * (-0.5f * (v30942.y + mad(v30941.y, v2158, mad(v30940.y, v2155, (v30939.y * v2153)))));
            float v2340 = (v2330 == 0.0f) ? 0.0f : (v2330 * v2325);
            float v2343 = (v2331 == 0.0f) ? 0.0f : (v2331 * v2325);
            v2346 = v1801;
            v2347 = v1580;
            v2348 = v1802;
            v2349 = v30956;
            v2350 = v30969;
            v2351 = v30928;
            v2352 = v2344;
            v2353 = v1850;
            v2354 = v1853;
            v2355 = v2280;
            v2356 = v2283;
            v2357 = v2333;
            v2358 = v2200;
            v2359 = v30968;
            v2360 = v2179;
            v2361 = v2327;
            v2362 = v2201;
            v2363 = v2320;
            v2364 = v2315;
            v2365 = v2337;
            v2366 = v2334;
            v2367 = v30960;
            v2368 = v2293;
            v2369 = v2336;
            v2370 = v2335;
            v2371 = v2304;
            v2372 = v30971;
            v2373 = v30972;
            v2374 = v30970;
            v30761 = v1800;
            v2375 = v2343;
            v2376 = v2340;
            v30760 = v30973;
            v2377 = v30974;
            v2378 = v30967;
            v2379 = v30966;
#else
            float v2151 = asfloat((((((v2096 >> 23u) & 255u) - 1u) <= 250u) ? v2149 : v2119));
            float v2153 = (v2113 ? (v2107 * v2072) : 0.0f) + v2039;
            float v2155 = (v2113 ? (v2107 * v2068) : 0.0f) + v2046;
            float v2158 = (v2113 ? (v2107 * v2076) : 0.0f) + v2051;
            float v2163 = mad(v1884, v1561, (-(v1885 * v1559)));
            float v2179 = v1932.x + mad(v1926.x, v2158, mad(v1920.x, v2155, (v1914.x * v2153)));
            float v2184 = mad(v1926.y, v2158, mad(v1920.y, v2155, (v1914.y * v2153)));
            float v2185 = mad(v1926.z, v2158, mad(v1920.z, v2155, (v1914.z * v2153)));
            float v2190 = 1.0f / v2117;
            float v2191 = mad(v2086, v1462, mad(v2079, v1459, (v2082 * v1460)));
            float v2192 = mad(v2086, v1563, mad(v2079, v1559, (v2082 * v1561)));
            float v2197 = 1.0f / v2191;
            float v2199 = mad(v1885, v1563, (-(v1886 * v1561)));
            float v2200 = v1956.z + mad(v1950.z, v2158, mad(v1944.z, v2155, (v1938.z * v2153)));
            float v2201 = v1956.w + mad(v1950.w, v2158, mad(v1944.w, v2155, (v1938.w * v2153)));
            float v2202 = v1983.x * ((mad(v1950.x, v2158, mad(v1944.x, v2155, (v1938.x * v2153))) + v1956.x) * 0.5f);
            float v2203 = 1.0f / v2192;
            float v2204 = v2095 + v2095;
            float v2207 = (v2111 == 0.0f) ? 0.0f : (v2111 * v2190);
            float v2208 = v1932.w + mad(v1926.w, v2158, mad(v1920.w, v2155, (v1914.w * v2153)));
            float v2209 = -0.5f * (v1956.y + mad(v1950.y, v2158, mad(v1944.y, v2155, (v1938.y * v2153))));
            float v2214 = (v2110 == 0.0f) ? 0.0f : (v2110 * v2197);
            float v2215 = -v2095;
            float v2216 = mad(v2110, v2197, v2215);
            float v2217 = mad(v2111, v2190, v2215);
            float v2220 = 1.0f / v2204;
            float v2223 = mad(v2108, v2203, v2215);
            float v2224 = -v1965;
            float v2225 = mad(v2214, v2082, v2224);
            float v2226 = mad(v2190, (-v2111), v2064) * v2117;
            float v2229 = (v2108 == 0.0f) ? 0.0f : (v2108 * v2203);
            float v2230 = -v1966;
            float v2231 = mad(v2214, v2079, v2230);
            float v2232 = mad((-v2108), v2203, v2064) * v2192;
            float v2237 = (v2226 == 0.0f) ? 0.0f : (v2226 * v2220);
            float v2238 = mad(v2216, v2082, v2224);
            float v2239 = mad(v2197, (-v2110), v2064) * v2191;
            float v2242 = (v2232 == 0.0f) ? 0.0f : (v2232 * v2220);
            float v2243 = mad(v2216, v2079, v2230);
            float v2248 = -v2000;
            float v2249 = mad(v2214, v2086, v2248);
            float v2250 = mad(v2216, v2086, v2248);
            float v2251 = mad(v2207, v2082, v2224);
            float v2255 = v2208 + v2208;
            float v2260 = mad(v2207, v2079, v2230);
            float v2265 = (v2255 == 0.0f) ? 0.0f : ((1.0f / v1879) * v2255);
            float v2266 = mad(v2207, v2086, v2248);
            float v2267 = mad(mad(v2249, v1882, mad(v2231, v1992, (v2225 * v1994))), v1587, 0.5f);
            float v2269 = mad(mad(v2250, v1964, mad(v2243, v1856, (v2238 * v1855))), v1586, 0.5f);
            float v2273 = mad(v2229, v2082, v2224);
            float v2274 = mad(v2217, v2082, v2224);
            float v2280 = mad(mad(v2266, v2101, mad(v2260, v1900, (v2251 * v1997))), v1587, 0.5f);
            float v2281 = mad(v2229, v2079, v2230);
            float v2283 = mad(mad(v2250, v1882, mad(v2243, v1992, (v2238 * v1994))), v1587, 0.5f);
            float v2284 = mad(v2217, v2079, v2230);
            uint v2287 = 0xffffffffu + max(1u, uint(((v2265 == 0.0f) ? 0.0f : (v2265 * v2151))));
            float v2290 = mad(v2229, v2086, v2248);
            float v2293 = (v2239 == 0.0f) ? 0.0f : (v2239 * v2220);
            float v2297 = mad(v2217, v2086, v2248);
            float v2301 = mad(mad(v2249, v1964, mad(v2231, v1856, (v2225 * v1855))), v1586, 0.5f);
            float v2303 = mad(v2223, v2086, v2248);
            float v2304 = mad(mad(v2266, v1863, mad(v2260, v1961, (v2251 * v1864))), v1586, 0.5f);
            float v2313 = mad(v2223, v2082, v2224);
            float v2314 = mad(v2223, v2079, v2230);
            float v2315 = mad(mad(v2290, v1886, mad(v2281, v1884, (v2273 * v1885))), v1586, 0.5f);
            float v2320 = mad(mad(v2290, v2163, mad(v2281, v2199, (v2273 * v1999))), v1587, 0.5f);
            float v2325 = 1.0f / float((2u << (firstbithigh(v2287) & 31u)));
            float v2327 = v1932.y + v2184;
            float v2330 = mad(v2315, v1802, mad(v2304, v1580, mad(v2301, v1801, -0.5f))) * v1854;
            float v2331 = mad(v2320, v1802, mad(v2280, v1580, mad(v2267, v1801, -0.5f))) * v1854;
            float v2332 = v1932.z + v2185;
            float v2333 = v1983.y * v2209;
            float v2334 = mad(mad(v2297, v1863, mad(v2284, v1961, (v2274 * v1864))), v1586, 0.5f);
            float v2335 = mad(mad(v2297, v2101, mad(v2284, v1900, (v2274 * v1997))), v1587, 0.5f);
            float v2336 = mad(mad(v2303, v1886, mad(v2314, v1884, (v2313 * v1885))), v1586, 0.5f);
            float v2337 = mad(mad(v2303, v2163, mad(v2314, v2199, (v2313 * v1999))), v1587, 0.5f);
            float v2340 = (v2330 == 0.0f) ? 0.0f : (v2330 * v2325);
            float v2343 = (v2331 == 0.0f) ? 0.0f : (v2331 * v2325);
            float v2344 = float(v490);
            v2346 = v1801;
            v2347 = v1580;
            v2348 = v1802;
            v2349 = v2204;
            v2350 = v2344;
            v2351 = v1850;
            v2352 = v1853;
            v2353 = v1859;
            v2354 = v2202;
            v2355 = v2333;
            v2356 = v2200;
            v2357 = v2201;
            v2358 = v2179;
            v2359 = v2327;
            v2360 = v2332;
            v2361 = v2208;
            v2362 = v2301;
            v2363 = v2267;
            v2364 = v2269;
            v2365 = v2283;
            v2366 = v2293;
            v2367 = v2237;
            v2368 = v2242;
            v2369 = v2304;
            v2370 = v2280;
            v2371 = v2334;
            v2372 = v2335;
            v2373 = v2315;
            v2374 = v2320;
            v2375 = v2336;
            v2376 = v2337;
            v2377 = v1800;
            v2378 = v2340;
            v2379 = v2343;
#endif
        } else {
            v2346 = 0.0f;
            v2347 = 0.0f;
            v2348 = 0.0f;
            v2349 = 0.0f;
            v2350 = 0.0f;
            v2351 = 0u;
            v2352 = 0u;
            v2353 = 0u;
#endif
            v2354 = 0.0f;
            v2355 = 0.0f;
            v2356 = 0.0f;
            v2357 = 0.0f;
            v2358 = 0.0f;
#ifdef DIRECT_VIEWS
            v2360 = 0.0f;
            v2359 = 0.0f;
#else
            v2359 = 0.0f;
            v2360 = 0.0f;
#endif
            v2361 = 0.0f;
            v2362 = 0.0f;
            v2363 = 0.0f;
            v2364 = 0.0f;
            v2365 = 0.0f;
            v2366 = 0.0f;
            v2367 = 0.0f;
            v2368 = 0.0f;
            v2369 = 0.0f;
            v2370 = 0.0f;
            v2371 = 0.0f;
            v2372 = 0.0f;
            v2373 = 0.0f;
            v2374 = 0.0f;
#ifdef EXTENDED_VARYINGS
            v30761 = 0u;
            v2375 = 0.0f;
            v2376 = 0.0f;
            v30760 = 0.0f;
            v2377 = 0.0f;
#else
            v2375 = 0.0f;
            v2376 = 0.0f;
            v2377 = 0u;
#endif
            v2378 = 0.0f;
            v2379 = 0.0f;
        }
        uint v2382 = asuint((0.003921569f * float(v451)));
        uint v2390 = asuint((0.003921569f * float(v640)));
#ifdef DIRECT_VIEWS
        uint v40673 = asuint((0.003921569f * float((v10466.z & 255u))));
        uint v2392 = asuint((0.003921569f * float(v645)));
        v2398 = v490;
        v2394 = v40673;
        v2395 = v2390;
        v2396 = v2392;
        v2397 = v2382;
        v40554 = v40576;
        v2399 = v2346;
        v2401 = v2348;
        v2402 = v2349;
        v2404 = v2350;
        v2405 = v2351;
        v2406 = v2352;
        v2403 = v2353;
#else
        uint v2392 = asuint((0.003921569f * float(v645)));
        v2394 = asuint((0.003921569f * float((v10466.z & 255u))));
        v2395 = v2390;
        v2396 = v2392;
        v2397 = v2382;
        v2398 = v490;
        v2399 = v2346;
        v2400 = v2347;
        v2401 = v2348;
        v2402 = v2349;
        v2403 = v2350;
        v2404 = v2351;
        v2405 = v2352;
        v2406 = v2353;
#endif
        v2407 = v2354;
        v2408 = v2355;
        v2409 = v2356;
        v2410 = v2357;
        v2411 = v2358;
#ifdef DIRECT_VIEWS
        v40553 = v2360;
        v2412 = v2359;
#else
        v2412 = v2359;
        v2413 = v2360;
#endif
        v2414 = v2361;
        v2415 = v2362;
        v2416 = v2363;
        v2417 = v2364;
        v2418 = v2365;
        v2419 = v2366;
        v2420 = v2367;
        v2421 = v2368;
        v2422 = v2369;
        v2423 = v2370;
        v2424 = v2371;
        v2425 = v2372;
        v2426 = v2373;
        v2427 = v2374;
#ifdef DIRECT_VIEWS
        v2428 = v2375;
        v2429 = v2376;
        v2430 = v2377;
        v2431 = v2378;
        v2432 = v2379;
    } else {
        v2398 = rowIndex;
        v2394 = v154;
        v2395 = v265;
        v2396 = v239;
        v2397 = v40552;
        v40554 = v40551;
        v2399 = 0.0f;
        v2401 = 0.0f;
        v2402 = 0.0f;
        v2404 = 0u;
        v2405 = 0u;
        v2406 = 0u;
        v2403 = 0.0f;
#else
#ifdef EXTENDED_VARYINGS
        v2430 = v30761;
        v2428 = v2375;
        v2429 = v2376;
        v30754 = v30760;
        v30755 = v2377;
        v2431 = v2378;
        v2432 = v2379;
    } else {
        v2394 = v153;
        v2395 = v264;
        v2396 = v242;
        v2397 = v239;
#else
        v2428 = v2375;
        v2429 = v2376;
        v2430 = v2377;
        v2431 = v2378;
        v2432 = v2379;
    } else {
        v2394 = v153;
        v2395 = v154;
        v2396 = v242;
        v2397 = v264;
#endif
        v2398 = rowIndex;
        v2399 = 0.0f;
        v2400 = 0.0f;
        v2401 = 0.0f;
        v2402 = 0.0f;
        v2403 = 0.0f;
        v2404 = 0u;
        v2405 = 0u;
        v2406 = 0u;
#endif
        v2407 = 0.0f;
        v2408 = 0.0f;
        v2409 = 0.0f;
        v2410 = 0.0f;
        v2411 = 0.0f;
#ifdef DIRECT_VIEWS
        v40553 = 0.0f;
        v2412 = 0.0f;
#else
        v2412 = 0.0f;
        v2413 = 0.0f;
#endif
        v2414 = 0.0f;
        v2415 = 0.0f;
        v2416 = 0.0f;
        v2417 = 0.0f;
        v2418 = 0.0f;
        v2419 = 0.0f;
        v2420 = 0.0f;
        v2421 = 0.0f;
        v2422 = 0.0f;
        v2423 = 0.0f;
        v2424 = 0.0f;
        v2425 = 0.0f;
        v2426 = 0.0f;
        v2427 = 0.0f;
#ifdef EXTENDED_VARYINGS
        v2430 = 0u;
        v2428 = 0.0f;
        v2429 = 0.0f;
        v30754 = 0.0f;
        v30755 = 0.0f;
#else
        v2428 = 0.0f;
        v2429 = 0.0f;
        v2430 = 0u;
#endif
        v2431 = 0.0f;
        v2432 = 0.0f;
    }
    uint packedTriangle;
    if (tid < v263) {
        uint v2439 = ((v229.x << 1u) & 0x10000u) | (v229.y >> 16u);
#ifdef DIRECT_VIEWS
        uint v40674 = (v40545.x >> 28u) & 12u;
        uint v2461 = t2_0.Load(((min((((v264 + v2439) << 2u) + v235), (0x7fffffc0u - v40674))) + v40674));
#else
        bool v2450 = asint(v23.z) < 0;
        uint v2454 = v2450 ? (v23.z << 4u) : ((v23.z >> 26u) & 12u);
        ByteAddressBuffer v2459 = ResourceDescriptorHeap[min((v2450 ? 606783u : (v23.z & 0xfffffffu)), 999999u)];
        uint v2461 = v2459.Load(((min((((v265 + v2439) << 2u) + v235), (0x7fffffc0u - v2454))) + v2454));
#endif
        uint v2471 = ((127u & v2461) + v262) | ((((v2461 >> 7u) & 127u) + v262) << 10u);
        packedTriangle = (v2471 | ((((v2461 >> 14u) & 127u) + v262) << 20u));
    } else {
        packedTriangle = v2398;
    }
    // A malformed group emits a single zero triangle. Valid groups emit
    // each primitive once, with the same bounds checks as the packed form.
    bool invalid = vertexCount - 1u >= 128u || triangleCount - 1u >= 128u;
    uint verticesOut = invalid ? 1u : vertexCount;
    uint trianglesOut = invalid ? 1u : triangleCount;
    SetMeshOutputCounts(verticesOut, trianglesOut);
    if (tid < trianglesOut) {
        uint3 indicesOut = (packedTriangle >> uint3(0, 10, 20)) & 1023u;
        bool valid = !invalid && asint(packedTriangle) >= 0 && all(indicesOut < verticesOut);
        tris[tid] = valid ? indicesOut : uint3(0, 0, 0);
    }
    if (!invalid && tid < verticesOut) {
#ifdef EXTENDED_VARYINGS
        verts[tid].position.x = v2412;
        verts[tid].position.y = v2413;
        verts[tid].position.z = v2414;
        verts[tid].position.w = v2415;
        verts[tid].t1.x = v30754;
        verts[tid].t1.y = v30755;
        verts[tid].t1.z = v2431;
        verts[tid].t1.w = v2432;
#elif defined(DIRECT_VIEWS)
        verts[tid].position.x = v2426;
        verts[tid].position.y = v2427;
        verts[tid].position.z = v2428;
        verts[tid].position.w = v2429;
        verts[tid].t1.x = v2414;
        verts[tid].t1.y = v2415;
        verts[tid].t1.z = v2416;
        verts[tid].t1.w = v2417;
#else
        verts[tid].position.x = v2411;
        verts[tid].position.y = v2412;
        verts[tid].position.z = v2413;
        verts[tid].position.w = v2414;
        verts[tid].t1.x = v2407;
        verts[tid].t1.y = v2408;
        verts[tid].t1.z = v2409;
        verts[tid].t1.w = v2410;
#endif
        verts[tid].color1.x = asfloat(v2394);
        verts[tid].color1.y = asfloat(v2395);
        verts[tid].color1.z = asfloat(v2396);
        verts[tid].color1.w = asfloat(v2397);
#ifdef EXTENDED_VARYINGS
        verts[tid].t2.x = v2415;
        verts[tid].t2.y = asfloat(v2430);
        verts[tid].t2.z = v2428;
        verts[tid].t2.w = v2429;
        verts[tid].t3.x = v2408;
        verts[tid].t3.y = v2409;
        verts[tid].t3.z = v2410;
        verts[tid].t3.w = v2411;
        verts[tid].t4.x = v2416;
        verts[tid].t4.y = v2417;
        verts[tid].t4.z = v2418;
        verts[tid].t4.w = v2419;
        verts[tid].t5.x = v2420;
        verts[tid].t5.y = v2421;
        verts[tid].t5.z = v2422;
        verts[tid].t5.w = v2423;
        verts[tid].t7.x = v2399;
        verts[tid].t7.y = v2400;
#elif defined(DIRECT_VIEWS)
        verts[tid].t2.x = v2429;
        verts[tid].t2.y = asfloat(v2430);
        verts[tid].t2.z = v2431;
        verts[tid].t2.w = v2432;
        verts[tid].t3.x = v2410;
        verts[tid].t3.y = v2411;
        verts[tid].t3.z = v40553;
        verts[tid].t3.w = v2412;
        verts[tid].t4.x = v2418;
        verts[tid].t4.y = v2419;
        verts[tid].t4.z = v2420;
        verts[tid].t4.w = v2421;
        verts[tid].t5.x = v2422;
        verts[tid].t5.y = v2423;
        verts[tid].t5.z = v2424;
        verts[tid].t5.w = v2425;
        verts[tid].t6.x = v2407;
        verts[tid].t6.y = v2408;
        verts[tid].t6.z = v2409;
        verts[tid].t7.x = asfloat(v40554);
        verts[tid].t7.y = v2399;
#else
        verts[tid].t2.x = v2414;
        verts[tid].t2.y = asfloat(v2430);
        verts[tid].t2.z = v2431;
        verts[tid].t2.w = v2432;
        verts[tid].t3.x = v2415;
        verts[tid].t3.y = v2416;
        verts[tid].t3.z = v2417;
        verts[tid].t3.w = v2418;
        verts[tid].t4.x = v2422;
        verts[tid].t4.y = v2423;
        verts[tid].t4.z = v2424;
        verts[tid].t4.w = v2425;
        verts[tid].t5.x = v2426;
        verts[tid].t5.y = v2427;
        verts[tid].t5.z = v2428;
        verts[tid].t5.w = v2429;
        verts[tid].t6.x = v2419;
        verts[tid].t6.y = v2420;
        verts[tid].t6.z = v2421;
        verts[tid].t7.x = v2399;
        verts[tid].t7.y = v2400;
#endif
        verts[tid].t7.z = v2401;
        verts[tid].t7.w = v2402;
        verts[tid].t9.x = v2403;
        verts[tid].t9.y = 0.0f;
        verts[tid].t9.z = 0.0f;
        verts[tid].t9.w = 0.0f;
#ifdef EXTENDED_VARYINGS
        verts[tid].t6.x = v2424;
        verts[tid].t6.y = v2425;
        verts[tid].t6.z = v2426;
        verts[tid].t10.x = v2427;
        verts[tid].t8.x = v2404;
        verts[tid].t8.y = v2405;
        verts[tid].t8.z = v2406;
        verts[tid].t11.x = v2407;
#else
        verts[tid].t8.x = v2404;
        verts[tid].t8.y = v2405;
        verts[tid].t8.z = v2406;
#endif
    }
}
