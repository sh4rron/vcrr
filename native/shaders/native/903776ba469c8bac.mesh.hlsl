// BINDS: 6dcbfb955968451d
// Form 0. Numbered values follow the unmasked DXIL listing.
// Build with -Gis and restore explicit FMad contraction as in build_gbuffer.py.
// Build: dxc -T ms_6_6 -E main -HV 2021 -O3 -Gis -Qstrip_reflect -Fo 903776ba469c8bac.mesh.dxil shaders/native/903776ba469c8bac.mesh.hlsl
// Build step 2: restore_mad on the -dumpbin listing, then native/tools/meshes/asm.cpp (see BUILD.md).
#include "gbuffer_words.hlsli"

cbuffer CB0 : register(b0, space0) { uint4 root[5]; };
SamplerState smp0 : register(s0, space0);
ByteAddressBuffer descriptors : register(t252, space1);
ByteAddressBuffer vertexData : register(t3, space1);
ByteAddressBuffer windData : register(t128, space1);
ByteAddressBuffer gusts : register(t1, space2);
ByteAddressBuffer volumes : register(t0, space2);
ByteAddressBuffer previousGusts : register(t2, space2);

static const uint coefficients[] = {
    0x3e633333u, 0x3eaa4a8cu, 0x3ebfc7c5u, 0x3ebac92au, 0x3e99999au, 0x3e6147aeu, 0x3df5c28fu, 0x00000000u,
    0x3f41080bu, 0x3ecc3fc4u, 0x3e0488c6u, 0x3cc955b4u, 0x00000000u, 0xbc23d70au, 0xbca3d70au, 0x00000000u,
    0x3ee33333u, 0x3f2a4a8cu, 0x3f3fc7c5u, 0x3f3ac92au, 0x3f19999au, 0x3ee147aeu, 0x3e75c28fu, 0x00000000u,
    0x4041080bu, 0x3fcc3fc4u, 0x3f0488c6u, 0x3dc955b4u, 0x00000000u, 0xbd23d70au, 0x3da3d70au, 0x00000000u,
    0xbf810000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u,
    0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u,
    0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u,
    0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u,
    0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u,
    0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u,
};

// Use 16-bit limbs for mulhi so this shader needs no 64-bit capability.
uint mulHigh(uint a, uint b)
{
    uint lo = a & 65535u, hi = a >> 16u;
    uint x = b & 65535u, y = b >> 16u;
    uint carry = hi * x + ((lo * x) >> 16u);
    return hi * y + (carry >> 16u) + (((carry & 65535u) + lo * y) >> 16u);
}

uint groupRemainder(uint index, uint count, out uint quotient)
{
    uint r = uint(4294966784.0f * (1.0f / float(count)));
    r += mulHigh(r, (0u - count) * r);
    quotient = mulHigh(index, r);
    uint rem = index - quotient * count;
    [unroll] for (uint step = 0; step < 2; ++step)
    {
        quotient += uint(rem >= count);
        rem = rem >= count ? rem - count : rem;
    }
    return rem;
}

struct Output {
    precise float4 pos : SV_Position;
    float4 color1 : COLOR1;
    float2 t0 : TEXCOORD0;
    float t9 : TEXCOORD9;
    float3 t1 : TEXCOORD1;
    float4 t4 : TEXCOORD4;
    float3 t3 : TEXCOORD3;
    float4 color2 : COLOR2;
    float4 t10 : TEXCOORD10;
    nointerpolation float4 t17 : TEXCOORD17;
};

// NVIDIA uses 32 lanes. DXC permits WaveSize only on compute and node entries.
[numthreads(128, 1, 1)]
[outputtopology("triangle")]
void main(uint tid : SV_GroupIndex, uint3 group : SV_GroupID,
          out vertices Output verts[128], out indices uint3 tris[128])
{
    uint rootOffset = root[4u].y;
    uint4 tables = root[(2u + rootOffset)];
    uint groupIndex = group.x & 33554431u;
    uint4 draw = root[(3u + rootOffset)];
    uint groupShift = draw.y >> 29u;
    uint v21 = tables.x >> 5u;
    uint4 sceneViews = descriptors.Load4(((v21 << 2u) + 344u));
    ByteAddressBuffer v34 = ResourceDescriptorHeap[buf(sceneViews.x).slot];
    uint v37 = buf(sceneViews.x).base;
    uint v41 = v34.Load(((min((draw.z + 8u), (0x7fffffc0u - v37))) + v37));
    uint tableOffset = (tables.y >> 5u) << 2u;
    uint4 meshViews = descriptors.Load4(tableOffset + 8u);
    ByteAddressBuffer v54 = ResourceDescriptorHeap[buf(meshViews.y).slot];
    uint v59 = v54.Load((20u + (buf(meshViews.y).base)));
    bool singleGroup = groupShift == 0u;
    ByteAddressBuffer v71 = ResourceDescriptorHeap[buf(sceneViews.w).slot];
    uint v74 = buf(sceneViews.w).base;
    uint v78 = v71.Load(((min(((v59 * 48u) + 36u), (0x7fffffc0u - v74))) + v74));
    uint v85 = buf(meshViews.w).slot;
    ByteAddressBuffer mesh = ResourceDescriptorHeap[v85];
    uint meshBase = buf(meshViews.w).base;
    uint2 meshHeader = mesh.Load2(meshBase);
    SamplerState v97 = SamplerDescriptorHeap[65u];
    uint viewBits = (root[(4u + rootOffset)]).z;
    SamplerState v104 = SamplerDescriptorHeap[64u];
    SamplerState v106 = SamplerDescriptorHeap[66u];
    SamplerState v114 = SamplerDescriptorHeap[67u];
    uint firstGroup, groupSlot, vertexSlot, primitiveSlot;
    if (singleGroup) {
        firstGroup = groupIndex;
        groupSlot = groupIndex;
        vertexSlot = 0u;
        primitiveSlot = 0u;
    } else {
        uint v118 = groupIndex << groupShift;
        uint v135 = mesh.Load((12u + meshBase));
        uint v138 = (v135 >> 7u) & 0x7fu;
        uint v139 = (v135 & 127u) + 1u;
        // Both divisors are seven-bit counts plus one; tid is below 128.
        uint v162 = tid / v139;
        firstGroup = v118;
        groupSlot = (v118 + v162);
        vertexSlot = v162;
        primitiveSlot = (tid / (v138 + 1u));
    }
    uint meshletCount = meshHeader.x & 131071u;
    uint v192 = v78 & 65535u;
    bool v193 = (draw.y & 268435456u) == 0u;
    uint v267, v268;
    if (v193) {
        v267 = 0u;
        v268 = 0xffffffffu;
    } else {
        bool v196 = (draw.y & 134217728u) == 0u;
        uint v256, v257, v258, v261, v264;
        Buffer<float4> v260;
        float4 v262;
        float v263;
        if (v196) {
            uint v254 = ((draw.y >> 6u) & 2097136u) + groupSlot;
            v256 = 0u;
            v257 = v254;
            v258 = (draw.y & 1023u);
            v260 = ResourceDescriptorHeap[v258];
            v261 = min(v257, 0x7ffffffu);
            v262 = v260.Load(v261);
            v263 = v262.x;
            v264 = asuint(v263);
            v267 = v256;
            v268 = v264;
        } else {
            uint v200 = v21 << 2u;
            ByteAddressBuffer v210 = ResourceDescriptorHeap[buf(sceneViews.x).slot];
            uint v215 = min((((draw.y << 2u) & 536870908u) + (buf(sceneViews.x).base)), 0x7fffffc0u);
            uint v216 = v210.Load(v215);
            uint v224, v225;
            if (singleGroup) {
                v224 = 0u;
                v225 = groupSlot;
            } else {
                uint v219 = v216 >> 15u;
                uint v221 = min((v219 + 0xffffffffu), groupSlot);
                v224 = v219;
                v225 = v221;
            }
            uint v226 = v216 & 32767u;
            bool v227 = v226 == 32767u;
            if (v227) {
                v267 = v224;
                v268 = 0xffffffffu;
            } else {
                uint v230 = descriptors.Load((v200 + 200u));
                ByteAddressBuffer v238 = ResourceDescriptorHeap[buf(v230).slot];
                uint v243 = v238.Load((2040u + (buf(v230).base)));
                uint v246 = (v226 << 4u) + v225;
                v256 = v224;
                v257 = v246;
                v258 = textureSlot(v243);
                v260 = ResourceDescriptorHeap[v258];
                v261 = min(v257, 0x7ffffffu);
                v262 = v260.Load(v261);
                v263 = v262.x;
                v264 = asuint(v263);
                v267 = v256;
                v268 = v264;
            }
        }
    }
    bool v269 = -1 < int(v268);
    uint v270 = v268 >> 16u;
    uint v271 = select(v269, v270, 0u);
    uint v272 = 65535u & v268;
    uint v273 = select(v269, v272, groupSlot);
    uint meshletIndex, instanceIndex;
    if (v269) {
        meshletIndex = v273;
        instanceIndex = v271;
    } else {
        // Keep the translated correction for a zero divisor or a wrapped group id.
        uint quotient;
        meshletIndex = groupRemainder(v273, meshletCount, quotient);
        instanceIndex = quotient;
    }
    uint v302 = meshletIndex << 4u;
    uint2 meshlet = mesh.Load2(((min((12u + v302), (0x7fffffc0u - meshBase))) + meshBase));
    uint indexStart = ((meshHeader.x << 4u) & 2097136u) | 12u;
    uint v335 = 127u & meshlet.x;
    uint vertexStart = ((meshlet.x << 2u) & 65536u) | (65535u & meshlet.y);
    uint verticesPerMeshlet = 1u + v335;
    uint trisPerMeshlet = 1u + ((meshlet.x >> 7u) & 0x7fu);
    uint v342 = (vertexStart << 1u) + (indexStart + (meshHeader.y << 2u));
    uint vertexBias, primitiveLimit, v360, primitiveLane, vertexLimit, vertexLane;
    if (singleGroup) {
        vertexBias = 0u;
        primitiveLimit = trisPerMeshlet;
        v360 = v335;
        primitiveLane = tid;
        vertexLimit = verticesPerMeshlet;
        vertexLane = tid;
    } else {
        uint v344 = verticesPerMeshlet * vertexSlot;
        uint v346 = verticesPerMeshlet * primitiveSlot;
        uint v347 = firstGroup + (1u << groupShift);
        bool v348 = v347 < v267;
        uint v349 = select(v348, v347, v267);
        uint v350 = v349 - firstGroup;
        uint v352 = trisPerMeshlet * primitiveSlot;
        vertexBias = v346;
        primitiveLimit = (v350 * trisPerMeshlet);
        v360 = v352;
        primitiveLane = (tid - v352);
        vertexLimit = (v350 * verticesPerMeshlet);
        vertexLane = (tid - v344);
    }
    uint waveVertices = WaveReadLaneFirst(vertexLimit);
    uint waveTriangles = WaveReadLaneFirst(primitiveLimit);

    // Resolve the three indices now. Only their packed word and validity
    // need to survive vertex deformation and its two bounded walks.
    bool hasTriangle = tid < primitiveLimit;
    uint packedTriangle = 0u;
    if (hasTriangle) {
        uint v8529 = primitiveLane + (((meshlet.x << 1u) & 65536u) | (meshlet.y >> 16u));
        uint v8551 = mesh.Load(min(((v8529 << 2u) + indexStart), 0x7fffffc0u - meshBase) + meshBase);
        uint v8555 = ((v8551 >> 7u) & 0x7fu) + vertexBias;
        uint v8557 = (127u & v8551) + vertexBias;
        uint v8558 = ((v8551 >> 14u) & 0x7fu) + vertexBias;
        packedTriangle = ((v8557 | (v8555 << 10u)) | (v8558 << 20u));
    }

    bool hasVertex = tid < vertexLimit;
    Output vertex = (Output)0;
    uint fallbackIndices;
    if (hasVertex) {
        uint v369 = vertexLane << 1u;
        uint v370 = v369 + v342;
        uint4 streams = vertexData.Load4(0u);
        uint v394 = mesh.Load(min((2147483644u & v370) + meshBase, 0x7fffffc0u));
        float4 v397 = vertexData.Load<float4>(96u);
        uint v402 = asuint(v397.w);
        float4 v403 = vertexData.Load<float4>(112u);
        bool v413 = v402 == 0u;
        uint vertexIndex = select((1u == ((v370 >> 1u) & 0x1u)), (v394 >> 16u), (65535u & v394));
        uint2 v418 = vertexData.Load2((streamAddress(streams.x, vertexIndex)));
        float v428 = mad((float((v418.y >> 16u))), v403.z, v397.z);
        float v431 = mad((float(((v418.x & 255u) | ((v418.y << 8u) & 16776960u)))), v403.y, v397.y);
        float v432 = mad((float((v418.x >> 8u))), v403.x, v397.x);
        float v440, v441, v442;
        if (v413) {
            v440 = v432;
            v441 = v431;
            v442 = v428;
        } else {
            bool v434 = v402 == 1u;
            v440 = (select(v434, v432, v428));
            v441 = (select(v434, v428, v431));
            v442 = (select(v434, v431, v432));
        }
        uint v447 = streamAddress(streams.y, vertexIndex);
        bool v449 = (streams.y & 15u) != 6u;
        float v472, v473;
        if (v449) {
            float3 v468 = vertexData.Load<float3>(v447);
            v472 = v468.x;
            v473 = v468.z;
        } else {
            uint v451 = vertexData.Load(v447);
            uint v453 = v451 & 255u;
            float v459 = unorm8(v453);
            uint v460 = (v451 >> 16u) & 0xffu;
            float v466 = unorm8(v460);
            v472 = v459;
            v473 = v466;
        }
        uint v478 = streamAddress(streams.w, vertexIndex);
        bool v480 = (streams.w & 15u) != 2u;
        uint v526, v527;
        if (v480) {
            uint v486 = vertexData.Load(v478);
            uint lo = asuint(asint(v486 << 16u) >> 16u);
            uint hi = asuint(asint(v486) >> 16u);
            v526 = asuint(v403.w * unpackSigned(lo));
            v527 = asuint(v403.w * unpackSigned(hi));
        } else {
            uint2 uv = vertexData.Load2(v478);
            v526 = uv.x;
            v527 = uv.y;
        }
        uint v533 = vertexData.Load((streamAddress(streams.z, vertexIndex)));
        bool v535 = 0 > int(v533);
        float v673, v674, v675, v676, v678;
        uint v677;
        if (v535) {
            float v605 = mad(asfloat(0x3b002008u), (float((1023u & v533))), -1.0f);
            float v606 = mad(asfloat(0x3b002008u), (float(((v533 >> 10u) & 0x3ffu))), -1.0f);
            float v611 = (1.0f - abs(v605)) - abs(v606);
            uint v614 = asuint((saturate((-v611))));
            uint v615 = v614 ^ 0x80000000u;
            float v619 = (asfloat((select((0.0f <= v606), v615, v614)))) + v606;
            float v621 = mad((float(((v533 >> 20u) & 0x3ffu))), asfloat(0x3bc9422cu), asfloat(0xc0490fdbu));
            float v623 = (asfloat((select((0.0f <= v605), v615, v614)))) + v605;
            float v629 = rsqrt((mad(v611, v611, (mad(v623, v623, (v619 * v619))))));
            float v632 = select((v611 == 0.0f), 0.0f, (v629 * v611));
            float v635 = select((v619 == 0.0f), 0.0f, (v619 * v629));
            float v637 = mad(v621, asfloat(0x3e22f983u), (-(trunc((asfloat(0x3e22f983u) * v621)))));
            float v640 = select((v623 == 0.0f), 0.0f, (v623 * v629));
            float v644 = (v637 - round(v637)) * asfloat(0x40c90fdbu);
            float v645 = cos(v644);
            float v646 = select((0.0f <= v632), 1.0f, -1.0f);
            float v648 = sin(v644);
            float v649 = v646 * v640;
            float v650 = 1.0f / mad(v629, v611, v646);
            float v653 = select((v635 == 0.0f), 0.0f, (v635 * v650));
            float v657 = v653 * v640;
            float v666 = mad((mad((select((v640 == 0.0f), 0.0f, (v650 * v640))), v649, -1.0f)), v645, (-(v657 * v648)));
            v673 = (mad(v649, v645, (-(v635 * v648))));
            v674 = v632;
            v675 = v635;
            v676 = v640;
            v677 = (asuint((mad((v646 * v657), v645, (-((mad(v653, v635, (-v646))) * v648))))));
            v678 = v666;
        } else {
            float v544 = mad(asfloat(0x3c008081u), (float((v533 & 255u))), -1.0f);
            float v546 = mad(asfloat(0x3c008081u), (float(((v533 >> 8u) & 0xffu))), -1.0f);
            float v547 = mad(asfloat(0x3c810204u), (float(((v533 >> 16u) & 0x7fu))), -1.0f);
            float v550 = mad(asfloat(0x3c810204u), (float(((v533 >> 23u) & 0x7fu))), -1.0f);
            float v555 = (1.0f - abs(v544)) - abs(v546);
            float v557 = (1.0f - abs(v547)) - abs(v550);
            uint v560 = asuint((saturate((-v555))));
            uint v563 = asuint((saturate((-v557))));
            uint v564 = v560 ^ 0x80000000u;
            float v568 = (asfloat((select((0.0f <= v546), v564, v560)))) + v546;
            uint v569 = v563 ^ 0x80000000u;
            float v574 = (asfloat((select((0.0f <= v550), v569, v563)))) + v550;
            float v578 = (asfloat((select((0.0f <= v544), v564, v560)))) + v544;
            float v582 = (asfloat((select((0.0f <= v547), v569, v563)))) + v547;
            float v586 = max((mad(v555, v555, (mad(v578, v578, (v568 * v568))))), asfloat(0x00800000u));
            float v587 = rsqrt(v586);
            float v589 = max((mad(v557, v557, (mad(v582, v582, (v574 * v574))))), asfloat(0x00800000u));
            float v590 = rsqrt(v589);
            v673 = (v590 * v557);
            v674 = (v587 * v555);
            v675 = (v568 * v587);
            v676 = (v578 * v587);
            v677 = (asuint((v574 * v590)));
            v678 = (v582 * v590);
        }
        uint v679 = (v533 >> 30u) & 0x1u;

        // Resolve this instance and its current and previous transforms.
        uint v680 = instanceIndex << 2u;
        uint4 transformViews = descriptors.Load4((tableOffset + 16u));
        uint v692 = buf(transformViews.w).base;
        ByteAddressBuffer v697 = ResourceDescriptorHeap[buf(transformViews.w).slot];
        uint v699 = v697.Load(((min(v680, (0x7fffffc0u - v692))) + v692));
        uint v701 = 65535u & v699;
        uint v702 = (v699 >> 16u) & 0xffu;
        uint v703 = v701 << 6u;
        uint v712 = buf(transformViews.x).base;
        ByteAddressBuffer v716 = ResourceDescriptorHeap[buf(transformViews.x).slot];
        uint v718 = v716.Load((min(((v703 + 52u) + v712), 0x7fffffc0u)));
        uint v723 = v716.Load((min(((v703 + 60u) + v712), 0x7fffffc0u)));
        uint v725 = v718 >> 24u;
        bool v727 = 0u == (128u & v725);
        float v731 = select(v727, 1.0f, (asfloat(0x3c010204u) * (float(((v718 >> 24u) & 0x7fu)))));
        float4 v734 = v716.Load<float4>((min((v703 + v712), 0x7fffffc0u)));
        uint v739 = v703 + 16u;
        float4 v742 = v716.Load<float4>((min((v739 + v712), 0x7fffffc0u)));
        ByteAddressBuffer v756 = ResourceDescriptorHeap[buf(meshViews.y).slot];
        uint v761 = v756.Load((36u + (buf(meshViews.y).base)));
        uint v763 = (v723 >> 16u) & 0xffu;
        uint v764 = (v718 >> 16u) & 0xffu;
        uint v765 = (v718 >> 8u) & 0xffu;
        float v766 = mad(255.0f, v472, 0.5f);
        uint v776 = buf(meshViews.x).base;
        ByteAddressBuffer v780 = ResourceDescriptorHeap[buf(meshViews.x).slot];
        float4 v782 = v780.Load<float4>((min((v739 + v776), 0x7fffffc0u)));
        float4 v789 = v780.Load<float4>((min((v703 + v776), 0x7fffffc0u)));
        uint v794 = v703 + 32u;
        float4 v797 = v716.Load<float4>((min((v794 + v712), 0x7fffffc0u)));
        float4 v804 = v780.Load<float4>((min((v794 + v776), 0x7fffffc0u)));
        uint2 maps = descriptors.Load2(tableOffset + 40u);
        uint v810 = maps.y;
        ByteAddressBuffer v819 = ResourceDescriptorHeap[buf(v810).slot];
        float4 v821 = v819.Load<float4>(((cbv(v810).base) + 208u));
        uint v826 = asuint(v821.w);
        float v829 = float(int((asuint(asint(v826 << 16u) >> 16u))));
        float v830 = float(int((uint(int(v826) >> 16u))));
        bool v831 = v761 == 0u;
        float v838 = trunc((0.03125f * v734.w));
        float v839 = trunc((0.03125f * v742.w));
        float v840 = mad(v734.z, v734.z, (mad(v734.x, v734.x, (v734.y * v734.y))));
        float v845 = mad(32.0f, (v838 - v829), (mad(-32.0f, v838, (v734.w - v821.x))));
        float v850 = mad(32.0f, (v839 - v830), (mad(-32.0f, v839, (v742.w - v821.y))));
        float v851 = trunc((0.03125f * v782.w));
        float v852 = trunc((0.03125f * v789.w));
        float v853 = v804.w - v821.z;
        uint v858 = uint(v766);
        float v859 = asfloat(0x3b808081u) * (float((v723 >> 24u)));
        uint v860 = asuint(v859);
        float v861 = v797.w - v821.z;
        float v862 = mad(32.0f, (v851 - v830), (mad(-32.0f, v851, (v782.w - v821.y))));
        float v863 = mad(32.0f, (v852 - v829), (mad(-32.0f, v852, (v789.w - v821.x))));
        uint v916;
        if (v831) {
            ByteAddressBuffer v877 = ResourceDescriptorHeap[buf(meshViews.y).slot];
            uint2 v882 = v877.Load2((40u + (buf(meshViews.y).base)));
            bool v886 = (1u & v882.x) == 1u;
            if (v886) {
                v916 = v882.y;
            } else {
                uint v897 = 1013904223u + ((uint(int((10.0f * v742.w)))) * 2438952949u);
                uint v898 = 1013904223u + ((uint(int((10.0f * v797.w)))) * 2438952949u);
                uint v901 = ((v897 * v898) + ((uint(int((10.0f * v734.w)))) * 2438952949u)) + 1013904223u;
                uint v903 = (v901 * v898) + v897;
                uint v907 = (v901 * v903) + v898;
                v916 = (((v901 >> 16u) ^ v901) + (((v903 >> 16u) ^ v903) * ((v907 >> 16u) ^ v907)));
            }
        } else {
            v916 = v860;
        }
        float v918 = asfloat(0x3b808081u) * float(v763);
        ByteAddressBuffer v930 = ResourceDescriptorHeap[buf(meshViews.y).slot];
        float v934 = v930.Load<float>((buf(meshViews.y).base));
        uint v936 = v192 * 76u;
        uint v940 = v21 << 2u;
        uint v942 = descriptors.Load((v940 + 200u));
        ByteAddressBuffer v950 = ResourceDescriptorHeap[buf(v942).slot];
        float v955 = v950.Load<float>((2032u + (buf(v942).base)));
        uint v958 = descriptors.Load((v940 + 100u));
        ByteAddressBuffer v966 = ResourceDescriptorHeap[buf(v958).slot];
        uint v969 = buf(v958).base;
        float v972 = v966.Load<float>((min(((v936 + 52u) + v969), 0x7fffffc0u)));
        float v978 = v966.Load<float>((min(((v936 + 60u) + v969), 0x7fffffc0u)));
        uint v982 = descriptors.Load(((tables.z >> 5u) << 2u));
        ByteAddressBuffer v991 = ResourceDescriptorHeap[buf(v982).slot];
        float v993 = v991.Load<float>(((cbv(v982).base) + 72u));
        bool v996 = abs(v934) > 0.0f;
        float v997 = v955 * v972;
        bool v999 = ((v761 != 0u) & (abs(v918) > 0.0f)) | v996;
        uint v1024;
        if (v999) {
            v1024 = 0xffffffffu;
        } else {
            uint v1003 = descriptors.Load((v940 + 100u));
            ByteAddressBuffer v1011 = ResourceDescriptorHeap[buf(v1003).slot];
            uint v1016 = min(((v936 + 72u) + (buf(v1003).base)), 0x7fffffc0u);
            uint v1017 = v1011.Load(v1016);
            v1024 = (select(((1u & v1017) == 1u), 0xffffffffu, 0u));
        }
        bool v1025 = 0xffffffffu == v1024;
        float v4695, v4696, v4697, v4698, v4699, v4700, v4701, v4702;
        float v4703;
        uint v4704;
        if (v1025) {
            v4695 = 0.0f;
            v4696 = 0.0f;
            v4697 = 0.0f;
            v4698 = 0.0f;
            v4699 = 0.0f;
            v4700 = 0.0f;
            v4701 = 0.0f;
            v4702 = 0.0f;
            v4703 = 0.0f;
            v4704 = 0u;
        } else {
            uint v1030 = maps.y;
            ByteAddressBuffer v1039 = ResourceDescriptorHeap[buf(v1030).slot];
            float3 v1041 = v1039.Load<float3>(((cbv(v1030).base) + 192u));
            uint v1046 = descriptors.Load((v940 + 296u));
            ByteAddressBuffer v1054 = ResourceDescriptorHeap[buf(v1046).slot];
            uint v1057 = buf(v1046).base;
            float2 v1058 = v1054.Load<float2>(v1057);
            float v1065 = 0.001953125f * ((v845 - v1041.x) - v1058.x);
            float v1066 = 0.001953125f * ((v850 - v1041.y) - v1058.y);
            bool v1069 = (0.0f <= v1066) & (0.0f <= v1065);
            float v1102;
            if (v1069) {
                bool v1074 = (2.0f > v1066) & (2.0f > v1065);
                if (v1074) {
                    float v1079 = frac(v1065);
                    float v1085 = frac(v1066);
                    uint v1090 = min((8u + (((uint(v1066) << 1u) + uint(v1065)) << 2u)), (0x7fffffc0u - v1057));
                    uint v1092 = v1054.Load((v1090 + v1057));
                    float v1094 = 1.0f - (select((v1085 >= 1.0f), asfloat(0x3f7fffffu), v1085));
                    Texture2D<float4> v1098 = ResourceDescriptorHeap[NonUniformResourceIndex(textureSlot(v1092))];
                    float4 v1099 = v1098.SampleLevel(v97, float2(((v1079 >= 1.0f) ? asfloat(0x3f7fffffu) : v1079), v1094), 0.0f);
                    v1102 = v1099.y;
                } else {
                    v1102 = 0.0f;
                }
            } else {
                v1102 = 0.0f;
            }
            bool v1103 = 0.0f >= v997;
            ByteAddressBuffer v1115 = ResourceDescriptorHeap[buf(transformViews.z).slot];
            float3 v1120 = v1115.Load<float3>((84u + (buf(transformViews.z).base)));
            float v1124 = v861 - v1120.z;
            float v1125 = v850 - v1120.y;
            float v1126 = v845 - v1120.x;
            float v1151;
            if (v1103) {
                v1151 = 1.0f;
            } else {
                float v1134 = (-((sqrt((mad(v1124, v1124, (mad(v1126, v1126, (v1125 * v1125))))))) - v997)) * v978;
                uint v1140 = maps.x;
                Texture1D<float4> v1145 = ResourceDescriptorHeap[(min((v1140 & 0xfffffffu), 999999u))];
                float4 v1146 = v1145.SampleLevel(v97, (saturate((v1134 + 1.0f))), 0.0f);
                v1151 = (1.0f - v1146.z);
            }
            uint4 v1154 = descriptors.Load4(tableOffset);
            ByteAddressBuffer v1162 = ResourceDescriptorHeap[buf(v1154.x).slot];
            uint4 v1163 = dimensions(v1162);
            uint v1167 = buf(v1154.x).base;
            uint v1171 = ((max(v1163.x, v1167) - v1167) / 80u) + 0xffffffffu;
            uint v1172 = v1171 * 80u;
            ByteAddressBuffer v1180 = ResourceDescriptorHeap[buf(v1154.w).slot];
            uint v1185 = v1180.Load((40u + (buf(v1154.w).base)));
            uint v1190 = v1162.Load(((min(v1172, (0x7fffffc0u - v1167))) + v1167));
            uint v1192 = viewBits & 3u;
            uint v1193 = v1192 << 2u;
            float v1195 = windData.Load<float>((92u + v1193));
            uint v1198 = windData.Load((140u + v1193));
            uint v1200 = v1185 & 1u;
            bool v1202 = v1200 == 0u;
            float v1203 = f16tof32((v1190 >> 16u));
            float v1204 = v1203 * asfloat(0x3f4ccccdu);
            float v1206 = v1195 * v993;
            bool v1209 = ((v1198 >> 2u) & 0x1u) == 1u;
            bool v1213 = 0.0f < v1206;
            bool v1214 = ((v1198 >> 1u) & 0x1u) == 1u;
            float v1215 = mad(v1204, v797.z, v861) - v1041.z;
            float v1216 = mad(v1204, v797.y, v850) - v1041.y;
            float v1217 = mad(v1204, v797.x, v845) - v1041.x;
            bool v1218 = (v1200 == 1u) & v996;
            float v1406, v1407, v1408, v1409, v1410;
            if (v1218) {
                v1406 = 0.0f;
                v1407 = 0.0f;
                v1408 = 0.0f;
                v1409 = 0.0f;
                v1410 = 0.0f;
            } else {
                float v1399, v1400, v1401, v1402, v1403;
                if (v1209) {
                    uint v1334 = v1192 << 2u;
                    float3 v1336 = windData.Load<float3>((488u + v1334));
                    float3 v1341 = windData.Load<float3>((524u + v1334));
                    float v1346 = windData.Load<float>((540u + v1334));
                    float v1351 = v1341.y * (v1216 - v1336.y);
                    float v1352 = v1341.x * (v1217 - v1336.x);
                    float v1353 = v1341.z * (v1215 - v1336.z);
                    float v1354 = v1346 * v1351;
                    float v1355 = mad(v1351, v1346, -0.5f);
                    float v1357 = v1346 * v1352;
                    float v1358 = mad(v1352, v1346, -0.5f);
                    float v1360 = v1346 * v1353;
                    float v1361 = mad(v1353, v1346, -0.5f);
                    uint v1365 = 2147483647u & asuint(v1355);
                    uint v1368 = 2147483647u & asuint(v1358);
                    uint v1371 = 2147483647u & asuint(v1361);
                    bool v1373 = (abs(v1361) <= 0.5f) & ((abs(v1358) <= 0.5f) & (abs(v1355) <= 0.5f));
                    if (v1373) {
                        uint v1377 = descriptors.Load((v940 + 736u));
                        Texture3D<float4> v1382 = ResourceDescriptorHeap[(min((v1377 & 0xfffffffu), 999999u))];
                        float4 v1383 = v1382.SampleLevel(v104, float3(v1357, v1354, v1360), 0.0f);
                        float v1394 = -10.0f * (-0.5f + (max((max(asfloat(v1368), asfloat(v1365))), asfloat(v1371))));
                        v1399 = saturate(v1394);
                        v1400 = v1383.x;
                        v1401 = v1383.y;
                        v1402 = v1383.z;
                        v1403 = (saturate((v1383.w * v1206)));
                    } else {
                        v1399 = 0.0f;
                        v1400 = 0.0f;
                        v1401 = 0.0f;
                        v1402 = 0.0f;
                        v1403 = 0.0f;
                    }
                } else {
                    uint v1221 = v1192 << 2u;
                    float3 v1223 = windData.Load<float3>((296u + v1221));
                    float3 v1228 = windData.Load<float3>((332u + v1221));
                    float v1233 = windData.Load<float>((348u + v1221));
                    float v1238 = v1228.y * (v1216 - v1223.y);
                    float v1239 = v1228.x * (v1217 - v1223.x);
                    float v1240 = v1228.z * (v1215 - v1223.z);
                    float v1241 = v1233 * v1238;
                    float v1242 = mad(v1238, v1233, -0.5f);
                    float v1244 = v1233 * v1239;
                    float v1245 = mad(v1239, v1233, -0.5f);
                    float v1247 = v1233 * v1240;
                    float v1248 = mad(v1240, v1233, -0.5f);
                    uint v1252 = 2147483647u & asuint(v1242);
                    uint v1255 = 2147483647u & asuint(v1245);
                    uint v1258 = 2147483647u & asuint(v1248);
                    bool v1260 = (abs(v1248) <= 0.5f) & ((abs(v1245) <= 0.5f) & (abs(v1242) <= 0.5f));
                    if (v1260) {
                        float v1269 = -5.0f * (-0.5f + (max((max(asfloat(v1255), asfloat(v1252))), asfloat(v1258))));
                        float v1270 = saturate(v1269);
                        bool v1271 = v1214 & v1213;
                        if (v1271) {
                            uint v1286 = descriptors.Load((v940 + 492u));
                            Texture3D<float4> v1291 = ResourceDescriptorHeap[(min((v1286 & 0xfffffffu), 999999u))];
                            float4 v1292 = v1291.SampleLevel(v104, float3(v1244, v1241, v1247), 0.0f);
                            uint v1297 = descriptors.Load((v940 + 432u));
                            Texture3D<float4> v1302 = ResourceDescriptorHeap[(min((v1297 & 0xfffffffu), 999999u))];
                            float4 v1303 = v1302.SampleLevel(v104, float3(v1244, v1241, v1247), 0.0f);
                            float v1306 = windData.Load<float>((96u + v1221));
                            float v1309 = windData.Load<float>((372u + v1221));
                            float v1311 = 2.0f - v1306;
                            float v1312 = 1.0f / v1309;
                            float v1319 = mad((-(sqrt((mad(v1292.z, v1292.z, (mad(v1292.x, v1292.x, (v1292.y * v1292.y)))))))), v1312, v1311);
                            float v1320 = log2((1.0f - v1303.x));
                            float v1323 = 1.0f / (min((max(v1319, asfloat(0x3a83126fu))), 1.0f));
                            float v1330 = 1.0f - (exp2((select(((v1320 == 0.0f) | (v1323 == 0.0f)), 0.0f, (v1320 * v1323)))));
                            v1399 = v1270;
                            v1400 = v1292.x;
                            v1401 = v1292.y;
                            v1402 = v1292.z;
                            v1403 = (saturate((v1330 * v1206)));
                        } else {
                            uint v1274 = descriptors.Load((v940 + 492u));
                            Texture3D<float4> v1279 = ResourceDescriptorHeap[(min((v1274 & 0xfffffffu), 999999u))];
                            float4 v1280 = v1279.SampleLevel(v104, float3(v1244, v1241, v1247), 0.0f);
                            v1399 = v1270;
                            v1400 = v1280.x;
                            v1401 = v1280.y;
                            v1402 = v1280.z;
                            v1403 = 0.0f;
                        }
                    } else {
                        v1399 = 0.0f;
                        v1400 = 0.0f;
                        v1401 = 0.0f;
                        v1402 = 0.0f;
                        v1403 = 0.0f;
                    }
                }
                v1406 = v1400;
                v1407 = v1399;
                v1408 = v1401;
                v1409 = v1402;
                v1410 = v1403;
            }
            bool v1411 = 0.0f < v1410;
            bool v1412 = v1411 | v1218;
            float v1468, v1469, v1470, v1471;
            if (v1412) {
                uint v1415 = v1192 << 2u;
                float v1417 = windData.Load<float>((292u + v1415));
                float3 v1420 = windData.Load<float3>((584u + v1415));
                float3 v1425 = windData.Load<float3>((620u + v1415));
                float v1430 = windData.Load<float>((636u + v1415));
                float v1439 = v1430 * (v1425.z * (v1215 - v1420.z));
                float v1440 = v1430 * (v1425.y * (v1216 - v1420.y));
                uint v1442 = descriptors.Load((v940 + 664u));
                Texture3D<float4> v1447 = ResourceDescriptorHeap[(min((v1442 & 0xfffffffu), 999999u))];
                float4 v1448 = v1447.SampleLevel(v104, float3((v1430 * (v1425.x * (v1217 - v1420.x))), v1440, v1439), 0.0f);
                float v1452 = v1417 * v1448.z;
                float v1453 = v1417 * v1448.y;
                float v1454 = v1417 * v1448.x;
                float v1464, v1465, v1466;
                if (v1218) {
                    v1464 = v1454;
                    v1465 = v1452;
                    v1466 = v1453;
                } else {
                    float v1456 = v1452 - v1409;
                    float v1457 = v1453 - v1408;
                    float v1458 = v1454 - v1406;
                    float v1459 = mad(v1456, v1410, v1409);
                    float v1460 = mad(v1457, v1410, v1408);
                    float v1461 = mad(v1458, v1410, v1406);
                    v1464 = v1461;
                    v1465 = v1459;
                    v1466 = v1460;
                }
                v1468 = v1464;
                v1469 = 1.0f;
                v1470 = v1466;
                v1471 = v1465;
            } else {
                v1468 = v1406;
                v1469 = v1407;
                v1470 = v1408;
                v1471 = v1409;
            }
            bool v1472 = 1.0f > v1469;
            bool v1473 = select(v1202, false, v996);
            bool v1474 = select(v1472, v1473, true);
            float v1578, v1579, v1580, v1581;
            if (v1474) {
                v1578 = v1468;
                v1579 = v1469;
                v1580 = v1470;
                v1581 = v1471;
            } else {
                uint v1476 = v1192 << 2u;
                float3 v1478 = windData.Load<float3>((392u + v1476));
                float v1483 = windData.Load<float>((444u + v1476));
                float3 v1486 = windData.Load<float3>((428u + v1476));
                float v1493 = v1483 * (v1217 - v1478.x);
                float v1494 = v1483 * (v1216 - v1478.y);
                float v1495 = v1483 * (v1215 - v1478.z);
                float v1496 = v1486.x * v1493;
                float v1497 = mad(v1493, v1486.x, -0.5f);
                float v1499 = mad(v1494, v1486.y, -0.5f);
                float v1501 = mad(v1495, v1486.z, -0.5f);
                float v1503 = v1486.y * v1494;
                float v1504 = v1486.z * v1495;
                uint v1511 = 2147483647u & asuint(v1497);
                uint v1512 = 2147483647u & asuint(v1499);
                uint v1513 = 2147483647u & asuint(v1501);
                bool v1515 = (abs(v1501) <= 0.5f) & ((abs(v1499) <= 0.5f) & (abs(v1497) <= 0.5f));
                if (v1515) {
                    uint v1525 = descriptors.Load((v940 + 620u));
                    Texture3D<float4> v1530 = ResourceDescriptorHeap[(min((v1525 & 0xfffffffu), 999999u))];
                    float4 v1531 = v1530.SampleLevel(v104, float3(v1496, v1503, v1504), 0.0f);
                    float4 v1536 = windData.Load<float4>((160u + v1476));
                    float2 v1542 = windData.Load<float2>((176u + v1476));
                    float v1546 = windData.Load<float>((288u + v1476));
                    float v1551 = mad((v1542.y - v1542.x), (saturate((v1536.w * v1215))), v1542.x);
                    float v1553 = -v1551;
                    float v1554 = mad(v1553, v1536.z, v1471);
                    float v1556 = mad(v1553, v1536.y, v1470);
                    float v1558 = mad(v1553, v1536.x, v1468);
                    float v1559 = mad(v1553, v1536.z, v1531.z);
                    float v1560 = mad(v1553, v1536.y, v1531.y);
                    float v1561 = mad(v1553, v1536.x, v1531.x);
                    float v1571 = mad((mad((-v1559), v1546, v1554)), v1469, (mad(v1546, v1559, (v1536.z * v1551))));
                    float v1572 = mad((mad((-v1561), v1546, v1558)), v1469, (mad(v1546, v1561, (v1536.x * v1551))));
                    float v1573 = mad((mad((-v1560), v1546, v1556)), v1469, (mad(v1546, v1560, (v1536.y * v1551))));
                    float v1574 = -10.0f * (-0.5f + (max((max(asfloat(v1511), asfloat(v1512))), asfloat(v1513))));
                    v1578 = v1572;
                    v1579 = saturate(v1574);
                    v1580 = v1573;
                    v1581 = v1571;
                } else {
                    v1578 = v1468;
                    v1579 = v1469;
                    v1580 = v1470;
                    v1581 = v1471;
                }
            }
            bool v1582 = 0.0f == v1410;
            bool v1583 = select(v1582, v1473, true);
            float v2246, v2247, v2248;
            if (v1583) {
                v2246 = v1578;
                v2247 = v1580;
                v2248 = v1581;
            } else {
                bool v1585 = 1.0f > v1579;
                bool v1586 = select(v1585, false, v1209);
                float v1866, v1867, v1868;
                if (v1586) {
                    v1866 = v1578;
                    v1867 = v1580;
                    v1868 = v1581;
                } else {
                    uint v1588 = v1192 << 2u;
                    float4 v1590 = windData.Load<float4>((184u + v1588));
                    float3 v1595 = windData.Load<float3>((200u + v1588));
                    float v1603 = v1590.z * (v1217 - v1590.x);
                    float v1604 = v1595.z * (v1216 - v1595.y);
                    float v1606 = v1590.z * (v1216 - v1590.y);
                    uint v1608 = descriptors.Load((v940 + 732u));
                    Texture2D<float4> v1613 = ResourceDescriptorHeap[(min((v1608 & 0xfffffffu), 999999u))];
                    float4 v1614 = v1613.SampleLevel(v106, float2((v1595.z * (v1217 - v1595.x)), v1604), 0.0f);
                    float3 v1619 = windData.Load<float3>((212u + v1588));
                    uint v1624 = windData.Load((284u + v1588));
                    bool v1626 = v1624 == 0u;
                    float v1627 = v1619.z * v1614.z;
                    float v1628 = v1619.y * v1614.y;
                    float v1629 = v1619.x * v1614.x;
                    float v1853, v1854, v1855, v1856, v1857, v1858;
                    if (v1626) {
                        v1853 = 0.0f;
                        v1854 = 0.0f;
                        v1855 = 0.0f;
                        v1856 = 0.0f;
                        v1857 = 0.0f;
                        v1858 = 0.0f;
                    } else {
                        uint v1635 = descriptors.Load((v940 + 612u));
                        Texture2D<float4> v1640 = ResourceDescriptorHeap[(min((v1635 & 0xfffffffu), 999999u))];
                        float4 v1641 = v1640.SampleLevel(v106, float2(v1603, v1606), 0.0f);
                        float v1649 = v1590.w * mad(v1641.y, 2.0f, -1.0f);
                        float v1650 = v1590.w * mad(v1641.x, 2.0f, -1.0f);
                        float v1651 = mad(v1641.z, v1641.z, (mad(v1641.x, v1641.x, (v1641.y * v1641.y))));
                        bool v1652 = asfloat(0x3a83126fu) < v1651;
                        float v1653 = rsqrt(v1651);
                        uint v1656 = 0u;
                        float v1657 = 0.0f;
                        float v1658 = 0.0f;
                        float v1659 = 0.0f;
                        float v1660 = 0.0f;
                        float v1661 = 0.0f;
                        float v1662 = 0.0f;
                        float v1826, v1839, v1843, v1844, v1845, v1846;
                        [loop] while (true) {
                            // Each gust walk begins at zero and visits at most 256 records.
                            // The last dword including the view shift is below 16 KiB.
                            uint v1663 = v1656 * 60u;
                            uint v1665 = (viewBits >> 26u) & 12u;
                            uint v1668 = v1663 + v1665;
                            float4 v1740 = gusts.Load<float4>(v1668);
                            float4 v1746 = gusts.Load<float4>((v1668 + 32u));
                            float4 v1752 = gusts.Load<float4>((v1668 + 16u));
                            float2 v1758 = gusts.Load<float2>((v1668 + 52u));
                            float v1776 = v1216 - v1740.y;
                            float v1777 = v1217 - v1740.x;
                            float v1778 = v1215 - v1740.z;
                            float v1779 = v1776 + v1649;
                            float v1780 = v1777 + v1650;
                            float v1781 = v1752.x * v1779;
                            float v1782 = v1746.z * v1779;
                            float v1783 = mad(v1740.w, v1780, v1781);
                            float v1784 = mad(v1746.y, v1780, v1782);
                            float v1785 = -v1752.y;
                            float v1788 = mad(v1746.w, v1778, v1784);
                            float v1789 = v1758.x * (mad(v1785, v1778, (-v1783)));
                            float v1790 = v1758.x * v1788;
                            uint v1792 = descriptors.Load((v940 + 724u));
                            Texture2D<float4> v1797 = ResourceDescriptorHeap[(min((v1792 & 0xfffffffu), 999999u))];
                            float4 v1798 = v1797.SampleLevel(v106, float2(v1790, v1789), 0.0f);
                            bool v1803 = v1202 | (!v996);
                            bool v1806 = v1652 & (select(v1585, v1803, (select(v1209, false, v1803))));
                            float v1819 = abs(v1752.z);
                            float v1820 = abs(v1662);
                            float v1822 = v1758.y * v1629;
                            float v1823 = v1758.y * v1628;
                            float v1824 = v1758.y * v1627;
                            uint v1825 = v1656 + 1u;
                            v1826 = select((v1819 > v1820), v1752.z, v1662);
                            float v1829 = v1824 * v1798.z;
                            float v1830 = abs(v1752.w);
                            float v1831 = abs(v1659);
                            float v1834 = (v1822 * v1798.x) * (select(v1806, (select((v1641.x == 0.0f), 0.0f, (v1653 * v1641.x))), 0.0f));
                            float v1835 = (v1823 * v1798.y) * (select(v1806, (select((v1641.y == 0.0f), 0.0f, (v1653 * v1641.y))), 0.0f));
                            float v1838 = select((v1829 == 0.0f), 0.0f, (v1829 * (select(v1806, (select((v1641.z == 0.0f), 0.0f, (v1653 * v1641.z))), 0.0f))));
                            v1839 = select((v1830 > v1831), v1752.w, v1659);
                            float v1840 = abs(v1746.x);
                            float v1841 = abs(v1658);
                            v1843 = max(v1661, v1834);
                            v1844 = max(v1660, v1835);
                            v1845 = max(v1657, v1838);
                            v1846 = select((v1840 > v1841), v1746.x, v1658);
                            bool v1849 = (v1825 >= v1624) | (v1825 >= 256u);
                            if (v1849) {
                                break;
                            } else {
                                v1656 = v1825;
                                v1657 = v1845;
                                v1658 = v1846;
                                v1659 = v1839;
                                v1660 = v1844;
                                v1661 = v1843;
                                v1662 = v1826;
                                continue;
                            }
                        }
                        v1853 = v1845;
                        v1854 = v1846;
                        v1855 = v1839;
                        v1856 = v1844;
                        v1857 = v1843;
                        v1858 = v1826;
                    }
                    float v1859 = v1856 + v1857;
                    float v1860 = v1859 + v1853;
                    float v1861 = mad(v1860, v1858, v1578);
                    float v1862 = mad(v1860, v1855, v1580);
                    float v1863 = mad(v1860, v1854, v1581);
                    v1866 = v1861;
                    v1867 = v1862;
                    v1868 = v1863;
                }
                if (v1585) {
                    uint v1872 = descriptors.Load((v940 + 588u));
                    Texture2D<float4> v1877 = ResourceDescriptorHeap[(min((v1872 & 0xfffffffu), 999999u))];
                    uint4 v1878 = dimensions(v1877);
                    uint v1881 = v1878.x - 1u;
                    uint v1885 = ((v1881 >> 2u) & 0x3fffu) | ((v1878.y - 1u) << 14u);
                    uint v1886 = v1192 << 2u;
                    float2 v1888 = windData.Load<float2>((176u + v1886));
                    float3 v1892 = windData.Load<float3>((236u + v1886));
                    float3 v1897 = windData.Load<float3>((256u + v1886));
                    float3 v1902 = windData.Load<float3>((268u + v1886));
                    uint v1913 = windData.Load(v1886);
                    float4 v1917 = windData.Load<float4>((160u + v1886));
                    float v1926 = v1902.y + v1902.y;
                    float v1929 = v1897.y * (v1217 - v1892.x);
                    float v1931 = mad((-(v1216 - v1892.y)), v1897.z, 1.0f);
                    float v1932 = v1926 * (v1902.x + v1902.x);
                    float v1933 = mad((float(int(((((v1881 & 3u) | (v1885 << 2u)) & 65535u) + 1u)))), v1929, -0.5f);
                    float4 v1934 = v1877.GatherRed(smp0, float2(v1929, v1931));
                    bool v1940 = v1913 == 0u;
                    float v1941 = frac(v1933);
                    float v1943 = select((v1941 >= 1.0f), asfloat(0x3f7fffffu), v1941);
                    float v1946 = frac((mad((float(int((((v1885 >> 14u) & 0xffffu) + 1u)))), v1931, -0.5f)));
                    float v1948 = select((v1946 >= 1.0f), asfloat(0x3f7fffffu), v1946);
                    float v1949 = mad((v1888.y - v1888.x), (saturate((v1917.w * v1215))), v1888.x);
                    float v1951 = v1934.x - v1934.w;
                    float v1952 = v1934.z - v1934.w;
                    float v1960 = mad(v1952, v1943, v1934.w);
                    float v1962 = v1917.x * v1949;
                    float v1966 = mad((mad(v1902.z, v1934.y, (mad((-v1902.z), v1952, (-(v1902.z * v1934.x)))))), v1948, (v1902.z * v1952));
                    float v1968 = (v1902.x * -2.0f) * (mad((v1902.z * ((v1934.y - v1934.z) - v1951)), v1943, (v1902.z * v1951)));
                    float v1969 = v1926 * v1966;
                    float v1973 = v1917.z * v1949;
                    float v1975 = mad(v1897.x, (mad(((mad((v1934.y - v1934.x), v1943, v1934.x)) - v1960), v1948, v1960)), v1892.z);
                    float v1977 = rsqrt((mad(v1932, v1932, (mad(v1969, v1969, (v1968 * v1968))))));
                    float v1978 = v1917.y * v1949;
                    float v1981 = select((v1969 == 0.0f), 0.0f, (v1969 * v1977));
                    float v1984 = select((v1968 == 0.0f), 0.0f, (v1968 * v1977));
                    float v1985 = -v1932;
                    float v1988 = select((v1985 == 0.0f), 0.0f, (v1977 * v1985));
                    float v2182, v2183, v2184;
                    if (v1940) {
                        v2182 = 0.0f;
                        v2183 = 0.0f;
                        v2184 = 0.0f;
                    } else {
                        float v1990 = v1215 - v1975;
                        float v1991 = v1975 - v1215;
                        uint v1994 = 0u;
                        float v1995 = 0.0f;
                        float v1996 = 0.0f;
                        float v1997 = 0.0f;
                        float v2173, v2174, v2175;
                        [loop] while (true) {
                            // Zero-based volume walks stay below 37 KiB, including the view shift.
                            uint v1998 = v1994 * 144u;
                            uint v2001 = (viewBits >> 28u) & 12u;
                            float4 v2005 = volumes.Load<float4>(v1998 + v2001 + 128u);
                            uint v2009 = asuint(v2005.z);
                            float3 v2014 = volumes.Load<float3>(v1998 + v2001);
                            float2 v2021 = volumes.Load<float2>(v1998 + v2001 + 24u);
                            float v2028 = mad((-(v1216 - v2014.y)), v2021.y, 1.0f);
                            float v2029 = v2005.y * (v1215 - v2014.z);
                            Texture2D<float4> v2034 = ResourceDescriptorHeap[textureSlot(asuint(v2005.w))];
                            float4 v2035 = v2034.SampleLevel(v104, float2((v2021.x * (v1217 - v2014.x)), v2028), v2029);
                            float3 v2043 = volumes.Load<float3>(v1998 + v2001 + 64u);
                            float3 v2050 = volumes.Load<float3>(v1998 + v2001 + 80u);
                            float3 v2057 = volumes.Load<float3>(v1998 + v2001 + 112u);
                            float3 v2063 = volumes.Load<float3>(v1998 + v2001 + 96u);
                            bool v2069 = v2009 != 1u;
                            float3 v2072 = asfloat(volumes.Load3(v1998 + v2001 + 52u));
                            float4 v2082 = asfloat(volumes.Load4(v1998 + v2001 + 36u));
                            float v2104 = mad((saturate(((v2035.y - v2043.y) * v2050.y))), v2057.y, v2063.y);
                            float v2105 = mad((saturate(((v2035.z - v2043.z) * v2050.z))), v2057.z, v2063.z);
                            float v2106 = mad((saturate(((v2035.x - v2043.x) * v2050.x))), v2057.x, v2063.x);
                            float v2145, v2146, v2147;
                            if (v2069) {
                                bool v2123 = v2009 != 2u;
                                if (v2123) {
                                    v2145 = v2104;
                                    v2146 = v2106;
                                    v2147 = v2105;
                                } else {
                                    float v2127 = mad(v2105, v2105, (mad(v2106, v2106, (v2104 * v2104))));
                                    float v2133 = select(((asfloat(0x38d1b717u) < v2127) & (v1202 | (!v996))), rsqrt(v2127), 0.0f);
                                    v2145 = (select((v2104 == 0.0f), 0.0f, (v2133 * v2104)));
                                    v2146 = (select((v2106 == 0.0f), 0.0f, (v2133 * v2106)));
                                    v2147 = (select((v2105 == 0.0f), 0.0f, (v2133 * v2105)));
                                }
                            } else {
                                float v2109 = mad(v2106, v2106, (v2104 * v2104));
                                float v2115 = select(((asfloat(0x38d1b717u) < v2109) & (v1202 | (!v996))), rsqrt(v2109), 0.0f);
                                v2145 = (select((v2104 == 0.0f), 0.0f, (v2115 * v2104)));
                                v2146 = (select((v2106 == 0.0f), 0.0f, (v2115 * v2106)));
                                v2147 = v2105;
                            }
                            float v2150 = v2082.z * v2147;
                            uint v2151 = v1994 + 1u;
                            float v2153 = saturate(((v1990 - v2072.y) * v2072.z));
                            float v2155 = saturate(((v2082.w + v1991) * v2072.x));
                            bool v2162 = v1202 | (!v996);
                            float v2168 = v2005.x * (select(((1.0f > v2153) & v2162), 1.0f, 0.0f));
                            float v2170 = select(((0.0f < v2153) & v2162), (v2082.y * v2153), (v2082.x * v2155));
                            float v2171 = v2170 * v2146;
                            float v2172 = v2170 * v2145;
                            v2173 = mad((v2150 * (1.0f - max(v2153, v2155))), v2168, v1995);
                            v2174 = mad(v2171, v2168, v1997);
                            v2175 = mad(v2172, v2168, v1996);
                            bool v2178 = (v2151 == v1913) | (v2151 >= 256u);
                            if (v2178) {
                                break;
                            } else {
                                v1994 = v2151;
                                v1995 = v2173;
                                v1996 = v2175;
                                v1997 = v2174;
                                continue;
                            }
                        }
                        v2182 = v2173;
                        v2183 = v2175;
                        v2184 = v2174;
                    }
                    float v2185 = v2183 + v1978;
                    float v2186 = v2184 + v1962;
                    float v2187 = v2182 + v1973;
                    float v2191 = -(mad(v1988, v2187, (mad(v1981, v2186, (v1984 * v2185)))));
                    float v2192 = mad(v1984, v2191, v2185);
                    float v2193 = mad(v1981, v2191, v2186);
                    float v2194 = mad(v1988, v2191, v2187);
                    float v2197 = mad(v2194, v2194, (mad(v2193, v2193, (v2192 * v2192))));
                    bool v2201 = (asfloat(0x3a83126fu) < v2197) & (v1202 | (!v996));
                    float v2203 = rsqrt(v2197);
                    float v2215 = sqrt((mad(v2187, v2187, (mad(v2185, v2185, (v2186 * v2186))))));
                    float v2223 = (select(v2201, ((select((v2194 == 0.0f), 0.0f, (v2203 * v2194))) * v2215), 0.0f)) - v2187;
                    float v2224 = (select(v2201, ((select((v2192 == 0.0f), 0.0f, (v2203 * v2192))) * v2215), 0.0f)) - v2185;
                    float v2225 = (select(v2201, ((select((v2193 == 0.0f), 0.0f, (v2203 * v2193))) * v2215), 0.0f)) - v2186;
                    float3 v2227 = windData.Load<float3>((224u + v1886));
                    float v2234 = v2227.z * (saturate(((v2227.x + (v1975 - v1215)) * v2227.y)));
                    float v2235 = mad(v2234, v2224, v2185);
                    float v2236 = mad(v2234, v2225, v2186);
                    float v2237 = mad(v2234, v2223, v2187);
                    float v2238 = v1867 - v2235;
                    float v2239 = v1866 - v2236;
                    float v2240 = v1868 - v2237;
                    float v2241 = mad(v2238, v1579, v2235);
                    float v2242 = mad(v2239, v1579, v2236);
                    float v2243 = mad(v2240, v1579, v2237);
                    v2246 = v2242;
                    v2247 = v2241;
                    v2248 = v2243;
                } else {
                    v2246 = v1866;
                    v2247 = v1867;
                    v2248 = v1868;
                }
            }
            uint v2249 = v916 & 16777215u;
            uint v2250 = v2249 * 12616645u + 1013904223u;
            float v2253 = rsqrt(v840);
            uint v2254 = v2250 & 16777215u;
            uint v2256 = 12616645u * v2254 + 1013904223u;
            uint v2260 = 12616645u * ((v2254 * 12616645u + 1289706101u) & 16777215u) + 1013904223u;
            bool v2261 = 0.0f < v840;
            float v2262 = mad(v742.z, v742.z, (mad(v742.x, v742.x, (v742.y * v742.y))));
            float v2263 = mad(v797.z, v797.z, (mad(v797.x, v797.x, (v797.y * v797.y))));
            uint v2265 = v2260 & 16777215u;
            uint v2266 = (v2256 & 16777215u) * v2265 + v2250;
            float v2269 = windData.Load<float>((280u + (v1192 << 2u)));
            uint v2271 = v858 * 80u;
            uint v2275 = descriptors.Load(tableOffset);
            uint v2283 = buf(v2275).base;
            uint v2284 = 0x7fffffc0u - v2283;
            ByteAddressBuffer v2288 = ResourceDescriptorHeap[buf(v2275).slot];
            float3 v2290 = v2288.Load<float3>(((min((v2271 + 56u), v2284)) + v2283));
            float3 v2297 = v2288.Load<float3>(((min((v2271 + 68u), v2284)) + v2283));
            uint v2303 = v2288.Load((min(v2271, v2284) + v2283));
            uint v2307 = (min((v2271 + 44u), v2284)) + v2283;
            uint v2311 = v2288.Load(((min((v2271 + 12u), v2284)) + v2283));
            uint v2316 = v2288.Load(((min((v2271 + 16u), v2284)) + v2283));
            uint v2321 = v2288.Load(((min((v2271 + 20u), v2284)) + v2283));
            uint v2326 = v2288.Load(((min((v2271 + 24u), v2284)) + v2283));
            uint v2330 = (min((v2271 + 28u), v2284)) + v2283;
            uint v2333 = (min((v2271 + 32u), v2284)) + v2283;
            uint v2334 = v2266 & 16777215u;
            uint v2335 = v2334 * v2265 + v2256;
            float v2337 = rsqrt(v2262);
            bool v2338 = 0.0f < v2262;
            bool v2339 = 0.0f < v2263;
            uint v2341 = v2334 * (v2335 & 16777215u) + v2260;
            uint v2342 = v2335 >> 12u;
            float v2344 = rsqrt(v2263);
            float v2345 = v2269 * v2246;
            uint v2346 = v2341 >> 12u;
            uint v2347 = v2342 ^ v2335;
            float v2348 = v2269 * v2247;
            float v2349 = v2269 * v2248;
            uint v2351 = v2346 ^ v2341;
            uint v2355 = v2351 & 16777215u;
            float v2359 = mad(v734.z, v2349, (mad(v734.y, v2348, (v2345 * v734.x))));
            uint v2360 = (v2347 * v2355 + ((v2266 >> 12u) ^ v2266)) & 16777215u;
            uint v2361 = v2360 * v2355 + v2347;
            float v2362 = mad(v797.z, v2349, (mad(v797.y, v2348, (v2345 * v797.x))));
            float v2363 = mad(v742.z, v2349, (mad(v742.y, v2348, (v2345 * v742.x))));
            uint v2367 = v2361 & 16777215u;
            float v2371 = select((v2362 == 0.0f), 0.0f, (v2344 * v2362));
            float v2372 = float(v2360);
            float v2374 = float(v2367);
            float v2375 = select(v2339, v2371, 0.0f);
            float v2376 = float((16777215u & (v2360 * v2367 + v2351)));
            float v2377 = v441 - v2290.y;
            float v2381 = v442 - v2290.x;
            bool v2383 = (v2303 & 255u) == 0u;
            float v2385 = select(v2261, (select((v2359 == 0.0f), 0.0f, (v2253 * v2359))), 0.0f);
            float v2386 = v440 - v2290.z;
            uint v2388 = asuint((asfloat(0x33800000u) * v2376));
            float v2390 = select(v2338, (select((v2363 == 0.0f), 0.0f, (v2337 * v2363))), 0.0f);
            float v2392 = saturate((mad(v2386, v2297.z, (mad(v2381, v2297.x, (v2377 * v2297.y))))));
            float v2393 = 1.0f - v1102;
            float v2412, v2413, v2414, v2416, v2417, v2418, v2421;
            uint v2415, v2419, v2420, v2422;
            if (v2383) {
                float v2398 = mad(v2375, v2375, (mad(v2390, v2390, (v2385 * v2385))));
                float v2399 = rsqrt(v2398);
                v2412 = 0.0f;
                v2413 = 0.0f;
                v2414 = 0.0f;
                v2415 = (asuint(sqrt(v2398)));
                v2416 = (select((v2375 == 0.0f), 0.0f, (v2375 * v2399)));
                v2417 = (select((v2390 == 0.0f), 0.0f, (v2390 * v2399)));
                v2418 = (select((v2385 == 0.0f), 0.0f, (v2385 * v2399)));
                v2419 = 0u;
                v2420 = 1065353216u;
                v2421 = 1.0f;
                v2422 = v2388;
            } else {
                v2412 = v1102;
                v2413 = v2376;
                v2414 = v2371;
                v2415 = v2361;
                v2416 = v2375;
                v2417 = v2390;
                v2418 = v2385;
                v2419 = v2342;
                v2420 = v2346;
                v2421 = 0.0f;
                v2422 = 0u;
            }
            float v2904, v2905, v2906, v2908, v2909, v2910, v2913, v2914;
            float v2915, v2916, v2917, v2918, v2919;
            uint v2907, v2911, v2912, v2920;
            if (v2383) {
                v2904 = v2412;
                v2905 = v2413;
                v2906 = v2414;
                v2907 = v2415;
                v2908 = v2416;
                v2909 = v2417;
                v2910 = v2418;
                v2911 = v2419;
                v2912 = v2420;
                v2913 = 0.0f;
                v2914 = v2421;
                v2915 = v2421;
                v2916 = 0.0f;
                v2917 = 0.0f;
                v2918 = 0.0f;
                v2919 = 0.0f;
                v2920 = v2422;
            } else {
                float v2424 = v2418 * v2418;
                float v2425 = f16tof32(v2311);
                float v2426 = mad(v2417, v2417, v2424);
                float v2427 = mad(v2416, v2416, v2426);
                float v2428 = rsqrt(v2427);
                uint v2432 = descriptors.Load(tableOffset);
                uint v2440 = buf(v2432).base;
                ByteAddressBuffer v2445 = ResourceDescriptorHeap[buf(v2432).slot];
                uint2 v2447 = v2445.Load2(((min((v2271 + 4u), (0x7fffffc0u - v2440))) + v2440));
                float v2450 = sqrt(v2427);
                uint v2451 = asuint(v2450);
                float v2452 = v2416 * v2428;
                bool v2453 = v2416 == 0.0f;
                float v2454 = select(v2453, 0.0f, v2452);
                float v2455 = v2417 * v2428;
                bool v2456 = v2417 == 0.0f;
                float v2457 = select(v2456, 0.0f, v2455);
                float v2458 = v2418 * v2428;
                bool v2459 = v2418 == 0.0f;
                float v2460 = select(v2459, 0.0f, v2458);
                bool v2461 = asfloat(0x38d1b717u) < v2450;
                uint v2463 = 0u;
                uint v2464 = 0u;
                float v2465 = 0.0f;
                float v2466 = 0.0f;
                float v2467 = 0.0f;
                uint v2468 = v2447.x;
                float v2469 = 0.0f;
                float v2470 = 1.0f;
                float v2471 = 0.0f;
                float v2472 = 1.0f;
                float v2473 = 1.0f;
                float v2474 = 0.0f;
                float v2475 = 0.0f;
                float v2476 = 0.0f;
                float v2477 = 0.0f;
                uint v2478 = v2388;
                uint v2683, v2835, v2842;
                float v2831, v2870, v2879, v2882, v2885, v2888, v2891, v2893;
                float v2894, v2895;
                [loop] while (true) {
                    uint v2479 = 255u & v2468;
                    uint v2480 = v2464 + 1u;
                    uint v2481 = v2479 * 80u;
                    uint v2484 = descriptors.Load(tableOffset);
                    uint v2492 = buf(v2484).base;
                    ByteAddressBuffer v2496 = ResourceDescriptorHeap[buf(v2484).slot];
                    uint4 v2497 = v2496.Load4((v2481 + v2492));
                    float4 v2502 = v2496.Load<float4>(((v2481 + 16u) + v2492));
                    uint v2504 = asuint(v2502.x);
                    uint v2506 = asuint(v2502.y);
                    uint v2508 = asuint(v2502.z);
                    float3 v2512 = v2496.Load<float3>(((v2481 + 32u) + v2492));
                    float3 v2518 = v2496.Load<float3>(((v2481 + 44u) + v2492));
                    bool v2523 = int(v2480) < int((v2303 & 255u));
                    uint v2551;
                    float v2552;
                    if (v2523) {
                        uint v2526 = v2468 >> 8u;
                        uint v2528 = select((v2480 == 4u), v2447.y, v2526);
                        uint v2534 = descriptors.Load(tableOffset);
                        uint v2543 = (((255u & v2528) * 80u) + 12u) + (buf(v2534).base);
                        ByteAddressBuffer v2546 = ResourceDescriptorHeap[buf(v2534).slot];
                        uint v2547 = v2546.Load(v2543);
                        v2551 = v2528;
                        v2552 = f16tof32(v2547);
                    } else {
                        v2551 = v2468;
                        v2552 = v2425;
                    }
                    uint v2553 = v2478 + v2479;
                    bool v2554 = v2464 == 0u;
                    float v2557 = f16tof32(v2504);
                    float v2559 = v2450 - v2557;
                    uint v2561 = 12616645u * (v2553 & 16777215u) + 1013904223u;
                    uint v2564 = 12616645u * (v2561 & 16777215u) + 1013904223u;
                    uint v2571 = 12616645u * (v2564 & 16777215u) + v2561;
                    float v2574 = select((v2559 == 0.0f), 0.0f, (v2559 * (1.0f / ((f16tof32((v2504 >> 16u))) - v2557))));
                    uint v2579 = 12616645u * (v2571 & 16777215u) + v2564;
                    uint v2582 = (tables.x >> 5u) << 2u;
                    uint v2584 = descriptors.Load((v2582 + 220u));
                    ByteAddressBuffer v2592 = ResourceDescriptorHeap[buf(v2584).slot];
                    float v2597 = v2592.Load<float>((1544u + (buf(v2584).base)));
                    float v2600 = v2512.x * v2477;
                    float v2603 = v2512.x * v2470;
                    uint v2604 = 28u & (v2497.x >> 6u);
                    float v2605 = v2512.x * v2469;
                    uint v2606 = (v2579 >> 12u) ^ v2579;
                    float v2607 = mad(v2512.y, v2473, v2600);
                    float v2608 = v2518.x * v2470;
                    float v2609 = v2518.x * v2477;
                    uint v2611 = 12616645u * (v2606 & 16777215u) + ((v2571 >> 12u) ^ v2571);
                    uint v2615 = maps.x;
                    Texture1D<float4> v2620 = ResourceDescriptorHeap[(min((v2615 & 0xfffffffu), 999999u))];
                    float4 v2621 = v2620.SampleLevel(v97, saturate(v2574), 0.0f);
                    float v2623 = v2518.x * v2469;
                    float v2624 = mad(v2512.y, v2474, v2603);
                    uint v2627 = 12616645u * (v2611 & 16777215u) + v2606;
                    float v2628 = v2597 * asfloat(0x3e22f983u);
                    float v2629 = mad(v2518.y, v2474, v2608);
                    float v2630 = mad(v2512.y, v2476, v2605);
                    float v2634 = (f16tof32(v2506) * asfloat(0x3c23d70au)) * v2628;
                    float v2635 = ((f16tof32((v2506 >> 16u))) * asfloat(0x3c23d70au)) * v2628;
                    uint v2636 = ((v2611 >> 12u) ^ v2611) & 16777215u;
                    uint v2637 = 12616645u * v2636 + 1013904223u;
                    float v2639 = mad(v2518.y, v2473, v2609);
                    float v2640 = mad(v2518.y, v2476, v2623);
                    uint v2642 = 12616645u * (v2637 & 16777215u) + 1013904223u;
                    float v2647 = (f16tof32((v2497.w >> 16u))) * v1151;
                    float v2648 = mad(v2512.z, v2475, v2607);
                    uint v2650 = 12616645u * (v2642 & 16777215u) + v2637;
                    float v2654 = v2552 * v2552;
                    uint v2656 = 12616645u * (v2650 & 16777215u) + v2642;
                    float v2657 = asfloat(0x33800000u) * (float(v2636) + v2372);
                    float v2659 = asfloat(0x33800000u) * ((float(((16777215u & v2627) ^ (v2627 >> 12u)))) + v2374);
                    float v2662 = f16tof32(v2508);
                    float v2665 = mad(v2512.z, v2471, v2624);
                    float v2667 = mad(v2518.z, v2472, v2640);
                    float v2668 = mad(v2518.z, v2475, v2639);
                    uint v2669 = (v2656 >> 12u) ^ v2656;
                    float v2670 = mad(v2512.z, v2472, v2630);
                    float v2671 = mad(v2518.z, v2471, v2629);
                    uint v2675 = 12616645u * (v2669 & 16777215u) + ((v2650 >> 12u) ^ v2650);
                    uint v2679 = 12616645u * (v2675 & 16777215u) + v2669;
                    v2683 = (v2675 >> 12u) ^ v2675;
                    float v2688 = mad(asfloat(0x34000000u), (float(((16777215u & v2679) ^ (v2679 >> 12u)))), -1.0f);
                    float v2689 = mad(asfloat(0x34000000u), (float((16777215u & v2683))), -1.0f);
                    float v2692 = rsqrt((mad(v2689, v2689, (v2688 * v2688))));
                    float v2695 = select((v2689 == 0.0f), 0.0f, (v2689 * v2692));
                    float v2698 = select((v2688 == 0.0f), 0.0f, (v2688 * v2692));
                    uint v2704 = descriptors.Load((v2582 + 480u));
                    Texture2D<float4> v2709 = ResourceDescriptorHeap[(min((v2704 & 0xfffffffu), 999999u))];
                    float4 v2710 = v2709.SampleLevel(v114, float2(mad(v2634, v2695, v2657), mad(v2634, v2698, v2659)), 0.0f);
                    float4 v2713 = v2709.SampleLevel(v114, float2(mad(v2635, v2695, v2657), mad(v2635, v2698, v2659)), 0.0f);
                    float v2731 = select(v2461, v2457, 0.0f);
                    float v2734 = select(v2461, v2460, 0.0f);
                    float v2737 = select(v2461, v2454, 0.0f);
                    float v2740 = v2647 * v2621.x;
                    float v2741 = mad(v2740, ((f16tof32((v2508 >> 16u))) - v2662), v2662);
                    float v2742 = v2740 * v2502.w;
                    float v2750 = asfloat((coefficients[((v2604 + 64u) >> 2u)]));
                    float v2755 = (mad(v2654, (asfloat((coefficients[((v2604 + 96u) >> 2u)]))), v2750)) * v2552;
                    float v2756 = (mad(((v2713.x - v2710.x) * 2.0f), v2740, mad(v2710.x, 2.0f, -1.0f))) * v2741;
                    float v2757 = (mad(((v2713.y - v2710.y) * 2.0f), v2740, mad(v2710.y, 2.0f, -1.0f))) * v2741;
                    float v2759 = v2654 * (asfloat((coefficients[(v2604 >> 2u)])));
                    float v2760 = v2755 * (1.0f / (max(asfloat(0x38d1b717u), (f16tof32((v2497.x >> 16u))))));
                    float v2762 = select((v2755 == 0.0f), 0.0f, v2760);
                    float v2763 = mad((mad(v2670, v2737, (mad(v2665, v2734, (v2648 * v2731))))), v2742, v2756);
                    float v2764 = mad((mad(v2667, v2737, (mad(v2671, v2734, (v2668 * v2731))))), v2742, v2757);
                    float v2766 = mad((asfloat((coefficients[((v2604 + 32u) >> 2u)]))), (v2654 * v2654), v2759);
                    float v2768 = mad(v2671, v2670, (-(v2667 * v2665)));
                    float v2770 = mad(v2667, v2648, (-(v2668 * v2670)));
                    float v2771 = v2762 * v2763;
                    float v2772 = v2762 * v2764;
                    float v2773 = v2766 * v2763;
                    float v2775 = mad(v2668, v2665, (-(v2671 * v2648)));
                    float v2776 = v2766 * v2764;
                    float v2777 = -v2771;
                    float v2778 = mad(v2768, v2777, v2648);
                    float v2779 = mad(v2771, v2771, 1.0f);
                    float v2781 = mad(v2772, v2772, 1.0f);
                    float v2783 = mad(v2770, v2777, v2665);
                    float v2787 = rsqrt(v2779);
                    float v2789 = mad(v2775, v2777, v2670);
                    float v2791 = -v2772;
                    float v2792 = mad(v2768, v2791, v2668);
                    float v2795 = mad(v2770, v2791, v2671);
                    float v2796 = mad(v2775, v2791, v2667);
                    float v2799 = mad(v2772, v2671, mad(v2771, v2665, v2770));
                    float v2802 = mad(v2772, v2667, mad(v2771, v2670, v2775));
                    float v2803 = rsqrt(v2781);
                    float v2807 = mad(v2772, v2668, mad(v2771, v2648, v2768));
                    float v2817 = rsqrt((mad(v2789, v2789, (mad(v2783, v2783, (v2778 * v2778))))));
                    float v2818 = (select((v2773 == 0.0f), 0.0f, (v2773 * (1.0f / v2771)))) * (-1.0f + sqrt(v2779));
                    float v2827 = (select((v2776 == 0.0f), 0.0f, (v2776 * (1.0f / v2772)))) * (-1.0f + sqrt(v2781));
                    v2831 = select((v2778 == 0.0f), 0.0f, (v2817 * v2778));
                    float v2834 = select((v2789 == 0.0f), 0.0f, (v2817 * v2789));
                    v2835 = asuint(v2834);
                    float v2836 = select((asfloat(0x3a83126fu) < abs(v2771)), v2818, 0.0f);
                    float v2838 = mad(v2836, v2768, (-(v2773 * v2648)));
                    float v2841 = select((v2783 == 0.0f), 0.0f, (v2817 * v2783));
                    v2842 = asuint(v2841);
                    float v2844 = mad(v2836, v2770, (-(v2773 * v2665)));
                    float v2846 = mad(v2836, v2775, (-(v2773 * v2670)));
                    float v2847 = rsqrt((mad(v2796, v2796, (mad(v2795, v2795, (v2792 * v2792))))));
                    float v2848 = select((asfloat(0x3a83126fu) < abs(v2772)), v2827, 0.0f);
                    float v2858 = rsqrt((mad(v2802, v2802, (mad(v2799, v2799, (v2807 * v2807))))));
                    float v2866 = -(select((v2844 == 0.0f), 0.0f, (v2844 * v2787)));
                    v2870 = select((v2795 == 0.0f), 0.0f, (v2847 * v2795));
                    float v2872 = -(select((v2838 == 0.0f), 0.0f, (v2838 * v2787)));
                    float v2875 = -(select((v2846 == 0.0f), 0.0f, (v2846 * v2787)));
                    v2879 = select((v2792 == 0.0f), 0.0f, (v2847 * v2792));
                    v2882 = select((v2796 == 0.0f), 0.0f, (v2847 * v2796));
                    v2885 = select((v2799 == 0.0f), 0.0f, (v2858 * v2799));
                    v2888 = select((v2807 == 0.0f), 0.0f, (v2858 * v2807));
                    v2891 = select((v2802 == 0.0f), 0.0f, (v2858 * v2802));
                    float v2892 = select(v2554, v2393, 1.0f);
                    v2893 = mad((mad((-(mad(v2848, v2770, (-(v2776 * v2671))))), v2803, v2866)), v2892, v2467);
                    v2894 = mad((mad((-(mad(v2848, v2768, (-(v2776 * v2668))))), v2803, v2872)), v2892, v2466);
                    v2895 = mad((mad((-(mad(v2848, v2775, (-(v2776 * v2667))))), v2803, v2875)), v2892, v2465);
                    bool v2897 = v2480 == (v2303 & 255u);
                    if (v2897) {
                        break;
                    } else {
                        uint v2899 = v2463 + 1u;
                        bool v2900 = v2899 < 256u;
                        if (v2900) {
                            v2463 = v2899;
                            v2464 = v2480;
                            v2465 = v2895;
                            v2466 = v2894;
                            v2467 = v2893;
                            v2468 = v2551;
                            v2469 = v2834;
                            v2470 = v2841;
                            v2471 = v2885;
                            v2472 = v2891;
                            v2473 = v2879;
                            v2474 = v2870;
                            v2475 = v2888;
                            v2476 = v2882;
                            v2477 = v2831;
                            v2478 = v2683;
                            continue;
                        } else {
                            return;
                        }
                    }
                }
                v2904 = v2895;
                v2905 = v2894;
                v2906 = v2893;
                v2907 = v2451;
                v2908 = v2454;
                v2909 = v2457;
                v2910 = v2460;
                v2911 = v2835;
                v2912 = v2842;
                v2913 = v2885;
                v2914 = v2891;
                v2915 = v2879;
                v2916 = v2870;
                v2917 = v2888;
                v2918 = v2882;
                v2919 = v2831;
                v2920 = v2683;
            }
            float3 v2921 = v2288.Load<float3>(v2307);
            float v2925 = v2288.Load<float>(v2330);
            float3 v2927 = v2288.Load<float3>(v2333);
            uint v2931 = v2920 + v858;
            float v2932 = asfloat(v2907);
            float v2933 = f16tof32(v2316);
            float v2934 = v2932 - v2933;
            uint v2936 = 12616645u * (v2931 & 16777215u) + 1013904223u;
            uint v2938 = 12616645u * (v2936 & 16777215u) + 1013904223u;
            uint v2940 = 12616645u * (v2938 & 16777215u) + v2936;
            uint v2942 = 12616645u * (v2940 & 16777215u) + v2938;
            uint v2946 = (v2942 >> 12u) ^ v2942;
            uint v2948 = 12616645u * (v2946 & 16777215u) + ((v2940 >> 12u) ^ v2940);
            uint v2951 = 12616645u * (v2948 & 16777215u) + v2946;
            float v2954 = f16tof32((v2303 >> 16u));
            uint v2955 = asuint(v2954);
            uint v2956 = ((v2948 >> 12u) ^ v2948) & 16777215u;
            uint v2957 = 12616645u * v2956 + 1013904223u;
            uint v2959 = 12616645u * (v2957 & 16777215u) + 1013904223u;
            uint v2961 = (tables.x >> 5u) << 2u;
            uint v2963 = descriptors.Load((v2961 + 220u));
            ByteAddressBuffer v2971 = ResourceDescriptorHeap[buf(v2963).slot];
            float v2976 = v2971.Load<float>((1544u + (buf(v2963).base)));
            uint v2979 = 12616645u * (v2959 & 16777215u) + v2957;
            uint v2981 = 12616645u * (v2979 & 16777215u) + v2959;
            uint v2985 = (v2981 >> 12u) ^ v2981;
            uint v2987 = 12616645u * (v2985 & 16777215u) + ((v2979 >> 12u) ^ v2979);
            uint v2988 = v2987 & 16777215u;
            uint v2989 = 12616645u * v2988 + v2985;
            float v2999 = mad(asfloat(0x34000000u), (float((v2988 ^ (v2987 >> 12u)))), -1.0f);
            float v3001 = mad(asfloat(0x34000000u), (float(((16777215u & v2989) ^ (v2989 >> 12u)))), -1.0f);
            float v3013 = rsqrt((mad(v2999, v2999, (v3001 * v3001))));
            float v3016 = v2976 * asfloat(0x3e22f983u);
            float v3019 = select((v3001 == 0.0f), 0.0f, (v3001 * v3013));
            float v3022 = select((v2999 == 0.0f), 0.0f, (v2999 * v3013));
            float v3025 = select((v2934 == 0.0f), 0.0f, (v2934 * (1.0f / ((f16tof32((v2316 >> 16u))) - v2933))));
            uint v3028 = tableOffset;
            uint v3030 = maps.x;
            Texture1D<float4> v3035 = ResourceDescriptorHeap[(min((v3030 & 0xfffffffu), 999999u))];
            float4 v3036 = v3035.SampleLevel(v97, saturate(v3025), 0.0f);
            float v3042 = (f16tof32((v2311 >> 16u))) * v1151;
            float v3043 = (f16tof32(v2321) * asfloat(0x3c23d70au)) * v3016;
            float v3044 = ((f16tof32((v2321 >> 16u))) * asfloat(0x3c23d70au)) * v3016;
            float v3045 = asfloat(0x33800000u) * ((float(((16777215u & v2951) ^ (v2951 >> 12u)))) + v2374);
            float v3046 = asfloat(0x33800000u) * (float(v2956) + v2372);
            float v3047 = v3042 * v3036.x;
            uint v3053 = descriptors.Load((v2961 + 480u));
            Texture2D<float4> v3058 = ResourceDescriptorHeap[(min((v3053 & 0xfffffffu), 999999u))];
            float4 v3059 = v3058.SampleLevel(v114, float2(mad(v3043, v3022, v3046), mad(v3043, v3019, v3045)), 0.0f);
            float4 v3064 = v3058.SampleLevel(v114, float2(mad(v3044, v3022, v3046), mad(v3044, v3019, v3045)), 0.0f);
            float v3071 = asfloat(v2911);
            bool v3074 = asfloat(0x38d1b717u) < v2932;
            float v3076 = asfloat(v2912);
            float v3079 = v2919 * v2927.x;
            float v3080 = mad(v2927.y, v2918, (v3071 * v2927.x));
            float v3081 = mad(v2921.y, v2918, (v3071 * v2921.x));
            float v3082 = mad(v2927.y, v2916, (v3076 * v2927.x));
            float v3084 = mad(v2927.y, v2915, v3079);
            float v3085 = mad(v2927.z, v2914, v3080);
            float v3086 = mad(v2921.z, v2914, v3081);
            float v3087 = mad(v2927.z, v2913, v3082);
            uint v3088 = 28u & (v2303 >> 6u);
            float v3089 = mad(v2927.z, v2917, v3084);
            float v3091 = v2919 * v2921.x;
            float v3092 = v3047 * v2925;
            float v3093 = mad(v2921.y, v2916, (v3076 * v2921.x));
            float v3094 = mad(v2921.y, v2915, v3091);
            float v3095 = select(v3074, v2909, 0.0f);
            float v3096 = mad(v2921.z, v2913, v3093);
            float v3097 = mad(v2921.z, v2917, v3094);
            float v3098 = select(v3074, v2908, 0.0f);
            float v3101 = mad(v3086, v3089, (-(v3097 * v3085)));
            float v3104 = mad(v3096, v3085, (-(v3086 * v3087)));
            float v3107 = mad(v3097, v3087, (-(v3096 * v3089)));
            float v3110 = f16tof32(v2326);
            float v3112 = mad(v3047, ((f16tof32((v2326 >> 16u))) - v3110), v3110);
            float v3113 = select(v3074, v2910, 0.0f);
            float v3114 = (mad(((v3064.x - v3059.x) * 2.0f), v3047, mad(v3059.x, 2.0f, -1.0f))) * v3112;
            float v3115 = (mad(((v3064.y - v3059.y) * 2.0f), v3047, mad(v3059.y, 2.0f, -1.0f))) * v3112;
            float v3122 = mad((mad(v3085, v3098, (mad(v3087, v3113, (v3089 * v3095))))), v3092, v3114);
            float v3123 = mad((mad(v3086, v3098, (mad(v3096, v3113, (v3097 * v3095))))), v3092, v3115);
            float v3139 = v2392 * v2392;
            float v3142 = v3139 * (asfloat((coefficients[(v3088 >> 2u)])));
            float v3144 = mad((asfloat((coefficients[((v3088 + 32u) >> 2u)]))), (v3139 * v3139), v3142);
            float v3146 = asfloat((coefficients[((v3088 + 64u) >> 2u)]));
            float v3149 = v3144 * v3122;
            float v3150 = v3144 * v3123;
            float v3151 = (mad(v3139, (asfloat((coefficients[((v3088 + 96u) >> 2u)]))), v3146)) * v2392;
            float v3155 = select((v3151 == 0.0f), 0.0f, (v3151 * (1.0f / (max(asfloat(0x38d1b717u), v2954)))));
            float v3156 = v3155 * v3122;
            float v3157 = v3155 * v3123;
            float v3158 = mad(v3156, v3156, 1.0f);
            float v3159 = mad(v3157, v3157, 1.0f);
            float v3166 = rsqrt(v3158);
            float v3174 = rsqrt(v3159);
            float v3177 = (select((v3149 == 0.0f), 0.0f, (v3149 * (1.0f / v3156)))) * (-1.0f + sqrt(v3158));
            float v3181 = (select((v3150 == 0.0f), 0.0f, (v3150 * (1.0f / v3157)))) * (-1.0f + sqrt(v3159));
            float v3182 = select((asfloat(0x3a83126fu) < abs(v3156)), v3177, 0.0f);
            float v3184 = mad(v3182, v3101, (-(v3149 * v3087)));
            float v3187 = select((asfloat(0x3a83126fu) < abs(v3157)), v3181, 0.0f);
            float v3191 = mad(v3182, v3104, (-(v3149 * v3089)));
            float v3193 = mad(v3182, v3107, (-(v3149 * v3085)));
            float v3210 = -(select((v3191 == 0.0f), 0.0f, (v3191 * v3166)));
            float v3213 = -(select((v3184 == 0.0f), 0.0f, (v3184 * v3166)));
            float v3216 = -(select((v3193 == 0.0f), 0.0f, (v3193 * v3166)));
            float v3218 = select(v2383, v2393, 1.0f);
            float v3219 = mad((mad((-(mad(v3187, v3104, (-(v3150 * v3097))))), v3174, v3210)), v3218, v2905);
            float v3220 = mad((mad((-(mad(v3187, v3101, (-(v3150 * v3096))))), v3174, v3213)), v3218, v2906);
            float v3221 = mad((mad((-(mad(v3187, v3107, (-(v3150 * v3086))))), v3174, v3216)), v3218, v2904);
            bool v3222 = 1.0f > v1151;
            if (v3222) {
                float v3228 = mad(v1203, v797.y, v850) - v1041.y;
                float v3229 = mad(v1203, v797.x, v845) - v1041.x;
                float v3230 = mad(v1203, v797.z, v861) - v1041.z;
                float v3426, v3427, v3428, v3429, v3430;
                if (v1218) {
                    v3426 = 0.0f;
                    v3427 = 0.0f;
                    v3428 = 0.0f;
                    v3429 = 0.0f;
                    v3430 = 0.0f;
                } else {
                    if (v1209) {
                        uint v3354 = (viewBits & 3u) << 2u;
                        float3 v3356 = windData.Load<float3>((488u + v3354));
                        float3 v3361 = windData.Load<float3>((524u + v3354));
                        float v3366 = windData.Load<float>((540u + v3354));
                        float v3371 = v3361.x * (v3229 - v3356.x);
                        float v3372 = v3361.y * (v3228 - v3356.y);
                        float v3373 = v3361.z * (v3230 - v3356.z);
                        float v3374 = v3366 * v3371;
                        float v3375 = mad(v3371, v3366, -0.5f);
                        float v3377 = v3366 * v3372;
                        float v3378 = mad(v3372, v3366, -0.5f);
                        float v3380 = v3366 * v3373;
                        float v3381 = mad(v3373, v3366, -0.5f);
                        uint v3385 = 2147483647u & asuint(v3375);
                        uint v3388 = 2147483647u & asuint(v3378);
                        uint v3391 = 2147483647u & asuint(v3381);
                        bool v3393 = (abs(v3381) <= 0.5f) & ((abs(v3378) <= 0.5f) & (abs(v3375) <= 0.5f));
                        float v3419, v3420, v3421, v3422, v3423;
                        if (v3393) {
                            float v3402 = -10.0f * (-0.5f + (max((max(asfloat(v3385), asfloat(v3388))), asfloat(v3391))));
                            uint v3405 = descriptors.Load((v2961 + 736u));
                            Texture3D<float4> v3410 = ResourceDescriptorHeap[(min((v3405 & 0xfffffffu), 999999u))];
                            float4 v3411 = v3410.SampleLevel(v104, float3(v3374, v3377, v3380), 0.0f);
                            v3419 = v3411.x;
                            v3420 = v3411.y;
                            v3421 = v3411.z;
                            v3422 = (saturate((v3411.w * v1206)));
                            v3423 = saturate(v3402);
                        } else {
                            v3419 = 0.0f;
                            v3420 = 0.0f;
                            v3421 = 0.0f;
                            v3422 = 0.0f;
                            v3423 = 0.0f;
                        }
                        v3426 = v3419;
                        v3427 = v3420;
                        v3428 = v3421;
                        v3429 = v3422;
                        v3430 = v3423;
                    } else {
                        uint v3234 = (viewBits & 3u) << 2u;
                        float3 v3236 = windData.Load<float3>((296u + v3234));
                        float3 v3241 = windData.Load<float3>((332u + v3234));
                        float v3246 = windData.Load<float>((348u + v3234));
                        float v3251 = v3241.x * (v3229 - v3236.x);
                        float v3252 = v3241.y * (v3228 - v3236.y);
                        float v3253 = v3241.z * (v3230 - v3236.z);
                        float v3254 = v3246 * v3251;
                        float v3255 = mad(v3251, v3246, -0.5f);
                        float v3257 = v3246 * v3252;
                        float v3258 = mad(v3252, v3246, -0.5f);
                        float v3260 = v3246 * v3253;
                        float v3261 = mad(v3253, v3246, -0.5f);
                        uint v3265 = 2147483647u & asuint(v3255);
                        uint v3268 = 2147483647u & asuint(v3258);
                        uint v3271 = 2147483647u & asuint(v3261);
                        bool v3273 = (abs(v3261) <= 0.5f) & ((abs(v3258) <= 0.5f) & (abs(v3255) <= 0.5f));
                        float v3347, v3348, v3349, v3350, v3351;
                        if (v3273) {
                            float v3282 = -5.0f * (-0.5f + (max((max(asfloat(v3265), asfloat(v3268))), asfloat(v3271))));
                            float v3283 = saturate(v3282);
                            bool v3284 = v1214 & v1213;
                            if (v3284) {
                                uint v3299 = descriptors.Load((v2961 + 492u));
                                Texture3D<float4> v3304 = ResourceDescriptorHeap[(min((v3299 & 0xfffffffu), 999999u))];
                                float4 v3305 = v3304.SampleLevel(v104, float3(v3254, v3257, v3260), 0.0f);
                                uint v3310 = descriptors.Load((v2961 + 432u));
                                Texture3D<float4> v3315 = ResourceDescriptorHeap[(min((v3310 & 0xfffffffu), 999999u))];
                                float4 v3316 = v3315.SampleLevel(v104, float3(v3254, v3257, v3260), 0.0f);
                                float v3319 = windData.Load<float>((96u + v3234));
                                float v3322 = windData.Load<float>((372u + v3234));
                                float v3324 = 2.0f - v3319;
                                float v3325 = 1.0f / v3322;
                                float v3332 = mad((-(sqrt((mad(v3305.z, v3305.z, (mad(v3305.x, v3305.x, (v3305.y * v3305.y)))))))), v3325, v3324);
                                float v3333 = log2((1.0f - v3316.x));
                                float v3336 = 1.0f / (min((max(v3332, asfloat(0x3a83126fu))), 1.0f));
                                float v3343 = 1.0f - (exp2((select(((v3333 == 0.0f) | (v3336 == 0.0f)), 0.0f, (v3333 * v3336)))));
                                v3347 = v3305.x;
                                v3348 = v3305.y;
                                v3349 = v3305.z;
                                v3350 = (saturate((v3343 * v1206)));
                                v3351 = v3283;
                            } else {
                                uint v3287 = descriptors.Load((v2961 + 492u));
                                Texture3D<float4> v3292 = ResourceDescriptorHeap[(min((v3287 & 0xfffffffu), 999999u))];
                                float4 v3293 = v3292.SampleLevel(v104, float3(v3254, v3257, v3260), 0.0f);
                                v3347 = v3293.x;
                                v3348 = v3293.y;
                                v3349 = v3293.z;
                                v3350 = 0.0f;
                                v3351 = v3283;
                            }
                        } else {
                            v3347 = 0.0f;
                            v3348 = 0.0f;
                            v3349 = 0.0f;
                            v3350 = 0.0f;
                            v3351 = 0.0f;
                        }
                        v3426 = v3347;
                        v3427 = v3348;
                        v3428 = v3349;
                        v3429 = v3350;
                        v3430 = v3351;
                    }
                }
                bool v3431 = 0.0f < v3429;
                bool v3432 = v3431 | v1218;
                float v3489, v3490, v3491, v3492;
                if (v3432) {
                    uint v3436 = (viewBits & 3u) << 2u;
                    float v3438 = windData.Load<float>((292u + v3436));
                    float3 v3441 = windData.Load<float3>((584u + v3436));
                    float3 v3446 = windData.Load<float3>((620u + v3436));
                    float v3451 = windData.Load<float>((636u + v3436));
                    float v3460 = v3451 * (v3446.z * (v3230 - v3441.z));
                    float v3461 = v3451 * (v3446.y * (v3228 - v3441.y));
                    uint v3463 = descriptors.Load((v2961 + 664u));
                    Texture3D<float4> v3468 = ResourceDescriptorHeap[(min((v3463 & 0xfffffffu), 999999u))];
                    float4 v3469 = v3468.SampleLevel(v104, float3((v3451 * (v3446.x * (v3229 - v3441.x))), v3461, v3460), 0.0f);
                    float v3473 = v3438 * v3469.z;
                    float v3474 = v3438 * v3469.y;
                    float v3475 = v3438 * v3469.x;
                    float v3485, v3486, v3487;
                    if (v1218) {
                        v3485 = v3473;
                        v3486 = v3475;
                        v3487 = v3474;
                    } else {
                        float v3477 = v3473 - v3428;
                        float v3478 = v3474 - v3427;
                        float v3479 = v3475 - v3426;
                        float v3480 = mad(v3477, v3429, v3428);
                        float v3481 = mad(v3478, v3429, v3427);
                        float v3482 = mad(v3479, v3429, v3426);
                        v3485 = v3480;
                        v3486 = v3482;
                        v3487 = v3481;
                    }
                    v3489 = v3486;
                    v3490 = v3487;
                    v3491 = v3485;
                    v3492 = 1.0f;
                } else {
                    v3489 = v3426;
                    v3490 = v3427;
                    v3491 = v3428;
                    v3492 = v3430;
                }
                bool v3493 = 1.0f > v3492;
                bool v3494 = select(v3493, v1473, true);
                float v3599, v3600, v3601, v3602;
                if (v3494) {
                    v3599 = v3489;
                    v3600 = v3490;
                    v3601 = v3491;
                    v3602 = v3492;
                } else {
                    uint v3497 = (viewBits & 3u) << 2u;
                    float3 v3499 = windData.Load<float3>((392u + v3497));
                    float v3504 = windData.Load<float>((444u + v3497));
                    float3 v3507 = windData.Load<float3>((428u + v3497));
                    float v3514 = v3504 * (v3229 - v3499.x);
                    float v3515 = v3504 * (v3228 - v3499.y);
                    float v3516 = v3504 * (v3230 - v3499.z);
                    float v3517 = v3507.x * v3514;
                    float v3518 = mad(v3514, v3507.x, -0.5f);
                    float v3520 = mad(v3515, v3507.y, -0.5f);
                    float v3522 = mad(v3516, v3507.z, -0.5f);
                    float v3524 = v3507.y * v3515;
                    float v3525 = v3507.z * v3516;
                    uint v3532 = 2147483647u & asuint(v3518);
                    uint v3533 = 2147483647u & asuint(v3520);
                    uint v3534 = 2147483647u & asuint(v3522);
                    bool v3536 = (abs(v3522) <= 0.5f) & ((abs(v3520) <= 0.5f) & (abs(v3518) <= 0.5f));
                    if (v3536) {
                        uint v3546 = descriptors.Load((v2961 + 620u));
                        Texture3D<float4> v3551 = ResourceDescriptorHeap[(min((v3546 & 0xfffffffu), 999999u))];
                        float4 v3552 = v3551.SampleLevel(v104, float3(v3517, v3524, v3525), 0.0f);
                        float4 v3557 = windData.Load<float4>((160u + v3497));
                        float2 v3563 = windData.Load<float2>((176u + v3497));
                        float v3567 = windData.Load<float>((288u + v3497));
                        float v3572 = mad((v3563.y - v3563.x), (saturate((v3557.w * v3230))), v3563.x);
                        float v3574 = -v3572;
                        float v3575 = mad(v3574, v3557.z, v3491);
                        float v3577 = mad(v3574, v3557.y, v3490);
                        float v3579 = mad(v3574, v3557.x, v3489);
                        float v3580 = mad(v3574, v3557.z, v3552.z);
                        float v3581 = mad(v3574, v3557.y, v3552.y);
                        float v3582 = mad(v3574, v3557.x, v3552.x);
                        float v3592 = mad((mad((-v3580), v3567, v3575)), v3492, (mad(v3567, v3580, (v3557.z * v3572))));
                        float v3593 = mad((mad((-v3582), v3567, v3579)), v3492, (mad(v3567, v3582, (v3557.x * v3572))));
                        float v3594 = mad((mad((-v3581), v3567, v3577)), v3492, (mad(v3567, v3581, (v3557.y * v3572))));
                        float v3595 = -10.0f * (-0.5f + (max((max(asfloat(v3532), asfloat(v3533))), asfloat(v3534))));
                        v3599 = v3593;
                        v3600 = v3594;
                        v3601 = v3592;
                        v3602 = saturate(v3595);
                    } else {
                        v3599 = v3489;
                        v3600 = v3490;
                        v3601 = v3491;
                        v3602 = v3492;
                    }
                }
                bool v3603 = 0.0f == v3429;
                bool v3604 = select(v3603, v1473, true);
                float v4290, v4291, v4292, v4293, v4294, v4295, v4296, v4297;
                float v4298;
                uint v4299;
                if (v3604) {
                    v4290 = v3599;
                    v4291 = v3600;
                    v4292 = v3601;
                    v4293 = v3104;
                    v4294 = v3107;
                    v4295 = v2916;
                    v4296 = v2917;
                    v4297 = v2918;
                    v4298 = v2919;
                    v4299 = v2955;
                } else {
                    bool v3606 = 1.0f > v3602;
                    bool v3607 = select(v3606, false, v1209);
                    float v3896, v3897, v3898, v3899, v3900, v3901, v3902, v3903;
                    float v3904;
                    uint v3905;
                    if (v3607) {
                        v3896 = v3599;
                        v3897 = v3600;
                        v3898 = v3601;
                        v3899 = v3104;
                        v3900 = v3107;
                        v3901 = v2916;
                        v3902 = v2917;
                        v3903 = v2918;
                        v3904 = v2919;
                        v3905 = v2955;
                    } else {
                        uint v3610 = (viewBits & 3u) << 2u;
                        float4 v3612 = windData.Load<float4>((184u + v3610));
                        float3 v3617 = windData.Load<float3>((200u + v3610));
                        float v3625 = v3612.z * (v3229 - v3612.x);
                        float v3626 = v3617.z * (v3228 - v3617.y);
                        float v3628 = v3612.z * (v3228 - v3612.y);
                        uint v3630 = descriptors.Load((v2961 + 732u));
                        Texture2D<float4> v3635 = ResourceDescriptorHeap[(min((v3630 & 0xfffffffu), 999999u))];
                        float4 v3636 = v3635.SampleLevel(v106, float2((v3617.z * (v3229 - v3617.x)), v3626), 0.0f);
                        float3 v3641 = windData.Load<float3>((212u + v3610));
                        uint v3646 = windData.Load((284u + v3610));
                        bool v3648 = v3646 == 0u;
                        float v3649 = v3641.z * v3636.z;
                        float v3650 = v3641.y * v3636.y;
                        float v3651 = v3641.x * v3636.x;
                        float v3876, v3877, v3878, v3879, v3880, v3881, v3882, v3883;
                        float v3884, v3885, v3886, v3887;
                        uint v3888;
                        if (v3648) {
                            v3876 = 0.0f;
                            v3877 = 0.0f;
                            v3878 = 0.0f;
                            v3879 = 0.0f;
                            v3880 = 0.0f;
                            v3881 = 0.0f;
                            v3882 = v3104;
                            v3883 = v3107;
                            v3884 = v2916;
                            v3885 = v2917;
                            v3886 = v2918;
                            v3887 = v2919;
                            v3888 = v2955;
                        } else {
                            uint v3657 = descriptors.Load((v2961 + 612u));
                            Texture2D<float4> v3662 = ResourceDescriptorHeap[(min((v3657 & 0xfffffffu), 999999u))];
                            float4 v3663 = v3662.SampleLevel(v106, float2(v3625, v3628), 0.0f);
                            float v3671 = v3612.w * mad(v3663.y, 2.0f, -1.0f);
                            float v3672 = v3612.w * mad(v3663.x, 2.0f, -1.0f);
                            float v3673 = mad(v3663.z, v3663.z, (mad(v3663.x, v3663.x, (v3663.y * v3663.y))));
                            bool v3674 = asfloat(0x3a83126fu) < v3673;
                            float v3675 = rsqrt(v3673);
                            uint v3678 = 0u;
                            float v3679 = 0.0f;
                            float v3680 = 0.0f;
                            float v3681 = 0.0f;
                            float v3682 = 0.0f;
                            float v3683 = 0.0f;
                            float v3684 = 0.0f;
                            float v3832, v3836, v3840, v3851, v3855, v3856, v3859, v3861;
                            float v3865, v3866, v3867, v3868;
                            [loop] while (true) {
                                uint v3685 = v3678 * 60u;
                                uint v3687 = (viewBits >> 26u) & 12u;
                                uint v3690 = v3685 + v3687;
                                float4 v3762 = gusts.Load<float4>(v3690);
                                float4 v3768 = gusts.Load<float4>((v3690 + 32u));
                                float4 v3774 = gusts.Load<float4>((v3690 + 16u));
                                float2 v3780 = gusts.Load<float2>((v3690 + 52u));
                                float v3798 = v3228 - v3762.y;
                                float v3799 = v3229 - v3762.x;
                                float v3800 = v3230 - v3762.z;
                                float v3801 = v3798 + v3671;
                                float v3802 = v3799 + v3672;
                                float v3803 = v3774.x * v3801;
                                float v3804 = v3768.z * v3801;
                                float v3805 = mad(v3762.w, v3802, v3803);
                                float v3806 = mad(v3768.y, v3802, v3804);
                                float v3807 = -v3774.y;
                                float v3810 = mad(v3768.w, v3800, v3806);
                                float v3811 = v3780.x * (mad(v3807, v3800, (-v3805)));
                                float v3812 = v3780.x * v3810;
                                uint v3814 = descriptors.Load((v2961 + 724u));
                                Texture2D<float4> v3819 = ResourceDescriptorHeap[(min((v3814 & 0xfffffffu), 999999u))];
                                float4 v3820 = v3819.SampleLevel(v106, float2(v3812, v3811), 0.0f);
                                bool v3825 = v1202 | (!v996);
                                bool v3828 = v3674 & (select(v3606, v3825, (select(v1209, false, v3825))));
                                v3832 = select(v3828, (select((v3663.x == 0.0f), 0.0f, (v3675 * v3663.x))), 0.0f);
                                v3836 = select(v3828, (select((v3663.y == 0.0f), 0.0f, (v3675 * v3663.y))), 0.0f);
                                v3840 = select(v3828, (select((v3663.z == 0.0f), 0.0f, (v3675 * v3663.z))), 0.0f);
                                float v3841 = v3780.y * v3651;
                                float v3842 = v3780.y * v3650;
                                float v3843 = v3780.y * v3649;
                                float v3844 = abs(v3774.z);
                                float v3845 = abs(v3684);
                                uint v3847 = v3678 + 1u;
                                float v3850 = v3843 * v3820.z;
                                v3851 = select((v3844 > v3845), v3774.z, v3684);
                                float v3852 = abs(v3774.w);
                                float v3853 = abs(v3681);
                                v3855 = (v3841 * v3820.x) * v3832;
                                v3856 = (v3842 * v3820.y) * v3836;
                                v3859 = select((v3850 == 0.0f), 0.0f, (v3850 * v3840));
                                v3861 = select((v3852 > v3853), v3774.w, v3681);
                                float v3862 = abs(v3768.x);
                                float v3863 = abs(v3680);
                                v3865 = max(v3683, v3855);
                                v3866 = max(v3682, v3856);
                                v3867 = max(v3679, v3859);
                                v3868 = select((v3862 > v3863), v3768.x, v3680);
                                bool v3871 = (v3847 >= v3646) | (v3847 >= 256u);
                                if (v3871) {
                                    break;
                                } else {
                                    v3678 = v3847;
                                    v3679 = v3867;
                                    v3680 = v3868;
                                    v3681 = v3861;
                                    v3682 = v3866;
                                    v3683 = v3865;
                                    v3684 = v3851;
                                    continue;
                                }
                            }
                            v3876 = v3867;
                            v3877 = v3868;
                            v3878 = v3861;
                            v3879 = v3866;
                            v3880 = v3865;
                            v3881 = v3851;
                            v3882 = v3671;
                            v3883 = v3855;
                            v3884 = v3856;
                            v3885 = v3859;
                            v3886 = v3840;
                            v3887 = v3832;
                            v3888 = asuint(v3836);
                        }
                        float v3889 = v3879 + v3880;
                        float v3890 = v3889 + v3876;
                        float v3891 = mad(v3890, v3881, v3599);
                        float v3892 = mad(v3890, v3878, v3600);
                        float v3893 = mad(v3890, v3877, v3601);
                        v3896 = v3891;
                        v3897 = v3892;
                        v3898 = v3893;
                        v3899 = v3882;
                        v3900 = v3883;
                        v3901 = v3884;
                        v3902 = v3885;
                        v3903 = v3886;
                        v3904 = v3887;
                        v3905 = v3888;
                    }
                    if (v3606) {
                        uint v3909 = descriptors.Load((v2961 + 588u));
                        Texture2D<float4> v3914 = ResourceDescriptorHeap[(min((v3909 & 0xfffffffu), 999999u))];
                        uint4 v3915 = dimensions(v3914);
                        uint v3918 = v3915.x - 1u;
                        uint v3922 = ((v3918 >> 2u) & 0x3fffu) | ((v3915.y - 1u) << 14u);
                        uint v3924 = (viewBits & 3u) << 2u;
                        float2 v3926 = windData.Load<float2>((176u + v3924));
                        float3 v3930 = windData.Load<float3>((236u + v3924));
                        float3 v3935 = windData.Load<float3>((256u + v3924));
                        float3 v3940 = windData.Load<float3>((268u + v3924));
                        uint v3951 = windData.Load(v3924);
                        float4 v3955 = windData.Load<float4>((160u + v3924));
                        float v3964 = v3940.y + v3940.y;
                        float v3967 = v3935.y * (v3229 - v3930.x);
                        float v3969 = mad((-(v3228 - v3930.y)), v3935.z, 1.0f);
                        float v3970 = v3964 * (v3940.x + v3940.x);
                        float v3971 = mad((float(int(((((v3918 & 3u) | (v3922 << 2u)) & 65535u) + 1u)))), v3967, -0.5f);
                        float4 v3972 = v3914.GatherRed(smp0, float2(v3967, v3969));
                        bool v3978 = v3951 == 0u;
                        float v3979 = frac(v3971);
                        float v3981 = select((v3979 >= 1.0f), asfloat(0x3f7fffffu), v3979);
                        float v3984 = frac((mad((float(int((((v3922 >> 14u) & 0xffffu) + 1u)))), v3969, -0.5f)));
                        float v3986 = select((v3984 >= 1.0f), asfloat(0x3f7fffffu), v3984);
                        float v3987 = mad((v3926.y - v3926.x), (saturate((v3955.w * v3230))), v3926.x);
                        float v3989 = v3972.x - v3972.w;
                        float v3990 = v3972.z - v3972.w;
                        float v3998 = mad(v3990, v3981, v3972.w);
                        float v4000 = v3955.x * v3987;
                        float v4001 = mad(v3940.z, v3972.y, (mad((-v3940.z), v3990, (-(v3940.z * v3972.x)))));
                        float v4004 = mad(v4001, v3986, (v3940.z * v3990));
                        float v4006 = (v3940.x * -2.0f) * (mad((v3940.z * ((v3972.y - v3972.z) - v3989)), v3981, (v3940.z * v3989)));
                        float v4007 = v3964 * v4004;
                        float v4011 = v3955.z * v3987;
                        float v4013 = mad(v3935.x, (mad(((mad((v3972.y - v3972.x), v3981, v3972.x)) - v3998), v3986, v3998)), v3930.z);
                        float v4015 = rsqrt((mad(v3970, v3970, (mad(v4007, v4007, (v4006 * v4006))))));
                        float v4016 = v3955.y * v3987;
                        float v4019 = select((v4007 == 0.0f), 0.0f, (v4007 * v4015));
                        float v4022 = select((v4006 == 0.0f), 0.0f, (v4006 * v4015));
                        float v4023 = -v3970;
                        float v4026 = select((v4023 == 0.0f), 0.0f, (v4015 * v4023));
                        float v4220, v4221, v4222, v4223, v4224, v4225, v4226, v4227;
                        float v4228;
                        if (v3978) {
                            v4220 = 0.0f;
                            v4221 = 0.0f;
                            v4222 = 0.0f;
                            v4223 = v4001;
                            v4224 = v4004;
                            v4225 = v3901;
                            v4226 = v3902;
                            v4227 = v3903;
                            v4228 = v3904;
                        } else {
                            float v4028 = v3230 - v4013;
                            float v4029 = v4013 - v3230;
                            uint v4032 = 0u;
                            float v4033 = 0.0f;
                            float v4034 = 0.0f;
                            float v4035 = 0.0f;
                            float v4196, v4202, v4204, v4206, v4207, v4208, v4211, v4212;
                            float v4213;
                            [loop] while (true) {
                                uint v4036 = v4032 * 144u;
                                uint v4039 = (viewBits >> 28u) & 12u;
                                float4 v4043 = volumes.Load<float4>(v4036 + v4039 + 128u);
                                uint v4047 = asuint(v4043.z);
                                float3 v4052 = volumes.Load<float3>(v4036 + v4039);
                                float2 v4059 = volumes.Load<float2>(v4036 + v4039 + 24u);
                                float v4066 = mad((-(v3228 - v4052.y)), v4059.y, 1.0f);
                                float v4067 = v4043.y * (v3230 - v4052.z);
                                Texture2D<float4> v4072 = ResourceDescriptorHeap[textureSlot(asuint(v4043.w))];
                                float4 v4073 = v4072.SampleLevel(v104, float2((v4059.x * (v3229 - v4052.x)), v4066), v4067);
                                float3 v4081 = volumes.Load<float3>(v4036 + v4039 + 64u);
                                float3 v4088 = volumes.Load<float3>(v4036 + v4039 + 80u);
                                float3 v4095 = volumes.Load<float3>(v4036 + v4039 + 112u);
                                float3 v4101 = volumes.Load<float3>(v4036 + v4039 + 96u);
                                bool v4107 = v4047 != 1u;
                                float3 v4110 = asfloat(volumes.Load3(v4036 + v4039 + 52u));
                                float4 v4120 = asfloat(volumes.Load4(v4036 + v4039 + 36u));
                                float v4142 = mad((saturate(((v4073.y - v4081.y) * v4088.y))), v4095.y, v4101.y);
                                float v4143 = mad((saturate(((v4073.z - v4081.z) * v4088.z))), v4095.z, v4101.z);
                                float v4144 = mad((saturate(((v4073.x - v4081.x) * v4088.x))), v4095.x, v4101.x);
                                float v4183, v4184, v4185;
                                if (v4107) {
                                    bool v4161 = v4047 != 2u;
                                    if (v4161) {
                                        v4183 = v4142;
                                        v4184 = v4144;
                                        v4185 = v4143;
                                    } else {
                                        float v4165 = mad(v4143, v4143, (mad(v4144, v4144, (v4142 * v4142))));
                                        float v4171 = select(((asfloat(0x38d1b717u) < v4165) & (v1202 | (!v996))), rsqrt(v4165), 0.0f);
                                        v4183 = (select((v4142 == 0.0f), 0.0f, (v4171 * v4142)));
                                        v4184 = (select((v4144 == 0.0f), 0.0f, (v4171 * v4144)));
                                        v4185 = (select((v4143 == 0.0f), 0.0f, (v4171 * v4143)));
                                    }
                                } else {
                                    float v4147 = mad(v4144, v4144, (v4142 * v4142));
                                    float v4153 = select(((asfloat(0x38d1b717u) < v4147) & (v1202 | (!v996))), rsqrt(v4147), 0.0f);
                                    v4183 = (select((v4142 == 0.0f), 0.0f, (v4153 * v4142)));
                                    v4184 = (select((v4144 == 0.0f), 0.0f, (v4153 * v4144)));
                                    v4185 = v4143;
                                }
                                float v4188 = v4120.z * v4185;
                                uint v4189 = v4032 + 1u;
                                float v4191 = saturate(((v4028 - v4110.y) * v4110.z));
                                float v4193 = saturate(((v4120.w + v4029) * v4110.x));
                                v4196 = v4120.x * v4193;
                                bool v4200 = v1202 | (!v996);
                                v4202 = select(((1.0f > v4191) & v4200), 1.0f, 0.0f);
                                v4204 = 1.0f - max(v4191, v4193);
                                v4206 = select(((0.0f < v4191) & v4200), (v4120.y * v4191), v4196);
                                v4207 = v4043.x * v4202;
                                v4208 = v4188 * v4204;
                                float v4209 = v4206 * v4184;
                                float v4210 = v4206 * v4183;
                                v4211 = mad(v4208, v4207, v4033);
                                v4212 = mad(v4209, v4207, v4035);
                                v4213 = mad(v4210, v4207, v4034);
                                bool v4216 = (v4189 == v3951) | (v4189 >= 256u);
                                if (v4216) {
                                    break;
                                } else {
                                    v4032 = v4189;
                                    v4033 = v4211;
                                    v4034 = v4213;
                                    v4035 = v4212;
                                    continue;
                                }
                            }
                            v4220 = v4211;
                            v4221 = v4213;
                            v4222 = v4212;
                            v4223 = v4208;
                            v4224 = v4206;
                            v4225 = v4204;
                            v4226 = v4207;
                            v4227 = v4196;
                            v4228 = v4202;
                        }
                        float v4229 = v4221 + v4016;
                        float v4230 = v4222 + v4000;
                        float v4231 = v4220 + v4011;
                        float v4235 = -(mad(v4026, v4231, (mad(v4019, v4230, (v4022 * v4229)))));
                        float v4236 = mad(v4022, v4235, v4229);
                        float v4237 = mad(v4019, v4235, v4230);
                        float v4238 = mad(v4026, v4235, v4231);
                        float v4241 = mad(v4238, v4238, (mad(v4237, v4237, (v4236 * v4236))));
                        bool v4245 = (asfloat(0x3a83126fu) < v4241) & (v1202 | (!v996));
                        float v4247 = rsqrt(v4241);
                        float v4259 = sqrt((mad(v4231, v4231, (mad(v4229, v4229, (v4230 * v4230))))));
                        float v4267 = (select(v4245, ((select((v4238 == 0.0f), 0.0f, (v4247 * v4238))) * v4259), 0.0f)) - v4231;
                        float v4268 = (select(v4245, ((select((v4236 == 0.0f), 0.0f, (v4247 * v4236))) * v4259), 0.0f)) - v4229;
                        float v4269 = (select(v4245, ((select((v4237 == 0.0f), 0.0f, (v4247 * v4237))) * v4259), 0.0f)) - v4230;
                        float3 v4271 = windData.Load<float3>((224u + v3924));
                        float v4278 = v4271.z * (saturate(((v4271.x + (v4013 - v3230)) * v4271.y)));
                        float v4279 = mad(v4278, v4268, v4229);
                        float v4280 = mad(v4278, v4269, v4230);
                        float v4281 = mad(v4278, v4267, v4231);
                        float v4282 = v3897 - v4279;
                        float v4283 = v3896 - v4280;
                        float v4284 = v3898 - v4281;
                        float v4285 = mad(v4282, v3602, v4279);
                        float v4286 = mad(v4283, v3602, v4280);
                        float v4287 = mad(v4284, v3602, v4281);
                        v4290 = v4286;
                        v4291 = v4285;
                        v4292 = v4287;
                        v4293 = v4223;
                        v4294 = v4224;
                        v4295 = v4225;
                        v4296 = v4226;
                        v4297 = v4227;
                        v4298 = v4228;
                        v4299 = v3905;
                    } else {
                        v4290 = v3896;
                        v4291 = v3897;
                        v4292 = v3898;
                        v4293 = v3899;
                        v4294 = v3900;
                        v4295 = v3901;
                        v4296 = v3902;
                        v4297 = v3903;
                        v4298 = v3904;
                        v4299 = v3905;
                    }
                }
                float v4301 = v2269 * v4290;
                float v4302 = v2269 * v4291;
                uint v4304 = 12616645u * ((v1171 + v2388) & 16777215u) + 1013904223u;
                float v4305 = v2269 * v4292;
                uint v4308 = v1172 + 44u;
                uint v4310 = 12616645u * (v4304 & 16777215u) + 1013904223u;
                uint v4313 = 12616645u * (v4310 & 16777215u) + v4304;
                float v4314 = mad(v734.z, v4305, (mad(v734.y, v4302, (v4301 * v734.x))));
                uint v4316 = 12616645u * (v4313 & 16777215u) + v4310;
                float v4320 = select((v4314 == 0.0f), 0.0f, (v2253 * v4314));
                uint v4323 = (v4316 >> 12u) ^ v4316;
                uint v4325 = 12616645u * (v4323 & 16777215u) + ((v4313 >> 12u) ^ v4313);
                uint v4328 = 12616645u * (v4325 & 16777215u) + v4323;
                uint v4330 = ((v4325 >> 12u) ^ v4325) & 16777215u;
                uint v4331 = 12616645u * v4330 + 1013904223u;
                uint v4333 = 12616645u * (v4331 & 16777215u) + 1013904223u;
                uint v4334 = descriptors.Load(v3028);
                ByteAddressBuffer v4342 = ResourceDescriptorHeap[buf(v4334).slot];
                uint v4345 = buf(v4334).base;
                uint v4346 = 0x7fffffc0u - v4345;
                uint v4349 = v4342.Load(((min((v1172 + 12u), v4346)) + v4345));
                uint v4354 = v4342.Load(((min((v1172 + 16u), v4346)) + v4345));
                uint v4359 = v4342.Load(((min((v1172 + 20u), v4346)) + v4345));
                float v4361 = float(v4330);
                uint v4363 = min(v4308, v4346) + v4345;
                uint v4366 = min(v4346, (v4345 ^ 0xffffffffu));
                bool v4370 = (v4366 >= 27u) & ((v4308 - 16u) <= (v4366 - 27u));
                float v4416, v4417, v4418, v4419, v4420, v4421, v4422;
                if (v4370) {
                    float3 v4405 = v4342.Load<float3>(v4363);
                    float4 v4410 = v4342.Load<float4>((v4363 + 4294967280u));
                    v4416 = v4405.x;
                    v4417 = v4405.y;
                    v4418 = v4405.z;
                    v4419 = v4410.x;
                    v4420 = v4410.y;
                    v4421 = v4410.z;
                    v4422 = v4410.w;
                } else {
                    float v4372 = v4342.Load<float>(v4363);
                    float v4377 = v4342.Load<float>(((min((v4308 + 4u), v4346)) + v4345));
                    float v4382 = v4342.Load<float>(((min((v4308 + 8u), v4346)) + v4345));
                    float v4387 = v4342.Load<float>(((min((v4308 + 4294967280u), v4346)) + v4345));
                    float v4392 = v4342.Load<float>(((min((v4308 + 4294967284u), v4346)) + v4345));
                    float v4397 = v4342.Load<float>(((min((v4308 + 4294967288u), v4346)) + v4345));
                    float v4402 = v4342.Load<float>(((min((v4308 + 4294967292u), v4346)) + v4345));
                    v4416 = v4372;
                    v4417 = v4377;
                    v4418 = v4382;
                    v4419 = v4387;
                    v4420 = v4392;
                    v4421 = v4397;
                    v4422 = v4402;
                }
                uint v4427 = 12616645u * (v4333 & 16777215u) + v4331;
                uint v4430 = 12616645u * (v4427 & 16777215u) + v4333;
                uint v4436 = (v4430 >> 12u) ^ v4430;
                uint v4440 = 12616645u * (v4436 & 16777215u) + ((v4427 >> 12u) ^ v4427);
                float v4441 = mad(v742.z, v4305, (mad(v742.y, v4302, (v4301 * v742.x))));
                float v4442 = mad(v797.z, v4305, (mad(v797.y, v4302, (v4301 * v797.x))));
                uint v4443 = v4440 & 16777215u;
                uint v4444 = 12616645u * v4443 + v4436;
                float2 v4456 = v4342.Load<float2>(((min((v1172 + 56u), v4346)) + v4345));
                float v4462 = v4342.Load<float>(((min((v1172 + 64u), v4346)) + v4345));
                float v4464 = select(v2261, v4320, 0.0f);
                float2 v4471 = v4342.Load<float2>(((min((v1172 + 68u), v4346)) + v4345));
                float v4477 = v4342.Load<float>(((min((v1172 + 76u), v4346)) + v4345));
                float v4479 = select(v2338, (select((v4441 == 0.0f), 0.0f, (v2337 * v4441))), 0.0f);
                float v4481 = mad(asfloat(0x34000000u), (float((v4443 ^ (v4440 >> 12u)))), -1.0f);
                float v4482 = mad(asfloat(0x34000000u), (float(((16777215u & v4444) ^ (v4444 >> 12u)))), -1.0f);
                float v4485 = select(v2339, (select((v4442 == 0.0f), 0.0f, (v2344 * v4442))), 0.0f);
                float v4486 = mad(v4485, v4485, (mad(v4479, v4479, (v4464 * v4464))));
                float v4489 = f16tof32(v4354);
                float v4493 = sqrt(v4486);
                float v4498 = v441 - v4456.y;
                float v4501 = v442 - v4456.x;
                float v4502 = ((f16tof32((v4359 >> 16u))) * asfloat(0x3c23d70au)) * v3016;
                float v4504 = rsqrt((mad(v4481, v4481, (v4482 * v4482))));
                float v4508 = v4493 - v4489;
                float v4509 = asfloat(0x33800000u) * (v4361 + v2372);
                float v4510 = rsqrt(v4486);
                float v4511 = v440 - v4462;
                float v4515 = select((v4508 == 0.0f), 0.0f, (v4508 * (1.0f / ((f16tof32((v4354 >> 16u))) - v4489))));
                float v4517 = (f16tof32(v4359) * asfloat(0x3c23d70au)) * v3016;
                float v4520 = select((v4481 == 0.0f), 0.0f, (v4481 * v4504));
                float v4521 = asfloat(0x33800000u) * ((float(((16777215u & v4328) ^ (v4328 >> 12u)))) + v2374);
                float v4524 = select((v4482 == 0.0f), 0.0f, (v4482 * v4504));
                float v4526 = saturate((mad(v4511, v4477, (mad(v4471.x, v4501, (v4471.y * v4498))))));
                float v4529 = (f16tof32((v4349 >> 16u))) * saturate(v4515);
                float4 v4534 = v3058.SampleLevel(v114, float2(mad(v4517, v4520, v4509), mad(v4517, v4524, v4521)), 0.0f);
                float4 v4539 = v3058.SampleLevel(v114, float2(mad(v4502, v4520, v4509), mad(v4502, v4524, v4521)), 0.0f);
                uint v4546 = v4342.Load(((min((v1172 + 24u), v4346)) + v4345));
                uint v4548 = (v1190 >> 6u) & 28u;
                bool v4549 = asfloat(0x38d1b717u) < v4493;
                float v4573 = v4526 * v4526;
                float v4576 = f16tof32(v4546);
                float v4578 = select(v4549, (select((v4479 == 0.0f), 0.0f, (v4479 * v4510))), 0.0f);
                float v4579 = v4421 * v4578;
                float v4583 = v4417 * v4578;
                float v4585 = mad(v4529, ((f16tof32((v4546 >> 16u))) - v4576), v4576);
                float v4590 = select(v4549, (select((v4464 == 0.0f), 0.0f, (v4464 * v4510))), 0.0f);
                float v4591 = mad(v4420, v4590, v4579);
                float v4593 = asfloat((coefficients[((v4548 + 64u) >> 2u)]));
                float v4596 = mad(v4416, v4590, v4583);
                float v4597 = v4419 * v4529;
                float v4599 = (mad(v4573, (asfloat((coefficients[((v4548 + 96u) >> 2u)]))), v4593)) * v4526;
                float v4600 = select(v4549, (select((v4485 == 0.0f), 0.0f, (v4485 * v4510))), 0.0f);
                float v4601 = mad(v4422, v4600, v4591);
                float v4602 = mad(v4418, v4600, v4596);
                float v4604 = v4418 * v4420;
                float v4605 = v4416 * v4421;
                float v4608 = select((v4599 == 0.0f), 0.0f, (v4599 * (1.0f / (max(asfloat(0x38d1b717u), v1203)))));
                float v4609 = mad(v4601, v4597, ((mad(((v4539.x - v4534.x) * 2.0f), v4529, mad(v4534.x, 2.0f, -1.0f))) * v4585));
                float v4610 = mad(v4602, v4597, ((mad(((v4539.y - v4534.y) * 2.0f), v4529, mad(v4534.y, 2.0f, -1.0f))) * v4585));
                float v4613 = (asfloat((coefficients[(v4548 >> 2u)]))) * v4573;
                float v4614 = v4417 * v4422;
                float v4615 = v4608 * v4609;
                float v4616 = v4608 * v4610;
                float v4618 = mad(v4416, v4422, (-v4604));
                float v4620 = mad((asfloat((coefficients[((v4548 + 32u) >> 2u)]))), (v4573 * v4573), v4613);
                float v4622 = mad(v4418, v4421, (-v4614));
                float v4623 = mad(v4615, v4615, 1.0f);
                float v4624 = mad(v4616, v4616, 1.0f);
                float v4626 = v4620 * v4609;
                float v4627 = v4620 * v4610;
                float v4631 = mad(v4417, v4420, (-v4605));
                float v4633 = v4420 * v4626;
                float v4634 = v4421 * v4626;
                float v4635 = v4416 * v4627;
                float v4640 = v4422 * v4626;
                float v4644 = (select((v4626 == 0.0f), 0.0f, (v4626 * (1.0f / v4615)))) * (-1.0f + sqrt(v4623));
                float v4645 = rsqrt(v4623);
                float v4646 = v4417 * v4627;
                float v4652 = v4418 * v4627;
                float v4653 = rsqrt(v4624);
                float v4654 = (select((v4627 == 0.0f), 0.0f, (v4627 * (1.0f / v4616)))) * (-1.0f + sqrt(v4624));
                float v4655 = select((asfloat(0x3a83126fu) < abs(v4615)), v4644, 0.0f);
                float v4657 = mad(v4655, v4622, (-v4633));
                float v4659 = mad(v4655, v4631, (-v4640));
                float v4661 = mad(v4655, v4618, (-v4634));
                float v4668 = select((asfloat(0x3a83126fu) < abs(v4616)), v4654, 0.0f);
                float v4680 = mad((-(mad(v4668, v4622, (-v4635)))), v4653, (-(select((v4657 == 0.0f), 0.0f, (v4657 * v4645)))));
                float v4683 = mad((-(mad(v4668, v4618, (-v4646)))), v4653, (-(select((v4661 == 0.0f), 0.0f, (v4661 * v4645)))));
                float v4686 = mad((-(mad(v4668, v4631, (-v4652)))), v4653, (-(select((v4659 == 0.0f), 0.0f, (v4659 * v4645)))));
                float v4690 = mad((v3220 - v4680), v1151, v4680);
                float v4691 = mad((v3219 - v4683), v1151, v4683);
                float v4692 = mad((v3221 - v4686), v1151, v4686);
                v4695 = v4692;
                v4696 = v4691;
                v4697 = v4690;
                v4698 = v4293;
                v4699 = v4294;
                v4700 = v4295;
                v4701 = v4296;
                v4702 = v4297;
                v4703 = v4298;
                v4704 = v4299;
            } else {
                v4695 = v3221;
                v4696 = v3219;
                v4697 = v3220;
                v4698 = v3104;
                v4699 = v3107;
                v4700 = v2916;
                v4701 = v2917;
                v4702 = v2918;
                v4703 = v2919;
                v4704 = v2955;
            }
        }

        // Save the current position before evaluating the previous frame.
        float v4705 = v4695 + v440;
        float v4706 = v4697 + v442;
        float v4707 = v4696 + v441;
        uint v4734;
        if (v999) {
            v4734 = 0xffffffffu;
        } else {
            uint v4713 = descriptors.Load((((tables.x >> 5u) << 2u) + 100u));
            ByteAddressBuffer v4721 = ResourceDescriptorHeap[buf(v4713).slot];
            uint v4726 = min(((v936 + 72u) + (buf(v4713).base)), 0x7fffffc0u);
            uint v4727 = v4721.Load(v4726);
            v4734 = (select(((1u & v4727) == 1u), 0xffffffffu, 0u));
        }
        bool v4735 = 0xffffffffu == v4734;
        uint v4736 = select(v4735, 0u, v916);
        float v4737 = select(v4735, 0.0f, v4696);
        float v4738 = select(v4735, 0.0f, v4697);
        uint v8232;
        float v8233, v8234;
        if (v4735) {
            v8232 = v4736;
            v8233 = v4737;
            v8234 = v4738;
        } else {
            uint v4741 = tableOffset;
            uint v4743 = maps.y;
            ByteAddressBuffer v4752 = ResourceDescriptorHeap[buf(v4743).slot];
            float3 v4754 = v4752.Load<float3>(((cbv(v4743).base) + 192u));
            uint v4759 = (tables.x >> 5u) << 2u;
            uint v4761 = descriptors.Load((v4759 + 296u));
            ByteAddressBuffer v4769 = ResourceDescriptorHeap[buf(v4761).slot];
            uint v4772 = buf(v4761).base;
            float2 v4773 = v4769.Load<float2>(v4772);
            float v4780 = 0.001953125f * ((v863 - v4754.x) - v4773.x);
            float v4781 = 0.001953125f * ((v862 - v4754.y) - v4773.y);
            bool v4784 = (0.0f <= v4781) & (0.0f <= v4780);
            float v4817;
            if (v4784) {
                bool v4789 = (2.0f > v4781) & (2.0f > v4780);
                if (v4789) {
                    float v4794 = frac(v4780);
                    float v4800 = frac(v4781);
                    float v4803 = 1.0f - (select((v4800 >= 1.0f), asfloat(0x3f7fffffu), v4800));
                    uint v4806 = min((8u + (((uint(v4781) << 1u) + uint(v4780)) << 2u)), (0x7fffffc0u - v4772));
                    uint v4808 = v4769.Load((v4806 + v4772));
                    Texture2D<float4> v4813 = ResourceDescriptorHeap[NonUniformResourceIndex(textureSlot(v4808))];
                    float4 v4814 = v4813.SampleLevel(v97, float2(((v4794 >= 1.0f) ? asfloat(0x3f7fffffu) : v4794), v4803), 0.0f);
                    v4817 = v4814.y;
                } else {
                    v4817 = 0.0f;
                }
            } else {
                v4817 = 0.0f;
            }
            bool v4818 = 0.0f >= v997;
            ByteAddressBuffer v4828 = ResourceDescriptorHeap[buf(transformViews.z).slot];
            float3 v4833 = v4828.Load<float3>((84u + (buf(transformViews.z).base)));
            float v4837 = v853 - v4833.z;
            float v4838 = v862 - v4833.y;
            float v4839 = v863 - v4833.x;
            float v4861;
            if (v4818) {
                v4861 = 1.0f;
            } else {
                float v4847 = mad((-((sqrt((mad(v4837, v4837, (mad(v4839, v4839, (v4838 * v4838))))))) - v997)), v978, 1.0f);
                uint v4850 = maps.x;
                Texture1D<float4> v4855 = ResourceDescriptorHeap[(min((v4850 & 0xfffffffu), 999999u))];
                float4 v4856 = v4855.SampleLevel(v97, saturate(v4847), 0.0f);
                v4861 = (1.0f - v4856.z);
            }
            uint4 v4862 = descriptors.Load4(v4741);
            ByteAddressBuffer v4870 = ResourceDescriptorHeap[buf(v4862.x).slot];
            uint4 v4871 = dimensions(v4870);
            uint v4875 = buf(v4862.x).base;
            uint v4879 = ((max(v4871.x, v4875) - v4875) / 80u) + 0xffffffffu;
            uint v4880 = v4879 * 80u;
            ByteAddressBuffer v4888 = ResourceDescriptorHeap[buf(v4862.w).slot];
            uint v4893 = v4888.Load((40u + (buf(v4862.w).base)));
            uint v4898 = v4870.Load(((min(v4880, (0x7fffffc0u - v4875))) + v4875));
            uint v4901 = (viewBits & 3u) << 2u;
            float v4903 = windData.Load<float>((772u + v4901));
            uint v4906 = windData.Load((820u + v4901));
            uint v4908 = v4893 & 1u;
            float v4910 = f16tof32((v4898 >> 16u));
            float v4911 = v4910 * asfloat(0x3f4ccccdu);
            float v4913 = v4903 * v993;
            bool v4916 = ((v4906 >> 2u) & 0x1u) == 1u;
            uint v4919 = (v4906 >> 1u) & 0x1u;
            float v4920 = mad(v4911, v804.z, v853) - v4754.z;
            float v4921 = mad(v4911, v804.y, v862) - v4754.y;
            float v4922 = mad(v4911, v804.x, v863) - v4754.x;
            bool v4923 = (v4908 == 1u) & v996;
            float v5109, v5110, v5111, v5112, v5113;
            if (v4923) {
                v5109 = 0.0f;
                v5110 = 0.0f;
                v5111 = 0.0f;
                v5112 = 0.0f;
                v5113 = 0.0f;
            } else {
                float v5102, v5103, v5104, v5105, v5106;
                if (v4916) {
                    float3 v5039 = windData.Load<float3>((1168u + v4901));
                    float3 v5044 = windData.Load<float3>((1204u + v4901));
                    float v5049 = windData.Load<float>((1220u + v4901));
                    float v5054 = v5044.y * (v4921 - v5039.y);
                    float v5055 = v5044.x * (v4922 - v5039.x);
                    float v5056 = v5044.z * (v4920 - v5039.z);
                    float v5057 = v5049 * v5054;
                    float v5058 = mad(v5054, v5049, -0.5f);
                    float v5059 = v5049 * v5055;
                    float v5060 = mad(v5055, v5049, -0.5f);
                    float v5061 = v5049 * v5056;
                    float v5062 = mad(v5056, v5049, -0.5f);
                    bool v5070 = (abs(v5062) <= 0.5f) & ((abs(v5060) <= 0.5f) & (abs(v5058) <= 0.5f));
                    if (v5070) {
                        float v5082 = max((asfloat((2147483647u & asuint(v5060)))), (asfloat((2147483647u & asuint(v5058)))));
                        float v5086 = saturate((-10.0f * (-0.5f + (max(v5082, (asfloat((2147483647u & asuint(v5062)))))))));
                        uint v5088 = descriptors.Load((v4759 + 500u));
                        Texture3D<float4> v5093 = ResourceDescriptorHeap[(min((v5088 & 0xfffffffu), 999999u))];
                        float4 v5094 = v5093.SampleLevel(v104, float3(v5059, v5057, v5061), 0.0f);
                        v5102 = v5086;
                        v5103 = (saturate((v5094.w * v4913)));
                        v5104 = v5094.x;
                        v5105 = v5094.y;
                        v5106 = v5094.z;
                    } else {
                        v5102 = 0.0f;
                        v5103 = 0.0f;
                        v5104 = 0.0f;
                        v5105 = 0.0f;
                        v5106 = 0.0f;
                    }
                } else {
                    float3 v4927 = windData.Load<float3>((976u + v4901));
                    float3 v4932 = windData.Load<float3>((1012u + v4901));
                    float v4937 = windData.Load<float>((1028u + v4901));
                    float v4942 = v4932.x * (v4922 - v4927.x);
                    float v4943 = v4932.y * (v4921 - v4927.y);
                    float v4944 = v4932.z * (v4920 - v4927.z);
                    float v4945 = mad(v4942, v4937, -0.5f);
                    float v4946 = mad(v4943, v4937, -0.5f);
                    float v4947 = mad(v4944, v4937, -0.5f);
                    float v4954 = v4937 * v4944;
                    float v4955 = v4937 * v4943;
                    float v4956 = v4937 * v4942;
                    bool v4958 = (abs(v4947) <= 0.5f) & ((abs(v4946) <= 0.5f) & (abs(v4945) <= 0.5f));
                    if (v4958) {
                        float v4972 = max((asfloat((2147483647u & asuint(v4945)))), (asfloat((2147483647u & asuint(v4946)))));
                        float v4976 = saturate((-5.0f * (-0.5f + (max(v4972, (asfloat((2147483647u & asuint(v4947)))))))));
                        bool v4977 = (v4919 == 1u) & (0.0f < v4913);
                        if (v4977) {
                            uint v4992 = descriptors.Load((v4759 + 540u));
                            Texture3D<float4> v4997 = ResourceDescriptorHeap[(min((v4992 & 0xfffffffu), 999999u))];
                            float4 v4998 = v4997.SampleLevel(v104, float3(v4956, v4955, v4954), 0.0f);
                            uint v5003 = descriptors.Load((v4759 + 432u));
                            Texture3D<float4> v5008 = ResourceDescriptorHeap[(min((v5003 & 0xfffffffu), 999999u))];
                            float4 v5009 = v5008.SampleLevel(v104, float3(v4956, v4955, v4954), 0.0f);
                            float v5012 = windData.Load<float>((776u + v4901));
                            float v5015 = windData.Load<float>((1052u + v4901));
                            float v5017 = 2.0f - v5012;
                            float v5018 = 1.0f / v5015;
                            float v5025 = mad((-(sqrt((mad(v4998.z, v4998.z, (mad(v4998.x, v4998.x, (v4998.y * v4998.y)))))))), v5018, v5017);
                            float v5029 = 1.0f / (min((max(v5025, asfloat(0x3a83126fu))), 1.0f));
                            float v5034 = 1.0f - (exp2((select((v5029 == 0.0f), 0.0f, ((log2((1.0f - v5009.x))) * v5029)))));
                            v5102 = v4976;
                            v5103 = (saturate((v5034 * v4913)));
                            v5104 = v4998.x;
                            v5105 = v4998.y;
                            v5106 = v4998.z;
                        } else {
                            uint v4980 = descriptors.Load((v4759 + 540u));
                            Texture3D<float4> v4985 = ResourceDescriptorHeap[(min((v4980 & 0xfffffffu), 999999u))];
                            float4 v4986 = v4985.SampleLevel(v104, float3(v4956, v4955, v4954), 0.0f);
                            v5102 = v4976;
                            v5103 = 0.0f;
                            v5104 = v4986.x;
                            v5105 = v4986.y;
                            v5106 = v4986.z;
                        }
                    } else {
                        v5102 = 0.0f;
                        v5103 = 0.0f;
                        v5104 = 0.0f;
                        v5105 = 0.0f;
                        v5106 = 0.0f;
                    }
                }
                v5109 = v5102;
                v5110 = v5103;
                v5111 = v5105;
                v5112 = v5106;
                v5113 = v5104;
            }
            bool v5114 = 0.0f < v5110;
            bool v5115 = v5114 | v4923;
            float v5170, v5171, v5172, v5173;
            if (v5115) {
                float v5119 = windData.Load<float>((972u + v4901));
                float3 v5122 = windData.Load<float3>((1264u + v4901));
                float3 v5127 = windData.Load<float3>((1300u + v4901));
                float v5132 = windData.Load<float>((1316u + v4901));
                float v5141 = v5132 * (v5127.z * (v4920 - v5122.z));
                float v5142 = v5132 * (v5127.y * (v4921 - v5122.y));
                uint v5144 = descriptors.Load((v4759 + 704u));
                Texture3D<float4> v5149 = ResourceDescriptorHeap[(min((v5144 & 0xfffffffu), 999999u))];
                float4 v5150 = v5149.SampleLevel(v104, float3((v5132 * (v5127.x * (v4922 - v5122.x))), v5142, v5141), 0.0f);
                float v5154 = v5119 * v5150.z;
                float v5155 = v5119 * v5150.y;
                float v5156 = v5119 * v5150.x;
                float v5166, v5167, v5168;
                if (v4923) {
                    v5166 = v5154;
                    v5167 = v5155;
                    v5168 = v5156;
                } else {
                    float v5158 = v5154 - v5112;
                    float v5159 = v5155 - v5111;
                    float v5160 = v5156 - v5113;
                    float v5161 = mad(v5158, v5110, v5112);
                    float v5162 = mad(v5159, v5110, v5111);
                    float v5163 = mad(v5160, v5110, v5113);
                    v5166 = v5161;
                    v5167 = v5162;
                    v5168 = v5163;
                }
                v5170 = 1.0f;
                v5171 = v5167;
                v5172 = v5166;
                v5173 = v5168;
            } else {
                v5170 = v5109;
                v5171 = v5111;
                v5172 = v5112;
                v5173 = v5113;
            }
            bool v5174 = v4908 == 0u;
            bool v5175 = 1.0f > v5170;
            bool v5176 = select(v5174, false, v996);
            bool v5177 = select(v5175, v5176, true);
            float v5280, v5281, v5282, v5283;
            if (v5177) {
                v5280 = v5170;
                v5281 = v5171;
                v5282 = v5172;
                v5283 = v5173;
            } else {
                float3 v5180 = windData.Load<float3>((1072u + v4901));
                float v5185 = windData.Load<float>((1124u + v4901));
                float3 v5188 = windData.Load<float3>((1108u + v4901));
                float v5195 = v5185 * (v4922 - v5180.x);
                float v5196 = v5185 * (v4921 - v5180.y);
                float v5197 = v5185 * (v4920 - v5180.z);
                float v5198 = v5188.x * v5195;
                float v5199 = mad(v5195, v5188.x, -0.5f);
                float v5200 = mad(v5196, v5188.y, -0.5f);
                float v5201 = mad(v5197, v5188.z, -0.5f);
                float v5202 = v5188.y * v5196;
                float v5203 = v5188.z * v5197;
                bool v5211 = (abs(v5201) <= 0.5f) & ((abs(v5200) <= 0.5f) & (abs(v5199) <= 0.5f));
                if (v5211) {
                    float v5223 = max((asfloat((2147483647u & asuint(v5199)))), (asfloat((2147483647u & asuint(v5200)))));
                    uint v5227 = descriptors.Load((v4759 + 388u));
                    Texture3D<float4> v5232 = ResourceDescriptorHeap[(min((v5227 & 0xfffffffu), 999999u))];
                    float4 v5233 = v5232.SampleLevel(v104, float3(v5198, v5202, v5203), 0.0f);
                    float4 v5238 = windData.Load<float4>((840u + v4901));
                    float2 v5244 = windData.Load<float2>((856u + v4901));
                    float v5248 = windData.Load<float>((968u + v4901));
                    float v5253 = mad((v5244.y - v5244.x), (saturate((v5238.w * v4920))), v5244.x);
                    float v5255 = -v5253;
                    float v5256 = mad(v5255, v5238.z, v5172);
                    float v5258 = mad(v5255, v5238.y, v5171);
                    float v5260 = mad(v5255, v5238.x, v5173);
                    float v5261 = mad(v5255, v5238.z, v5233.z);
                    float v5262 = mad(v5255, v5238.y, v5233.y);
                    float v5263 = mad(v5255, v5238.x, v5233.x);
                    float v5273 = mad((mad((-v5261), v5248, v5256)), v5170, (mad(v5248, v5261, (v5238.z * v5253))));
                    float v5274 = mad((mad((-v5263), v5248, v5260)), v5170, (mad(v5248, v5263, (v5238.x * v5253))));
                    float v5275 = mad((mad((-v5262), v5248, v5258)), v5170, (mad(v5248, v5262, (v5238.y * v5253))));
                    float v5277 = saturate((-10.0f * (-0.5f + (max(v5223, (asfloat((2147483647u & asuint(v5201)))))))));
                    v5280 = v5277;
                    v5281 = v5275;
                    v5282 = v5273;
                    v5283 = v5274;
                } else {
                    v5280 = v5170;
                    v5281 = v5171;
                    v5282 = v5172;
                    v5283 = v5173;
                }
            }
            bool v5284 = 0.0f == v5110;
            bool v5285 = select(v5284, v5176, true);
            float v5931, v5932, v5933;
            if (v5285) {
                v5931 = v5281;
                v5932 = v5282;
                v5933 = v5283;
            } else {
                bool v5287 = 1.0f > v5280;
                bool v5288 = select(v5287, false, v4916);
                float v5560, v5561, v5562;
                if (v5288) {
                    v5560 = v5281;
                    v5561 = v5282;
                    v5562 = v5283;
                } else {
                    float4 v5291 = windData.Load<float4>((864u + v4901));
                    float3 v5296 = windData.Load<float3>((880u + v4901));
                    float v5304 = v5291.z * (v4922 - v5291.x);
                    float v5305 = v5296.z * (v4921 - v5296.y);
                    float v5307 = v5291.z * (v4921 - v5291.y);
                    uint v5309 = descriptors.Load((v4759 + 732u));
                    Texture2D<float4> v5314 = ResourceDescriptorHeap[(min((v5309 & 0xfffffffu), 999999u))];
                    float4 v5315 = v5314.SampleLevel(v106, float2((v5296.z * (v4922 - v5296.x)), v5305), 0.0f);
                    float3 v5320 = windData.Load<float3>((892u + v4901));
                    uint v5325 = windData.Load((964u + v4901));
                    bool v5327 = v5325 == 0u;
                    float v5328 = v5320.z * v5315.z;
                    float v5329 = v5320.y * v5315.y;
                    float v5330 = v5320.x * v5315.x;
                    float v5547, v5548, v5549, v5550, v5551, v5552;
                    if (v5327) {
                        v5547 = 0.0f;
                        v5548 = 0.0f;
                        v5549 = 0.0f;
                        v5550 = 0.0f;
                        v5551 = 0.0f;
                        v5552 = 0.0f;
                    } else {
                        uint v5336 = descriptors.Load((v4759 + 612u));
                        Texture2D<float4> v5341 = ResourceDescriptorHeap[(min((v5336 & 0xfffffffu), 999999u))];
                        float4 v5342 = v5341.SampleLevel(v106, float2(v5304, v5307), 0.0f);
                        float v5350 = v5291.w * mad(v5342.y, 2.0f, -1.0f);
                        float v5351 = v5291.w * mad(v5342.x, 2.0f, -1.0f);
                        float v5352 = mad(v5342.z, v5342.z, (mad(v5342.x, v5342.x, (v5342.y * v5342.y))));
                        bool v5353 = asfloat(0x3a83126fu) < v5352;
                        float v5355 = rsqrt((max(v5352, asfloat(0x00800000u))));
                        uint v5358 = 0u;
                        float v5359 = 0.0f;
                        float v5360 = 0.0f;
                        float v5361 = 0.0f;
                        float v5362 = 0.0f;
                        float v5363 = 0.0f;
                        float v5364 = 0.0f;
                        float v5522, v5533, v5537, v5538, v5539, v5540;
                        [loop] while (true) {
                            uint v5365 = v5358 * 60u;
                            uint v5367 = (viewBits >> 24u) & 12u;
                            uint v5370 = v5365 + v5367;
                            float4 v5442 = previousGusts.Load<float4>(v5370);
                            float4 v5448 = previousGusts.Load<float4>((v5370 + 32u));
                            float4 v5454 = previousGusts.Load<float4>((v5370 + 16u));
                            float2 v5460 = previousGusts.Load<float2>((v5370 + 52u));
                            float v5478 = v4921 - v5442.y;
                            float v5479 = v4922 - v5442.x;
                            float v5480 = v4920 - v5442.z;
                            float v5481 = v5478 + v5350;
                            float v5482 = v5479 + v5351;
                            float v5483 = v5454.x * v5481;
                            float v5484 = v5448.z * v5481;
                            float v5485 = mad(v5442.w, v5482, v5483);
                            float v5486 = mad(v5448.y, v5482, v5484);
                            float v5487 = -v5454.y;
                            float v5490 = mad(v5448.w, v5480, v5486);
                            float v5491 = v5460.x * (mad(v5487, v5480, (-v5485)));
                            float v5492 = v5460.x * v5490;
                            uint v5494 = descriptors.Load((v4759 + 724u));
                            Texture2D<float4> v5499 = ResourceDescriptorHeap[(min((v5494 & 0xfffffffu), 999999u))];
                            float4 v5500 = v5499.SampleLevel(v106, float2(v5492, v5491), 0.0f);
                            bool v5505 = v5174 | (!v996);
                            bool v5508 = v5353 & (select(v5287, v5505, (select(v4916, false, v5505))));
                            float v5515 = abs(v5454.z);
                            float v5516 = abs(v5364);
                            float v5518 = v5460.y * v5330;
                            float v5519 = v5460.y * v5329;
                            float v5520 = v5460.y * v5328;
                            uint v5521 = v5358 + 1u;
                            v5522 = select((v5515 > v5516), v5454.z, v5364);
                            float v5526 = abs(v5454.w);
                            float v5527 = abs(v5361);
                            v5533 = select((v5526 > v5527), v5454.w, v5361);
                            float v5534 = abs(v5448.x);
                            float v5535 = abs(v5360);
                            v5537 = max(v5363, ((v5518 * v5500.x) * (select(v5508, (v5355 * v5342.x), 0.0f))));
                            v5538 = max(v5362, ((v5519 * v5500.y) * (select(v5508, (v5355 * v5342.y), 0.0f))));
                            v5539 = max(v5359, ((v5520 * v5500.z) * (select(v5508, (v5355 * v5342.z), 0.0f))));
                            v5540 = select((v5534 > v5535), v5448.x, v5360);
                            bool v5543 = (v5521 >= v5325) | (v5521 >= 256u);
                            if (v5543) {
                                break;
                            } else {
                                v5358 = v5521;
                                v5359 = v5539;
                                v5360 = v5540;
                                v5361 = v5533;
                                v5362 = v5538;
                                v5363 = v5537;
                                v5364 = v5522;
                                continue;
                            }
                        }
                        v5547 = v5539;
                        v5548 = v5540;
                        v5549 = v5533;
                        v5550 = v5538;
                        v5551 = v5537;
                        v5552 = v5522;
                    }
                    float v5553 = v5550 + v5551;
                    float v5554 = v5553 + v5547;
                    float v5555 = mad(v5554, v5552, v5283);
                    float v5556 = mad(v5554, v5549, v5281);
                    float v5557 = mad(v5554, v5548, v5282);
                    v5560 = v5556;
                    v5561 = v5557;
                    v5562 = v5555;
                }
                if (v5287) {
                    uint v5566 = descriptors.Load((v4759 + 588u));
                    Texture2D<float4> v5571 = ResourceDescriptorHeap[(min((v5566 & 0xfffffffu), 999999u))];
                    uint4 v5572 = dimensions(v5571);
                    uint v5575 = v5572.x - 1u;
                    uint v5579 = ((v5575 >> 2u) & 0x3fffu) | ((v5572.y - 1u) << 14u);
                    float3 v5581 = windData.Load<float3>((916u + v4901));
                    float3 v5586 = windData.Load<float3>((936u + v4901));
                    float3 v5591 = windData.Load<float3>((948u + v4901));
                    uint v5598 = windData.Load((680u + v4901));
                    float v5602 = v5586.y * (v4922 - v5581.x);
                    float v5604 = mad((-(v4921 - v5581.y)), v5586.z, 1.0f);
                    uint v5605 = v5598 << 1u;
                    float4 v5606 = v5571.GatherRed(smp0, float2(v5602, v5604));
                    float4 v5619 = windData.Load<float4>((840u + v4901));
                    float2 v5625 = windData.Load<float2>((856u + v4901));
                    bool v5628 = v5598 >= v5605;
                    float v5630 = mad((float(int(((((v5575 & 3u) | (v5579 << 2u)) & 65535u) + 1u)))), v5602, -0.5f);
                    float v5631 = frac((mad((float(int((((v5579 >> 14u) & 0xffffu) + 1u)))), v5604, -0.5f)));
                    float v5633 = select((v5631 >= 1.0f), asfloat(0x3f7fffffu), v5631);
                    float v5634 = frac(v5630);
                    float v5636 = select((v5634 >= 1.0f), asfloat(0x3f7fffffu), v5634);
                    float v5638 = v5606.x - v5606.w;
                    float v5639 = v5606.z - v5606.w;
                    float v5649 = mad(v5639, v5636, v5606.w);
                    float v5653 = v5591.y + v5591.y;
                    float v5654 = mad((mad(v5591.z, v5606.y, (mad((-v5591.z), v5639, (-(v5591.z * v5606.x)))))), v5633, (v5591.z * v5639));
                    float v5657 = (v5591.x * -2.0f) * (mad((v5591.z * ((v5606.y - v5606.z) - v5638)), v5636, (v5591.z * v5638)));
                    float v5659 = v5653 * v5654;
                    float v5660 = v5653 * (v5591.x + v5591.x);
                    float v5667 = mad((v5625.y - v5625.x), (saturate((v5619.w * v4920))), v5625.x);
                    float v5668 = mad(v5586.x, (mad(((mad((v5606.y - v5606.x), v5636, v5606.x)) - v5649), v5633, v5649)), v5581.z);
                    float v5670 = v5619.x * v5667;
                    float v5671 = v5619.y * v5667;
                    float v5672 = v5619.z * v5667;
                    float v5673 = max((mad(v5660, v5660, (mad(v5659, v5659, (v5657 * v5657))))), asfloat(0x00800000u));
                    float v5674 = rsqrt(v5673);
                    float v5675 = v5659 * v5674;
                    float v5676 = v5657 * v5674;
                    float v5678 = v5674 * (-v5660);
                    float v5872, v5873, v5874;
                    if (v5628) {
                        v5872 = 0.0f;
                        v5873 = 0.0f;
                        v5874 = 0.0f;
                    } else {
                        float v5680 = v4920 - v5668;
                        float v5681 = v5668 - v4920;
                        uint v5683 = 0u;
                        uint v5684 = v5598;
                        float v5685 = 0.0f;
                        float v5686 = 0.0f;
                        float v5687 = 0.0f;
                        float v5863, v5864, v5865;
                        [loop] while (true) {
                            // This volume walk starts at a table index. Keep per-offset address clamps.
                            uint v5688 = v5684 * 144u;
                            uint v5691 = (viewBits >> 28u) & 12u;
                            uint v5692 = 0x7fffffc0u - v5691;
                            float4 v5695 = volumes.Load<float4>(((min((v5688 + 128u), v5692)) + v5691));
                            uint v5699 = asuint(v5695.z);
                            float3 v5704 = volumes.Load<float3>((min(v5688, v5692) + v5691));
                            float2 v5711 = volumes.Load<float2>(((min((v5688 + 24u), v5692)) + v5691));
                            float v5718 = mad((-(v4921 - v5704.y)), v5711.y, 1.0f);
                            float v5719 = v5695.y * (v4920 - v5704.z);
                            Texture2D<float4> v5724 = ResourceDescriptorHeap[textureSlot(asuint(v5695.w))];
                            float4 v5725 = v5724.SampleLevel(v104, float2((v5711.x * (v4922 - v5704.x)), v5718), v5719);
                            float3 v5733 = volumes.Load<float3>(((min((v5688 + 64u), v5692)) + v5691));
                            float3 v5740 = volumes.Load<float3>(((min((v5688 + 80u), v5692)) + v5691));
                            float3 v5747 = volumes.Load<float3>(((min((v5688 + 112u), v5692)) + v5691));
                            float3 v5753 = volumes.Load<float3>(((min((v5688 + 96u), v5692)) + v5691));
                            bool v5759 = v5699 != 1u;
                            float2 v5762 = volumes.Load<float2>(((min((v5688 + 52u), v5692)) + v5691));
                            float v5768 = volumes.Load<float>(((min((v5688 + 60u), v5692)) + v5691));
                            float2 v5772 = volumes.Load<float2>(((min((v5688 + 36u), v5692)) + v5691));
                            float v5778 = volumes.Load<float>(((min((v5688 + 44u), v5692)) + v5691));
                            float v5783 = volumes.Load<float>(((min((v5688 + 48u), v5692)) + v5691));
                            float v5794 = mad((saturate(((v5725.y - v5733.y) * v5740.y))), v5747.y, v5753.y);
                            float v5795 = mad((saturate(((v5725.z - v5733.z) * v5740.z))), v5747.z, v5753.z);
                            float v5796 = mad((saturate(((v5725.x - v5733.x) * v5740.x))), v5747.x, v5753.x);
                            float v5835, v5836, v5837;
                            if (v5759) {
                                bool v5813 = v5699 != 2u;
                                if (v5813) {
                                    v5835 = v5794;
                                    v5836 = v5796;
                                    v5837 = v5795;
                                } else {
                                    float v5817 = mad(v5795, v5795, (mad(v5796, v5796, (v5794 * v5794))));
                                    float v5823 = select(((asfloat(0x38d1b717u) < v5817) & (v5174 | (!v996))), rsqrt(v5817), 0.0f);
                                    v5835 = (select((v5794 == 0.0f), 0.0f, (v5823 * v5794)));
                                    v5836 = (select((v5796 == 0.0f), 0.0f, (v5823 * v5796)));
                                    v5837 = (select((v5795 == 0.0f), 0.0f, (v5823 * v5795)));
                                }
                            } else {
                                float v5799 = mad(v5796, v5796, (v5794 * v5794));
                                float v5805 = select(((asfloat(0x38d1b717u) < v5799) & (v5174 | (!v996))), rsqrt(v5799), 0.0f);
                                v5835 = (select((v5794 == 0.0f), 0.0f, (v5805 * v5794)));
                                v5836 = (select((v5796 == 0.0f), 0.0f, (v5805 * v5796)));
                                v5837 = v5795;
                            }
                            float v5840 = v5778 * v5837;
                            uint v5841 = v5684 + 1u;
                            float v5843 = saturate(((v5680 - v5762.y) * v5768));
                            float v5845 = saturate(((v5783 + v5681) * v5762.x));
                            bool v5852 = v5174 | (!v996);
                            float v5858 = v5695.x * (select(((1.0f > v5843) & v5852), 1.0f, 0.0f));
                            float v5860 = select(((0.0f < v5843) & v5852), (v5772.y * v5843), (v5772.x * v5845));
                            float v5861 = v5860 * v5836;
                            float v5862 = v5860 * v5835;
                            v5863 = mad((v5840 * (1.0f - max(v5843, v5845))), v5858, v5685);
                            v5864 = mad(v5861, v5858, v5687);
                            v5865 = mad(v5862, v5858, v5686);
                            uint v5866 = v5683 + 1u;
                            bool v5868 = (v5841 == v5605) | (v5866 >= 256u);
                            if (v5868) {
                                break;
                            } else {
                                v5683 = v5866;
                                v5684 = v5841;
                                v5685 = v5863;
                                v5686 = v5865;
                                v5687 = v5864;
                                continue;
                            }
                        }
                        v5872 = v5863;
                        v5873 = v5865;
                        v5874 = v5864;
                    }
                    float v5875 = v5873 + v5671;
                    float v5876 = v5874 + v5670;
                    float v5877 = v5872 + v5672;
                    float v5881 = -(mad(v5678, v5877, (mad(v5675, v5876, (v5676 * v5875)))));
                    float v5882 = mad(v5676, v5881, v5875);
                    float v5883 = mad(v5675, v5881, v5876);
                    float v5884 = mad(v5678, v5881, v5877);
                    float v5887 = mad(v5884, v5884, (mad(v5883, v5883, (v5882 * v5882))));
                    bool v5891 = (asfloat(0x3a83126fu) < v5887) & (v5174 | (!v996));
                    float v5894 = rsqrt((max(v5887, asfloat(0x00800000u))));
                    float v5900 = sqrt((mad(v5877, v5877, (mad(v5875, v5875, (v5876 * v5876))))));
                    float3 v5912 = windData.Load<float3>((904u + v4901));
                    float v5919 = v5912.z * (saturate(((v5912.x + (v5668 - v4920)) * v5912.y)));
                    float v5920 = mad(v5919, ((select(v5891, ((v5894 * v5884) * v5900), 0.0f)) - v5877), v5877);
                    float v5921 = mad(v5919, ((select(v5891, ((v5894 * v5882) * v5900), 0.0f)) - v5875), v5875);
                    float v5922 = mad(v5919, ((select(v5891, ((v5894 * v5883) * v5900), 0.0f)) - v5876), v5876);
                    float v5923 = v5561 - v5920;
                    float v5924 = v5560 - v5921;
                    float v5925 = v5562 - v5922;
                    float v5926 = mad(v5923, v5280, v5920);
                    float v5927 = mad(v5924, v5280, v5921);
                    float v5928 = mad(v5925, v5280, v5922);
                    v5931 = v5927;
                    v5932 = v5926;
                    v5933 = v5928;
                } else {
                    v5931 = v5560;
                    v5932 = v5561;
                    v5933 = v5562;
                }
            }
            uint v5935 = (v4736 & 16777215u) * 12616645u + 1013904223u;
            uint v5939 = v5935 & 16777215u;
            uint v5941 = 12616645u * v5939 + 1013904223u;
            uint v5946 = 12616645u * ((v5939 * 12616645u + 1289706101u) & 16777215u) + 1013904223u;
            float v5947 = mad(v789.z, v789.z, (mad(v789.x, v789.x, (v789.y * v789.y))));
            float v5948 = mad(v782.z, v782.z, (mad(v782.x, v782.x, (v782.y * v782.y))));
            float v5949 = mad(v804.z, v804.z, (mad(v804.x, v804.x, (v804.y * v804.y))));
            uint v5951 = v5946 & 16777215u;
            uint v5952 = (v5941 & 16777215u) * v5951 + v5935;
            uint v5953 = v858 * 80u;
            uint v5955 = descriptors.Load(v4741);
            uint v5963 = buf(v5955).base;
            uint v5964 = 0x7fffffc0u - v5963;
            ByteAddressBuffer v5968 = ResourceDescriptorHeap[buf(v5955).slot];
            float3 v5970 = v5968.Load<float3>(((min((v5953 + 56u), v5964)) + v5963));
            float3 v5977 = v5968.Load<float3>(((min((v5953 + 68u), v5964)) + v5963));
            uint v5983 = v5968.Load((min(v5953, v5964) + v5963));
            uint v5988 = v5968.Load(((min((v5953 + 12u), v5964)) + v5963));
            uint v5993 = v5968.Load(((min((v5953 + 16u), v5964)) + v5963));
            uint v5998 = v5968.Load(((min((v5953 + 20u), v5964)) + v5963));
            uint v6003 = v5968.Load(((min((v5953 + 24u), v5964)) + v5963));
            float v6006 = windData.Load<float>((960u + v4901));
            uint v6008 = v5952 & 16777215u;
            uint v6009 = v6008 * v5951 + v5941;
            float v6011 = rsqrt(v5947);
            bool v6012 = 0.0f < v5947;
            bool v6013 = 0.0f < v5948;
            uint v6015 = v6008 * (v6009 & 16777215u) + v5946;
            uint v6016 = v6009 >> 12u;
            float v6017 = rsqrt(v5948);
            bool v6019 = 0.0f < v5949;
            uint v6021 = v6016 ^ v6009;
            float v6022 = rsqrt(v5949);
            uint v6023 = (v6015 >> 12u) ^ v6015;
            float v6024 = v6006 * v5933;
            uint v6025 = v6023 & 16777215u;
            float v6027 = v6006 * v5931;
            float v6028 = v6006 * v5932;
            uint v6032 = (v6021 * v6025 + ((v5952 >> 12u) ^ v5952)) & 16777215u;
            uint v6037 = (v6032 * v6025 + v6021) & 16777215u;
            float v6039 = mad(v789.z, v6028, (mad(v789.y, v6027, (v6024 * v789.x))));
            float v6040 = mad(v782.z, v6028, (mad(v782.y, v6027, (v6024 * v782.x))));
            float v6041 = mad(v804.z, v6028, (mad(v804.y, v6027, (v6024 * v804.x))));
            float v6049 = float((16777215u & (v6032 * v6037 + v6023)));
            float v6050 = v441 - v5970.y;
            float v6051 = v442 - v5970.x;
            float v6052 = select(v6012, (select((v6039 == 0.0f), 0.0f, (v6011 * v6039))), 0.0f);
            float v6053 = v440 - v5970.z;
            float v6054 = select(v6013, (select((v6040 == 0.0f), 0.0f, (v6017 * v6040))), 0.0f);
            uint v6059 = v5983 & 255u;
            bool v6060 = v6059 == 0u;
            float v6062 = select(v6019, (select((v6041 == 0.0f), 0.0f, (v6022 * v6041))), 0.0f);
            uint v6064 = asuint((asfloat(0x33800000u) * v6049));
            float v6065 = mad(v6053, v5977.z, (mad(v6051, v5977.x, (v6050 * v5977.y))));
            float v6079, v6080, v6081, v6083, v6084, v6085, v6086, v6087;
            float v6088, v6089, v6090, v6091, v6092, v6093, v6094;
            uint v6082, v6095;
            if (v6060) {
                float v6070 = mad(v6062, v6062, (mad(v6054, v6054, (v6052 * v6052))));
                float v6072 = rsqrt((max(v6070, asfloat(0x00800000u))));
                v6079 = 0.0f;
                v6080 = 0.0f;
                v6081 = 0.0f;
                v6082 = (asuint(sqrt(v6070)));
                v6083 = (v6062 * v6072);
                v6084 = (v6054 * v6072);
                v6085 = (v6052 * v6072);
                v6086 = 0.0f;
                v6087 = 1.0f;
                v6088 = 0.0f;
                v6089 = 1.0f;
                v6090 = 1.0f;
                v6091 = 0.0f;
                v6092 = 0.0f;
                v6093 = 0.0f;
                v6094 = 0.0f;
                v6095 = v6064;
            } else {
                v6079 = v6049;
                v6080 = v4817;
                v6081 = v6053;
                v6082 = v6016;
                v6083 = v6062;
                v6084 = v6054;
                v6085 = v6052;
                v6086 = v5977.x;
                v6087 = v5977.y;
                v6088 = v5977.z;
                v6089 = v4698;
                v6090 = v4699;
                v6091 = v4700;
                v6092 = v4701;
                v6093 = v4702;
                v6094 = v4703;
                v6095 = v4704;
            }
            float v6096 = float(v6037);
            float v6097 = float(v6032);
            float v6098 = 1.0f - v4817;
            float v6505, v6506, v6507, v6509, v6510, v6511, v6512, v6513;
            float v6514, v6515, v6516, v6517, v6518, v6519, v6520;
            uint v6508, v6521;
            if (v6060) {
                v6505 = v6079;
                v6506 = v6080;
                v6507 = v6081;
                v6508 = v6082;
                v6509 = v6083;
                v6510 = v6084;
                v6511 = v6085;
                v6512 = v6086;
                v6513 = v6087;
                v6514 = v6088;
                v6515 = v6089;
                v6516 = v6090;
                v6517 = v6091;
                v6518 = v6092;
                v6519 = v6093;
                v6520 = v6094;
                v6521 = v6095;
            } else {
                float v6100 = v6085 * v6085;
                float v6101 = f16tof32(v5988);
                float v6102 = mad(v6084, v6084, v6100);
                float v6103 = mad(v6083, v6083, v6102);
                float v6105 = rsqrt((max(v6103, asfloat(0x00800000u))));
                uint2 v6109 = v5968.Load2(((min((v5953 + 4u), v5964)) + v5963));
                float v6112 = sqrt(v6103);
                float v6113 = v6083 * v6105;
                float v6114 = v6084 * v6105;
                float v6115 = v6085 * v6105;
                bool v6116 = asfloat(0x38d1b717u) < v6112;
                uint v6118 = 0u;
                uint v6119 = 0u;
                float v6120 = 0.0f;
                float v6121 = 0.0f;
                float v6122 = 0.0f;
                uint v6123 = v6109.x;
                float v6124 = 0.0f;
                float v6125 = 1.0f;
                float v6126 = 0.0f;
                float v6127 = 1.0f;
                float v6128 = 1.0f;
                float v6129 = 0.0f;
                float v6130 = 0.0f;
                float v6131 = 0.0f;
                float v6132 = 0.0f;
                uint v6133 = v6064;
                uint v6305;
                float v6447, v6448, v6452, v6480, v6487, v6488, v6489, v6490;
                float v6491, v6493, v6494, v6495;
                [loop] while (true) {
                    uint v6134 = 255u & v6123;
                    uint v6135 = v6119 + 1u;
                    uint v6136 = v6134 * 80u;
                    uint4 v6138 = v5968.Load4((v6136 + v5963));
                    float4 v6143 = v5968.Load<float4>(((v6136 + 16u) + v5963));
                    float3 v6150 = v5968.Load<float3>(((v6136 + 32u) + v5963));
                    float3 v6156 = v5968.Load<float3>(((v6136 + 44u) + v5963));
                    bool v6160 = int(v6135) < int(v6059);
                    uint v6174;
                    float v6175;
                    if (v6160) {
                        uint v6163 = v6123 >> 8u;
                        uint v6165 = select((v6135 == 4u), v6109.y, v6163);
                        uint v6170 = v5968.Load(((((255u & v6165) * 80u) + 12u) + v5963));
                        v6174 = v6165;
                        v6175 = f16tof32(v6170);
                    } else {
                        v6174 = v6123;
                        v6175 = v6101;
                    }
                    uint v6176 = asuint(v6143.x);
                    uint v6177 = asuint(v6143.y);
                    uint v6178 = asuint(v6143.z);
                    uint v6179 = v6133 + v6134;
                    bool v6180 = v6119 == 0u;
                    float v6183 = f16tof32(v6176);
                    float v6185 = v6112 - v6183;
                    uint v6187 = 12616645u * (v6179 & 16777215u) + 1013904223u;
                    uint v6190 = 12616645u * (v6187 & 16777215u) + 1013904223u;
                    uint v6197 = 12616645u * (v6190 & 16777215u) + v6187;
                    float v6200 = select((v6185 == 0.0f), 0.0f, (v6185 * (1.0f / ((f16tof32((v6176 >> 16u))) - v6183))));
                    uint v6205 = 12616645u * (v6197 & 16777215u) + v6190;
                    uint v6208 = descriptors.Load((v4759 + 220u));
                    ByteAddressBuffer v6216 = ResourceDescriptorHeap[buf(v6208).slot];
                    float v6221 = v6216.Load<float>((1548u + (buf(v6208).base)));
                    float v6224 = v6150.x * v6132;
                    float v6227 = v6150.x * v6125;
                    uint v6228 = 28u & (v6138.x >> 6u);
                    float v6229 = v6150.x * v6124;
                    uint v6230 = (v6205 >> 12u) ^ v6205;
                    float v6231 = mad(v6150.y, v6128, v6224);
                    float v6232 = v6156.x * v6125;
                    float v6233 = v6156.x * v6132;
                    uint v6235 = 12616645u * (v6230 & 16777215u) + ((v6197 >> 12u) ^ v6197);
                    uint v6237 = maps.x;
                    Texture1D<float4> v6242 = ResourceDescriptorHeap[(min((v6237 & 0xfffffffu), 999999u))];
                    float4 v6243 = v6242.SampleLevel(v97, saturate(v6200), 0.0f);
                    float v6245 = v6156.x * v6124;
                    float v6246 = mad(v6150.y, v6129, v6227);
                    uint v6249 = 12616645u * (v6235 & 16777215u) + v6230;
                    float v6250 = v6221 * asfloat(0x3e22f983u);
                    float v6251 = mad(v6156.y, v6129, v6232);
                    float v6252 = mad(v6150.y, v6131, v6229);
                    float v6256 = (f16tof32(v6177) * asfloat(0x3c23d70au)) * v6250;
                    float v6257 = ((f16tof32((v6177 >> 16u))) * asfloat(0x3c23d70au)) * v6250;
                    uint v6258 = ((v6235 >> 12u) ^ v6235) & 16777215u;
                    uint v6259 = 12616645u * v6258 + 1013904223u;
                    float v6261 = mad(v6156.y, v6128, v6233);
                    float v6262 = mad(v6156.y, v6131, v6245);
                    uint v6264 = 12616645u * (v6259 & 16777215u) + 1013904223u;
                    float v6269 = (f16tof32((v6138.w >> 16u))) * v4861;
                    float v6270 = mad(v6150.z, v6130, v6231);
                    uint v6272 = 12616645u * (v6264 & 16777215u) + v6259;
                    float v6276 = v6175 * v6175;
                    uint v6278 = 12616645u * (v6272 & 16777215u) + v6264;
                    float v6279 = asfloat(0x33800000u) * (float(v6258) + v6097);
                    float v6281 = asfloat(0x33800000u) * ((float(((16777215u & v6249) ^ (v6249 >> 12u)))) + v6096);
                    float v6284 = f16tof32(v6178);
                    float v6287 = mad(v6150.z, v6126, v6246);
                    float v6289 = mad(v6156.z, v6127, v6262);
                    float v6290 = mad(v6156.z, v6130, v6261);
                    uint v6291 = (v6278 >> 12u) ^ v6278;
                    float v6292 = mad(v6150.z, v6127, v6252);
                    float v6293 = mad(v6156.z, v6126, v6251);
                    uint v6297 = 12616645u * (v6291 & 16777215u) + ((v6272 >> 12u) ^ v6272);
                    uint v6301 = 12616645u * (v6297 & 16777215u) + v6291;
                    v6305 = (v6297 >> 12u) ^ v6297;
                    float v6310 = mad(asfloat(0x34000000u), (float(((16777215u & v6301) ^ (v6301 >> 12u)))), -1.0f);
                    float v6311 = mad(asfloat(0x34000000u), (float((16777215u & v6305))), -1.0f);
                    float v6315 = rsqrt((max((mad(v6311, v6311, (v6310 * v6310))), asfloat(0x00800000u))));
                    float v6316 = v6311 * v6315;
                    float v6317 = v6310 * v6315;
                    uint v6323 = descriptors.Load((v4759 + 480u));
                    Texture2D<float4> v6328 = ResourceDescriptorHeap[(min((v6323 & 0xfffffffu), 999999u))];
                    float4 v6329 = v6328.SampleLevel(v114, float2(mad(v6256, v6316, v6279), mad(v6256, v6317, v6281)), 0.0f);
                    float4 v6332 = v6328.SampleLevel(v114, float2(mad(v6257, v6316, v6279), mad(v6257, v6317, v6281)), 0.0f);
                    float v6350 = select(v6116, v6114, 0.0f);
                    float v6353 = select(v6116, v6115, 0.0f);
                    float v6356 = select(v6116, v6113, 0.0f);
                    float v6359 = v6269 * v6243.x;
                    float v6360 = mad(v6359, ((f16tof32((v6178 >> 16u))) - v6284), v6284);
                    float v6361 = v6359 * v6143.w;
                    float v6369 = asfloat((coefficients[((v6228 + 64u) >> 2u)]));
                    float v6374 = (mad(v6276, (asfloat((coefficients[((v6228 + 96u) >> 2u)]))), v6369)) * v6175;
                    float v6375 = (mad(((v6332.x - v6329.x) * 2.0f), v6359, mad(v6329.x, 2.0f, -1.0f))) * v6360;
                    float v6376 = (mad(((v6332.y - v6329.y) * 2.0f), v6359, mad(v6329.y, 2.0f, -1.0f))) * v6360;
                    float v6378 = v6276 * (asfloat((coefficients[(v6228 >> 2u)])));
                    float v6379 = v6374 * (1.0f / (max(asfloat(0x38d1b717u), (f16tof32((v6138.x >> 16u))))));
                    float v6380 = mad((mad(v6292, v6356, (mad(v6287, v6353, (v6270 * v6350))))), v6361, v6375);
                    float v6381 = mad((mad(v6289, v6356, (mad(v6293, v6353, (v6290 * v6350))))), v6361, v6376);
                    float v6383 = mad((asfloat((coefficients[((v6228 + 32u) >> 2u)]))), (v6276 * v6276), v6378);
                    float v6385 = mad(v6293, v6292, (-(v6289 * v6287)));
                    float v6387 = mad(v6289, v6270, (-(v6290 * v6292)));
                    float v6388 = v6379 * v6380;
                    float v6389 = v6379 * v6381;
                    float v6390 = v6383 * v6380;
                    float v6392 = mad(v6290, v6287, (-(v6293 * v6270)));
                    float v6393 = v6383 * v6381;
                    float v6394 = -v6388;
                    float v6395 = mad(v6385, v6394, v6270);
                    float v6396 = mad(v6388, v6388, 1.0f);
                    float v6398 = mad(v6389, v6389, 1.0f);
                    float v6400 = mad(v6387, v6394, v6287);
                    float v6404 = rsqrt(v6396);
                    float v6406 = mad(v6392, v6394, v6292);
                    float v6408 = -v6389;
                    float v6409 = mad(v6385, v6408, v6290);
                    float v6412 = mad(v6387, v6408, v6293);
                    float v6413 = mad(v6392, v6408, v6289);
                    float v6416 = mad(v6389, v6293, mad(v6388, v6287, v6387));
                    float v6419 = mad(v6389, v6289, mad(v6388, v6292, v6392));
                    float v6420 = rsqrt(v6398);
                    float v6424 = mad(v6389, v6290, mad(v6388, v6270, v6385));
                    float v6434 = max((mad(v6406, v6406, (mad(v6400, v6400, (v6395 * v6395))))), asfloat(0x00800000u));
                    float v6435 = rsqrt(v6434);
                    float v6436 = (select((v6390 == 0.0f), 0.0f, (v6390 * (1.0f / v6388)))) * (-1.0f + sqrt(v6396));
                    float v6445 = (select((v6393 == 0.0f), 0.0f, (v6393 * (1.0f / v6389)))) * (-1.0f + sqrt(v6398));
                    v6447 = v6435 * v6395;
                    v6448 = v6435 * v6406;
                    float v6449 = select((asfloat(0x3a83126fu) < abs(v6388)), v6436, 0.0f);
                    float v6451 = mad(v6449, v6385, (-(v6390 * v6270)));
                    v6452 = v6435 * v6400;
                    float v6454 = mad(v6449, v6387, (-(v6390 * v6287)));
                    float v6456 = mad(v6449, v6392, (-(v6390 * v6292)));
                    float v6457 = max((mad(v6413, v6413, (mad(v6412, v6412, (v6409 * v6409))))), asfloat(0x00800000u));
                    float v6458 = rsqrt(v6457);
                    float v6459 = select((asfloat(0x3a83126fu) < abs(v6389)), v6445, 0.0f);
                    float v6469 = max((mad(v6419, v6419, (mad(v6416, v6416, (v6424 * v6424))))), asfloat(0x00800000u));
                    float v6470 = rsqrt(v6469);
                    float v6478 = -(select((v6454 == 0.0f), 0.0f, (v6454 * v6404)));
                    v6480 = v6458 * v6412;
                    float v6482 = -(select((v6451 == 0.0f), 0.0f, (v6451 * v6404)));
                    float v6485 = -(select((v6456 == 0.0f), 0.0f, (v6456 * v6404)));
                    v6487 = v6458 * v6409;
                    v6488 = v6458 * v6413;
                    v6489 = v6470 * v6416;
                    v6490 = v6470 * v6424;
                    v6491 = v6470 * v6419;
                    float v6492 = select(v6180, v6098, 1.0f);
                    v6493 = mad((mad((-(mad(v6459, v6387, (-(v6393 * v6293))))), v6420, v6478)), v6492, v6122);
                    v6494 = mad((mad((-(mad(v6459, v6385, (-(v6393 * v6290))))), v6420, v6482)), v6492, v6121);
                    v6495 = mad((mad((-(mad(v6459, v6392, (-(v6393 * v6289))))), v6420, v6485)), v6492, v6120);
                    bool v6496 = v6135 == v6059;
                    if (v6496) {
                        break;
                    } else {
                        uint v6498 = v6118 + 1u;
                        bool v6499 = v6498 < 256u;
                        if (v6499) {
                            v6118 = v6498;
                            v6119 = v6135;
                            v6120 = v6495;
                            v6121 = v6494;
                            v6122 = v6493;
                            v6123 = v6174;
                            v6124 = v6448;
                            v6125 = v6452;
                            v6126 = v6489;
                            v6127 = v6491;
                            v6128 = v6487;
                            v6129 = v6480;
                            v6130 = v6490;
                            v6131 = v6488;
                            v6132 = v6447;
                            v6133 = v6305;
                            continue;
                        } else {
                            return;
                        }
                    }
                }
                v6505 = v6495;
                v6506 = v6494;
                v6507 = v6493;
                v6508 = asuint(v6112);
                v6509 = v6113;
                v6510 = v6114;
                v6511 = v6115;
                v6512 = v6448;
                v6513 = v6452;
                v6514 = v6489;
                v6515 = v6491;
                v6516 = v6487;
                v6517 = v6480;
                v6518 = v6490;
                v6519 = v6488;
                v6520 = v6447;
                v6521 = v6305;
            }
            float v6531 = saturate(v6065);
            float3 v6532 = v5968.Load<float3>(((min((v5953 + 44u), v5964)) + v5963));
            float v6536 = v5968.Load<float>(((min((v5953 + 28u), v5964)) + v5963));
            float3 v6538 = v5968.Load<float3>(((min((v5953 + 32u), v5964)) + v5963));
            uint v6542 = v6521 + v858;
            float v6543 = asfloat(v6508);
            float v6544 = f16tof32(v5993);
            float v6545 = v6543 - v6544;
            uint v6547 = 12616645u * (v6542 & 16777215u) + 1013904223u;
            uint v6549 = 12616645u * (v6547 & 16777215u) + 1013904223u;
            uint v6551 = 12616645u * (v6549 & 16777215u) + v6547;
            uint v6553 = 12616645u * (v6551 & 16777215u) + v6549;
            uint v6557 = (v6553 >> 12u) ^ v6553;
            uint v6559 = 12616645u * (v6557 & 16777215u) + ((v6551 >> 12u) ^ v6551);
            uint v6562 = 12616645u * (v6559 & 16777215u) + v6557;
            uint v6567 = ((v6559 >> 12u) ^ v6559) & 16777215u;
            uint v6568 = 12616645u * v6567 + 1013904223u;
            uint v6571 = 12616645u * (v6568 & 16777215u) + 1013904223u;
            uint v6573 = descriptors.Load((v4759 + 220u));
            ByteAddressBuffer v6581 = ResourceDescriptorHeap[buf(v6573).slot];
            uint v6584 = buf(v6573).base;
            float v6586 = v6581.Load<float>((1548u + v6584));
            uint v6589 = 12616645u * (v6571 & 16777215u) + v6568;
            uint v6591 = 12616645u * (v6589 & 16777215u) + v6571;
            uint v6595 = (v6591 >> 12u) ^ v6591;
            float v6596 = v6586 * asfloat(0x3e22f983u);
            uint v6598 = 12616645u * (v6595 & 16777215u) + ((v6589 >> 12u) ^ v6589);
            uint v6599 = v6598 & 16777215u;
            uint v6600 = 12616645u * v6599 + v6595;
            float v6610 = mad(asfloat(0x34000000u), (float((v6599 ^ (v6598 >> 12u)))), -1.0f);
            float v6612 = mad(asfloat(0x34000000u), (float(((16777215u & v6600) ^ (v6600 >> 12u)))), -1.0f);
            float v6624 = rsqrt((max((mad(v6610, v6610, (v6612 * v6612))), asfloat(0x00800000u))));
            float v6626 = v6612 * v6624;
            float v6627 = v6610 * v6624;
            float v6630 = select((v6545 == 0.0f), 0.0f, (v6545 * (1.0f / ((f16tof32((v5993 >> 16u))) - v6544))));
            uint v6633 = maps.x;
            Texture1D<float4> v6638 = ResourceDescriptorHeap[(min((v6633 & 0xfffffffu), 999999u))];
            float4 v6639 = v6638.SampleLevel(v97, saturate(v6630), 0.0f);
            float v6645 = (f16tof32((v5988 >> 16u))) * v4861;
            float v6646 = (f16tof32(v5998) * asfloat(0x3c23d70au)) * v6596;
            float v6647 = asfloat(0x33800000u) * (float(v6567) + v6097);
            float v6648 = asfloat(0x33800000u) * ((float(((16777215u & v6562) ^ (v6562 >> 12u)))) + v6096);
            float v6649 = ((f16tof32((v5998 >> 16u))) * asfloat(0x3c23d70au)) * v6596;
            float v6650 = v6645 * v6639.x;
            uint v6656 = descriptors.Load((v4759 + 480u));
            Texture2D<float4> v6661 = ResourceDescriptorHeap[(min((v6656 & 0xfffffffu), 999999u))];
            float4 v6662 = v6661.SampleLevel(v114, float2(mad(v6646, v6627, v6647), mad(v6646, v6626, v6648)), 0.0f);
            float4 v6667 = v6661.SampleLevel(v114, float2(mad(v6649, v6627, v6647), mad(v6649, v6626, v6648)), 0.0f);
            float v6674 = v6512 * v6538.x;
            float v6675 = v6512 * v6532.x;
            bool v6676 = asfloat(0x38d1b717u) < v6543;
            float v6678 = v6513 * v6538.x;
            float v6680 = v6520 * v6538.x;
            float v6681 = mad(v6538.y, v6519, v6674);
            float v6682 = mad(v6532.y, v6519, v6675);
            float v6683 = mad(v6538.y, v6517, v6678);
            float v6685 = mad(v6538.y, v6516, v6680);
            float v6686 = mad(v6538.z, v6515, v6681);
            float v6687 = mad(v6532.z, v6515, v6682);
            float v6688 = mad(v6538.z, v6514, v6683);
            uint v6689 = 28u & (v5983 >> 6u);
            float v6690 = mad(v6538.z, v6518, v6685);
            float v6691 = v6513 * v6532.x;
            float v6692 = v6520 * v6532.x;
            float v6693 = v6650 * v6536;
            float v6694 = mad(v6532.y, v6517, v6691);
            float v6695 = mad(v6532.y, v6516, v6692);
            float v6696 = select(v6676, v6510, 0.0f);
            float v6697 = mad(v6532.z, v6514, v6694);
            float v6698 = mad(v6532.z, v6518, v6695);
            float v6699 = select(v6676, v6509, 0.0f);
            float v6702 = mad(v6687, v6690, (-(v6698 * v6686)));
            float v6705 = mad(v6697, v6686, (-(v6687 * v6688)));
            float v6708 = mad(v6698, v6688, (-(v6697 * v6690)));
            float v6711 = f16tof32(v6003);
            float v6713 = mad(v6650, ((f16tof32((v6003 >> 16u))) - v6711), v6711);
            float v6714 = select(v6676, v6511, 0.0f);
            float v6715 = (mad(((v6667.x - v6662.x) * 2.0f), v6650, mad(v6662.x, 2.0f, -1.0f))) * v6713;
            float v6716 = (mad(((v6667.y - v6662.y) * 2.0f), v6650, mad(v6662.y, 2.0f, -1.0f))) * v6713;
            float v6723 = mad((mad(v6686, v6699, (mad(v6688, v6714, (v6690 * v6696))))), v6693, v6715);
            float v6724 = mad((mad(v6687, v6699, (mad(v6697, v6714, (v6698 * v6696))))), v6693, v6716);
            float v6740 = v6531 * v6531;
            float v6743 = v6740 * (asfloat((coefficients[(v6689 >> 2u)])));
            float v6745 = mad((asfloat((coefficients[((v6689 + 32u) >> 2u)]))), (v6740 * v6740), v6743);
            float v6747 = asfloat((coefficients[((v6689 + 64u) >> 2u)]));
            float v6750 = v6745 * v6723;
            float v6751 = v6745 * v6724;
            float v6753 = 1.0f / (max(asfloat(0x38d1b717u), (f16tof32((v5983 >> 16u)))));
            float v6754 = ((mad(v6740, (asfloat((coefficients[((v6689 + 96u) >> 2u)]))), v6747)) * v6531) * v6753;
            float v6755 = v6754 * v6723;
            float v6756 = v6754 * v6724;
            float v6757 = mad(v6755, v6755, 1.0f);
            float v6758 = mad(v6756, v6756, 1.0f);
            float v6765 = rsqrt(v6757);
            float v6773 = rsqrt(v6758);
            float v6776 = (select((v6750 == 0.0f), 0.0f, (v6750 * (1.0f / v6755)))) * (-1.0f + sqrt(v6757));
            float v6780 = (select((v6751 == 0.0f), 0.0f, (v6751 * (1.0f / v6756)))) * (-1.0f + sqrt(v6758));
            float v6781 = select((asfloat(0x3a83126fu) < abs(v6755)), v6776, 0.0f);
            float v6783 = mad(v6781, v6702, (-(v6750 * v6688)));
            float v6786 = select((asfloat(0x3a83126fu) < abs(v6756)), v6780, 0.0f);
            float v6790 = mad(v6781, v6705, (-(v6750 * v6690)));
            float v6792 = mad(v6781, v6708, (-(v6750 * v6686)));
            float v6809 = -(select((v6790 == 0.0f), 0.0f, (v6790 * v6765)));
            float v6812 = -(select((v6783 == 0.0f), 0.0f, (v6783 * v6765)));
            float v6815 = -(select((v6792 == 0.0f), 0.0f, (v6792 * v6765)));
            float v6817 = select(v6060, v6098, 1.0f);
            float v6818 = mad((mad((-(mad(v6786, v6705, (-(v6751 * v6698))))), v6773, v6809)), v6817, v6506);
            float v6819 = mad((mad((-(mad(v6786, v6702, (-(v6751 * v6697))))), v6773, v6812)), v6817, v6507);
            float v6820 = mad((mad((-(mad(v6786, v6708, (-(v6751 * v6687))))), v6773, v6815)), v6817, v6505);
            bool v6821 = 1.0f > v4861;
            if (v6821) {
                float v6826 = mad(v4910, v804.x, v863) - v4754.x;
                float v6828 = mad(v4910, v804.y, v862) - v4754.y;
                float v6830 = mad(v4910, v804.z, v853) - v4754.z;
                float v6832 = windData.Load<float>((92u + v4901));
                uint v6835 = windData.Load((140u + v4901));
                float v6837 = v6832 * v993;
                bool v6839 = ((v6835 >> 2u) & 0x1u) == 1u;
                uint v6840 = (v6835 >> 1u) & 0x1u;
                float v7032, v7033, v7034, v7035, v7036;
                if (v4923) {
                    v7032 = 0.0f;
                    v7033 = 0.0f;
                    v7034 = 0.0f;
                    v7035 = 0.0f;
                    v7036 = 0.0f;
                } else {
                    if (v6839) {
                        float3 v6962 = windData.Load<float3>((488u + v4901));
                        float3 v6967 = windData.Load<float3>((524u + v4901));
                        float v6972 = windData.Load<float>((540u + v4901));
                        float v6977 = v6967.x * (v6826 - v6962.x);
                        float v6978 = v6967.y * (v6828 - v6962.y);
                        float v6979 = v6967.z * (v6830 - v6962.z);
                        float v6980 = v6972 * v6977;
                        float v6981 = mad(v6977, v6972, -0.5f);
                        float v6982 = v6972 * v6978;
                        float v6983 = mad(v6978, v6972, -0.5f);
                        float v6984 = v6972 * v6979;
                        float v6985 = mad(v6979, v6972, -0.5f);
                        bool v6993 = (abs(v6985) <= 0.5f) & ((abs(v6983) <= 0.5f) & (abs(v6981) <= 0.5f));
                        float v7025, v7026, v7027, v7028, v7029;
                        if (v6993) {
                            float v7005 = max((asfloat((2147483647u & asuint(v6981)))), (asfloat((2147483647u & asuint(v6983)))));
                            float v7009 = saturate((-10.0f * (-0.5f + (max(v7005, (asfloat((2147483647u & asuint(v6985)))))))));
                            uint v7011 = descriptors.Load((v4759 + 736u));
                            Texture3D<float4> v7016 = ResourceDescriptorHeap[(min((v7011 & 0xfffffffu), 999999u))];
                            float4 v7017 = v7016.SampleLevel(v104, float3(v6980, v6982, v6984), 0.0f);
                            v7025 = v7017.x;
                            v7026 = v7017.y;
                            v7027 = v7017.z;
                            v7028 = (saturate((v7017.w * v6837)));
                            v7029 = v7009;
                        } else {
                            v7025 = 0.0f;
                            v7026 = 0.0f;
                            v7027 = 0.0f;
                            v7028 = 0.0f;
                            v7029 = 0.0f;
                        }
                        v7032 = v7025;
                        v7033 = v7026;
                        v7034 = v7027;
                        v7035 = v7028;
                        v7036 = v7029;
                    } else {
                        float3 v6844 = windData.Load<float3>((296u + v4901));
                        float3 v6849 = windData.Load<float3>((332u + v4901));
                        float v6854 = windData.Load<float>((348u + v4901));
                        float v6859 = v6849.x * (v6826 - v6844.x);
                        float v6860 = v6849.y * (v6828 - v6844.y);
                        float v6861 = v6849.z * (v6830 - v6844.z);
                        float v6862 = mad(v6859, v6854, -0.5f);
                        float v6863 = mad(v6860, v6854, -0.5f);
                        float v6864 = mad(v6861, v6854, -0.5f);
                        float v6865 = v6854 * v6861;
                        float v6872 = v6854 * v6860;
                        float v6873 = v6854 * v6859;
                        bool v6875 = (abs(v6864) <= 0.5f) & ((abs(v6863) <= 0.5f) & (abs(v6862) <= 0.5f));
                        float v6955, v6956, v6957, v6958, v6959;
                        if (v6875) {
                            float v6889 = max((asfloat((2147483647u & asuint(v6862)))), (asfloat((2147483647u & asuint(v6863)))));
                            float v6893 = saturate((-5.0f * (-0.5f + (max(v6889, (asfloat((2147483647u & asuint(v6864)))))))));
                            bool v6894 = (v6840 == 1u) & (0.0f < v6837);
                            if (v6894) {
                                uint v6909 = descriptors.Load((v4759 + 492u));
                                Texture3D<float4> v6914 = ResourceDescriptorHeap[(min((v6909 & 0xfffffffu), 999999u))];
                                float4 v6915 = v6914.SampleLevel(v104, float3(v6873, v6872, v6865), 0.0f);
                                uint v6920 = descriptors.Load((v4759 + 432u));
                                Texture3D<float4> v6925 = ResourceDescriptorHeap[(min((v6920 & 0xfffffffu), 999999u))];
                                float4 v6926 = v6925.SampleLevel(v104, float3(v6873, v6872, v6865), 0.0f);
                                float v6929 = windData.Load<float>((96u + v4901));
                                float v6932 = windData.Load<float>((372u + v4901));
                                float v6934 = 2.0f - v6929;
                                float v6935 = 1.0f / v6932;
                                float v6942 = mad((-(sqrt((mad(v6915.z, v6915.z, (mad(v6915.x, v6915.x, (v6915.y * v6915.y)))))))), v6935, v6934);
                                float v6946 = 1.0f / (min((max(v6942, asfloat(0x3a83126fu))), 1.0f));
                                float v6951 = 1.0f - (exp2((select((v6946 == 0.0f), 0.0f, ((log2((1.0f - v6926.x))) * v6946)))));
                                v6955 = v6915.x;
                                v6956 = v6915.y;
                                v6957 = v6915.z;
                                v6958 = (saturate((v6951 * v6837)));
                                v6959 = v6893;
                            } else {
                                uint v6897 = descriptors.Load((v4759 + 492u));
                                Texture3D<float4> v6902 = ResourceDescriptorHeap[(min((v6897 & 0xfffffffu), 999999u))];
                                float4 v6903 = v6902.SampleLevel(v104, float3(v6873, v6872, v6865), 0.0f);
                                v6955 = v6903.x;
                                v6956 = v6903.y;
                                v6957 = v6903.z;
                                v6958 = 0.0f;
                                v6959 = v6893;
                            }
                        } else {
                            v6955 = 0.0f;
                            v6956 = 0.0f;
                            v6957 = 0.0f;
                            v6958 = 0.0f;
                            v6959 = 0.0f;
                        }
                        v7032 = v6955;
                        v7033 = v6956;
                        v7034 = v6957;
                        v7035 = v6958;
                        v7036 = v6959;
                    }
                }
                bool v7037 = 0.0f < v7035;
                bool v7038 = v7037 | v4923;
                float v7093, v7094, v7095, v7096;
                if (v7038) {
                    float v7042 = windData.Load<float>((292u + v4901));
                    float3 v7045 = windData.Load<float3>((584u + v4901));
                    float3 v7050 = windData.Load<float3>((620u + v4901));
                    float v7055 = windData.Load<float>((636u + v4901));
                    float v7064 = v7055 * (v7050.z * (v6830 - v7045.z));
                    float v7065 = v7055 * (v7050.y * (v6828 - v7045.y));
                    uint v7067 = descriptors.Load((v4759 + 664u));
                    Texture3D<float4> v7072 = ResourceDescriptorHeap[(min((v7067 & 0xfffffffu), 999999u))];
                    float4 v7073 = v7072.SampleLevel(v104, float3((v7055 * (v7050.x * (v6826 - v7045.x))), v7065, v7064), 0.0f);
                    float v7077 = v7042 * v7073.z;
                    float v7078 = v7042 * v7073.y;
                    float v7079 = v7042 * v7073.x;
                    float v7089, v7090, v7091;
                    if (v4923) {
                        v7089 = v7079;
                        v7090 = v7077;
                        v7091 = v7078;
                    } else {
                        float v7081 = v7077 - v7034;
                        float v7082 = v7078 - v7033;
                        float v7083 = v7079 - v7032;
                        float v7084 = mad(v7081, v7035, v7034);
                        float v7085 = mad(v7082, v7035, v7033);
                        float v7086 = mad(v7083, v7035, v7032);
                        v7089 = v7086;
                        v7090 = v7084;
                        v7091 = v7085;
                    }
                    v7093 = v7089;
                    v7094 = v7091;
                    v7095 = v7090;
                    v7096 = 1.0f;
                } else {
                    v7093 = v7032;
                    v7094 = v7033;
                    v7095 = v7034;
                    v7096 = v7036;
                }
                bool v7097 = 1.0f > v7096;
                bool v7098 = select(v7097, v5176, true);
                float v7201, v7202, v7203, v7204;
                if (v7098) {
                    v7201 = v7093;
                    v7202 = v7094;
                    v7203 = v7095;
                    v7204 = v7096;
                } else {
                    float3 v7101 = windData.Load<float3>((392u + v4901));
                    float v7106 = windData.Load<float>((444u + v4901));
                    float3 v7109 = windData.Load<float3>((428u + v4901));
                    float v7116 = v7106 * (v6826 - v7101.x);
                    float v7117 = v7106 * (v6828 - v7101.y);
                    float v7118 = v7106 * (v6830 - v7101.z);
                    float v7119 = v7109.x * v7116;
                    float v7120 = mad(v7116, v7109.x, -0.5f);
                    float v7121 = mad(v7117, v7109.y, -0.5f);
                    float v7122 = mad(v7118, v7109.z, -0.5f);
                    float v7123 = v7109.y * v7117;
                    float v7124 = v7109.z * v7118;
                    bool v7132 = (abs(v7122) <= 0.5f) & ((abs(v7121) <= 0.5f) & (abs(v7120) <= 0.5f));
                    if (v7132) {
                        float v7144 = max((asfloat((2147483647u & asuint(v7120)))), (asfloat((2147483647u & asuint(v7121)))));
                        uint v7148 = descriptors.Load((v4759 + 620u));
                        Texture3D<float4> v7153 = ResourceDescriptorHeap[(min((v7148 & 0xfffffffu), 999999u))];
                        float4 v7154 = v7153.SampleLevel(v104, float3(v7119, v7123, v7124), 0.0f);
                        float4 v7159 = windData.Load<float4>((160u + v4901));
                        float2 v7165 = windData.Load<float2>((176u + v4901));
                        float v7169 = windData.Load<float>((288u + v4901));
                        float v7174 = mad((v7165.y - v7165.x), (saturate((v7159.w * v6830))), v7165.x);
                        float v7176 = -v7174;
                        float v7177 = mad(v7176, v7159.z, v7095);
                        float v7179 = mad(v7176, v7159.y, v7094);
                        float v7181 = mad(v7176, v7159.x, v7093);
                        float v7182 = mad(v7176, v7159.z, v7154.z);
                        float v7183 = mad(v7176, v7159.y, v7154.y);
                        float v7184 = mad(v7176, v7159.x, v7154.x);
                        float v7194 = mad((mad((-v7182), v7169, v7177)), v7096, (mad(v7169, v7182, (v7159.z * v7174))));
                        float v7195 = mad((mad((-v7184), v7169, v7181)), v7096, (mad(v7169, v7184, (v7159.x * v7174))));
                        float v7196 = mad((mad((-v7183), v7169, v7179)), v7096, (mad(v7169, v7183, (v7159.y * v7174))));
                        float v7198 = saturate((-10.0f * (-0.5f + (max(v7144, (asfloat((2147483647u & asuint(v7122)))))))));
                        v7201 = v7195;
                        v7202 = v7196;
                        v7203 = v7194;
                        v7204 = v7198;
                    } else {
                        v7201 = v7093;
                        v7202 = v7094;
                        v7203 = v7095;
                        v7204 = v7096;
                    }
                }
                bool v7205 = 0.0f == v7035;
                bool v7206 = select(v7205, v5176, true);
                float v7850, v7851, v7852;
                if (v7206) {
                    v7850 = v7201;
                    v7851 = v7202;
                    v7852 = v7203;
                } else {
                    bool v7208 = 1.0f > v7204;
                    bool v7209 = select(v7208, false, v6839);
                    float v7481, v7482, v7483;
                    if (v7209) {
                        v7481 = v7201;
                        v7482 = v7202;
                        v7483 = v7203;
                    } else {
                        float4 v7212 = windData.Load<float4>((184u + v4901));
                        float3 v7217 = windData.Load<float3>((200u + v4901));
                        float v7225 = v7212.z * (v6826 - v7212.x);
                        float v7226 = v7217.z * (v6828 - v7217.y);
                        float v7228 = v7212.z * (v6828 - v7212.y);
                        uint v7230 = descriptors.Load((v4759 + 732u));
                        Texture2D<float4> v7235 = ResourceDescriptorHeap[(min((v7230 & 0xfffffffu), 999999u))];
                        float4 v7236 = v7235.SampleLevel(v106, float2((v7217.z * (v6826 - v7217.x)), v7226), 0.0f);
                        float3 v7241 = windData.Load<float3>((212u + v4901));
                        uint v7246 = windData.Load((284u + v4901));
                        bool v7248 = v7246 == 0u;
                        float v7249 = v7241.z * v7236.z;
                        float v7250 = v7241.y * v7236.y;
                        float v7251 = v7241.x * v7236.x;
                        float v7468, v7469, v7470, v7471, v7472, v7473;
                        if (v7248) {
                            v7468 = 0.0f;
                            v7469 = 0.0f;
                            v7470 = 0.0f;
                            v7471 = 0.0f;
                            v7472 = 0.0f;
                            v7473 = 0.0f;
                        } else {
                            uint v7257 = descriptors.Load((v4759 + 612u));
                            Texture2D<float4> v7262 = ResourceDescriptorHeap[(min((v7257 & 0xfffffffu), 999999u))];
                            float4 v7263 = v7262.SampleLevel(v106, float2(v7225, v7228), 0.0f);
                            float v7271 = v7212.w * mad(v7263.y, 2.0f, -1.0f);
                            float v7272 = v7212.w * mad(v7263.x, 2.0f, -1.0f);
                            float v7273 = mad(v7263.z, v7263.z, (mad(v7263.x, v7263.x, (v7263.y * v7263.y))));
                            bool v7274 = asfloat(0x3a83126fu) < v7273;
                            float v7276 = rsqrt((max(v7273, asfloat(0x00800000u))));
                            uint v7279 = 0u;
                            float v7280 = 0.0f;
                            float v7281 = 0.0f;
                            float v7282 = 0.0f;
                            float v7283 = 0.0f;
                            float v7284 = 0.0f;
                            float v7285 = 0.0f;
                            float v7446, v7454, v7458, v7459, v7460, v7461;
                            [loop] while (true) {
                                uint v7286 = v7279 * 60u;
                                uint v7288 = (viewBits >> 26u) & 12u;
                                uint v7291 = v7286 + v7288;
                                float4 v7363 = gusts.Load<float4>(v7291);
                                float4 v7369 = gusts.Load<float4>((v7291 + 32u));
                                float4 v7375 = gusts.Load<float4>((v7291 + 16u));
                                float2 v7381 = gusts.Load<float2>((v7291 + 52u));
                                float v7399 = v6828 - v7363.y;
                                float v7400 = v6826 - v7363.x;
                                float v7401 = v6830 - v7363.z;
                                float v7402 = v7399 + v7271;
                                float v7403 = v7400 + v7272;
                                float v7404 = v7375.x * v7402;
                                float v7405 = v7369.z * v7402;
                                float v7406 = mad(v7363.w, v7403, v7404);
                                float v7407 = mad(v7369.y, v7403, v7405);
                                float v7408 = -v7375.y;
                                float v7411 = mad(v7369.w, v7401, v7407);
                                float v7412 = v7381.x * (mad(v7408, v7401, (-v7406)));
                                float v7413 = v7381.x * v7411;
                                uint v7415 = descriptors.Load((v4759 + 724u));
                                Texture2D<float4> v7420 = ResourceDescriptorHeap[(min((v7415 & 0xfffffffu), 999999u))];
                                float4 v7421 = v7420.SampleLevel(v106, float2(v7413, v7412), 0.0f);
                                bool v7426 = v5174 | (!v996);
                                bool v7429 = v7274 & (select(v7208, v7426, (select(v6839, false, v7426))));
                                float v7436 = v7381.y * v7251;
                                float v7437 = v7381.y * v7250;
                                float v7438 = v7381.y * v7249;
                                float v7439 = abs(v7375.z);
                                float v7440 = abs(v7285);
                                uint v7442 = v7279 + 1u;
                                v7446 = select((v7439 > v7440), v7375.z, v7285);
                                float v7447 = abs(v7375.w);
                                float v7448 = abs(v7282);
                                v7454 = select((v7447 > v7448), v7375.w, v7282);
                                float v7455 = abs(v7369.x);
                                float v7456 = abs(v7281);
                                v7458 = max(v7284, ((v7436 * v7421.x) * (select(v7429, (v7276 * v7263.x), 0.0f))));
                                v7459 = max(v7283, ((v7437 * v7421.y) * (select(v7429, (v7276 * v7263.y), 0.0f))));
                                v7460 = max(v7280, ((v7438 * v7421.z) * (select(v7429, (v7276 * v7263.z), 0.0f))));
                                v7461 = select((v7455 > v7456), v7369.x, v7281);
                                bool v7464 = (v7442 >= v7246) | (v7442 >= 256u);
                                if (v7464) {
                                    break;
                                } else {
                                    v7279 = v7442;
                                    v7280 = v7460;
                                    v7281 = v7461;
                                    v7282 = v7454;
                                    v7283 = v7459;
                                    v7284 = v7458;
                                    v7285 = v7446;
                                    continue;
                                }
                            }
                            v7468 = v7460;
                            v7469 = v7461;
                            v7470 = v7454;
                            v7471 = v7459;
                            v7472 = v7458;
                            v7473 = v7446;
                        }
                        float v7474 = v7471 + v7472;
                        float v7475 = v7474 + v7468;
                        float v7476 = mad(v7475, v7473, v7201);
                        float v7477 = mad(v7475, v7470, v7202);
                        float v7478 = mad(v7475, v7469, v7203);
                        v7481 = v7476;
                        v7482 = v7477;
                        v7483 = v7478;
                    }
                    if (v7208) {
                        uint v7487 = descriptors.Load((v4759 + 588u));
                        Texture2D<float4> v7492 = ResourceDescriptorHeap[(min((v7487 & 0xfffffffu), 999999u))];
                        uint4 v7493 = dimensions(v7492);
                        uint v7496 = v7493.x - 1u;
                        uint v7500 = ((v7496 >> 2u) & 0x3fffu) | ((v7493.y - 1u) << 14u);
                        float2 v7502 = windData.Load<float2>((176u + v4901));
                        float3 v7506 = windData.Load<float3>((236u + v4901));
                        float3 v7511 = windData.Load<float3>((256u + v4901));
                        float3 v7516 = windData.Load<float3>((268u + v4901));
                        uint v7527 = windData.Load(v4901);
                        float4 v7531 = windData.Load<float4>((160u + v4901));
                        float v7540 = v7516.y + v7516.y;
                        float v7543 = v7511.y * (v6826 - v7506.x);
                        float v7545 = mad((-(v6828 - v7506.y)), v7511.z, 1.0f);
                        float v7546 = v7540 * (v7516.x + v7516.x);
                        float v7547 = mad((float(int(((((v7496 & 3u) | (v7500 << 2u)) & 65535u) + 1u)))), v7543, -0.5f);
                        float4 v7548 = v7492.GatherRed(smp0, float2(v7543, v7545));
                        bool v7554 = v7527 == 0u;
                        float v7555 = frac(v7547);
                        float v7557 = select((v7555 >= 1.0f), asfloat(0x3f7fffffu), v7555);
                        float v7560 = frac((mad((float(int((((v7500 >> 14u) & 0xffffu) + 1u)))), v7545, -0.5f)));
                        float v7562 = select((v7560 >= 1.0f), asfloat(0x3f7fffffu), v7560);
                        float v7563 = mad((v7502.y - v7502.x), (saturate((v7531.w * v6830))), v7502.x);
                        float v7565 = v7548.x - v7548.w;
                        float v7566 = v7548.z - v7548.w;
                        float v7574 = mad(v7566, v7557, v7548.w);
                        float v7576 = v7531.x * v7563;
                        float v7580 = mad((mad(v7516.z, v7548.y, (mad((-v7516.z), v7566, (-(v7516.z * v7548.x)))))), v7562, (v7516.z * v7566));
                        float v7582 = (v7516.x * -2.0f) * (mad((v7516.z * ((v7548.y - v7548.z) - v7565)), v7557, (v7516.z * v7565)));
                        float v7583 = v7540 * v7580;
                        float v7587 = v7531.z * v7563;
                        float v7589 = mad(v7511.x, (mad(((mad((v7548.y - v7548.x), v7557, v7548.x)) - v7574), v7562, v7574)), v7506.z);
                        float v7591 = max((mad(v7546, v7546, (mad(v7583, v7583, (v7582 * v7582))))), asfloat(0x00800000u));
                        float v7592 = rsqrt(v7591);
                        float v7593 = v7531.y * v7563;
                        float v7594 = v7583 * v7592;
                        float v7595 = v7582 * v7592;
                        float v7597 = v7592 * (-v7546);
                        float v7791, v7792, v7793;
                        if (v7554) {
                            v7791 = 0.0f;
                            v7792 = 0.0f;
                            v7793 = 0.0f;
                        } else {
                            float v7599 = v6830 - v7589;
                            float v7600 = v7589 - v6830;
                            uint v7603 = 0u;
                            float v7604 = 0.0f;
                            float v7605 = 0.0f;
                            float v7606 = 0.0f;
                            float v7782, v7783, v7784;
                            [loop] while (true) {
                                uint v7607 = v7603 * 144u;
                                uint v7610 = (viewBits >> 28u) & 12u;
                                float4 v7614 = volumes.Load<float4>(v7607 + v7610 + 128u);
                                uint v7618 = asuint(v7614.z);
                                float3 v7623 = volumes.Load<float3>(v7607 + v7610);
                                float2 v7630 = volumes.Load<float2>(v7607 + v7610 + 24u);
                                float v7637 = mad((-(v6828 - v7623.y)), v7630.y, 1.0f);
                                float v7638 = v7614.y * (v6830 - v7623.z);
                                Texture2D<float4> v7643 = ResourceDescriptorHeap[textureSlot(asuint(v7614.w))];
                                float4 v7644 = v7643.SampleLevel(v104, float2((v7630.x * (v6826 - v7623.x)), v7637), v7638);
                                float3 v7652 = volumes.Load<float3>(v7607 + v7610 + 64u);
                                float3 v7659 = volumes.Load<float3>(v7607 + v7610 + 80u);
                                float3 v7666 = volumes.Load<float3>(v7607 + v7610 + 112u);
                                float3 v7672 = volumes.Load<float3>(v7607 + v7610 + 96u);
                                bool v7678 = v7618 != 1u;
                                float3 v7681 = asfloat(volumes.Load3(v7607 + v7610 + 52u));
                                float4 v7691 = asfloat(volumes.Load4(v7607 + v7610 + 36u));
                                float v7713 = mad((saturate(((v7644.y - v7652.y) * v7659.y))), v7666.y, v7672.y);
                                float v7714 = mad((saturate(((v7644.z - v7652.z) * v7659.z))), v7666.z, v7672.z);
                                float v7715 = mad((saturate(((v7644.x - v7652.x) * v7659.x))), v7666.x, v7672.x);
                                float v7754, v7755, v7756;
                                if (v7678) {
                                    bool v7732 = v7618 != 2u;
                                    if (v7732) {
                                        v7754 = v7713;
                                        v7755 = v7715;
                                        v7756 = v7714;
                                    } else {
                                        float v7736 = mad(v7714, v7714, (mad(v7715, v7715, (v7713 * v7713))));
                                        float v7742 = select(((asfloat(0x38d1b717u) < v7736) & (v5174 | (!v996))), rsqrt(v7736), 0.0f);
                                        v7754 = (select((v7713 == 0.0f), 0.0f, (v7742 * v7713)));
                                        v7755 = (select((v7715 == 0.0f), 0.0f, (v7742 * v7715)));
                                        v7756 = (select((v7714 == 0.0f), 0.0f, (v7742 * v7714)));
                                    }
                                } else {
                                    float v7718 = mad(v7715, v7715, (v7713 * v7713));
                                    float v7724 = select(((asfloat(0x38d1b717u) < v7718) & (v5174 | (!v996))), rsqrt(v7718), 0.0f);
                                    v7754 = (select((v7713 == 0.0f), 0.0f, (v7724 * v7713)));
                                    v7755 = (select((v7715 == 0.0f), 0.0f, (v7724 * v7715)));
                                    v7756 = v7714;
                                }
                                float v7759 = v7691.z * v7756;
                                uint v7760 = v7603 + 1u;
                                float v7762 = saturate(((v7599 - v7681.y) * v7681.z));
                                float v7764 = saturate(((v7691.w + v7600) * v7681.x));
                                bool v7771 = v5174 | (!v996);
                                float v7777 = v7614.x * (select(((1.0f > v7762) & v7771), 1.0f, 0.0f));
                                float v7779 = select(((0.0f < v7762) & v7771), (v7691.y * v7762), (v7691.x * v7764));
                                float v7780 = v7779 * v7755;
                                float v7781 = v7779 * v7754;
                                v7782 = mad((v7759 * (1.0f - max(v7762, v7764))), v7777, v7604);
                                v7783 = mad(v7780, v7777, v7606);
                                v7784 = mad(v7781, v7777, v7605);
                                bool v7787 = (v7760 == v7527) | (v7760 >= 256u);
                                if (v7787) {
                                    break;
                                } else {
                                    v7603 = v7760;
                                    v7604 = v7782;
                                    v7605 = v7784;
                                    v7606 = v7783;
                                    continue;
                                }
                            }
                            v7791 = v7782;
                            v7792 = v7784;
                            v7793 = v7783;
                        }
                        float v7794 = v7792 + v7593;
                        float v7795 = v7793 + v7576;
                        float v7796 = v7791 + v7587;
                        float v7800 = -(mad(v7597, v7796, (mad(v7594, v7795, (v7595 * v7794)))));
                        float v7801 = mad(v7595, v7800, v7794);
                        float v7802 = mad(v7594, v7800, v7795);
                        float v7803 = mad(v7597, v7800, v7796);
                        float v7806 = mad(v7803, v7803, (mad(v7802, v7802, (v7801 * v7801))));
                        bool v7810 = (asfloat(0x3a83126fu) < v7806) & (v5174 | (!v996));
                        float v7813 = rsqrt((max(v7806, asfloat(0x00800000u))));
                        float v7819 = sqrt((mad(v7796, v7796, (mad(v7794, v7794, (v7795 * v7795))))));
                        float3 v7831 = windData.Load<float3>((224u + v4901));
                        float v7838 = v7831.z * (saturate(((v7831.x + (v7589 - v6830)) * v7831.y)));
                        float v7839 = mad(v7838, ((select(v7810, ((v7813 * v7801) * v7819), 0.0f)) - v7794), v7794);
                        float v7840 = mad(v7838, ((select(v7810, ((v7813 * v7802) * v7819), 0.0f)) - v7795), v7795);
                        float v7841 = mad(v7838, ((select(v7810, ((v7813 * v7803) * v7819), 0.0f)) - v7796), v7796);
                        float v7842 = v7482 - v7839;
                        float v7843 = v7481 - v7840;
                        float v7844 = v7483 - v7841;
                        float v7845 = mad(v7842, v7204, v7839);
                        float v7846 = mad(v7843, v7204, v7840);
                        float v7847 = mad(v7844, v7204, v7841);
                        v7850 = v7846;
                        v7851 = v7845;
                        v7852 = v7847;
                    } else {
                        v7850 = v7481;
                        v7851 = v7482;
                        v7852 = v7483;
                    }
                }
                uint v7855 = 12616645u * ((v4879 + v6064) & 16777215u) + 1013904223u;
                uint v7858 = 12616645u * (v7855 & 16777215u) + 1013904223u;
                uint v7860 = 12616645u * (v7858 & 16777215u) + v7855;
                uint v7862 = 12616645u * (v7860 & 16777215u) + v7858;
                float v7865 = v6581.Load<float>((1544u + v6584));
                float v7868 = windData.Load<float>((280u + v4901));
                float2 v7874 = v5968.Load<float2>(((min((v4880 + 56u), v5964)) + v5963));
                float v7880 = v5968.Load<float>(((min((v4880 + 64u), v5964)) + v5963));
                uint v7883 = (v7862 >> 12u) ^ v7862;
                float2 v7886 = v5968.Load<float2>(((min((v4880 + 68u), v5964)) + v5963));
                float v7892 = v5968.Load<float>(((min((v4880 + 76u), v5964)) + v5963));
                uint v7895 = 12616645u * (v7883 & 16777215u) + ((v7860 >> 12u) ^ v7860);
                uint v7898 = 12616645u * (v7895 & 16777215u) + v7883;
                float v7899 = v7868 * v7850;
                float v7901 = v7868 * v7851;
                float v7902 = v7868 * v7852;
                float v7904 = v7899 * v789.x;
                uint v7905 = ((v7895 >> 12u) ^ v7895) & 16777215u;
                uint v7906 = 12616645u * v7905 + 1013904223u;
                uint v7909 = v5968.Load(((min((v4880 + 12u), v5964)) + v5963));
                uint v7914 = v5968.Load(((min((v4880 + 16u), v5964)) + v5963));
                uint v7919 = v5968.Load(((min((v4880 + 20u), v5964)) + v5963));
                uint v7924 = v5968.Load(((min((v4880 + 24u), v5964)) + v5963));
                uint v7926 = v4880 + 28u;
                uint v7928 = min(v7926, v5964) + v5963;
                uint v7930 = min(v5964, (v5963 ^ 0xffffffffu));
                bool v7934 = (v7930 >= 27u) & (v7926 <= (v7930 - 27u));
                float v7980, v7981, v7982, v7983, v7984, v7985, v7986;
                if (v7934) {
                    float4 v7969 = v5968.Load<float4>(v7928);
                    float3 v7975 = v5968.Load<float3>((v7928 + 16u));
                    v7980 = v7969.x;
                    v7981 = v7969.y;
                    v7982 = v7969.z;
                    v7983 = v7969.w;
                    v7984 = v7975.x;
                    v7985 = v7975.y;
                    v7986 = v7975.z;
                } else {
                    float v7936 = v5968.Load<float>(v7928);
                    float v7941 = v5968.Load<float>(((min((v7926 + 4u), v5964)) + v5963));
                    float v7946 = v5968.Load<float>(((min((v7926 + 8u), v5964)) + v5963));
                    float v7951 = v5968.Load<float>(((min((v7926 + 12u), v5964)) + v5963));
                    float v7956 = v5968.Load<float>(((min((v7926 + 16u), v5964)) + v5963));
                    float v7961 = v5968.Load<float>(((min((v7926 + 20u), v5964)) + v5963));
                    float v7966 = v5968.Load<float>(((min((v7926 + 24u), v5964)) + v5963));
                    v7980 = v7936;
                    v7981 = v7941;
                    v7982 = v7946;
                    v7983 = v7951;
                    v7984 = v7956;
                    v7985 = v7961;
                    v7986 = v7966;
                }
                float v7987 = v7865 * asfloat(0x3e22f983u);
                float v7988 = v442 - v7874.x;
                uint v7991 = 12616645u * (v7906 & 16777215u) + 1013904223u;
                float v7992 = v440 - v7880;
                float v7994 = mad(v789.z, v7902, mad(v789.y, v7901, v7904));
                uint v7996 = 12616645u * (v7991 & 16777215u) + v7906;
                uint v8002 = 12616645u * (v7996 & 16777215u) + v7991;
                uint v8008 = (v8002 >> 12u) ^ v8002;
                uint v8012 = 12616645u * (v8008 & 16777215u) + ((v7996 >> 12u) ^ v7996);
                float v8013 = mad(v782.z, v7902, (mad(v782.y, v7901, (v7899 * v782.x))));
                float v8014 = mad(v804.z, v7902, (mad(v804.y, v7901, (v7899 * v804.x))));
                uint v8015 = v8012 & 16777215u;
                uint v8016 = 12616645u * v8015 + v8008;
                float v8027 = select(v6012, (select((v7994 == 0.0f), 0.0f, (v6011 * v7994))), 0.0f);
                float v8033 = select(v6013, (select((v8013 == 0.0f), 0.0f, (v6017 * v8013))), 0.0f);
                float v8037 = mad(asfloat(0x34000000u), (float(((16777215u & v8016) ^ (v8016 >> 12u)))), -1.0f);
                float v8038 = select(v6019, (select((v8014 == 0.0f), 0.0f, (v6022 * v8014))), 0.0f);
                float v8039 = mad(v8038, v8038, (mad(v8033, v8033, (v8027 * v8027))));
                float v8040 = mad(asfloat(0x34000000u), (float((v8015 ^ (v8012 >> 12u)))), -1.0f);
                float v8043 = f16tof32(v7914);
                float v8047 = sqrt(v8039);
                float v8052 = v441 - v7874.y;
                float v8054 = (f16tof32(v7919) * asfloat(0x3c23d70au)) * v7987;
                float v8056 = rsqrt((max((mad(v8040, v8040, (v8037 * v8037))), asfloat(0x00800000u))));
                float v8061 = v8047 - v8043;
                float v8062 = asfloat(0x33800000u) * ((float(((16777215u & v7898) ^ (v7898 >> 12u)))) + v6096);
                float v8064 = rsqrt((max(v8039, asfloat(0x00800000u))));
                float v8066 = ((f16tof32((v7919 >> 16u))) * asfloat(0x3c23d70au)) * v7987;
                float v8067 = asfloat(0x33800000u) * (float(v7905) + v6097);
                float v8070 = select((v8061 == 0.0f), 0.0f, (v8061 * (1.0f / ((f16tof32((v7914 >> 16u))) - v8043))));
                float v8072 = v8037 * v8056;
                float v8073 = v8040 * v8056;
                float v8075 = saturate((mad(v7992, v7892, (mad(v7886.x, v7988, (v7886.y * v8052))))));
                float v8078 = (f16tof32((v7909 >> 16u))) * saturate(v8070);
                float4 v8083 = v6661.SampleLevel(v114, float2(mad(v8054, v8073, v8067), mad(v8054, v8072, v8062)), 0.0f);
                float4 v8088 = v6661.SampleLevel(v114, float2(mad(v8066, v8073, v8067), mad(v8066, v8072, v8062)), 0.0f);
                bool v8092 = asfloat(0x38d1b717u) < v8047;
                uint v8093 = (v4898 >> 6u) & 28u;
                float v8116 = f16tof32(v7924);
                float v8119 = v8075 * v8075;
                float v8121 = select(v8092, (v8033 * v8064), 0.0f);
                float v8122 = v7982 * v8121;
                float v8123 = v7985 * v8121;
                float v8126 = mad(v8078, ((f16tof32((v7924 >> 16u))) - v8116), v8116);
                float v8127 = select(v8092, (v8027 * v8064), 0.0f);
                float v8128 = mad(v7981, v8127, v8122);
                float v8129 = 1.0f / (max(asfloat(0x38d1b717u), v4910));
                float v8130 = mad(v7984, v8127, v8123);
                float v8131 = v7980 * v8078;
                float v8134 = asfloat((coefficients[((v8093 + 64u) >> 2u)]));
                float v8137 = select(v8092, (v8038 * v8064), 0.0f);
                float v8138 = mad(v7983, v8137, v8128);
                float v8139 = mad(v7986, v8137, v8130);
                float v8143 = mad(v8138, v8131, ((mad(((v8088.x - v8083.x) * 2.0f), v8078, mad(v8083.x, 2.0f, -1.0f))) * v8126));
                float v8144 = v7986 * v7981;
                float v8145 = v7984 * v7982;
                float v8146 = ((mad(v8119, (asfloat((coefficients[((v8093 + 96u) >> 2u)]))), v8134)) * v8075) * v8129;
                float v8147 = mad(v8139, v8131, ((mad(((v8088.y - v8083.y) * 2.0f), v8078, mad(v8083.y, 2.0f, -1.0f))) * v8126));
                float v8149 = (asfloat((coefficients[(v8093 >> 2u)]))) * v8119;
                float v8150 = v7985 * v7983;
                float v8152 = mad(v7984, v7983, (-v8144));
                float v8153 = v8146 * v8143;
                float v8154 = v8146 * v8147;
                float v8156 = mad((asfloat((coefficients[((v8093 + 32u) >> 2u)]))), (v8119 * v8119), v8149);
                float v8158 = mad(v7986, v7982, (-v8150));
                float v8160 = mad(v7985, v7981, (-v8145));
                float v8161 = mad(v8153, v8153, 1.0f);
                float v8162 = mad(v8154, v8154, 1.0f);
                float v8164 = v8156 * v8143;
                float v8165 = v8156 * v8147;
                float v8169 = v7981 * v8164;
                float v8170 = v7982 * v8164;
                float v8171 = v7984 * v8165;
                float v8176 = v7983 * v8164;
                float v8180 = (select((v8164 == 0.0f), 0.0f, (v8164 * (1.0f / v8153)))) * (-1.0f + sqrt(v8161));
                float v8181 = rsqrt(v8161);
                float v8182 = v7985 * v8165;
                float v8188 = v7986 * v8165;
                float v8189 = rsqrt(v8162);
                float v8190 = (select((v8165 == 0.0f), 0.0f, (v8165 * (1.0f / v8154)))) * (-1.0f + sqrt(v8162));
                float v8191 = select((asfloat(0x3a83126fu) < abs(v8153)), v8180, 0.0f);
                float v8193 = mad(v8191, v8160, (-v8176));
                float v8195 = mad(v8191, v8158, (-v8169));
                float v8197 = mad(v8191, v8152, (-v8170));
                float v8204 = select((asfloat(0x3a83126fu) < abs(v8154)), v8190, 0.0f);
                float v8216 = mad((-(mad(v8204, v8160, (-v8188)))), v8189, (-(select((v8193 == 0.0f), 0.0f, (v8193 * v8181)))));
                float v8219 = mad((-(mad(v8204, v8152, (-v8182)))), v8189, (-(select((v8197 == 0.0f), 0.0f, (v8197 * v8181)))));
                float v8222 = mad((-(mad(v8204, v8158, (-v8171)))), v8189, (-(select((v8195 == 0.0f), 0.0f, (v8195 * v8181)))));
                float v8226 = mad((v6820 - v8216), v4861, v8216);
                float v8228 = mad((v6818 - v8219), v4861, v8219);
                float v8229 = mad((v6819 - v8222), v4861, v8222);
                v8232 = asuint(v8226);
                v8233 = v8228;
                v8234 = v8229;
            } else {
                v8232 = asuint(v6820);
                v8233 = v6818;
                v8234 = v6819;
            }
        }
        uint v8240 = select(v727, (uint(float(v725))), 0u);
        Texture1D<float4> v8253 = ResourceDescriptorHeap[textureSlot(v41)];
        uint4 v8254 = dimensions(v8253);
        uint v8256 = v8254.x - 1u;
        float v8258 = asfloat(v8232);
        float v8259 = v8258 + v440;
        float v8260 = v675 * v675;
        float v8261 = v734.x * v678;
        float v8262 = v734.y * v678;
        float v8263 = v734.z * v678;
        float v8264 = mad(v676, v676, v8260);
        float v8265 = v8233 + v441;
        float v8266 = asfloat(v677);
        float v8270 = mad(v674, v674, v8264);
        float v8271 = mad(255.0f, v473, 0.5f);
        float v8272 = mad(v673, v797.x, mad(v8266, v742.x, v8261));
        float v8275 = v8234 + v442;
        bool v8276 = asfloat(0x3dcccccdu) > v8270;
        float v8281 = select(v8276, 0.0f, v676);
        uint v8282 = ((v8256 & 3u) | (((v8256 >> 2u) & 0x3fffu) << 2u)) + 1u;
        uint maskView = descriptors.Load(tableOffset + 32u);
        ByteAddressBuffer v8299 = ResourceDescriptorHeap[buf(maskView).slot];
        uint v8300 = v8299.Load((((v701 >> 5u) << 2u) + (buf(maskView).base)));
        uint v8302 = v8282 & 7u;
        float v8305 = select(v8276, 0.0f, v675);
        uint v8307 = v8282 >> (8u - v8302);
        float v8310 = mad(v673, v797.y, mad(v8266, v742.y, v8262));
        uint v8317 = ((select((v8240 >= v8307), (0xffffffffu + v8307), v8240)) * (256u >> v8302)) + uint(v8271);
        float4 v8319 = v8253.Load(int2(v8317, 0u));
        float v8324 = select(v8276, 1.0f, v674);
        uint v8331 = cbv(maps.y).base;
        ByteAddressBuffer v8334 = ResourceDescriptorHeap[buf(maps.y).slot];
        float4 v8336 = v8334.Load<float4>((v8331 + 352u));
        float4 v8342 = v8334.Load<float4>((v8331 + 368u));
        float4 v8348 = v8334.Load<float4>((v8331 + 384u));
        float4 v8354 = v8334.Load<float4>((v8331 + 400u));
        float4 v8370 = v8334.Load<float4>((v8331 + 416u));
        float4 v8376 = v8334.Load<float4>((v8331 + 432u));
        float4 v8382 = v8334.Load<float4>((v8331 + 448u));
        float4 v8388 = v8334.Load<float4>((v8331 + 464u));
        float v8393 = mad(v8324, v797.y, (mad(v8305, v742.y, (v8281 * v734.y))));
        float v8394 = (mad(v4705, v797.x, (mad(v4707, v742.x, (v4706 * v734.x))))) + v845;
        float v8396 = (mad(v4705, v797.y, (mad(v4707, v742.y, (v4706 * v734.y))))) + v850;
        float v8397 = mad(v8324, v797.x, (mad(v8305, v742.x, (v8281 * v734.x))));
        float v8399 = mad(v8324, v797.z, (mad(v8305, v742.z, (v8281 * v734.z))));
        float v8400 = (mad(v4705, v797.z, (mad(v4707, v742.z, (v4706 * v734.z))))) + v861;
        float v8417 = (mad(v8259, v804.x, (mad(v8265, v782.x, (v8275 * v789.x))))) + v863;
        float v8418 = (mad(v8259, v804.y, (mad(v8265, v782.y, (v8275 * v789.y))))) + v862;
        precise float4 clip = v8354 + mad(v8348, v8400, mad(v8342, v8396, v8336 * v8394));
        float v8427 = (mad(v8259, v804.z, (mad(v8265, v782.z, (v8275 * v789.z))))) + v853;
        ByteAddressBuffer v8438 = ResourceDescriptorHeap[buf(transformViews.z).slot];
        float2 v8443 = v8438.Load<float2>((68u + (buf(transformViews.z).base)));
        float v8448 = max((mad(v8399, v8399, (mad(v8397, v8397, (v8393 * v8393))))), asfloat(0x00800000u));
        float v8449 = rsqrt(v8448);
        float v8465 = ((mad(v8382.x, v8427, (mad(v8376.x, v8418, (v8370.x * v8417))))) + v8388.x) * 0.5f;
        float v8466 = mad(v673, v797.z, mad(v8266, v742.z, v8263));
        float v8470 = -0.5f * (v8388.y + (mad(v8382.y, v8427, (mad(v8376.y, v8418, (v8370.y * v8417))))));
        bool v8482 = 0u != (v8300 & (1u << (v699 & 31u)));

        // Current clip position remains full precision. Round the two
        // direction vectors once at the original half output boundary.
        vertex.pos = select(v8482, float4(0, 0, 0, 1), clip);
        vertex.color1 = v8319;
        vertex.t0 = asfloat(uint2(v526, v527));
        vertex.t9 = sqrt(v840);
        vertex.t1 = halves(v8449 * float3(v8397, v8393, v8399));
        vertex.t4 = float4(halves(float3(v8272, v8310, v8466)), v679 == 1u ? -1.0f : 1.0f);
        vertex.t3 = float3(v8394, v8396, v8400);
        vertex.color2 = float4(asfloat(0x3b808081u) * float3(v718 & 255u, v765, v764), v731);
        vertex.t10.xy = v8443 * float2(v8465, v8470);
        vertex.t10.zw = v8388.zw + mad(v8382.zw, v8427, mad(v8376.zw, v8418, v8370.zw * v8417));
        vertex.t17 = float4(asfloat(0x3b808081u) * float(v702), float(v701), v918, v859);
        fallbackIndices = asuint(clip.z);
    } else {
        vertex.t0 = asfloat(uint2(vertexSlot, primitiveSlot));
        vertex.t9 = asfloat(vertexStart);
        fallbackIndices = v360;
    }

    // Retain form 0's one-degenerate-triangle fallback for invalid counts.
    uint packedIndices = select(hasTriangle, packedTriangle, fallbackIndices);
    bool invalid = (waveVertices == 0u) | (waveTriangles == 0u) | (waveVertices > 128u) | (waveTriangles > 128u);
    uint vertexCount = select(invalid, 1u, waveVertices);
    uint triangleCount = select(invalid, 1u, waveTriangles);
    SetMeshOutputCounts(vertexCount, triangleCount);
    if (tid < triangleCount) {
        uint3 indices = (packedIndices >> uint3(0, 10, 20)) & 1023u;
        bool valid = !invalid & (asint(packedIndices) >= 0) & all(indices < vertexCount);
        tris[tid] = valid ? indices : uint3(0, 0, 0);
    }
    if (!invalid & (tid < vertexCount))
        verts[tid] = vertex;
}
