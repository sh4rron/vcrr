// Layered G-buffer materials. GBUFFER_DIRECT uses the space-2 table,
// GBUFFER_EXTENDED carries the extra interpolants. The default is the
// descriptor-backed table with the compact vertex layout.
// v numbers follow the compact layout where possible. Keep the individual
// multiply-add chains and branch joins in the order of each form-0 program.
#include "gbuffer_words.hlsli"

cbuffer CB0 : register(b0, space0) { uint4 root[5]; }
cbuffer CB128 : register(b128, space1) { uint4 cb128[4096]; }
cbuffer CB129 : register(b129, space1) { float4 cb129[4096]; }
SamplerState samp0 : register(s0, space0);
SamplerState samp1 : register(s1, space0);
SamplerState samp2 : register(s2, space0);
ByteAddressBuffer stream131 : register(t131, space1);
ByteAddressBuffer descriptors : register(t252, space1);
#ifdef GBUFFER_DIRECT
ByteAddressBuffer stream130 : register(t130, space1);
ByteAddressBuffer stream128 : register(t128, space1);
ByteAddressBuffer stream129 : register(t129, space1);
ByteAddressBuffer stream132 : register(t132, space1);
ByteAddressBuffer data6 : register(t6, space2);
ByteAddressBuffer data0 : register(t0, space2);
ByteAddressBuffer data4 : register(t4, space2);
ByteAddressBuffer data3 : register(t3, space2);
Texture2D<float4> data11 : register(t11, space2);
ByteAddressBuffer data5 : register(t5, space2);
ByteAddressBuffer data1 : register(t1, space2);
Texture2D<float4> data9 : register(t9, space2);
ByteAddressBuffer data2 : register(t2, space2);
Texture2D<float4> data8 : register(t8, space2);
Texture2D<float4> data7 : register(t7, space2);
Texture2D<float4> data10 : register(t10, space2);
#else
#ifdef GBUFFER_EXTENDED
ByteAddressBuffer stream128 : register(t128, space1);
ByteAddressBuffer stream130 : register(t130, space1);
ByteAddressBuffer stream129 : register(t129, space1);
#else
ByteAddressBuffer stream130 : register(t130, space1);
ByteAddressBuffer stream129 : register(t129, space1);
ByteAddressBuffer stream128 : register(t128, space1);
#endif
ByteAddressBuffer stream132 : register(t132, space1);
ByteAddressBuffer data4 : register(t4, space2);
ByteAddressBuffer data3 : register(t3, space2);
ByteAddressBuffer data2 : register(t2, space2);
Texture2D<float4> data10 : register(t10, space2);
ByteAddressBuffer data1 : register(t1, space2);
ByteAddressBuffer data0 : register(t0, space2);
Texture2D<float4> data7 : register(t7, space2);
Texture2D<float4> data6 : register(t6, space2);
Texture2D<float4> data8 : register(t8, space2);
Texture2D<float4> data5 : register(t5, space2);
Texture2D<float4> data9 : register(t9, space2);
#endif

// Each active lane of the nested sampler/texture ballots ultimately takes
// its own pair. On Wave32 each pass resolves at least the first pending
// lane, so the 128-iteration escape cannot select a different result.
// Mark both heap indices nonuniform and sample once with the full quad.
float4 sampleLayer(uint textureWord, uint samplerWord, float2 uv)
{
    uint textureIndex = min(textureWord >> 5, 606782u);
    uint samplerIndex = min(samplerWord >> 4, 2047u);
    Texture2D<float4> tex = ResourceDescriptorHeap[NonUniformResourceIndex(textureIndex)];
    SamplerState state = SamplerDescriptorHeap[NonUniformResourceIndex(samplerIndex)];
    return tex.Sample(state, uv);
}

// The three packed RGB stops are in byte units. Keep normalization and
// opacity outside the ramp, in the same order as the layer blend.
float3 unpackRGB(uint value)
{
    return float3((value >> 16) & 255u, (value >> 8) & 255u, value & 255u);
}

float3 rampRGB(uint3 stops, bool lower, float position)
{
    float3 middle = unpackRGB(stops.y);
    if (lower) {
        float3 first = unpackRGB(stops.x);
        return mad(middle - first, position + position, first);
    }
    return mad(unpackRGB(stops.z) - middle, (position - 0.5f) * 2.0f, middle);
}

// Each material field is a table of eight 16-byte records. The default
// arm of all seven equality tests in form 0 selects record zero.
uint layerOffset(uint layer)
{
    return layer < 8u ? layer << 4 : 0u;
}

struct Input {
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
    nointerpolation uint front : SV_IsFrontFace;
};

struct Output {
    float4 rt0 : SV_Target0;
    float4 rt1 : SV_Target1;
    float4 rt2 : SV_Target2;
    float4 rt3 : SV_Target3;
    float2 rt4 : SV_Target4;
    float4 rt5 : SV_Target5;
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
    uint4 v10 = root[2u + zero];
    uint4 v12 = root[3u + zero];
#ifdef GBUFFER_DIRECT
    uint v10071 = (rawShifts >> 16u) & 12u;
    uint v25 = data6.Load((min((v12.z + 8u), (0x7fffffc0u - v10071))) + v10071);
    uint2 v10072 = stream131.Load2(20u + ((rawShifts >> 4u) & 12u));
    uint4 v52 = cb128[1u + zero];
    uint v10073 = (rawShifts >> 28u) & 12u;
    uint v10074 = 0x7fffffc0u - v10073;
    uint v62 = data0.Load((min((v52.w + 3600u), v10074)) + v10073);
    uint v10075 = v10072.x * 48u;
    uint v17 = (rawShifts >> 20u) & 12u;
    uint v66 = 0x7fffffc0u - v17;
    uint v73 = data4.Load((min((v10075 + 28u), v66)) + v17);
    uint v10076 = data4.Load(min((v10075 | 4u), v66) + v17);
    float v105 = mad(input.t1.x, input.t5.z, -(input.t1.z * input.t5.x));
    float v10077 = input.t11.z * (-input.t11.y);
    uint v10078 = v10072.y + 1u;
    float v91 = mad(input.t1.z, input.t5.y, -(input.t1.y * input.t5.z));
    float v100 = mad(input.t1.y, input.t5.x, -(input.t1.x * input.t5.y));
    float v10079 = mad(v105, input.t11.y, (input.t5.y * input.t11.x));
    float v82 = input.t11.z * input.t11.x;
    float v119 = v91 * input.t5.w;
    float v120 = v105 * input.t5.w;
    float v121 = v100 * input.t5.w;
    float v10080 = mad(v91, input.t11.y, (input.t5.x * input.t11.x));
    float v10081 = mad(v100, input.t11.y, (input.t5.z * input.t11.x));
    float v10082 = mad(v91, v82, (input.t5.x * v10077));
    float v10083 = mad(v105, v82, (input.t5.y * v10077));
    float v10084 = mad(v100, v82, (input.t5.z * v10077));
    SamplerState v1489 = SamplerDescriptorHeap[82u];
    SamplerState v3649 = SamplerDescriptorHeap[75u];
    SamplerState v10085 = SamplerDescriptorHeap[80u];
    uint v1438, layerIndex, v1443;
    float v1440, v1441, v1442, v1444, v1445, v1446, v1447, v10089;
    float v10090;
    if (((1u << (v10078 & 31u)) & v62) != 0u) {
        uint v165 = data0.Load(min(v52.w, v10074) + v10073);
        Texture2D<float4> v170 = ResourceDescriptorHeap[textureSlot(v165)];
        float4 v171 = v170.SampleBias(samp0, float2(input.t0.x, input.t0.y), -1.0f);
        uint transformIndex = min(7u, (uint(63.0f * v171.x)));
        uint v414 = transformIndex << 4u;
        uint v415 = v52.w + v414;
        float3 v426 = data0.Load<float3>((min((528u + v415), v10074)) + v10073);
        float3 v10086 = data0.Load<float3>((min((656u + v415), v10074)) + v10073);

        // The selected transform is one float3 per 16-byte row, eight rows per field.
        float3 uvRow0 = asfloat(read3(data0, v10073, v52.w + 784u + (transformIndex << 4u)));
        float v949 = mad(v426.y, input.t0.w, mad(v426.x, input.t0.z, v426.z));
        float v444 = mad(v10086.y, input.t0.w, mad(v10086.x, input.t0.z, v10086.z));
        float3 uvRow1 = asfloat(read3(data0, v10073, v52.w + 912u + (transformIndex << 4u)));
        float v447 = mad(uvRow0.y, input.t0.w, mad(uvRow0.x, input.t0.z, uvRow0.z));
        float3 uvRow2 = asfloat(read3(data0, v10073, v52.w + 1040u + (transformIndex << 4u)));
        float3 uvRow3 = asfloat(read3(data0, v10073, v52.w + 1168u + (transformIndex << 4u)));
        float v1237 = mad(uvRow2.y, input.t0.w, mad(uvRow2.x, input.t0.z, uvRow2.z));
        float3 uvRow4 = asfloat(read3(data0, v10073, v52.w + 1296u + (transformIndex << 4u)));
        float v1360 = mad(uvRow3.y, input.t0.w, mad(uvRow3.x, input.t0.z, uvRow3.z));
        float3 uvRow5 = asfloat(read3(data0, v10073, v52.w + 1424u + (transformIndex << 4u)));
        float v1425 = mad(uvRow4.y, input.t0.w, mad(uvRow4.x, input.t0.z, uvRow4.z));
        uint v1108 = asuint(mad(uvRow1.y, input.t0.w, mad(uvRow1.x, input.t0.z, uvRow1.z)));
        float3 uvRow6 = asfloat(read3(data0, v10073, v52.w + 1552u + (transformIndex << 4u)));
        float v1434 = mad(uvRow5.y, input.t0.w, mad(uvRow5.x, input.t0.z, uvRow5.z));
        float v10087 = mad(uvRow6.y, input.t0.w, mad(uvRow6.x, input.t0.z, uvRow6.z));
        float3 uvRow7 = asfloat(read3(data0, v10073, v52.w + 1680u + (transformIndex << 4u)));
        float v10088 = mad(uvRow7.y, input.t0.w, mad(uvRow7.x, input.t0.z, uvRow7.z));
        v1438 = v414;
        layerIndex = transformIndex;
        v1440 = v447;
        v1441 = v444;
        v1442 = v949;
        v1443 = v1108;
        v1444 = v1237;
        v1445 = v1360;
        v1446 = v1425;
        v1447 = v1434;
        v10089 = v10087;
        v10090 = v10088;
    } else {
        v1438 = (input.color0.x << 4u);
        layerIndex = input.color0.x;
        v1440 = input.t8.x;
        v1441 = input.t0.w;
        v1442 = input.t0.z;
        v1443 = asuint(input.t8.y);
        v1444 = input.t8.z;
        v1445 = input.t8.w;
        v1446 = input.t14.x;
        v1447 = input.t14.y;
        v10089 = input.t14.z;
        v10090 = input.t14.w;
    }
    uint4 v10091 = asuint(cb129[5u + zero]);
    uint v1478 = v52.w + v1438;
    float v10092 = mad(input.t1.z, input.t1.z, (mad(input.t1.x, input.t1.x, (input.t1.y * input.t1.y))));
    float v10093 = mad(input.t5.z, input.t5.z, (mad(input.t5.x, input.t5.x, (input.t5.y * input.t5.y))));
    float v10094 = rsqrt(max(v10092, 1.1754944e-38f));
    uint3 v9100 = read3(data0, v10073, v52.w + 4u);
    float v10095 = rsqrt(max(v10093, 1.1754944e-38f));
    float v10096 = max((mad(v121, v121, (mad(v119, v119, (v120 * v120))))), 1.1754944e-38f);
    float v108 = v10094 * input.t1.z;
    float v10097 = v10095 * input.t5.y;
    uint v10098 = data0.Load((min((1936u + v1478), v10074)) + v10073);
    Texture2D<float4> v1487 = ResourceDescriptorHeap[textureSlot(v9100.y)];
    float4 v1490 = v1487.Sample(v1489, float2(input.t0.x, input.t0.y));
    bool v10099 = (asfloat(v10091.z) == 0.0f) || (asfloat(v10091.w) == 0.0f);
    float v10100 = (asfloat(v10099 ? 0x40000000u : v10091.w)) * input.t0.y;
    float v10101 = v10095 * input.t5.z;
    float v10102 = v10095 * input.t5.x;
    float v10103 = (asfloat(v10099 ? 0x40000000u : v10091.z)) * input.t0.x;
    float v106 = v10094 * input.t1.y;
    float v101 = v10094 * input.t1.x;
    Texture2D<float4> v1601 = ResourceDescriptorHeap[NonUniformResourceIndex(textureSlot(v10098))];
    float4 v1502 = v1601.Sample(samp1, float2(v1442, v1441));
    uint v1508 = data0.Load((min((16u + v1478), v10074)) + v10073);
    float v1542;
    if (0u == (0x20000u & v1508)) {
        uint v1536 = data0.Load((min((3648u + (v52.w + (4u | v1438))), v10074)) + v10073);
        v1542 = (0.003921569f * (float(v1536 >> 24u)));
    } else {
        v1542 = v1502.z;
    }
    float v1568;
    if (0u == (0x10000u & v1508)) {
        float v1565 = data0.Load<float>((min((16u + (v52.w + (8u | v1438))), v10074)) + v10073);
        v1568 = v1565;
    } else {
        v1568 = v1502.z;
    }
    Texture2D<float4> v1590 = ResourceDescriptorHeap[textureSlot(v25)];
    float4 v1591 = v1590.Sample(samp1, float2(v1442, v1441));
    float v1585 = data0.Load<float>(v10073 + min(v52.w + 144u + layerOffset(layerIndex), 0x7fffffc0u - v10073));
    float v1593 = v1585 * v1502.x;
    float v10104 = (1.0f - asfloat(v10091.x)) - v1591.w;
    float4 v1602 = v1601.Sample(v1489, float2(v1442, v1441));
    bool v1605 = (v62 & 1u) == 0u;
    uint v10112;
    float v2241, v2242, v2243;
    if (v1605) {
        uint v10107 = v52.w + 2064u;
        uint v10108 = data0.Load<uint>(v10073 + min(v52.w + 2192u + layerOffset(layerIndex), 0x7fffffc0u - v10073));
        uint v10109 = data0.Load<uint>(v10073 + min(v52.w + 2064u + layerOffset(layerIndex), 0x7fffffc0u - v10073));

        float4 v10110 = sampleLayer((v10109 << 5u), (v10108 << 4u), float2(v1440, asfloat(v1443)));
        uint v10111 = asuint(v10110.x);
        float v1797 = data0.Load<float>((min((v10107 + (4u | v1438)), v10074)) + v10073);
        uint v1845 = data0.Load<uint>(v10073 + min(v52.w + 2196u + layerOffset(layerIndex), 0x7fffffc0u - v10073));
        float4 v1994 = sampleLayer((asuint(v1797) << 5u), (v1845 << 4u), float2(v1444, v1445));
        float v1912 = data0.Load<float>((min((v10107 + (8u | v1438)), v10074)) + v10073);
        uint v1960 = data0.Load<uint>(v10073 + min(v52.w + 2200u + layerOffset(layerIndex), 0x7fffffc0u - v10073));
        float4 v2109 = sampleLayer((asuint(v1912) << 5u), (v1960 << 4u), float2(v1446, v1447));
        float v2027 = data0.Load<float>((min((v10107 + (12u | v1438)), v10074)) + v10073);
        uint v2075 = data0.Load<uint>(v10073 + min(v52.w + 2204u + layerOffset(layerIndex), 0x7fffffc0u - v10073));
        float4 v2224 = sampleLayer((asuint(v2027) << 5u), (v2075 << 4u), float2(v10089, v10090));
        v10112 = v10111;
        v2241 = v1994.x;
        v2242 = v2109.x;
        v2243 = v2224.x;
    } else {
        uint v10105 = data0.Load((min((2064u + v1478), v10074)) + v10073);
        uint v10106 = data0.Load<uint>(v10073 + min(v52.w + 2192u + layerOffset(layerIndex), 0x7fffffc0u - v10073));
        float4 v1759 = sampleLayer((v10105 << 5u), (v10106 << 4u), float2(v1440, asfloat(v1443)));
        v10112 = asuint(v1759.x);
        v2241 = v1759.y;
        v2242 = v1759.z;
        v2243 = v1759.w;
    }
    uint3 v2260 = data0.Load3((min((2320u + v1478), v10074)) + v10073);
    float v2267 = data0.Load<float>((min((v52.w + 3616u), v10074)) + v10073);
    bool v2275 = 0.5f > v1602.y;
    float3 rgb0 = rampRGB(v2260, v2275, v1602.y);
    float v2306 = rgb0.x;
    float v2307 = rgb0.y;
    float v2308 = rgb0.z;
    float v2310 = float(v2260.y >> 24u);
    float v2314 = 0.003921569f * v2310;
    float v2312 = mad(-0.003921569f, v2310, 1.0f) * v1602.y;
    float v2316 = 0.003921569f * v2307;
    uint v2320 = 2576u + v1478;
    float v2319 = mad((0.003921569f * v2308), v2314, v2312);
    float v2317 = mad(v2316, v2314, v2312);
    float v2315 = mad((0.003921569f * v2306), v2314, v2312);
    float v2934, v2935, v2936;
    if (v1605) {
        uint v10117 = data0.Load((min((796u + v1478), v10074)) + v10073);
        uint v2629 = data0.Load((min((1052u + v1478), v10074)) + v10073);
        uint v2634 = data0.Load((min((1308u + v1478), v10074)) + v10073);
        uint v2639 = data0.Load((min((1564u + v1478), v10074)) + v10073);
        uint3 v2648 = data0.Load3(min(v2320, v10074) + v10073);
        float v10118 = data0.Load<float>((min((924u + v1478), v10074)) + v10073);
        float v2660 = data0.Load<float>((min((1180u + v1478), v10074)) + v10073);
        float v2655 = data0.Load<float>((min((1436u + v1478), v10074)) + v10073);
        float v2665 = data0.Load<float>((min((1692u + v1478), v10074)) + v10073);
        uint3 v2675 = data0.Load3((min((2704u + v1478), v10074)) + v10073);
        float v10119 = (1u == ((v10117 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v2686 = (1u == ((v2629 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v2681 = (1u == ((v2634 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v2689 = (mad(mad(v2686, -2.0f, 1.0f), v2241, v2686)) * v2660;
        float v2692 = (1u == ((v2639 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v10120 = (mad(mad(v10119, -2.0f, 1.0f), asfloat(v10112), v10119)) * v10118;
        float v2700 = (mad(mad(v2681, -2.0f, 1.0f), v2242, v2681)) * v2655;
        float v2701 = (mad(mad(v2692, -2.0f, 1.0f), v2243, v2692)) * v2665;
        uint3 v2706 = data0.Load3((min((2832u + v1478), v10074)) + v10073);
        uint3 v2713 = data0.Load3((min((2960u + v1478), v10074)) + v10073);
        float3 rgb1 = rampRGB(v2648, v2275, v1602.y);
        float v2753 = rgb1.x;
        float v2754 = rgb1.y;
        float v2755 = rgb1.z;
        float v2759 = 0.003921569f * (float(v2648.y >> 24u));
        float v2761 = v10120 * v2759;
        float v2760 = mad(-v10120, v2759, 1.0f);
        float v2766 = mad(v2760, v2319, (v2761 * (0.003921569f * v2755)));
        float v2769 = mad(v2760, v2317, ((0.003921569f * v2754) * v2761));
        float v2770 = mad(v2760, v2315, ((0.003921569f * v2753) * v2761));
        float3 rgb2 = rampRGB(v2675, v2275, v1602.y);
        float v2807 = rgb2.x;
        float v2808 = rgb2.y;
        float v2809 = rgb2.z;
        float v2813 = 0.003921569f * (float(v2675.y >> 24u));
        float v2815 = v2689 * v2813;
        float v2814 = mad(-v2689, v2813, 1.0f);
        float v2820 = mad(v2814, v2766, (v2815 * (0.003921569f * v2809)));
        float v2823 = mad(v2814, v2769, ((0.003921569f * v2808) * v2815));
        float v2824 = mad(v2814, v2770, ((0.003921569f * v2807) * v2815));
        float3 rgb3 = rampRGB(v2706, v2275, v1602.y);
        float v2861 = rgb3.x;
        float v2862 = rgb3.y;
        float v2863 = rgb3.z;
        float v2867 = 0.003921569f * (float(v2706.y >> 24u));
        float v2869 = v2700 * v2867;
        float v2868 = mad(-v2700, v2867, 1.0f);
        float v2874 = mad(v2868, v2820, (v2869 * (0.003921569f * v2863)));
        float v2877 = mad(v2868, v2823, ((0.003921569f * v2862) * v2869));
        float v2878 = mad(v2868, v2824, ((0.003921569f * v2861) * v2869));
        float3 rgb4 = rampRGB(v2713, v2275, v1602.y);
        float v2915 = rgb4.x;
        float v2916 = rgb4.y;
        float v2917 = rgb4.z;
        float v2921 = 0.003921569f * (float(v2713.y >> 24u));
        float v2923 = v2701 * v2921;
        float v2922 = mad(-v2701, v2921, 1.0f);
        v2934 = (mad(v2922, v2877, ((0.003921569f * v2916) * v2923)));
        v2935 = (mad(v2922, v2878, ((0.003921569f * v2915) * v2923)));
        v2936 = (mad(v2922, v2874, (v2923 * (0.003921569f * v2917))));
    } else {
        float3 v2337 = data0.Load<float3>(min(v2320, v10074) + v10073);
        uint v2341 = asuint(v2337.y);
        bool v2342 = 0xffffffu < v2341;
        uint v2557;
        float v2558, v2559;
        if (v2342) {
            float v2351 = v2275 ? (v1602.y * (v2241 + v2241)) : (mad((-2.0f * (1.0f - v1602.y)), (1.0f - v2241), 1.0f));
            bool v2358 = 0.5f > v2351;
            float v2357 = float(v2341 & 255u);
            float v2355 = float((v2341 >> 8u) & 255u);
            float v2353 = float((v2341 >> 16u) & 255u);
            float v2391, v2392, v2393;
            if (v2358) {
                uint v2376 = asuint(v2337.x);
                float v2378 = float(v2376 & 255u);
                float v2383 = float((v2376 >> 8u) & 255u);
                float v2387 = float((v2376 >> 16u) & 255u);
                float v2380 = v2351 + v2351;
#else
    uint v17 = (rawShifts >> 20u) & 12u;
    uint v25 = data4.Load((min((v12.z + 8u), (0x7fffffc0u - v17))) + v17);
    uint2 v32 = stream131.Load2(20u + ((rawShifts >> 4u) & 12u));
#ifdef GBUFFER_EXTENDED
    uint v65 = (rawShifts >> 22u) & 12u;
    uint v66 = 0x7fffffc0u - v65;
    uint v67 = v32.x * 48u;
    uint v73 = data3.Load((min((v67 + 28u), v66)) + v65);
    uint v38 = v10.x >> 5u;
    uint v41 = descriptors.Load((v38 << 2u) + 80u);
    uint v47 = buf(v41).base;
    uint4 v52 = cb128[1u + zero];
    ByteAddressBuffer v61 = ResourceDescriptorHeap[buf(v41).slot];
    uint v62 = v61.Load((min((v52.w + 3600u), (0x7fffffc0u - v47))) + v47);
    uint v78 = data3.Load((min((v67 | 4u), v66)) + v65);
    uint layerIndex, v1436, v10003;
    float v1437, v1438, v10002, v1441, v1440, v1443, v1445, v1446;
    float v1447;
#else
    uint v38 = v10.x >> 5u;
    uint v41 = descriptors.Load((v38 << 2u) + 80u);
    uint v47 = buf(v41).base;
    uint4 v52 = cb128[1u + zero];
    ByteAddressBuffer v61 = ResourceDescriptorHeap[buf(v41).slot];
    uint v62 = v61.Load((min((v52.w + 3600u), (0x7fffffc0u - v47))) + v47);
    uint v65 = (rawShifts >> 22u) & 12u;
    uint v66 = 0x7fffffc0u - v65;
    uint v67 = v32.x * 48u;
    uint v73 = data3.Load((min((v67 + 28u), v66)) + v65);
    uint v78 = data3.Load((min((v67 | 4u), v66)) + v65);
    float v82 = input.t11.z * input.t11.x;
    float v91 = mad(input.t1.y, input.t5.x, (-(input.t1.x * input.t5.y)));
    float v93 = mad(v91, input.t11.y, (input.t5.z * input.t11.x));
    float v95 = input.t11.z * (-input.t11.y);
    float v100 = mad(input.t1.z, input.t5.y, (-(input.t1.y * input.t5.z)));
    float v101 = mad(v100, v82, (input.t5.x * v95));
    float v105 = mad(input.t1.x, input.t5.z, (-(input.t1.z * input.t5.x)));
    float v106 = mad(v105, v82, (input.t5.y * v95));
    float v108 = mad(v91, v82, (input.t5.z * v95));
    float v117 = mad(v100, input.t11.y, (input.t5.x * input.t11.x));
    float v119 = v91 * input.t5.w;
    float v120 = v105 * input.t5.w;
    float v121 = v100 * input.t5.w;
    float v123 = mad(v105, input.t11.y, (input.t5.y * input.t11.x));
    uint v1436, layerIndex;
    float v1437, v1438, v1440, v1441, v1442, v1443, v1444, v1445;
    float v1446, v1447;
#endif
    if (((1u << ((v32.y + 1u) & 31u)) & v62) != 0u) {
        uint v150 = descriptors.Load((v38 << 2u) + 80u);
        uint v156 = buf(v150).base;
        uint v157 = 0x7fffffc0u - v156;
        ByteAddressBuffer v164 = ResourceDescriptorHeap[buf(v150).slot];
        uint v165 = v164.Load(min(v52.w, v157) + v156);
        Texture2D<float4> v170 = ResourceDescriptorHeap[textureSlot(v165)];
        float4 v171 = v170.SampleBias(samp0, float2(input.t0.x, input.t0.y), -1.0f);
        uint transformIndex = min(7u, (uint(63.0f * v171.x)));
        uint v414 = transformIndex << 4u;
        uint v415 = v52.w + v414;
        float3 v419 = v164.Load<float3>((min((528u + v415), v157)) + v156);
        float3 v426 = v164.Load<float3>((min((656u + v415), v157)) + v156);
        float v444 = mad(v419.y, input.t0.w, mad(v419.x, input.t0.z, v419.z));
#ifdef GBUFFER_EXTENDED
        float v10000 = mad(v426.y, input.t0.w, mad(v426.x, input.t0.z, v426.z));

        // The selected transform is one float3 per 16-byte row, eight rows per field.
        float3 uvRow0 = asfloat(read3(v164, v156, v52.w + 784u + (transformIndex << 4u)));
        float3 uvRow1 = asfloat(read3(v164, v156, v52.w + 912u + (transformIndex << 4u)));
        float v556 = mad(uvRow0.y, input.t0.w, mad(uvRow0.x, input.t0.z, uvRow0.z));
        float3 uvRow2 = asfloat(read3(v164, v156, v52.w + 1040u + (transformIndex << 4u)));
        float v949 = mad(uvRow1.y, input.t0.w, mad(uvRow1.x, input.t0.z, uvRow1.z));
        float3 uvRow3 = asfloat(read3(v164, v156, v52.w + 1168u + (transformIndex << 4u)));
        float3 uvRow4 = asfloat(read3(v164, v156, v52.w + 1296u + (transformIndex << 4u)));
        float3 uvRow5 = asfloat(read3(v164, v156, v52.w + 1424u + (transformIndex << 4u)));
        float v1237 = mad(uvRow4.y, input.t0.w, mad(uvRow4.x, input.t0.z, uvRow4.z));
        float3 uvRow6 = asfloat(read3(v164, v156, v52.w + 1552u + (transformIndex << 4u)));
        float v1360 = mad(uvRow5.y, input.t0.w, mad(uvRow5.x, input.t0.z, uvRow5.z));
        float v10001 = mad(uvRow3.y, input.t0.w, mad(uvRow3.x, input.t0.z, uvRow3.z));
        float v1425 = mad(uvRow6.y, input.t0.w, mad(uvRow6.x, input.t0.z, uvRow6.z));
        float3 uvRow7 = asfloat(read3(v164, v156, v52.w + 1680u + (transformIndex << 4u)));
        float v1434 = mad(uvRow7.y, input.t0.w, mad(uvRow7.x, input.t0.z, uvRow7.z));
        layerIndex = transformIndex;
        v1436 = v414;
        v1437 = v556;
        v1438 = v949;
        v10002 = (mad(uvRow2.y, input.t0.w, mad(uvRow2.x, input.t0.z, uvRow2.z)));
        v1441 = v444;
        v1440 = v10000;
        v1443 = v10001;
        v10003 = asuint(v1237);
        v1445 = v1360;
        v1446 = v1425;
        v1447 = v1434;
    } else {
        layerIndex = input.color0.x;
        v1436 = (input.color0.x << 4u);
        v1437 = input.t11.x;
        v1438 = input.t11.y;
        v10002 = input.t11.z;
        v1441 = input.t0.z;
        v1440 = input.t0.w;
        v1443 = input.t11.w;
        v10003 = asuint(input.t17.x);
        v1445 = input.t17.y;
        v1446 = input.t17.z;
        v1447 = input.t17.w;
    }
    uint v1449 = (v38 << 2u) + 80u;
    uint v1450 = descriptors.Load(v1449);
    uint v1456 = buf(v1450).base;
    uint v1457 = 0x7fffffc0u - v1456;
    ByteAddressBuffer v1465 = ResourceDescriptorHeap[buf(v1450).slot];
    uint3 v9100 = read3(v1465, v1456, v52.w + 4u);
    uint v10004 = v52.w + v1436;
    uint v1482 = v1465.Load((min((1936u + v10004), v1457)) + v1456);
    Texture2D<float4> v1487 = ResourceDescriptorHeap[textureSlot(v9100.y)];
    SamplerState v1489 = SamplerDescriptorHeap[82u];
    float4 v1490 = v1487.Sample(v1489, float2(input.t0.x, input.t0.y));
    float v7313 = v1465.Load<float>(v1456 + min(v52.w + 3660u + layerOffset(layerIndex), 0x7fffffc0u - v1456));
    uint v1496 = v1482 & 0x7ffffffu;
    Texture2D<float4> v1499 = ResourceDescriptorHeap[NonUniformResourceIndex(min(v1496, 0x9423eu))];
    float4 v1502 = v1499.Sample(samp1, float2(v1441, v1440));
    uint v1508 = v1465.Load((min((16u + v10004), v1457)) + v1456);
    float v1515 = mad(input.t1.x, input.t1.x, (input.t1.y * input.t1.y));
    float v10005 = mad(input.t6.x, input.t6.x, (input.t6.y * input.t6.y));
    float v1513 = mad(input.t5.x, input.t5.x, (input.t5.y * input.t5.y));
#else

        // The selected transform is one float3 per 16-byte row, eight rows per field.
        float3 uvRow0 = asfloat(read3(v164, v156, v52.w + 784u + (transformIndex << 4u)));
        float v447 = mad(v426.y, input.t0.w, mad(v426.x, input.t0.z, v426.z));
        float v556 = mad(uvRow0.y, input.t0.w, mad(uvRow0.x, input.t0.z, uvRow0.z));
        float3 uvRow1 = asfloat(read3(v164, v156, v52.w + 912u + (transformIndex << 4u)));
        float v701 = mad(uvRow1.y, input.t0.w, mad(uvRow1.x, input.t0.z, uvRow1.z));
        float3 uvRow2 = asfloat(read3(v164, v156, v52.w + 1040u + (transformIndex << 4u)));
        float3 uvRow3 = asfloat(read3(v164, v156, v52.w + 1168u + (transformIndex << 4u)));
        float v949 = mad(uvRow2.y, input.t0.w, mad(uvRow2.x, input.t0.z, uvRow2.z));
        float3 uvRow4 = asfloat(read3(v164, v156, v52.w + 1296u + (transformIndex << 4u)));
        float v1108 = mad(uvRow3.y, input.t0.w, mad(uvRow3.x, input.t0.z, uvRow3.z));
        float3 uvRow5 = asfloat(read3(v164, v156, v52.w + 1424u + (transformIndex << 4u)));
        float v1237 = mad(uvRow4.y, input.t0.w, mad(uvRow4.x, input.t0.z, uvRow4.z));
        float3 uvRow6 = asfloat(read3(v164, v156, v52.w + 1552u + (transformIndex << 4u)));
        float v1360 = mad(uvRow5.y, input.t0.w, mad(uvRow5.x, input.t0.z, uvRow5.z));
        float v1425 = mad(uvRow6.y, input.t0.w, mad(uvRow6.x, input.t0.z, uvRow6.z));
        float3 uvRow7 = asfloat(read3(v164, v156, v52.w + 1680u + (transformIndex << 4u)));
        float v1434 = mad(uvRow7.y, input.t0.w, mad(uvRow7.x, input.t0.z, uvRow7.z));
        v1436 = v414;
        v1437 = v556;
        v1438 = v701;
        layerIndex = transformIndex;
        v1440 = v447;
        v1441 = v444;
        v1442 = v949;
        v1443 = v1108;
        v1444 = v1237;
        v1445 = v1360;
        v1446 = v1425;
        v1447 = v1434;
    } else {
        v1436 = (input.color0.x << 4u);
        v1437 = input.t8.x;
        v1438 = input.t8.y;
        layerIndex = input.color0.x;
        v1440 = input.t0.w;
        v1441 = input.t0.z;
        v1442 = input.t8.z;
        v1443 = input.t8.w;
        v1444 = input.t14.x;
        v1445 = input.t14.y;
        v1446 = input.t14.z;
        v1447 = input.t14.w;
    }
    uint v1449 = (v38 << 2u) + 80u;
    uint v1450 = descriptors.Load(v1449);
    uint v1456 = buf(v1450).base;
    uint v1457 = 0x7fffffc0u - v1456;
    ByteAddressBuffer v1465 = ResourceDescriptorHeap[buf(v1450).slot];
    uint3 v9100 = read3(v1465, v1456, v52.w + 4u);
    uint v1478 = v52.w + v1436;
    uint v1482 = v1465.Load((min((1936u + v1478), v1457)) + v1456);
    Texture2D<float4> v1487 = ResourceDescriptorHeap[textureSlot(v9100.y)];
    SamplerState v1489 = SamplerDescriptorHeap[82u];
    float4 v1490 = v1487.Sample(v1489, float2(input.t0.x, input.t0.y));
    uint v1496 = v1482 & 0x7ffffffu;
    Texture2D<float4> v1499 = ResourceDescriptorHeap[NonUniformResourceIndex(min(v1496, 0x9423eu))];
    float4 v1502 = v1499.Sample(samp1, float2(v1441, v1440));
    uint v1508 = v1465.Load((min((16u + v1478), v1457)) + v1456);
    float v1513 = mad(input.t5.x, input.t5.x, (input.t5.y * input.t5.y));
    float v1515 = mad(input.t1.x, input.t1.x, (input.t1.y * input.t1.y));
#endif
    float v1542;
    if (0u == (0x20000u & v1508)) {
        uint v1518 = descriptors.Load(v1449);
        uint v1524 = buf(v1518).base;
        uint v1530 = (min((3648u + (v52.w + (4u | v1436))), (0x7fffffc0u - v1524))) + v1524;
        ByteAddressBuffer v1535 = ResourceDescriptorHeap[buf(v1518).slot];
        uint v1536 = v1535.Load(v1530);
        v1542 = (0.003921569f * (float(v1536 >> 24u)));
    } else {
        v1542 = v1502.z;
    }
    float v1568;
    if (0u == (0x10000u & v1508)) {
        uint v1547 = descriptors.Load(v1449);
        uint v1553 = buf(v1547).base;
        uint v1559 = (min((16u + (v52.w + (8u | v1436))), (0x7fffffc0u - v1553))) + v1553;
        ByteAddressBuffer v1564 = ResourceDescriptorHeap[buf(v1547).slot];
        float v1565 = v1564.Load<float>(v1559);
        v1568 = v1565;
    } else {
        v1568 = v1502.z;
    }
    uint v1569 = descriptors.Load(v1449);
    uint v1575 = buf(v1569).base;
#ifdef GBUFFER_EXTENDED
    uint v1478 = v52.w + v1436;
#endif
    ByteAddressBuffer v1584 = ResourceDescriptorHeap[buf(v1569).slot];
    float v1585 = v1584.Load<float>((min((144u + v1478), (0x7fffffc0u - v1575))) + v1575);
    Texture2D<float4> v1590 = ResourceDescriptorHeap[textureSlot(v25)];
    float4 v1591 = v1590.Sample(samp1, float2(v1441, v1440));
    float v1593 = v1585 * v1502.x;
    float4 v1595 = cb129[5u + zero];
    float v1598 = (1.0f - v1595.x) - v1591.w;
    Texture2D<float4> v1601 = ResourceDescriptorHeap[NonUniformResourceIndex(min(v1496, 0x9423eu))];
    float4 v1602 = v1601.Sample(v1489, float2(v1441, v1440));
    bool v1605 = (v62 & 1u) == 0u;
#ifdef GBUFFER_EXTENDED
    uint v10006 = 2064u + v1478;
    uint v5476, v10010, v10011;
    float v2240, v2242, v2243;
    if (v1605) {
        uint v1781 = descriptors.Load(v1449);
        uint v1787 = buf(v1781).base;
        ByteAddressBuffer v1796 = ResourceDescriptorHeap[buf(v1781).slot];
        float v1797 = v1796.Load<float>((min(v10006, (0x7fffffc0u - v1787))) + v1787);
        uint v1845 = v1796.Load<uint>(v1787 + min(v52.w + 2192u + layerOffset(layerIndex), 0x7fffffc0u - v1787));

        float4 v1879 = sampleLayer((asuint(v1797) << 5u), (v1845 << 4u), float2(v1437, v1438));
        uint v1894 = descriptors.Load(v1449);
        uint v1900 = buf(v1894).base;
        ByteAddressBuffer v1911 = ResourceDescriptorHeap[buf(v1894).slot];
        uint v1960 = v1911.Load<uint>(v1900 + min(v52.w + 2196u + layerOffset(layerIndex), 0x7fffffc0u - v1900));
        uint v10007 = v1911.Load<uint>(v1900 + min(v52.w + 2068u + layerOffset(layerIndex), 0x7fffffc0u - v1900));
        float4 v10008 = sampleLayer((v10007 << 5u), (v1960 << 4u), float2(v10002, v1443));
        uint v10009 = asuint(v10008.x);
        uint v2009 = descriptors.Load(v1449);
        uint v2015 = buf(v2009).base;
        uint v2021 = (min((2064u + (v52.w + (8u | v1436))), (0x7fffffc0u - v2015))) + v2015;
        ByteAddressBuffer v2026 = ResourceDescriptorHeap[buf(v2009).slot];
        float v2027 = v2026.Load<float>(v2021);
        uint v2075 = v2026.Load<uint>(v2015 + min(v52.w + 2200u + layerOffset(layerIndex), 0x7fffffc0u - v2015));
        float4 v2109 = sampleLayer((asuint(v2027) << 5u), (v2075 << 4u), float2(asfloat(v10003), v1445));
        uint v2124 = descriptors.Load(v1449);
        uint v2130 = buf(v2124).base;
        uint v2136 = (min((2064u + (v52.w + (12u | v1436))), (0x7fffffc0u - v2130))) + v2130;
        ByteAddressBuffer v2141 = ResourceDescriptorHeap[buf(v2124).slot];
        float v2142 = v2141.Load<float>(v2136);
        uint2 v10070 = read2(v2141, v2130, v52.w + 2196u);
        uint v2190 = v2141.Load<uint>(v2130 + min(v52.w + 2204u + layerOffset(layerIndex), 0x7fffffc0u - v2130));
        float4 v2224 = sampleLayer((asuint(v2142) << 5u), (v2190 << 4u), float2(v1446, v1447));
        v5476 = v10070.x;
        v10010 = v10070.y;
        v2240 = v1879.x;
        v10011 = v10009;
        v2242 = v2109.x;
        v2243 = v2224.x;
    } else {
        uint v1614 = descriptors.Load(v1449);
        uint v1620 = buf(v1614).base;
        ByteAddressBuffer v1629 = ResourceDescriptorHeap[buf(v1614).slot];
        uint v1720 = v1629.Load((min(v10006, (0x7fffffc0u - v1620))) + v1620);
        uint v1719 = v1629.Load<uint>(v1620 + min(v52.w + 2192u + layerOffset(layerIndex), 0x7fffffc0u - v1620));
        float4 v1759 = sampleLayer((v1720 << 5u), (v1719 << 4u), float2(v1437, v1438));
        v5476 = 0u;
        v10010 = 0u;
        v2240 = v1759.x;
        v10011 = asuint(v1759.y);
#else
    float v2240, v2241, v2242, v2243;
    if (v1605) {
        uint v1781 = descriptors.Load(v1449);
        uint v1787 = buf(v1781).base;
        ByteAddressBuffer v1796 = ResourceDescriptorHeap[buf(v1781).slot];
        float v1797 = v1796.Load<float>((min((2064u + v1478), (0x7fffffc0u - v1787))) + v1787);
        uint v1845 = v1796.Load<uint>(v1787 + min(v52.w + 2192u + layerOffset(layerIndex), 0x7fffffc0u - v1787));

        float4 v1879 = sampleLayer((asuint(v1797) << 5u), (v1845 << 4u), float2(v1437, v1438));
        uint v1894 = descriptors.Load(v1449);
        uint v1900 = buf(v1894).base;
        uint v1906 = (min((2064u + (v52.w + (4u | v1436))), (0x7fffffc0u - v1900))) + v1900;
        ByteAddressBuffer v1911 = ResourceDescriptorHeap[buf(v1894).slot];
        float v1912 = v1911.Load<float>(v1906);
        uint v1960 = v1911.Load<uint>(v1900 + min(v52.w + 2196u + layerOffset(layerIndex), 0x7fffffc0u - v1900));
        float4 v1994 = sampleLayer((asuint(v1912) << 5u), (v1960 << 4u), float2(v1442, v1443));
        uint v2009 = descriptors.Load(v1449);
        uint v2015 = buf(v2009).base;
        uint v2021 = (min((2064u + (v52.w + (8u | v1436))), (0x7fffffc0u - v2015))) + v2015;
        ByteAddressBuffer v2026 = ResourceDescriptorHeap[buf(v2009).slot];
        float v2027 = v2026.Load<float>(v2021);
        uint v2075 = v2026.Load<uint>(v2015 + min(v52.w + 2200u + layerOffset(layerIndex), 0x7fffffc0u - v2015));
        float4 v2109 = sampleLayer((asuint(v2027) << 5u), (v2075 << 4u), float2(v1444, v1445));
        uint v2124 = descriptors.Load(v1449);
        uint v2130 = buf(v2124).base;
        uint v2136 = (min((2064u + (v52.w + (12u | v1436))), (0x7fffffc0u - v2130))) + v2130;
        ByteAddressBuffer v2141 = ResourceDescriptorHeap[buf(v2124).slot];
        float v2142 = v2141.Load<float>(v2136);
        uint v2190 = v2141.Load<uint>(v2130 + min(v52.w + 2204u + layerOffset(layerIndex), 0x7fffffc0u - v2130));
        float4 v2224 = sampleLayer((asuint(v2142) << 5u), (v2190 << 4u), float2(v1446, v1447));
        v2240 = v1879.x;
        v2241 = v1994.x;
        v2242 = v2109.x;
        v2243 = v2224.x;
    } else {
        uint v1614 = descriptors.Load(v1449);
        uint v1620 = buf(v1614).base;
        ByteAddressBuffer v1629 = ResourceDescriptorHeap[buf(v1614).slot];
        uint v1719 = v1629.Load<uint>(v1620 + min(v52.w + 2192u + layerOffset(layerIndex), 0x7fffffc0u - v1620));
        uint v1720 = v1629.Load<uint>(v1620 + min(v52.w + 2064u + layerOffset(layerIndex), 0x7fffffc0u - v1620));
        float4 v1759 = sampleLayer((v1720 << 5u), (v1719 << 4u), float2(v1437, v1438));
        v2240 = v1759.x;
        v2241 = v1759.y;
#endif
        v2242 = v1759.z;
        v2243 = v1759.w;
    }
    uint v2244 = descriptors.Load(v1449);
    uint v2250 = buf(v2244).base;
    uint v2251 = 0x7fffffc0u - v2250;
    ByteAddressBuffer v2259 = ResourceDescriptorHeap[buf(v2244).slot];
    uint3 v2260 = v2259.Load3((min((2320u + v1478), v2251)) + v2250);
    float v2267 = v2259.Load<float>((min((v52.w + 3616u), v2251)) + v2250);
    bool v2275 = 0.5f > v1602.y;
    float3 rgb0 = rampRGB(v2260, v2275, v1602.y);
    float v2306 = rgb0.x;
    float v2307 = rgb0.y;
    float v2308 = rgb0.z;
    float v2310 = float(v2260.y >> 24u);
    float v2312 = mad(-0.003921569f, v2310, 1.0f) * v1602.y;
    float v2314 = 0.003921569f * v2310;
    float v2315 = mad((0.003921569f * v2306), v2314, v2312);
#ifdef GBUFFER_EXTENDED
    float v2317 = mad((0.003921569f * v2307), v2314, v2312);
#else
    float v2316 = 0.003921569f * v2307;
    float v2317 = mad(v2316, v2314, v2312);
#endif
    float v2319 = mad((0.003921569f * v2308), v2314, v2312);
    uint v2320 = 2576u + v1478;
    float v2934, v2935, v2936;
    if (v1605) {
        uint v2613 = descriptors.Load(v1449);
        uint v2619 = buf(v2613).base;
        uint v2620 = 0x7fffffc0u - v2619;
        ByteAddressBuffer v2628 = ResourceDescriptorHeap[buf(v2613).slot];
        uint v2629 = v2628.Load((min((796u + v1478), v2620)) + v2619);
        uint v2634 = v2628.Load((min((1052u + v1478), v2620)) + v2619);
        uint v2639 = v2628.Load((min((1308u + v1478), v2620)) + v2619);
        uint v2644 = v2628.Load((min((1564u + v1478), v2620)) + v2619);
        uint3 v2648 = v2628.Load3(min(v2320, v2620) + v2619);
        float v2655 = v2628.Load<float>((min((924u + v1478), v2620)) + v2619);
        float v2660 = v2628.Load<float>((min((1180u + v1478), v2620)) + v2619);
        float v2665 = v2628.Load<float>((min((1436u + v1478), v2620)) + v2619);
        float v2670 = v2628.Load<float>((min((1692u + v1478), v2620)) + v2619);
        uint3 v2675 = v2628.Load3((min((2704u + v1478), v2620)) + v2619);
#ifdef GBUFFER_EXTENDED
        uint3 v2706 = v2628.Load3((min((2832u + v1478), v2620)) + v2619);
        uint3 v2713 = v2628.Load3((min((2960u + v1478), v2620)) + v2619);
        float v2686 = (1u == ((v2629 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v10017 = (1u == ((v2634 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v2700 = (mad(mad(v2686, -2.0f, 1.0f), v2240, v2686)) * v2655;
        float v2689 = (mad(mad(v10017, -2.0f, 1.0f), asfloat(v10011), v10017)) * v2660;
        float v2681 = (1u == ((v2639 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v2701 = (mad(mad(v2681, -2.0f, 1.0f), v2242, v2681)) * v2665;
        float v2692 = (1u == ((v2644 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v2702 = (mad(mad(v2692, -2.0f, 1.0f), v2243, v2692)) * v2670;
#else
        float v2681 = (1u == ((v2629 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v2686 = (1u == ((v2634 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v2689 = (mad(mad(v2686, -2.0f, 1.0f), v2241, v2686)) * v2660;
        float v2692 = (1u == ((v2639 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v2697 = (1u == ((v2644 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v2700 = (mad(mad(v2681, -2.0f, 1.0f), v2240, v2681)) * v2655;
        float v2701 = (mad(mad(v2692, -2.0f, 1.0f), v2242, v2692)) * v2665;
        float v2702 = (mad(mad(v2697, -2.0f, 1.0f), v2243, v2697)) * v2670;
        uint3 v2706 = v2628.Load3((min((2832u + v1478), v2620)) + v2619);
        uint3 v2713 = v2628.Load3((min((2960u + v1478), v2620)) + v2619);
#endif
        float3 rgb1 = rampRGB(v2648, v2275, v1602.y);
        float v2753 = rgb1.x;
        float v2754 = rgb1.y;
        float v2755 = rgb1.z;
        float v2759 = 0.003921569f * (float(v2648.y >> 24u));
        float v2760 = mad(-v2700, v2759, 1.0f);
        float v2761 = v2700 * v2759;
        float v2766 = mad(v2760, v2319, (v2761 * (0.003921569f * v2755)));
        float v2769 = mad(v2760, v2317, ((0.003921569f * v2754) * v2761));
        float v2770 = mad(v2760, v2315, ((0.003921569f * v2753) * v2761));
        float3 rgb2 = rampRGB(v2675, v2275, v1602.y);
        float v2807 = rgb2.x;
        float v2808 = rgb2.y;
        float v2809 = rgb2.z;
        float v2813 = 0.003921569f * (float(v2675.y >> 24u));
        float v2814 = mad(-v2689, v2813, 1.0f);
        float v2815 = v2689 * v2813;
        float v2820 = mad(v2814, v2766, (v2815 * (0.003921569f * v2809)));
        float v2823 = mad(v2814, v2769, ((0.003921569f * v2808) * v2815));
        float v2824 = mad(v2814, v2770, ((0.003921569f * v2807) * v2815));
        float3 rgb3 = rampRGB(v2706, v2275, v1602.y);
        float v2861 = rgb3.x;
        float v2862 = rgb3.y;
        float v2863 = rgb3.z;
        float v2867 = 0.003921569f * (float(v2706.y >> 24u));
        float v2868 = mad(-v2701, v2867, 1.0f);
        float v2869 = v2701 * v2867;
        float v2874 = mad(v2868, v2820, (v2869 * (0.003921569f * v2863)));
        float v2877 = mad(v2868, v2823, ((0.003921569f * v2862) * v2869));
        float v2878 = mad(v2868, v2824, ((0.003921569f * v2861) * v2869));
        float3 rgb4 = rampRGB(v2713, v2275, v1602.y);
        float v2915 = rgb4.x;
        float v2916 = rgb4.y;
        float v2917 = rgb4.z;
        float v2921 = 0.003921569f * (float(v2713.y >> 24u));
        float v2922 = mad(-v2702, v2921, 1.0f);
        float v2923 = v2702 * v2921;
        v2934 = (mad(v2922, v2877, ((0.003921569f * v2916) * v2923)));
        v2935 = (mad(v2922, v2878, ((0.003921569f * v2915) * v2923)));
        v2936 = (mad(v2922, v2874, (v2923 * (0.003921569f * v2917))));
    } else {
        uint v2322 = descriptors.Load(v1449);
        uint v2328 = buf(v2322).base;
        ByteAddressBuffer v2336 = ResourceDescriptorHeap[buf(v2322).slot];
        float3 v2337 = v2336.Load<float3>((min(v2320, (0x7fffffc0u - v2328))) + v2328);
        uint v2341 = asuint(v2337.y);
        bool v2342 = 0xffffffu < v2341;
#ifdef GBUFFER_EXTENDED
        uint v2557, v2558;
        float v2559;
        if (v2342) {
            float v2241 = asfloat(v10011);
#else
        uint v2557;
        float v2558, v2559;
        if (v2342) {
#endif
            float v2351 = v2275 ? (v1602.y * (v2241 + v2241)) : (mad((-2.0f * (1.0f - v1602.y)), (1.0f - v2241), 1.0f));
            float v2353 = float((v2341 >> 16u) & 255u);
            float v2355 = float((v2341 >> 8u) & 255u);
            float v2357 = float(v2341 & 255u);
            bool v2358 = 0.5f > v2351;
            float v2391, v2392, v2393;
            if (v2358) {
                uint v2376 = asuint(v2337.x);
                float v2378 = float(v2376 & 255u);
                float v2380 = v2351 + v2351;
                float v2383 = float((v2376 >> 8u) & 255u);
                float v2387 = float((v2376 >> 16u) & 255u);
#endif
                v2391 = (mad((v2353 - v2387), v2380, v2387));
                v2392 = (mad((v2355 - v2383), v2380, v2383));
                v2393 = (mad((v2357 - v2378), v2380, v2378));
            } else {
                uint v2360 = asuint(v2337.z);
                float v2365 = (v2351 + -0.5f) * 2.0f;
                v2391 = (mad(((float((v2360 >> 16u) & 255u)) - v2353), v2365, v2353));
                v2392 = (mad(((float((v2360 >> 8u) & 255u)) - v2355), v2365, v2355));
                v2393 = (mad(((float(v2360 & 255u)) - v2357), v2365, v2357));
            }
#ifdef GBUFFER_DIRECT
            float v2415 = float(v2341 >> 24u);
            float v2417 = mad(-0.003921569f, v2415, 1.0f);
            uint3 v2410 = data0.Load3((min((2704u + v1478), v10074)) + v10073);
            float v2416 = 0.003921569f * v2415;
            float v10113 = mad((0.003921569f * v2391), v2416, (v2417 * v2242));
            float v10114 = asfloat(v10112);
            float v2423 = mad(v2417, v10114, ((0.003921569f * v2393) * v2416));
            float v2420 = mad(v2417, v2241, ((0.003921569f * v2392) * v2416));
            float3 rgb5 = rampRGB(v2410, v2358, v2351);
            float v10115 = rgb5.x;
            float v2463 = rgb5.y;
            float v2465 = rgb5.z;
            float v2488 = 0.003921569f * (float(v2410.y >> 24u));
            float v2489 = v2488 * v10114;
            uint3 v2482 = data0.Load3((min((2832u + v1478), v10074)) + v10073);
            float v2495 = mad(-v2488, v10114, 1.0f);
            float v10116 = mad(v2495, v10113, ((0.003921569f * v10115) * v2489));
            float v2496 = mad(v2495, v2423, (v2489 * (0.003921569f * v2465)));
            float v2500 = mad(v2495, v2420, ((0.003921569f * v2463) * v2489));
            float3 rgb6 = rampRGB(v2482, v2358, v2351);
            float v2537 = rgb6.x;
            float v2538 = rgb6.y;
            float v2539 = rgb6.z;
            float v2542 = 0.003921569f * (float(v2482.y >> 24u));
            float v2543 = v2542 * v2242;
            float v2549 = mad(-v2542, v2242, 1.0f);
            v2557 = (asuint(mad(v2549, v2496, (v2543 * (0.003921569f * v2539)))));
            v2558 = (mad(v2549, v2500, ((0.003921569f * v2538) * v2543)));
            v2559 = (mad(v2549, v10116, ((0.003921569f * v2537) * v2543)));
        } else {
            v2557 = v2320;
            v2558 = v2316;
            v2559 = v2337.x;
        }
        uint v2579;
        float v2580, v2581;
        if (v2342) {
            v2579 = v2557;
            v2580 = v2558;
            v2581 = v2559;
        } else {
            float v2565 = v1602.y + v1602.y;
            float v2240 = asfloat(v10112);
            float v2562 = mad((1.0f - v1602.y), -2.0f, -0.0f);
            uint v2576 = asuint(v2275 ? (v2565 * v2240) : (mad(v2562, (1.0f - v2240), 1.0f)));
            v2579 = v2576;
            v2580 = (v2275 ? (v2565 * v2241) : (mad(v2562, (1.0f - v2241), 1.0f)));
            v2581 = (v2275 ? (v2565 * v2242) : (mad(v2562, (1.0f - v2242), 1.0f)));
        }
        float v2598 = data0.Load<float>((min((924u + v1478), v10074)) + v10073);
        float v2601 = saturate(v2598 * v2243);
        float v2607 = saturate(mad(-v2598, v2243, 1.0f));
        v2934 = (mad(v2607, v2317, (v2601 * v2580)));
        v2935 = (mad(v2607, v2315, (v2601 * v2581)));
        v2936 = (mad(v2607, v2319, (v2601 * asfloat(v2579))));
    }
    uint3 v2956 = data0.Load3((min((2448u + v1478), v10074)) + v10073);
    float v3641, v3642, v3643;
    if ((0u != v2956.y) && (v2267 > 0.0f)) {
        float3 rgb7 = rampRGB(v2956, v2275, v1602.y);
        float v3001 = rgb7.x;
        float v3002 = rgb7.y;
        float v3003 = rgb7.z;
        float v3006 = float(v2956.y >> 24u);
        float v3009 = 0.003921569f * v3006;
        float v3008 = mad(-0.003921569f, v3006, 1.0f) * v1602.y;
        uint v10121 = 3088u + v1478;
        float v3014 = mad((0.003921569f * v3003), v3009, v3008);
        float v3012 = mad((0.003921569f * v3002), v3009, v3008);
        float v3010 = mad((0.003921569f * v3001), v3009, v3008);
        float v3630, v3631, v3632;
        if (v1605) {
            uint v3324 = data0.Load((min((796u + v1478), v10074)) + v10073);
            uint v10124 = data0.Load((min((1052u + v1478), v10074)) + v10073);
            uint v3329 = data0.Load((min((1308u + v1478), v10074)) + v10073);
            uint v3334 = data0.Load((min((1564u + v1478), v10074)) + v10073);
            float v10125 = data0.Load<float>((min((924u + v1478), v10074)) + v10073);
            float v3349 = data0.Load<float>((min((1180u + v1478), v10074)) + v10073);
            float v3354 = data0.Load<float>((min((1692u + v1478), v10074)) + v10073);
            uint3 v3359 = data0.Load3(min(v10121, v10074) + v10073);
            uint3 v3366 = data0.Load3((min((3216u + v1478), v10074)) + v10073);
            float v3372 = (1u == ((v3324 >> 2u) & 1u)) ? 1.0f : 0.0f;
            float v3383 = (1u == ((v10124 >> 2u) & 1u)) ? 1.0f : 0.0f;
            float v3378 = data0.Load<float>((min((1436u + v1478), v10074)) + v10073);
            float v3380 = (mad(mad(v3372, -2.0f, 1.0f), asfloat(v10112), v3372)) * v10125;
            float v3389 = (1u == ((v3329 >> 2u) & 1u)) ? 1.0f : 0.0f;
            float v3386 = (mad(mad(v3383, -2.0f, 1.0f), v2241, v3383)) * v3349;
            float v3394 = (1u == ((v3334 >> 2u) & 1u)) ? 1.0f : 0.0f;
            uint3 v3400 = data0.Load3((min((3344u + v1478), v10074)) + v10073);
            uint3 v3407 = data0.Load3((min((3472u + v1478), v10074)) + v10073);
            float v3411 = (mad(mad(v3389, -2.0f, 1.0f), v2242, v3389)) * v3378;
            float v3412 = (mad(mad(v3394, -2.0f, 1.0f), v2243, v3394)) * v3354;
            float3 rgb8 = rampRGB(v3359, v2275, v1602.y);
            float v3449 = rgb8.x;
            float v3450 = rgb8.y;
            float v3451 = rgb8.z;
            float v3455 = 0.003921569f * (float(v3359.y >> 24u));
            float v3457 = v3380 * v3455;
            float v3456 = mad(-v3380, v3455, 1.0f);
            float v3462 = mad(v3456, v3014, (v3457 * (0.003921569f * v3451)));
            float v3465 = mad(v3456, v3010, ((0.003921569f * v3449) * v3457));
            float v3466 = mad(v3456, v3012, ((0.003921569f * v3450) * v3457));
            float3 rgb9 = rampRGB(v3366, v2275, v1602.y);
            float v3503 = rgb9.x;
            float v3504 = rgb9.y;
            float v3505 = rgb9.z;
            float v3509 = 0.003921569f * (float(v3366.y >> 24u));
            float v3511 = v3386 * v3509;
            float v3510 = mad(-v3386, v3509, 1.0f);
            float v3516 = mad(v3510, v3462, (v3511 * (0.003921569f * v3505)));
            float v3519 = mad(v3510, v3466, ((0.003921569f * v3504) * v3511));
            float v3520 = mad(v3510, v3465, ((0.003921569f * v3503) * v3511));
            float3 rgb10 = rampRGB(v3400, v2275, v1602.y);
            float v3557 = rgb10.x;
            float v3558 = rgb10.y;
            float v3559 = rgb10.z;
            float v3563 = 0.003921569f * (float(v3400.y >> 24u));
            float v3565 = v3411 * v3563;
            float v3564 = mad(-v3411, v3563, 1.0f);
            float v3570 = mad(v3564, v3516, (v3565 * (0.003921569f * v3559)));
            float v3573 = mad(v3564, v3519, ((0.003921569f * v3558) * v3565));
            float v3574 = mad(v3564, v3520, ((0.003921569f * v3557) * v3565));
            float3 rgb11 = rampRGB(v3407, v2275, v1602.y);
            float v3611 = rgb11.x;
            float v3612 = rgb11.y;
            float v3613 = rgb11.z;
            float v3617 = 0.003921569f * (float(v3407.y >> 24u));
            float v3619 = v3412 * v3617;
            float v3618 = mad(-v3412, v3617, 1.0f);
            v3630 = (mad(v3618, v3570, (v3619 * (0.003921569f * v3613))));
            v3631 = (mad(v3618, v3573, ((0.003921569f * v3612) * v3619)));
            v3632 = (mad(v3618, v3574, ((0.003921569f * v3611) * v3619)));
        } else {
            float3 v3032 = data0.Load<float3>(min(v10121, v10074) + v10073);
            uint v3036 = asuint(v3032.y);
            bool v3037 = 0xffffffu < v3036;
            float v3252, v3254;
            uint v3253;
            if (v3037) {
                float v3046 = v2275 ? (v1602.y * (v2241 + v2241)) : (mad((-2.0f * (1.0f - v1602.y)), (1.0f - v2241), 1.0f));
                bool v3053 = 0.5f > v3046;
                float v3052 = float(v3036 & 255u);
                float v3050 = float((v3036 >> 8u) & 255u);
                float v3048 = float((v3036 >> 16u) & 255u);
                float v3086, v3087, v3088;
                if (v3053) {
                    uint v3071 = asuint(v3032.x);
                    float v3073 = float(v3071 & 255u);
                    float v3078 = float((v3071 >> 8u) & 255u);
                    float v3082 = float((v3071 >> 16u) & 255u);
                    float v3075 = v3046 + v3046;
#else
            uint v2394 = descriptors.Load(v1449);
            uint v2400 = buf(v2394).base;
            ByteAddressBuffer v2409 = ResourceDescriptorHeap[buf(v2394).slot];
            uint3 v2410 = v2409.Load3((min((2704u + v1478), (0x7fffffc0u - v2400))) + v2400);
            float v2415 = float(v2341 >> 24u);
            float v2416 = 0.003921569f * v2415;
            float v2417 = mad(-0.003921569f, v2415, 1.0f);
            float v2420 = mad((0.003921569f * v2391), v2416, (v2417 * v2242));
            float v2423 = mad(v2417, v2241, ((0.003921569f * v2392) * v2416));
            float v2432 = mad(v2417, v2240, ((0.003921569f * v2393) * v2416));
            float3 rgb5 = rampRGB(v2410, v2358, v2351);
            float v2463 = rgb5.x;
            float v2464 = rgb5.y;
            float v2465 = rgb5.z;
#ifdef GBUFFER_EXTENDED
            float v10012 = 0.003921569f * (float(v2410.y >> 24u));
            float v10013 = v10012 * v2240;
            float v10014 = mad(-v10012, v2240, 1.0f);
            float v10015 = mad(v10014, v2423, ((0.003921569f * v2464) * v10013));
            float v2496 = mad(v10014, v2432, (v10013 * (0.003921569f * v2465)));
            float v2500 = mad(v10014, v2420, ((0.003921569f * v2463) * v10013));
            uint v2466 = descriptors.Load(v1449);
            uint v2472 = buf(v2466).base;
            ByteAddressBuffer v2481 = ResourceDescriptorHeap[buf(v2466).slot];
            uint3 v2482 = v2481.Load3((min((2832u + v1478), (0x7fffffc0u - v2472))) + v2472);
            float3 rgb6 = rampRGB(v2482, v2358, v2351);
            float v2537 = rgb6.x;
            float v2538 = rgb6.y;
            float v2539 = rgb6.z;
            float v2542 = 0.003921569f * (float(v2482.y >> 24u));
            float v2543 = v2542 * v2242;
            float v2549 = mad(-v2542, v2242, 1.0f);
            v2557 = (asuint(mad(v2549, v2496, (v2543 * (0.003921569f * v2539)))));
            v2558 = (asuint(mad(v2549, v10015, ((0.003921569f * v2538) * v2543))));
            v2559 = (mad(v2549, v2500, ((0.003921569f * v2537) * v2543)));
        } else {
            v2557 = v1478;
            v2558 = v2320;
            v2559 = v2337.x;
        }
        uint v2579, v2580;
        float v2581;
        if (v2342) {
            v2579 = v2557;
            v2580 = v2558;
            v2581 = v2559;
        } else {
            float v2562 = mad((1.0f - v1602.y), -2.0f, -0.0f);
            float v2565 = v1602.y + v1602.y;
            float v10016 = asfloat(v10011);
            uint v2576 = asuint(v2275 ? (v2565 * v10016) : (mad(v2562, (1.0f - v10016), 1.0f)));
            v2579 = asuint(v2275 ? (v2565 * v2240) : (mad(v2562, (1.0f - v2240), 1.0f)));
            v2580 = v2576;
            v2581 = (v2275 ? (v2565 * v2242) : (mad(v2562, (1.0f - v2242), 1.0f)));
        }
        uint v2582 = descriptors.Load(v1449);
        uint v2588 = buf(v2582).base;
        ByteAddressBuffer v2597 = ResourceDescriptorHeap[buf(v2582).slot];
        float v2598 = v2597.Load<float>((min((924u + v1478), (0x7fffffc0u - v2588))) + v2588);
        float v2601 = saturate(v2598 * v2243);
        float v2607 = saturate(mad(-v2598, v2243, 1.0f));
        v2934 = (mad(v2607, v2317, (v2601 * asfloat(v2580))));
        v2935 = mad(v2607, v2315, (v2601 * v2581));
        v2936 = (mad(v2607, v2319, (v2601 * asfloat(v2579))));
    }
    uint v2940 = descriptors.Load(v1449);
#else
            uint v2466 = descriptors.Load(v1449);
            uint v2472 = buf(v2466).base;
            ByteAddressBuffer v2481 = ResourceDescriptorHeap[buf(v2466).slot];
            uint3 v2482 = v2481.Load3((min((2832u + v1478), (0x7fffffc0u - v2472))) + v2472);
            float v2488 = 0.003921569f * (float(v2410.y >> 24u));
            float v2489 = v2488 * v2240;
            float v2495 = mad(-v2488, v2240, 1.0f);
            float v2496 = mad(v2495, v2432, (v2489 * (0.003921569f * v2465)));
            float v2499 = mad(v2495, v2423, ((0.003921569f * v2464) * v2489));
            float v2500 = mad(v2495, v2420, ((0.003921569f * v2463) * v2489));
            float3 rgb6 = rampRGB(v2482, v2358, v2351);
            float v2537 = rgb6.x;
            float v2538 = rgb6.y;
            float v2539 = rgb6.z;
            float v2542 = 0.003921569f * (float(v2482.y >> 24u));
            float v2543 = v2542 * v2242;
            float v2549 = mad(-v2542, v2242, 1.0f);
            v2557 = (asuint(mad(v2549, v2496, (v2543 * (0.003921569f * v2539)))));
            v2558 = (mad(v2549, v2499, ((0.003921569f * v2538) * v2543)));
            v2559 = (mad(v2549, v2500, ((0.003921569f * v2537) * v2543)));
        } else {
            v2557 = v2320;
            v2558 = v2316;
            v2559 = v2337.x;
        }
        uint v2579;
        float v2580, v2581;
        if (v2342) {
            v2579 = v2557;
            v2580 = v2558;
            v2581 = v2559;
        } else {
            float v2562 = mad((1.0f - v1602.y), -2.0f, -0.0f);
            float v2565 = v1602.y + v1602.y;
            uint v2576 = asuint(v2275 ? (v2565 * v2240) : (mad(v2562, (1.0f - v2240), 1.0f)));
            v2579 = v2576;
            v2580 = (v2275 ? (v2565 * v2241) : (mad(v2562, (1.0f - v2241), 1.0f)));
            v2581 = (v2275 ? (v2565 * v2242) : (mad(v2562, (1.0f - v2242), 1.0f)));
        }
        uint v2582 = descriptors.Load(v1449);
        uint v2588 = buf(v2582).base;
        ByteAddressBuffer v2597 = ResourceDescriptorHeap[buf(v2582).slot];
        float v2598 = v2597.Load<float>((min((924u + v1478), (0x7fffffc0u - v2588))) + v2588);
        float v2601 = saturate(v2598 * v2243);
        float v2607 = saturate(mad(-v2598, v2243, 1.0f));
        v2934 = (mad(v2607, v2317, (v2601 * v2580)));
        v2935 = (mad(v2607, v2315, (v2601 * v2581)));
        v2936 = (mad(v2607, v2319, (v2601 * asfloat(v2579))));
    }
    uint v2939 = ((v10.x >> 5u) << 2u) + 80u;
    uint v2940 = descriptors.Load(v2939);
#endif
    uint v2946 = buf(v2940).base;
    ByteAddressBuffer v2955 = ResourceDescriptorHeap[buf(v2940).slot];
    uint3 v2956 = v2955.Load3((min((2448u + v1478), (0x7fffffc0u - v2946))) + v2946);
    float v3641, v3642, v3643;
    if ((0u != v2956.y) && (v2267 > 0.0f)) {
        float3 rgb7 = rampRGB(v2956, v2275, v1602.y);
        float v3001 = rgb7.x;
        float v3002 = rgb7.y;
        float v3003 = rgb7.z;
        float v3006 = float(v2956.y >> 24u);
        float v3008 = mad(-0.003921569f, v3006, 1.0f) * v1602.y;
        float v3009 = 0.003921569f * v3006;
        float v3010 = mad((0.003921569f * v3001), v3009, v3008);
        float v3012 = mad((0.003921569f * v3002), v3009, v3008);
        float v3014 = mad((0.003921569f * v3003), v3009, v3008);
        float v3630, v3631, v3632;
        if (v1605) {
#ifdef GBUFFER_EXTENDED
            uint v3308 = descriptors.Load(((v10.x >> 5u) << 2u) + 80u);
            uint v3314 = buf(v3308).base;
            uint v3315 = 0x7fffffc0u - v3314;
            ByteAddressBuffer v3323 = ResourceDescriptorHeap[buf(v3308).slot];
            uint v3324 = v3323.Load((min((796u + v1478), v3315)) + v3314);
            uint v3329 = v3323.Load((min((1052u + v1478), v3315)) + v3314);
            uint v3334 = v3323.Load((min((1308u + v1478), v3315)) + v3314);
            uint v3339 = v3323.Load((min((1564u + v1478), v3315)) + v3314);
            uint3 v3359 = v3323.Load3((min((3088u + v1478), v3315)) + v3314);
            float v3378 = v3323.Load<float>((min((924u + v1478), v3315)) + v3314);
            float v3349 = v3323.Load<float>((min((1180u + v1478), v3315)) + v3314);
            float v3344 = v3323.Load<float>((min((1436u + v1478), v3315)) + v3314);
            float v3354 = v3323.Load<float>((min((1692u + v1478), v3315)) + v3314);
            uint3 v3366 = v3323.Load3((min((3216u + v1478), v3315)) + v3314);
            uint3 v3400 = v3323.Load3((min((3344u + v1478), v3315)) + v3314);
            uint3 v3407 = v3323.Load3((min((3472u + v1478), v3315)) + v3314);
            float v3389 = (1u == ((v3324 >> 2u) & 1u)) ? 1.0f : 0.0f;
            float v10021 = (1u == ((v3329 >> 2u) & 1u)) ? 1.0f : 0.0f;
            float v3372 = (1u == ((v3334 >> 2u) & 1u)) ? 1.0f : 0.0f;
            float v3386 = (mad(mad(v10021, -2.0f, 1.0f), asfloat(v10011), v10021)) * v3349;
            float v3411 = (mad(mad(v3372, -2.0f, 1.0f), v2242, v3372)) * v3344;
            float v3394 = (1u == ((v3339 >> 2u) & 1u)) ? 1.0f : 0.0f;
            float v3380 = (mad(mad(v3389, -2.0f, 1.0f), v2240, v3389)) * v3378;
            float v3412 = (mad(mad(v3394, -2.0f, 1.0f), v2243, v3394)) * v3354;
            float3 rgb8 = rampRGB(v3359, v2275, v1602.y);
            float v3449 = rgb8.x;
            float v3450 = rgb8.y;
            float v3451 = rgb8.z;
            float v3455 = 0.003921569f * (float(v3359.y >> 24u));
            float v3456 = mad(-v3380, v3455, 1.0f);
            float v3457 = v3380 * v3455;
            float v3462 = mad(v3456, v3014, (v3457 * (0.003921569f * v3451)));
            float v3465 = mad(v3456, v3012, ((0.003921569f * v3450) * v3457));
            float v3466 = mad(v3456, v3010, ((0.003921569f * v3449) * v3457));
            float3 rgb9 = rampRGB(v3366, v2275, v1602.y);
            float v3503 = rgb9.x;
            float v3504 = rgb9.y;
            float v3505 = rgb9.z;
            float v3509 = 0.003921569f * (float(v3366.y >> 24u));
            float v3510 = mad(-v3386, v3509, 1.0f);
            float v3511 = v3386 * v3509;
            float v3516 = mad(v3510, v3462, (v3511 * (0.003921569f * v3505)));
            float v3519 = mad(v3510, v3465, ((0.003921569f * v3504) * v3511));
            float v3520 = mad(v3510, v3466, ((0.003921569f * v3503) * v3511));
#else
            uint v3308 = descriptors.Load(v2939);
            uint v3314 = buf(v3308).base;
            uint v3315 = 0x7fffffc0u - v3314;
            ByteAddressBuffer v3323 = ResourceDescriptorHeap[buf(v3308).slot];
            uint v3324 = v3323.Load((min((796u + v1478), v3315)) + v3314);
            uint v3329 = v3323.Load((min((1052u + v1478), v3315)) + v3314);
            uint v3334 = v3323.Load((min((1308u + v1478), v3315)) + v3314);
            uint v3339 = v3323.Load((min((1564u + v1478), v3315)) + v3314);
            float v3344 = v3323.Load<float>((min((924u + v1478), v3315)) + v3314);
            float v3349 = v3323.Load<float>((min((1180u + v1478), v3315)) + v3314);
            float v3354 = v3323.Load<float>((min((1692u + v1478), v3315)) + v3314);
            uint3 v3359 = v3323.Load3((min((3088u + v1478), v3315)) + v3314);
            uint3 v3366 = v3323.Load3((min((3216u + v1478), v3315)) + v3314);
            float v3372 = (1u == ((v3324 >> 2u) & 1u)) ? 1.0f : 0.0f;
            float v3378 = v3323.Load<float>((min((1436u + v1478), v3315)) + v3314);
            float v3380 = (mad(mad(v3372, -2.0f, 1.0f), v2240, v3372)) * v3344;
            float v3383 = (1u == ((v3329 >> 2u) & 1u)) ? 1.0f : 0.0f;
            float v3386 = (mad(mad(v3383, -2.0f, 1.0f), v2241, v3383)) * v3349;
            float v3389 = (1u == ((v3334 >> 2u) & 1u)) ? 1.0f : 0.0f;
            float v3394 = (1u == ((v3339 >> 2u) & 1u)) ? 1.0f : 0.0f;
            uint3 v3400 = v3323.Load3((min((3344u + v1478), v3315)) + v3314);
            uint3 v3407 = v3323.Load3((min((3472u + v1478), v3315)) + v3314);
            float v3411 = (mad(mad(v3389, -2.0f, 1.0f), v2242, v3389)) * v3378;
            float v3412 = (mad(mad(v3394, -2.0f, 1.0f), v2243, v3394)) * v3354;
            float3 rgb8 = rampRGB(v3359, v2275, v1602.y);
            float v3449 = rgb8.x;
            float v3450 = rgb8.y;
            float v3451 = rgb8.z;
            float v3455 = 0.003921569f * (float(v3359.y >> 24u));
            float v3456 = mad(-v3380, v3455, 1.0f);
            float v3457 = v3380 * v3455;
            float v3462 = mad(v3456, v3014, (v3457 * (0.003921569f * v3451)));
            float v3465 = mad(v3456, v3010, ((0.003921569f * v3449) * v3457));
            float v3466 = mad(v3456, v3012, ((0.003921569f * v3450) * v3457));
            float3 rgb9 = rampRGB(v3366, v2275, v1602.y);
            float v3503 = rgb9.x;
            float v3504 = rgb9.y;
            float v3505 = rgb9.z;
            float v3509 = 0.003921569f * (float(v3366.y >> 24u));
            float v3510 = mad(-v3386, v3509, 1.0f);
            float v3511 = v3386 * v3509;
            float v3516 = mad(v3510, v3462, (v3511 * (0.003921569f * v3505)));
            float v3519 = mad(v3510, v3466, ((0.003921569f * v3504) * v3511));
            float v3520 = mad(v3510, v3465, ((0.003921569f * v3503) * v3511));
#endif
            float3 rgb10 = rampRGB(v3400, v2275, v1602.y);
            float v3557 = rgb10.x;
            float v3558 = rgb10.y;
            float v3559 = rgb10.z;
            float v3563 = 0.003921569f * (float(v3400.y >> 24u));
            float v3564 = mad(-v3411, v3563, 1.0f);
            float v3565 = v3411 * v3563;
            float v3570 = mad(v3564, v3516, (v3565 * (0.003921569f * v3559)));
            float v3573 = mad(v3564, v3519, ((0.003921569f * v3558) * v3565));
            float v3574 = mad(v3564, v3520, ((0.003921569f * v3557) * v3565));
            float3 rgb11 = rampRGB(v3407, v2275, v1602.y);
            float v3611 = rgb11.x;
            float v3612 = rgb11.y;
            float v3613 = rgb11.z;
            float v3617 = 0.003921569f * (float(v3407.y >> 24u));
            float v3618 = mad(-v3412, v3617, 1.0f);
            float v3619 = v3412 * v3617;
            v3630 = (mad(v3618, v3570, (v3619 * (0.003921569f * v3613))));
            v3631 = (mad(v3618, v3573, ((0.003921569f * v3612) * v3619)));
            v3632 = (mad(v3618, v3574, ((0.003921569f * v3611) * v3619)));
        } else {
#ifdef GBUFFER_EXTENDED
            uint v3016 = descriptors.Load(v1449);
            uint v3022 = buf(v3016).base;
            ByteAddressBuffer v3031 = ResourceDescriptorHeap[buf(v3016).slot];
            float3 v3032 = v3031.Load<float3>((min((3088u + v1478), (0x7fffffc0u - v3022))) + v3022);
            uint v3036 = asuint(v3032.y);
            bool v3037 = 0xffffffu < v3036;
            float v3252, v3254;
            uint v3253;
            if (v3037) {
                float v10018 = asfloat(v10011);
                float v3046 = v2275 ? (v1602.y * (v10018 + v10018)) : (mad((-2.0f * (1.0f - v1602.y)), (1.0f - v10018), 1.0f));
#else
            uint v3016 = descriptors.Load(v2939);
            uint v3022 = buf(v3016).base;
            ByteAddressBuffer v3031 = ResourceDescriptorHeap[buf(v3016).slot];
            float3 v3032 = v3031.Load<float3>((min((3088u + v1478), (0x7fffffc0u - v3022))) + v3022);
            uint v3036 = asuint(v3032.y);
            bool v3037 = 0xffffffu < v3036;
            float v3252, v3254;
            uint v3253;
            if (v3037) {
                float v3046 = v2275 ? (v1602.y * (v2241 + v2241)) : (mad((-2.0f * (1.0f - v1602.y)), (1.0f - v2241), 1.0f));
#endif
                float v3048 = float((v3036 >> 16u) & 255u);
                float v3050 = float((v3036 >> 8u) & 255u);
                float v3052 = float(v3036 & 255u);
                bool v3053 = 0.5f > v3046;
                float v3086, v3087, v3088;
                if (v3053) {
                    uint v3071 = asuint(v3032.x);
                    float v3073 = float(v3071 & 255u);
                    float v3075 = v3046 + v3046;
                    float v3078 = float((v3071 >> 8u) & 255u);
                    float v3082 = float((v3071 >> 16u) & 255u);
#endif
                    v3086 = (mad((v3048 - v3082), v3075, v3082));
                    v3087 = (mad((v3050 - v3078), v3075, v3078));
                    v3088 = (mad((v3052 - v3073), v3075, v3073));
                } else {
                    uint v3055 = asuint(v3032.z);
                    float v3060 = (v3046 + -0.5f) * 2.0f;
                    v3086 = (mad(((float((v3055 >> 16u) & 255u)) - v3048), v3060, v3048));
                    v3087 = (mad(((float((v3055 >> 8u) & 255u)) - v3050), v3060, v3050));
                    v3088 = (mad(((float(v3055 & 255u)) - v3052), v3060, v3052));
                }
#ifdef GBUFFER_DIRECT
                float v3110 = float(v3036 >> 24u);
                float v3114 = mad(-0.003921569f, v3110, 1.0f);
                uint3 v3105 = data0.Load3((min((3216u + v1478), v10074)) + v10073);
                float v3111 = 0.003921569f * v3110;
                float v10122 = asfloat(v10112);
                float v3127 = mad(v3114, v10122, ((0.003921569f * v3088) * v3111));
                float v3115 = mad(v3114, v2241, ((0.003921569f * v3087) * v3111));
                float v3118 = mad((0.003921569f * v3086), v3111, (v3114 * v2242));
                float3 rgb12 = rampRGB(v3105, v3053, v3046);
                float v3158 = rgb12.x;
                float v3159 = rgb12.y;
                float v3160 = rgb12.z;
                float v3183 = 0.003921569f * (float(v3105.y >> 24u));
                float v3184 = v3183 * v10122;
                float v3190 = mad(-v3183, v10122, 1.0f);
                uint3 v3177 = data0.Load3((min((3344u + v1478), v10074)) + v10073);
                float v3191 = mad(v3190, v3127, (v3184 * (0.003921569f * v3160)));
                float v3194 = mad(v3190, v3115, ((0.003921569f * v3159) * v3184));
                float v3195 = mad(v3190, v3118, ((0.003921569f * v3158) * v3184));
                float3 rgb13 = rampRGB(v3177, v3053, v3046);
                float v3232 = rgb13.x;
                float v3233 = rgb13.y;
                float v3234 = rgb13.z;
                float v3237 = 0.003921569f * (float(v3177.y >> 24u));
                float v3238 = v3237 * v2242;
                float v3244 = mad(-v3237, v2242, 1.0f);
                v3252 = (mad(v3244, v3191, (v3238 * (0.003921569f * v3234))));
                v3253 = (asuint(mad(v3244, v3194, ((0.003921569f * v3233) * v3238))));
                v3254 = (mad(v3244, v3195, ((0.003921569f * v3232) * v3238)));
#elif defined(GBUFFER_EXTENDED)
                uint v3089 = descriptors.Load(v1449);
                uint v3095 = buf(v3089).base;
                ByteAddressBuffer v3104 = ResourceDescriptorHeap[buf(v3089).slot];
                uint3 v3105 = v3104.Load3((min((3216u + v1478), (0x7fffffc0u - v3095))) + v3095);
                float v3110 = float(v3036 >> 24u);
                float v3111 = 0.003921569f * v3110;
                float v3114 = mad(-0.003921569f, v3110, 1.0f);
                float v3115 = mad(v3114, v10018, ((0.003921569f * v3087) * v3111));
                float v3118 = mad((0.003921569f * v3086), v3111, (v3114 * v2242));
                float v3127 = mad(v3114, v2240, ((0.003921569f * v3088) * v3111));
                float3 rgb12 = rampRGB(v3105, v3053, v3046);
                float v3158 = rgb12.x;
                float v3159 = rgb12.y;
                float v3160 = rgb12.z;
                uint v3161 = descriptors.Load(v1449);
                uint v3167 = buf(v3161).base;
                ByteAddressBuffer v3176 = ResourceDescriptorHeap[buf(v3161).slot];
                uint3 v3177 = v3176.Load3((min((3344u + v1478), (0x7fffffc0u - v3167))) + v3167);
                float v3183 = 0.003921569f * (float(v3105.y >> 24u));
                float v3184 = v3183 * v2240;
                float v3190 = mad(-v3183, v2240, 1.0f);
                float v10019 = mad(v3190, v3118, ((0.003921569f * v3158) * v3184));
                float v3191 = mad(v3190, v3127, (v3184 * (0.003921569f * v3160)));
                float v3195 = mad(v3190, v3115, ((0.003921569f * v3159) * v3184));
                float3 rgb13 = rampRGB(v3177, v3053, v3046);
                float v3232 = rgb13.x;
                float v3233 = rgb13.y;
                float v3234 = rgb13.z;
                float v3237 = 0.003921569f * (float(v3177.y >> 24u));
                float v3238 = v3237 * v2242;
                float v3244 = mad(-v3237, v2242, 1.0f);
                v3252 = (mad(v3244, v3191, (v3238 * (0.003921569f * v3234))));
                v3253 = (asuint(mad(v3244, v3195, ((0.003921569f * v3233) * v3238))));
                v3254 = (mad(v3244, v10019, ((0.003921569f * v3232) * v3238)));
#else
                uint v3089 = descriptors.Load(v2939);
                uint v3095 = buf(v3089).base;
                ByteAddressBuffer v3104 = ResourceDescriptorHeap[buf(v3089).slot];
                uint3 v3105 = v3104.Load3((min((3216u + v1478), (0x7fffffc0u - v3095))) + v3095);
                float v3110 = float(v3036 >> 24u);
                float v3111 = 0.003921569f * v3110;
                float v3114 = mad(-0.003921569f, v3110, 1.0f);
                float v3115 = mad(v3114, v2241, ((0.003921569f * v3087) * v3111));
                float v3118 = mad((0.003921569f * v3086), v3111, (v3114 * v2242));
                float v3127 = mad(v3114, v2240, ((0.003921569f * v3088) * v3111));
                float3 rgb12 = rampRGB(v3105, v3053, v3046);
                float v3158 = rgb12.x;
                float v3159 = rgb12.y;
                float v3160 = rgb12.z;
                uint v3161 = descriptors.Load(v2939);
                uint v3167 = buf(v3161).base;
                ByteAddressBuffer v3176 = ResourceDescriptorHeap[buf(v3161).slot];
                uint3 v3177 = v3176.Load3((min((3344u + v1478), (0x7fffffc0u - v3167))) + v3167);
                float v3183 = 0.003921569f * (float(v3105.y >> 24u));
                float v3184 = v3183 * v2240;
                float v3190 = mad(-v3183, v2240, 1.0f);
                float v3191 = mad(v3190, v3127, (v3184 * (0.003921569f * v3160)));
                float v3194 = mad(v3190, v3115, ((0.003921569f * v3159) * v3184));
                float v3195 = mad(v3190, v3118, ((0.003921569f * v3158) * v3184));
                float3 rgb13 = rampRGB(v3177, v3053, v3046);
                float v3232 = rgb13.x;
                float v3233 = rgb13.y;
                float v3234 = rgb13.z;
                float v3237 = 0.003921569f * (float(v3177.y >> 24u));
                float v3238 = v3237 * v2242;
                float v3244 = mad(-v3237, v2242, 1.0f);
                v3252 = (mad(v3244, v3191, (v3238 * (0.003921569f * v3234))));
                v3253 = (asuint(mad(v3244, v3194, ((0.003921569f * v3233) * v3238))));
                v3254 = (mad(v3244, v3195, ((0.003921569f * v3232) * v3238)));
#endif
            } else {
                v3252 = v1602.y;
                v3253 = v1478;
                v3254 = v3032.x;
            }
            float v3274, v3276;
            uint v3275;
            if (v3037) {
                v3274 = v3252;
                v3275 = v3253;
                v3276 = v3254;
            } else {
#ifdef GBUFFER_DIRECT
                float v3260 = v3252 + v3252;
                float v10123 = asfloat(v10112);
                float v3257 = mad((1.0f - v3252), -2.0f, -0.0f);
                v3274 = (v2275 ? (v3260 * v10123) : (mad(v3257, (1.0f - v10123), 1.0f)));
                v3275 = (asuint(v2275 ? (v3260 * v2241) : (mad(v3257, (1.0f - v2241), 1.0f))));
                v3276 = (v2275 ? (v3260 * v2242) : (mad(v3257, (1.0f - v2242), 1.0f)));
            }
            float v3293 = data0.Load<float>((min((924u + v1478), v10074)) + v10073);
#else
                float v3257 = mad((1.0f - v3252), -2.0f, -0.0f);
                float v3260 = v3252 + v3252;
#ifdef GBUFFER_EXTENDED
                float v10020 = asfloat(v10011);
                uint v3271 = asuint(v2275 ? (v3260 * v10020) : (mad(v3257, (1.0f - v10020), 1.0f)));
                v3274 = (v2275 ? (v3260 * v2240) : (mad(v3257, (1.0f - v2240), 1.0f)));
                v3275 = v3271;
                v3276 = (v2275 ? (v3260 * v2242) : (mad(v3257, (1.0f - v2242), 1.0f)));
            }
            uint v3277 = descriptors.Load(v1449);
#else
                uint v3271 = asuint(v2275 ? (v3260 * v2241) : (mad(v3257, (1.0f - v2241), 1.0f)));
                v3274 = (v2275 ? (v3260 * v2240) : (mad(v3257, (1.0f - v2240), 1.0f)));
                v3275 = v3271;
                v3276 = (v2275 ? (v3260 * v2242) : (mad(v3257, (1.0f - v2242), 1.0f)));
            }
            uint v3277 = descriptors.Load(v2939);
#endif
            uint v3283 = buf(v3277).base;
            ByteAddressBuffer v3292 = ResourceDescriptorHeap[buf(v3277).slot];
            float v3293 = v3292.Load<float>((min((924u + v1478), (0x7fffffc0u - v3283))) + v3283);
#endif
            float v3298 = saturate(v3293 * v2243);
            float v3301 = saturate(mad(-v3293, v2243, 1.0f));
            v3630 = (mad(v3301, v3014, (v3298 * v3274)));
            v3631 = (mad(v3301, v3012, (v3298 * asfloat(v3275))));
            v3632 = (mad(v3301, v3010, (v3298 * v3276)));
        }
        float v3633 = v2267 * v1490.x;
        v3641 = (mad((v3631 - v2934), v3633, v2934));
        v3642 = (mad((v3632 - v2935), v3633, v2935));
        v3643 = (mad((v3630 - v2936), v3633, v2936));
    } else {
        v3641 = v2934;
        v3642 = v2935;
        v3643 = v2936;
    }
    Texture2D<float4> v3647 = ResourceDescriptorHeap[textureSlot(v9100.x)];
#ifndef GBUFFER_DIRECT
    SamplerState v3649 = SamplerDescriptorHeap[75u];
#endif
    float4 v3650 = v3647.Sample(v3649, float2(input.t0.x, input.t0.y));
    uint4 v3654 = cb128[2u + zero];
    float v3846, v3847;
    if (asint(v3654.x) < 0) {
        v3846 = v3650.x;
        v3847 = v3650.y;
    } else {
        uint4 v3659 = cb128[0u + zero];
        if ((v3659.z & 65280u) == 0u) {
            v3846 = v3650.x;
            v3847 = v3650.y;
        } else {
#ifdef GBUFFER_DIRECT
            Texture2DArray<float4> v3669 = ResourceDescriptorHeap[textureSlot(v3654.y)];
            float v3664 = f16tof32(0u);
            float4 v3670 = v3669.Sample(samp1, float3(input.t15.z, input.t15.w, v3664));
            float v3814, v3815, v3816;
            if ((0.0f < v3670.z) || ((0.0f < v3670.x) || (0.0f < v3670.y))) {
                Texture2DArray<float4> v3685 = ResourceDescriptorHeap[textureSlot(v3654.z)];
                float4 v3686 = v3685.SampleLevel(samp0, float3(input.t15.z, input.t15.w, v3664), 0.0f);
                uint v3692 = (v3659.z >> 8u) & 255u;
                uint v3693 = v3692 + 0xffffffffu;
                uint v3711 = asuint(min(asint(v3693), asint(asuint(int(mad(255.0f, v3686.y, -1.0f))))));
                uint v10126 = asuint(min(asint(v3693), asint(asuint(int(mad(255.0f, v3686.x, -1.0f))))));
                uint v3694 = asuint(min(asint(v3693), asint(asuint(int(mad(255.0f, v3686.z, -1.0f))))));
                uint v10127 = asuint(max(0, asint(v3711)));
                uint v10128 = asuint(max(0, asint(v10126)));
                uint v3712 = asuint(max(0, asint(v3694)));
                bool v10129 = 0 > asint(v10126);
                uint v3696 = (rawShifts >> 22u) & 12u;
                uint v3697 = 0x7fffffc0u - v3696;
                uint v10130 = data3.Load((min((v10128 << 2u), v3697)) + v3696);
                uint v10131 = data3.Load((min((v10127 << 2u), v3697)) + v3696);
                uint v10132 = data3.Load((min((v3712 << 2u), v3697)) + v3696);
                uint v10133 = data3.Load((min(((v3692 + (v10127 >> 1u)) << 2u), v3697)) + v3696);
                uint v10134 = data3.Load((min(((v3692 + (v10128 >> 1u)) << 2u), v3697)) + v3696);
                uint v10135 = data3.Load((min(((v3692 + (v3712 >> 1u)) << 2u), v3697)) + v3696);
                float v10136 = (v10129 ? 0.0f : 1.0f) * v3670.x;
                uint v10137 = 16u & (v10128 << 4u);
                float v3750 = ((0 > asint(v3711)) ? 0.0f : 1.0f) * v3670.y;
                uint v10138 = 16u & (v10127 << 4u);
                uint v10139 = 8u | v10137;
                uint v10140 = 8u | v10138;
                float v3753 = ((0 > asint(v3694)) ? 0.0f : 1.0f) * v3670.z;
                uint v3755 = 16u & (v3712 << 4u);
                float v10141 = float(v10130 & 255u);
                float v10142 = float(v10131 & 255u);
                float v10143 = float((v10131 >> 8u) & 255u);
                float v10144 = float((v10130 >> 8u) & 255u);
                float v10145 = float(v10132 & 255u);
                float v10146 = float((v10132 >> 8u) & 255u);
                float v10147 = float((v10134 >> v10139) & 255u);
                float v10148 = float((v10135 >> (8u | v3755)) & 255u);
                float v3761 = mad(mad(-0.003921569f, v3750, -0.0f), (float((v10133 >> v10140) & 255u)), 1.0f);
                float v10149 = float((v10134 >> v10137) & 255u);
                float v3785 = 0.003921569f * (v3761 * v3750);
                float v10150 = 0.003921569f * ((mad(mad(-0.003921569f, v10136, -0.0f), v10147, 1.0f)) * v10136);
                float v10151 = mad((0.003921569f * v10149), v10136, ((0.003921569f * (float((v10133 >> v10138) & 255u))) * v3750));
                float v10152 = 0.003921569f * ((mad(mad(-0.003921569f, v3753, -0.0f), v10148, 1.0f)) * v3753);
                float v10153 = saturate(mad(v10152, v10145, (mad(v10150, v10141, (v3785 * v10142)))));
                float v3802 = saturate(mad(v10152, v10146, (mad(v10150, v10144, (v3785 * v10143)))));
                v3814 = v3802;
                v3815 = (mad((0.003921569f * (float((v10135 >> v3755) & 255u))), v3753, v10151));
                v3816 = v10153;
            } else {
                v3814 = 0.0f;
                v3815 = 0.0f;
                v3816 = 0.0f;
            }
            float v3831 = saturate(1.0f - v3815);
            Texture2DArray<float4> v3821 = ResourceDescriptorHeap[textureSlot(v3654.w)];
            float4 v3822 = v3821.Sample(samp1, float3(input.t15.z, input.t15.w, v3664));
            float4 v3826 = v3821.Sample(samp1, float3(input.t15.z, input.t15.w, f16tof32(15360u)));
            float v3836 = mad((-0.5f + v3822.y), v3816, (mad(v3831, (-0.5f + v3650.y), 0.5f)));
            float v3838 = mad((-0.5f + v3822.x), v3816, (mad(v3831, (-0.5f + v3650.x), 0.5f)));
            v3846 = (mad((-0.5f + v3826.x), v3814, v3838));
            v3847 = (mad((-0.5f + v3826.y), v3814, v3836));
        }
    }
    uint v10154 = v10076 & 65535u;
    float v10155 = rsqrt(v10096);
    float v3856 = mad(v3847, 2.0f, -1.0f);
    float v3858 = mad(v3846, 2.0f, -1.0f);
    uint v3883 = data0.Load((min((1940u + v1478), v10074)) + v10073);
    float4 v3851 = cb129[3u + zero];
    float v10156 = sqrt(max(0.0001f, (mad(-v3858, v3858, mad(-v3856, v3856, 1.0f)))));
    bool v3855 = (v3851.w < 1.0f) || (v3851.w > 1.0f);
    float v3863 = v3855 ? (v3851.w * v3858) : v3858;
    float v3898 = v3855 ? (v3851.w * v3856) : v3856;
    float v3909 = mad((v10155 * v120), v3898, (mad(v10156, v106, (v10097 * v3863))));
    float v3915 = mad((v10155 * v119), v3898, (mad(v10156, v101, (v10102 * v3863))));
    float v3917 = mad((v10155 * v121), v3898, (mad(v10156, v108, (v10101 * v3863))));
    float v3921 = max((mad(v3917, v3917, (mad(v3915, v3915, (v3909 * v3909))))), 1.1754944e-38f);
    float v3922 = rsqrt(v3921);
    float v3923 = v3909 * v3922;
    float v3924 = v3915 * v3922;
    float v3926 = v3917 * v3922;
    float v3928 = mad(v3926, v108, (mad(v3924, v101, (v3923 * v106))));
    float v10157 = mad(v3926, v10084, (mad(v3924, v10082, (v3923 * v10083))));
    float v4067 = mad(v3926, v10081, (mad(v3924, v10080, (v3923 * v10079))));
    float v4072 = 1.0f + v3928;
    precise float v4076 = 1.0f / v4072;
    Texture2D<float4> v3932 = ResourceDescriptorHeap[NonUniformResourceIndex(textureSlot(v3883))];
    float4 v3933 = v3932.Sample(v3649, float2(v1442, v1441));
    uint v4378 = (v10.x >> 5u) << 2u;
    uint v3952 = descriptors.Load(v4378 + 572u);
    Texture2D<float4> v3957 = ResourceDescriptorHeap[(min((v3952 & 0xfffffffu), 0xf423fu))];
    float v4042 = mad(v3933.x, 2.0f, -1.0f);
    float v4056 = mad(v3933.y, 2.0f, -1.0f);
    uint v10158 = v10154 << 8u;
    float v3964 = data0.Load<float>((min((272u + v1478), v10074)) + v10073);
    float2 v3969 = data0.Load<float2>((min((528u + v1478), v10074)) + v10073);
    uint v4028 = asuint(v3969.x);
    uint v10159 = asuint(v3969.y);
    float2 v3975 = data0.Load<float2>((min((656u + v1478), v10074)) + v10073);
    float4 v3978 = v3957.Sample(v1489, float2(input.t15.x, input.t15.y));
    uint4 v9101 = read4(data0, v10073, v52.w + 3820u);
    float v3987 = asfloat(v9101.x);
    float v3992 = asfloat(v9101.y);
    float v3997 = asfloat(v9101.z);
    float v4002 = asfloat(v9101.w);
    uint v4008 = stream130.Load(72u + ((rawShifts >> 2u) & 12u));
    float4 v4012 = data11.Sample(v3649, float2(input.t15.x, input.t15.y));
    uint v10160 = (rawShifts >> 18u) & 12u;
    uint v10161 = data5.Load((min((v10158 + (v4008 << 2u)), (0x7fffffc0u - v10160))) + v10160);
    bool v10162 = asint(v10161) < 0;
    bool v10163 = v3975.x == 0.0f;
    bool v4030 = 0.0f > (mad(v3975.y, v3969.x, (-(v3975.x * v3969.y))));
    float v4036 = asfloat(v4030 ? (v10159 ^ 0x80000000u) : v10159);
    float v4047 = asfloat(v4030 ? (v4028 ^ 0x80000000u) : v4028);
    float v4039 = rsqrt(mad(v4036, v4036, (v3975.y * v3975.y)));
    float v4050 = rsqrt(mad(v4047, v4047, (v3975.x * v3975.x)));
    precise float v4051 = v4039 * v4042;
    bool v4043 = v4042 == 0.0f;
    precise float v4040 = v4039 * v3975.y;
    precise float v10164 = v4050 * v4042;
    precise float v4053 = v4050 * v3975.x;
    float v4057 = mad(((v3975.y == 0.0f) ? 0.0f : v4040), v4056, ((v4043 ? 0.0f : v4051) * v4036));
    float v4059 = mad((v10163 ? 0.0f : v4053), v4056, ((v4043 ? 0.0f : v10164) * v4047));
    float v4073 = (mad(v4067, (-(v3964 * v4059)), (-(v10157 * (v3964 * v4057))))) + v4072;
    float v4074 = v4073 * v4067;
    float v4079 = v4073 * v10157;
    precise float v4077 = v4074 * v4076;
    precise float v4081 = v4079 * v4076;
    float v4083 = mad(v3964, v4059, ((v4074 == 0.0f) ? 0.0f : v4077));
    float v4084 = mad(v3964, v4057, ((v4079 == 0.0f) ? 0.0f : v4081));
    float v4088 = v3997 * v3978.w;
    float v4089 = mad(mad(v4012.z, 2.0f, -v4073), v4088, (-1.0f + v4073));
    float v4094 = mad((mad(2.0f, v4012.x, (-1.0f - v4083))), v4088, v4083);
    float v4095 = mad((mad(2.0f, v4012.y, (-1.0f - v4084))), v4088, v4084);
    float v4119, v4124, v10184;
    if (v10162) {
        v4119 = v4095;
        v4124 = v4089;
        v10184 = v4094;
    } else {
        uint v4101 = v10161 * 100u;
        uint v4099 = (rawShifts >> 26u) & 12u;
        uint v4100 = 0x7fffffc0u - v4099;
        uint3 v9102 = read3(data1, v4099, v4101);
        uint v10165 = data1.Load(min((v4101 + 32u), v4100) + v4099);
        uint v10166 = data1.Load((min((v4101 + 80u), v4100)) + v4099);
        if ((v9102.y == 0u) || ((v9102.z | v9102.x) == 0u)) {
            v4119 = v4095;
            v4124 = v4089;
            v10184 = v4094;
        } else {
            float v10169;
            if ((v10166 & 0x100000u) == 0u) {
                Texture2D<float4> v10167 = ResourceDescriptorHeap[textureSlot(v9102.x)];
                float4 v10168 = v10167.Sample(samp2, float2(input.t2.x, input.t2.y));
                v10169 = v10168.w;
            } else {
                v10169 = (0.003921569f * (float(v9102.x >> 24u)));
            }
            float v10170 = (0.003921569f * v10169) * (float(v10165 >> 24u));
            float v10181, v10182, v10183;
            if (0.0f < v10170) {
                float v10173, v10174;
                if ((v10166 & 0x200000u) == 0u) {
                    Texture2D<float4> v10171 = ResourceDescriptorHeap[textureSlot(v9102.y)];
                    float4 v10172 = v10171.Sample(samp2, float2(input.t2.x, input.t2.y));
                    v10173 = v10172.x;
                    v10174 = v10172.y;
                } else {
                    v10173 = (0.003921569f * (float(v9102.y & 255u)));
                    v10174 = (0.003921569f * (float((v9102.y >> 8u) & 255u)));
                }
                float v10175 = mad(v10174, 2.0f, -1.0f);
                float v10176 = mad(v10173, 2.0f, -1.0f);
                float v10177 = sqrt(max(0.0001f, (mad(-v10176, v10176, mad(-v10175, v10175, 1.0f)))));
                float v10178, v10179, v10180;
                if ((v10166 & 512u) == 0u) {
                    v10178 = v4095;
                    v10179 = v4089;
                    v10180 = v4094;
                } else {
                    v10178 = (mad((v10175 - v4095), v10170, v4095));
                    v10179 = (mad((v10177 - v4089), v10170, v4089));
                    v10180 = (mad((v10176 - v4094), v10170, v4094));
                }
                if ((v10166 & 32768u) == 0u) {
                    v10181 = mad(v10175, v10170, v10178);
                    v10182 = v10179;
                    v10183 = mad(v10176, v10170, v10180);
                } else {
                    v10181 = (mad((v10175 - v10157), v10170, v10157));
                    v10182 = (mad((v10177 - v3928), v10170, v3928));
                    v10183 = (mad((v10176 - v4067), v10170, v4067));
                }
            } else {
                v10181 = v4095;
                v10182 = v4089;
                v10183 = v4094;
            }
            v4119 = v10181;
            v4124 = v10182;
            v10184 = v10183;
        }
    }
    bool v4241 = asint(v10161) > -1;
    float v4138, v4139, v10207;
    if (v4241) {
        uint v10185 = (v10161 + 1u) * 100u;
        uint v10186 = (rawShifts >> 26u) & 12u;
        uint v10187 = 0x7fffffc0u - v10186;
        uint3 v10677 = read3(data1, v10186, v10185);
        uint v10188 = data1.Load(min((v10185 + 32u), v10187) + v10186);
        uint v10189 = data1.Load((min((v10185 + 80u), v10187)) + v10186);
        if ((v10677.y == 0u) || ((v10677.z | v10677.x) == 0u)) {
            v4138 = v4119;
            v4139 = v4124;
            v10207 = v10184;
        } else {
            float v10192;
            if ((v10189 & 0x100000u) == 0u) {
                Texture2D<float4> v10190 = ResourceDescriptorHeap[textureSlot(v10677.x)];
                float4 v10191 = v10190.Sample(samp2, float2(input.t2.z, input.t2.w));
                v10192 = v10191.w;
            } else {
                v10192 = (0.003921569f * (float(v10677.x >> 24u)));
            }
            float v10193 = (0.003921569f * v10192) * (float(v10188 >> 24u));
            float v10204, v10205, v10206;
            if (0.0f < v10193) {
                float v10196, v10197;
                if ((v10189 & 0x200000u) == 0u) {
                    Texture2D<float4> v10194 = ResourceDescriptorHeap[textureSlot(v10677.y)];
                    float4 v10195 = v10194.Sample(samp2, float2(input.t2.z, input.t2.w));
                    v10196 = v10195.x;
                    v10197 = v10195.y;
                } else {
                    v10196 = (0.003921569f * (float(v10677.y & 255u)));
                    v10197 = (0.003921569f * (float((v10677.y >> 8u) & 255u)));
                }
                float v10198 = mad(v10197, 2.0f, -1.0f);
                float v10199 = mad(v10196, 2.0f, -1.0f);
                float v10200 = sqrt(max(0.0001f, (mad(-v10199, v10199, mad(-v10198, v10198, 1.0f)))));
                float v10201, v10202, v10203;
                if ((v10189 & 512u) == 0u) {
                    v10201 = v4119;
                    v10202 = v4124;
                    v10203 = v10184;
                } else {
                    v10201 = (mad((v10198 - v4119), v10193, v4119));
                    v10202 = (mad((v10200 - v4124), v10193, v4124));
                    v10203 = (mad((v10199 - v10184), v10193, v10184));
                }
                if ((v10189 & 32768u) == 0u) {
                    v10204 = mad(v10198, v10193, v10201);
                    v10205 = v10202;
                    v10206 = mad(v10199, v10193, v10203);
                } else {
                    v10204 = (mad((v10198 - v10157), v10193, v10157));
                    v10205 = (mad((v10200 - v3928), v10193, v3928));
                    v10206 = (mad((v10199 - v4067), v10193, v4067));
                }
            } else {
                v10204 = v4119;
                v10205 = v4124;
                v10206 = v10184;
            }
            v4138 = v10204;
            v4139 = v10205;
            v10207 = v10206;
        }
    } else {
        v4138 = v4119;
        v4139 = v4124;
        v10207 = v10184;
    }
    float v4375 = mad(v4139, v108, (mad(v4138, v10084, (v10207 * v10081))));
    float v4376 = mad(v4139, v106, (mad(v4138, v10083, (v10207 * v10079))));
    float v10208 = data0.Load<float>((min((276u + v1478), v10074)) + v10073);
    Texture2D<float4> v10209 = ResourceDescriptorHeap[textureSlot(v9100.z)];
    float4 v4402 = v10209.Sample(v1489, float2(input.t0.x, input.t0.y));
    float v10210 = data0.Load<float>((min((v52.w + 3836u), v10074)) + v10073);
    float v4414 = mad(v4139, v101, (mad(v4138, v10082, (v10207 * v10080))));
    float v10211 = -0.49411765f + v4402.w;
    float v4280 = mad(v10210, v10211, 0.49411765f);
    float v4416 = v10210 * v10211;
    float v4235, v4236, v10238;
    if (abs(v10208) > 0.0f) {
        bool v10212 = 0.5f > v1490.y;
        float v10213 = v10212 ? v1490.y : (1.0f - v1490.y);
        float v10214 = data0.Load<float>((min((148u + v1478), v10074)) + v10073);
        float v10215 = data0.Load<float>((min((v52.w + 3608u), v10074)) + v10073);
        precise float v10216 = (log2(v10213 + v10213)) * v10214;
        float v10217 = exp2((v10214 == 0.0f) ? 0.0f : v10216);
        precise float v10218 = 0.5f * v10217;
        float v10219 = v10212 ? v10218 : mad(v10217, -0.5f, 1.0f);
        precise float v10220 = 2.4f * (log2(0.94786733f * (0.055f + v10219)));
        float v10221 = (0.04045f < v10219) ? exp2(v10220) : (0.07739938f * v10219);
        precise float v10222 = 1.0f - v10221;
        precise float v10223 = 1.0f / v10215;
        precise float v10224 = v10221 * v3643;
        float v10225 = (v3643 == 0.0f) ? 0.0f : v10224;
        float v10226 = v10222 * (1.0f - v3643);
        precise float v10227 = 1.0f / (1.0f - v10215);
        precise float v10228 = v10221 * v3641;
        float v10229 = (v3641 == 0.0f) ? 0.0f : v10228;
        float v10230 = 1.0f - v3642;
        precise float v10231 = v10225 * v10223;
        precise float v10232 = v10221 * v3642;
        float v10233 = (v3642 == 0.0f) ? 0.0f : v10232;
        precise float v10234 = v10229 * v10223;
        precise float v10235 = v10233 * v10223;
        float v10236 = mad((((v10215 > v3643) ? ((v10225 == 0.0f) ? 0.0f : v10231) : mad(-v10226, v10227, 1.0f)) - v3643), v10208, v3643);
        float v10237 = ((v10215 > v3642) ? ((v10233 == 0.0f) ? 0.0f : v10235) : (mad((-(v10222 * v10230)), v10227, 1.0f))) - v3642;
        v4235 = (mad((((v10215 > v3641) ? ((v10229 == 0.0f) ? 0.0f : v10234) : (mad(-(v10222 * (1.0f - v3641)), v10227, 1.0f))) - v3641), v10208, v3641));
        v4236 = mad(v10237, v10208, v3642);
        v10238 = v10236;
    } else {
        v4235 = v3641;
        v4236 = v3642;
        v10238 = v3643;
    }
    float v10239 = data0.Load<float>((min((280u + v1478), v10074)) + v10073);
    float v4238, v4239, v4240;
    if ((0.0f < v10239) || (0.0f > v10239)) {
        float v10240 = data0.Load<float>((min((v52.w + 3612u), v10074)) + v10073);
        float v10241 = (saturate(mad(v10240, -2.0f, mad(2.0f, v1490.z, v10238)))) - v10238;
        float v10242 = (saturate(mad(v10240, -2.0f, mad(2.0f, v1490.z, v4235)))) - v4235;
        float v10243 = (saturate(mad(v10240, -2.0f, mad(2.0f, v1490.z, v4236)))) - v4236;
        v4238 = mad(v10242, v10239, v4235);
        v4239 = mad(v10243, v10239, v4236);
        v4240 = mad(v10241, v10239, v10238);
    } else {
        v4238 = v4235;
        v4239 = v4236;
        v4240 = v10238;
    }
    float v4368, v4841, v4370, v4843;
    if (v3997 <= 0.0f) {
        v4368 = v4238;
        v4841 = v4239;
        v4370 = v4240;
        v4843 = v3997;
    } else {
        float v4363, v4364, v4365;
        if (0.0f < v4088) {
            uint3 v10678 = read3(data0, v10073, v52.w + 3776u);
            if (v10678.y < 0x1000000u) {
                v4363 = v4238;
                v4364 = v4239;
                v4365 = v4240;
            } else {
                bool v10244 = 0.5f > v3978.y;
                float3 rgb14 = rampRGB(v10678, v10244, v3978.y);
                float v10245 = rgb14.x;
                float v10246 = rgb14.y;
                float v10247 = rgb14.z;
                float v10248 = float(v10678.y >> 24u);
                float v10249 = 0.003921569f * v10248;
                float v10250 = mad(-0.003921569f, v10248, 1.0f) * v3978.y;
                float v10251 = mad((0.003921569f * v10247), v10249, v10250);
                float v10252 = mad((0.003921569f * v10246), v10249, v10250);
                float v10253 = mad((0.003921569f * v10245), v10249, v10250);
                uint3 v10679 = read3(data0, v10073, v52.w + 3792u);
                float3 rgb15 = rampRGB(v10679, v10244, v3978.y);
                float v10254 = rgb15.x;
                float v10255 = rgb15.y;
                float v10256 = rgb15.z;
                float v10257 = 0.003921569f * (float(v10679.y >> 24u));
                float v10258 = v10257 * v3978.x;
                float v10259 = mad(-v10257, v3978.x, 1.0f);
                float v10260 = mad(v10259, v10251, (v10258 * (0.003921569f * v10256)));
                float v10261 = mad(v10259, v10252, ((0.003921569f * v10255) * v10258));
                float v10262 = mad(v10259, v10253, ((0.003921569f * v10254) * v10258));
                uint3 v10680 = read3(data0, v10073, v52.w + 3808u);
                float3 rgb16 = rampRGB(v10680, v10244, v3978.y);
                float v10263 = rgb16.x;
                float v10264 = rgb16.y;
                float v10265 = rgb16.z;
                float v10266 = 0.003921569f * (float(v10680.y >> 24u));
                float v10267 = 1.0f - v4088;
                float v10268 = v10266 * v3978.z;
                float v10269 = mad(-v10266, v3978.z, 1.0f);
                float v4189 = mad((mad(v10269, v10260, (v10268 * (0.003921569f * v10265)))), v4088, (v10267 * v4240));
                float v4187 = mad((mad(v10269, v10261, ((0.003921569f * v10264) * v10268))), v4088, (v10267 * v4238));
                float v4188 = mad((mad(v10269, v10262, ((0.003921569f * v10263) * v10268))), v4088, (v10267 * v4239));
                v4363 = v4187;
                v4364 = v4188;
                v4365 = v4189;
            }
        } else {
            v4363 = v4238;
            v4364 = v4239;
            v4365 = v4240;
        }
        v4368 = v4363;
        v4841 = v4364;
        v4370 = v4365;
        v4843 = v4088;
    }
    uint v4860 = data0.Load((min((v52.w + 3644u), v10074)) + v10073);
    float v4865 = data0.Load<float>((min((v52.w + 3632u), v10074)) + v10073);
    float v4870 = v4865 * v4402.x;
    float v5993, v5994, v5995;
    if (v4870 > (0.003921569f * (float((v4860 >> 16u) & 255u)))) {
        float v4875 = float(v4860 & 255u);
        float v4876 = mad(-0.003921569f, v4875, v4402.x);
        precise float v4905 = 1.0f / (0.003921569f * ((float((v4860 >> 8u) & 255u)) - v4875));
        uint2 v9104 = read2(data0, v10073, v52.w + 3636u);
        precise float v4906 = v4876 * v4905;
        float v4908 = saturate((v4876 == 0.0f) ? 0.0f : v4906);
        float v4911 = (v4908 * v4908) * mad(-2.0f, v4908, 3.0f);
        float v4915 = float(v9104.x & 255u);
        float v4921 = float((v9104.x >> 8u) & 255u);
        float v4927 = float((v9104.x >> 16u) & 255u);
        float v10270 = mad(0.003921569f, (mad(v4911, ((float(v9104.y & 255u)) - v4915), v4915)), -v4370);
        float v10271 = mad(0.003921569f, (mad(v4911, ((float((v9104.y >> 8u) & 255u)) - v4921), v4921)), -v4368);
        float v4935 = mad(0.003921569f, (mad(v4911, ((float((v9104.y >> 16u) & 255u)) - v4927), v4927)), -v4841);
        v5993 = mad(v10271, v4870, v4368);
        v5994 = mad(v4935, v4870, v4841);
        v5995 = mad(v10270, v4870, v4370);
    } else {
        v5993 = v4368;
        v5994 = v4841;
        v5995 = v4370;
    }
    float v4983;
    if (v3992 == 0.0f) {
        v4983 = v1593;
    } else {
        float v4949 = (1.0f - v4402.y) * (1.0f - v1593);
        float v4972 = v4402.y * v1593;
        float v4966 = data0.Load<float>((min((v52.w + 3604u), v10074)) + v10073);
        precise float v4974 = 1.0f / v4966;
        precise float v4970 = 1.0f / (1.0f - v4966);
        precise float v4975 = v4972 * v4974;
        float v4978 = (v4966 > v1593) ? ((v4972 == 0.0f) ? 0.0f : v4975) : mad(-v4949, v4970, 1.0f);
        v4983 = (mad(v3992, (v4978 - v1593), v1593));
    }
    float v5394, v5395, v5396;
    if (v1605) {
        uint4 v5003 = data0.Load4((min((2192u + v1478), v10074)) + v10073);
        uint4 v5011 = data0.Load4((min((2064u + v1478), v10074)) + v10073);
        float4 v5053 = sampleLayer((v5011.x << 5u), (v5003.x << 4u), float2(input.t8.x, input.t8.y));
        float4 v5098 = sampleLayer((v5011.y << 5u), (v5003.y << 4u), float2(input.t8.z, input.t8.w));
        float4 v5143 = sampleLayer((v5011.z << 5u), (v5003.z << 4u), float2(input.t14.x, input.t14.y));
        float4 v5189 = sampleLayer((v5011.w << 5u), (v5003.w << 4u), float2(input.t14.z, input.t14.w));
        uint v10272 = data0.Load((min((796u + v1478), v10074)) + v10073);
        uint v5225 = data0.Load((min((1052u + v1478), v10074)) + v10073);
        uint v10273 = data0.Load((min((1308u + v1478), v10074)) + v10073);
        uint v10274 = data0.Load((min((1564u + v1478), v10074)) + v10073);
        uint v5240 = data0.Load((min((2588u + v1478), v10074)) + v10073);
        float v10275 = float(v5240 >> 24u);
        uint v5249 = data0.Load((min((3100u + v1478), v10074)) + v10073);
        uint v10276 = data0.Load((min((3228u + v1478), v10074)) + v10073);
        float v5259 = (0.003921569f * (float((v5240 >> 8u) & 255u))) * (mad(0.003921569f, (float(v5240 & 255u)), -v4983));
        float v5266 = (1u == ((v10272 >> 2u) & 1u)) ? 1.0f : 0.0f;
        bool v10277 = 1u == ((v10273 >> 2u) & 1u);
        float v5263 = mad(0.003921569f, (float((v5240 >> 16u) & 255u)), -v1568);
        float v5268 = mad(mad(v5266, -2.0f, 1.0f), v5053.x, v5266);
        float v5271 = (1u == ((v5225 >> 2u) & 1u)) ? 1.0f : 0.0f;
        bool v10278 = 1u == ((v10274 >> 2u) & 1u);
        float v10279 = mad(mad(v5271, -2.0f, 1.0f), v5098.x, v5271);
        uint v10280 = data0.Load((min((2844u + v1478), v10074)) + v10073);
        uint v10281 = data0.Load((min((2716u + v1478), v10074)) + v10073);
        uint v5254 = data0.Load((min((3356u + v1478), v10074)) + v10073);
        uint v10282 = data0.Load((min((3484u + v1478), v10074)) + v10073);
        float v10283 = mad(v5259, v5268, v4983);
        float v10284 = float(v10276 & 255u);
        float v10285 = mad((0.003921569f * (float(v5249 & 255u))), mad(v5268, -0.5f, -v4416), v4280);
        uint v5282 = data0.Load((min((2972u + v1478), v10074)) + v10073);
        float v5308 = v10277 ? 1.0f : 0.0f;
        float v10286 = float((v10281 >> 16u) & 255u);
        float v5273 = mad(mad(v5308, -2.0f, 1.0f), v5143.x, v5308);
        float v10287 = float((v10281 >> 8u) & 255u);
        float v10288 = mad(((0.003921569f * v10275) * v5268), v5263, v1568);
        float v10289 = 0.003921569f * v10279;
        float v5300 = mad((0.003921569f * (mad(v10279, -0.5f, 0.49411765f) - v10285)), v10284, v10285);
        float v10290 = v10278 ? 1.0f : 0.0f;
        float v10291 = mad(mad(v10290, -2.0f, 1.0f), v5189.x, v10290);
        float v10292 = mad((v10289 * v10287), (mad(0.003921569f, (float(v10281 & 255u)), -v10283)), v10283);
        float v10293 = mad((v10289 * (float(v10281 >> 24u))), mad(0.003921569f, v10286, -v10288), v10288);
        float v10294 = float((v10280 >> 16u) & 255u);
        float v10295 = 0.003921569f * v5273;
        float v5321 = mad((0.003921569f * (mad(v5273, -0.5f, 0.49411765f) - v5300)), (float(v5254 & 255u)), v5300);
        float v5326 = 0.003921569f * v10291;
        float v5343 = mad((v10295 * (float(v10280 >> 24u))), mad(0.003921569f, v10294, -v10293), v10293);
        float v5294 = mad((v10295 * (float((v10280 >> 8u) & 255u))), mad(0.003921569f, (float(v10280 & 255u)), -v10292), v10292);
        float v5372 = mad((0.003921569f * (mad(v10291, -0.5f, 0.49411765f) - v5321)), (float(v10282 & 255u)), v5321);
        float v5388 = mad((v5326 * (float((v5282 >> 8u) & 255u))), (mad(0.003921569f, (float(v5282 & 255u)), -v5294)), v5294);
        float v5365 = mad((v5326 * (float(v5282 >> 24u))), (mad(0.003921569f, (float((v5282 >> 16u) & 255u)), -v5343)), v5343);
        v5394 = v5365;
        v5395 = v5388;
        v5396 = v5372;
    } else {
        v5394 = v1568;
        v5395 = v4983;
        v5396 = v4280;
    }
    float v5415 = data0.Load<float>((min((3648u + v1478), v10074)) + v10073);
    float v10296 = data0.Load<float>((min((20u + v1478), v10074)) + v10073);
    float v5423 = v4002 * (v5415 * v4402.z);
    float v5990, v5991, v5992, v5996;
    if (0.0f < v4843) {
        float4 v5445 = data9.Sample(v1489, float2(input.t15.x, input.t15.y));
        float v5449 = 1.0f - v4843;
        v5990 = (mad(v5445.x, v4843, (v5394 * v5449)));
        v5991 = (mad(v5445.y, v4843, (v5395 * v5449)));
        v5992 = (mad(mad(v5445.z, v1542, -v1542), v4843, v1542));
        v5996 = (mad((0.49411765f - v5396), v4843, v5396));
    } else {
        v5990 = v5394;
        v5991 = v5395;
        v5992 = v1542;
        v5996 = v5396;
    }
    float v6457, v6458, v6459, v6460, v6461, v6462, v6463;
    if (v4241) {
        uint v5483 = v10161 * 100u;
        uint v5481 = (rawShifts >> 26u) & 12u;
        uint v5482 = 0x7fffffc0u - v5481;
        uint v5486 = data1.Load(min(v5483, v5482) + v5481);
        uint v5491 = data1.Load((min((v5483 + 8u), v5482)) + v5481);
        uint v5496 = data1.Load((min((v5483 + 32u), v5482)) + v5481);
        uint3 v10681 = read3(data1, v5481, v5483 + 52u);
        uint4 v9106 = read4(data1, v5481, v5483 + 68u);
        uint4 v9107 = read4(data1, v5481, v5483 + 84u);
        if ((v5491 | v5486) != 0u) {
            uint v10297 = v9107.w & 255u;
            float v5898, v5899, v5900, v5901, v5902, v5903, v5904;
            if ((255u == v10297) || (v10297 == input.color0.x)) {
                float v5618, v5627, v4941, v4942;
                if (v5486 == 0u) {
                    v5618 = 0.0f;
                    v5627 = v5993;
                    v4941 = v5994;
                    v4942 = v5995;
                } else {
                    float v10300, v10301, v10302, v10303;
                    if ((v9106.w & 0x100000u) == 0u) {
                        Texture2D<float4> v10298 = ResourceDescriptorHeap[textureSlot(v5486)];
                        float4 v10299 = v10298.Sample(v10085, float2(input.t2.x, input.t2.y));
                        v10300 = v10299.x;
                        v10301 = v10299.y;
                        v10302 = v10299.z;
                        v10303 = v10299.w;
                    } else {
                        v10300 = (0.003921569f * (float(v5486 & 255u)));
                        v10301 = (0.003921569f * (float((v5486 >> 8u) & 255u)));
                        v10302 = (0.003921569f * (float((v5486 >> 16u) & 255u)));
                        v10303 = (0.003921569f * (float(v5486 >> 24u)));
                    }
                    float v10304 = (0.003921569f * v10303) * (float(v5496 >> 24u));
                    if ((v9106.w & 4096u) != 0u) {
                        v5618 = v10304;
                        v5627 = v5993;
                        v4941 = v5994;
                        v4942 = v5995;
                    } else {
                        float v10320, v10321, v10322, v10323, v10324, v10325, v10326;
                        if (v10681.y < 0x1000000u) {
                            v10320 = 0.0f;
                            v10321 = 0.0f;
                            v10322 = 0.0f;
                            v10323 = 0.0f;
                            v10324 = v10300;
                            v10325 = v10302;
                            v10326 = v10301;
                        } else {
                            float v10305 = float(v10681.y & 255u);
                            float v10306 = float((v10681.y >> 8u) & 255u);
                            float v10307 = float((v10681.y >> 16u) & 255u);
                            float v10313, v10314, v10315;
                            if (!(0.5f > v10301)) {
                                float v10312 = (v10301 + -0.5f) * 2.0f;
                                v10313 = (mad(((float(v10681.z & 255u)) - v10305), v10312, v10305));
                                v10314 = (mad(((float((v10681.z >> 8u) & 255u)) - v10306), v10312, v10306));
                                v10315 = (mad(((float((v10681.z >> 16u) & 255u)) - v10307), v10312, v10307));
                            } else {
                                float v10308 = float(v10681.x & 255u);
                                float v10309 = float((v10681.x >> 8u) & 255u);
                                float v10310 = float((v10681.x >> 16u) & 255u);
                                float v10311 = v10301 + v10301;
                                v10313 = (mad((v10305 - v10308), v10311, v10308));
                                v10314 = (mad((v10306 - v10309), v10311, v10309));
                                v10315 = (mad((v10307 - v10310), v10311, v10310));
                            }
                            float v10316 = 0.003921569f * (float(v10681.y >> 24u));
                            float v10317 = (0.003921569f * v10315) * v10316;
                            float v10318 = (0.003921569f * v10314) * v10316;
                            float v10319 = (0.003921569f * v10313) * v10316;
                            v10320 = v10317;
                            v10321 = v10304;
                            v10322 = v10318;
                            v10323 = v10319;
                            v10324 = v10319;
                            v10325 = v10317;
                            v10326 = v10318;
                        }
                        float v10403, v10404, v10405, v10406, v10345, v10346, v10347, v10348;
                        float v10350, v10352, v10354, v10370, v10372, v10374, v10375, v10376;
                        float v10377, v10378, v10379, v10380, v10381, v10382, v10383, v10384;
                        float v10385, v10357, v10359, v10361, v10362, v10363, v10364, v10365;
                        float v10366, v10367, v10368, v10387, v10388, v10389, v10390, v10391;
                        float v10392, v10393, v10394, v10395, v10396, v10397, v10398, v10399;
                        float v10400, v10401, v10402;
                        uint v10349, v10351, v10353, v10369, v10371, v10373, v10356, v10358;
                        uint v10360, v10386;
                        bool v10355;
                        if (v9106.y < 0x1000000u) {
                            if (v9107.y < 0x1000000u) {
                                v10403 = v10304;
                                v10404 = v10324;
                                v10405 = v10325;
                                v10406 = v10326;
                            } else {
                                v10345 = v10320;
                                v10346 = v10321;
                                v10347 = v10322;
                                v10348 = v10323;
                                v10349 = v9107.y & 255u;
                                v10350 = float(v10349);
                                v10351 = (v9107.y >> 8u) & 255u;
                                v10352 = float(v10351);
                                v10353 = (v9107.y >> 16u) & 255u;
                                v10354 = float(v10353);
                                v10355 = !(0.5f > v10301);
                                if (v10355) {
                                    v10369 = (v9107.z >> 16u) & 255u;
                                    v10370 = float(v10369);
                                    v10371 = (v9107.z >> 8u) & 255u;
                                    v10372 = float(v10371);
                                    v10373 = v9107.z & 255u;
                                    v10374 = float(v10373);
                                    v10375 = v10301 + -0.5f;
                                    v10376 = v10375 * 2.0f;
                                    v10377 = v10370 - v10354;
                                    v10378 = v10372 - v10352;
                                    v10379 = v10374 - v10350;
                                    v10380 = mad(v10377, v10376, v10354);
                                    v10381 = mad(v10378, v10376, v10352);
                                    v10382 = mad(v10379, v10376, v10350);
                                    v10383 = v10380;
                                    v10384 = v10381;
                                    v10385 = v10382;
                                } else {
                                    v10356 = v9107.x & 255u;
                                    v10357 = float(v10356);
                                    v10358 = (v9107.x >> 8u) & 255u;
                                    v10359 = float(v10358);
                                    v10360 = (v9107.x >> 16u) & 255u;
                                    v10361 = float(v10360);
                                    v10362 = v10301 + v10301;
                                    v10363 = v10350 - v10357;
                                    v10364 = v10352 - v10359;
                                    v10365 = v10354 - v10361;
                                    v10366 = mad(v10363, v10362, v10357);
                                    v10367 = mad(v10364, v10362, v10359);
                                    v10368 = mad(v10365, v10362, v10361);
                                    v10383 = v10368;
                                    v10384 = v10367;
                                    v10385 = v10366;
                                }
                                v10386 = v9107.y >> 24u;
                                v10387 = float(v10386);
                                v10388 = 0.003921569f * v10387;
                                v10389 = 0.003921569f * v10385;
                                v10390 = 0.003921569f * v10384;
                                v10391 = 0.003921569f * v10383;
                                v10392 = v10388 * v10302;
                                v10393 = -v10388;
                                v10394 = mad(v10393, v10302, 1.0f);
                                v10395 = v10392 * v10389;
                                v10396 = v10390 * v10392;
                                v10397 = v10391 * v10392;
                                v10398 = max(v10346, v10302);
                                v10399 = mad(v10394, v10348, v10395);
                                v10400 = mad(v10394, v10347, v10396);
                                v10401 = mad(v10394, v10345, v10397);
                                v10402 = min(v10398, v10304);
                                v10403 = v10402;
                                v10404 = v10399;
                                v10405 = v10401;
                                v10406 = v10400;
                            }
                        } else {
                            float v10327 = float(v9106.y & 255u);
                            float v10328 = float((v9106.y >> 8u) & 255u);
                            float v10329 = float((v9106.y >> 16u) & 255u);
                            float v10335, v10336, v10337;
                            if (!(0.5f > v10301)) {
                                float v10334 = (v10301 + -0.5f) * 2.0f;
                                v10335 = (mad(((float(v9106.z & 255u)) - v10327), v10334, v10327));
                                v10336 = (mad(((float((v9106.z >> 8u) & 255u)) - v10328), v10334, v10328));
                                v10337 = (mad(((float((v9106.z >> 16u) & 255u)) - v10329), v10334, v10329));
                            } else {
                                float v10330 = float(v9106.x & 255u);
                                float v10331 = float((v9106.x >> 8u) & 255u);
                                float v10332 = float((v9106.x >> 16u) & 255u);
                                float v10333 = v10301 + v10301;
                                v10335 = (mad((v10327 - v10330), v10333, v10330));
                                v10336 = (mad((v10328 - v10331), v10333, v10331));
                                v10337 = (mad((v10329 - v10332), v10333, v10332));
                            }
                            float v10338 = 0.003921569f * (float(v9106.y >> 24u));
                            float v10339 = v10338 * v10300;
                            float v10340 = mad(-v10338, v10300, 1.0f);
                            float v10341 = min(max(v10321, v10300), v10304);
                            float v10342 = mad(v10340, v10320, ((0.003921569f * v10337) * v10339));
                            float v10343 = mad(v10340, v10322, ((0.003921569f * v10336) * v10339));
                            float v10344 = mad(v10340, v10323, (v10339 * (0.003921569f * v10335)));
                            if (v9107.y < 0x1000000u) {
                                v10403 = v10341;
                                v10404 = v10344;
                                v10405 = v10342;
                                v10406 = v10343;
                            } else {
                                v10345 = v10342;
                                v10346 = v10341;
                                v10347 = v10343;
                                v10348 = v10344;
                                v10349 = v9107.y & 255u;
                                v10350 = float(v10349);
                                v10351 = (v9107.y >> 8u) & 255u;
                                v10352 = float(v10351);
                                v10353 = (v9107.y >> 16u) & 255u;
                                v10354 = float(v10353);
                                v10355 = !(0.5f > v10301);
                                if (v10355) {
                                    v10369 = (v9107.z >> 16u) & 255u;
                                    v10370 = float(v10369);
                                    v10371 = (v9107.z >> 8u) & 255u;
                                    v10372 = float(v10371);
                                    v10373 = v9107.z & 255u;
                                    v10374 = float(v10373);
                                    v10375 = v10301 + -0.5f;
                                    v10376 = v10375 * 2.0f;
                                    v10377 = v10370 - v10354;
                                    v10378 = v10372 - v10352;
                                    v10379 = v10374 - v10350;
                                    v10380 = mad(v10377, v10376, v10354);
                                    v10381 = mad(v10378, v10376, v10352);
                                    v10382 = mad(v10379, v10376, v10350);
                                    v10383 = v10380;
                                    v10384 = v10381;
                                    v10385 = v10382;
                                } else {
                                    v10356 = v9107.x & 255u;
                                    v10357 = float(v10356);
                                    v10358 = (v9107.x >> 8u) & 255u;
                                    v10359 = float(v10358);
                                    v10360 = (v9107.x >> 16u) & 255u;
                                    v10361 = float(v10360);
                                    v10362 = v10301 + v10301;
                                    v10363 = v10350 - v10357;
                                    v10364 = v10352 - v10359;
                                    v10365 = v10354 - v10361;
                                    v10366 = mad(v10363, v10362, v10357);
                                    v10367 = mad(v10364, v10362, v10359);
                                    v10368 = mad(v10365, v10362, v10361);
                                    v10383 = v10368;
                                    v10384 = v10367;
                                    v10385 = v10366;
                                }
                                v10386 = v9107.y >> 24u;
                                v10387 = float(v10386);
                                v10388 = 0.003921569f * v10387;
                                v10389 = 0.003921569f * v10385;
                                v10390 = 0.003921569f * v10384;
                                v10391 = 0.003921569f * v10383;
                                v10392 = v10388 * v10302;
                                v10393 = -v10388;
                                v10394 = mad(v10393, v10302, 1.0f);
                                v10395 = v10392 * v10389;
                                v10396 = v10390 * v10392;
                                v10397 = v10391 * v10392;
                                v10398 = max(v10346, v10302);
                                v10399 = mad(v10394, v10348, v10395);
                                v10400 = mad(v10394, v10347, v10396);
                                v10401 = mad(v10394, v10345, v10397);
                                v10402 = min(v10398, v10304);
                                v10403 = v10402;
                                v10404 = v10399;
                                v10405 = v10401;
                                v10406 = v10400;
                            }
                        }
                        float v10407 = data1.Load<float>((min((v5483 + 64u), v5482)) + v5481);
                        float v10423, v10424, v10425;
                        if (v10407 == 1.0f) {
                            v10423 = v10404;
                            v10424 = v10405;
                            v10425 = v10406;
                        } else {
                            float v10408 = max(v10406, v10405);
                            float v10409 = min(v10406, v10405);
                            bool v10410 = v10406 < v10405;
                            float v10411 = min(v10404, v10408);
                            float v10412 = max(v10404, v10408);
                            float v10413 = v10412 - min(v10411, v10409);
                            float v10414 = (v10404 < v10408) ? (v10410 ? 0.6666667f : -0.33333334f) : (v10410 ? -1.0f : 0.0f);
                            precise float v10415 = 1.0f / (1e-10f + v10412);
                            precise float v10416 = 1.0f / mad(6.0f, v10413, 1e-10f);
                            precise float v10417 = v10413 * v10415;
                            float v10418 = v10407 * ((v10413 == 0.0f) ? 0.0f : v10417);
                            float v10419 = abs(mad((v10411 - v10409), v10416, v10414));
                            float v10420 = mad((-1.0f + (saturate((abs(mad(v10419, 6.0f, -3.0f))) + -1.0f))), v10418, 1.0f);
                            float v10421 = mad((-1.0f + (saturate(2.0f - (abs(mad(6.0f, v10419, -2.0f)))))), v10418, 1.0f);
                            float v10422 = mad((-1.0f + (saturate(2.0f - (abs(mad(6.0f, v10419, -4.0f)))))), v10418, 1.0f);
                            v10423 = (v10420 * v10412);
                            v10424 = (v10422 * v10412);
                            v10425 = (v10421 * v10412);
                        }
                        float v10426 = float((v9107.w >> 8u) & 255u);
                        float v10427 = 1.0f - v10403;
                        bool v10428 = (v9106.w & 0x10000u) == 0u;
                        float v10429 = 0.003921569f * v10426;
                        float v10430 = mad(-0.003921569f, v10426, 1.0f);
                        float v10431 = v10423 * mad(v10429, v5995, v10430);
                        float v10432 = v10425 * mad(v10429, v5993, v10430);
                        float v10433 = v10424 * mad(v10429, v5994, v10430);
                        v5618 = v10403;
                        v5627 = (mad(v10427, v5993, (v10428 ? (v10432 * v10403) : v10432)));
                        v4941 = (mad(v10427, v5994, (v10428 ? (v10433 * v10403) : v10433)));
                        v4942 = (mad(v10427, v5995, (v10428 ? (v10431 * v10403) : v10431)));
                    }
                }
                if (v5491 == 0u) {
                    v5898 = v5990;
                    v5899 = v5991;
                    v5900 = v5992;
                    v5901 = v5627;
                    v5902 = v4941;
                    v5903 = v4942;
                    v5904 = v5996;
                } else {
                    float v10436, v10437, v10438;
                    if ((v9106.w & 0x400000u) == 0u) {
                        Texture2D<float4> v10434 = ResourceDescriptorHeap[textureSlot(v5491)];
                        float4 v10435 = v10434.Sample(samp2, float2(input.t2.x, input.t2.y));
                        v10436 = v10435.x;
                        v10437 = v10435.y;
                        v10438 = v10435.z;
                    } else {
                        v10436 = (0.003921569f * (float(v5491 & 255u)));
                        v10437 = (0.003921569f * (float((v5491 >> 8u) & 255u)));
                        v10438 = (0.003921569f * (float((v5491 >> 16u) & 255u)));
                    }
                    float v5887 = 1.0f - v5618;
                    v5898 = (mad(v10436, v5618, (v5887 * v5990)));
                    v5899 = (mad(v10437, v5618, (v5887 * v5991)));
                    v5900 = (mad(v10438, v5618, (v5887 * v5992)));
                    v5901 = v5627;
                    v5902 = v4941;
                    v5903 = v4942;
                    v5904 = ((0.1f >= v5618) ? v5996 : 0.49411765f);
                }
            } else {
                v5898 = v5990;
                v5899 = v5991;
                v5900 = v5992;
                v5901 = v5993;
                v5902 = v5994;
                v5903 = v5995;
                v5904 = v5996;
            }
            v6457 = v5898;
            v6458 = v5899;
            v6459 = v5900;
            v6460 = v5901;
            v6461 = v5902;
            v6462 = v5903;
            v6463 = v5904;
        } else {
            v6457 = v5990;
            v6458 = v5991;
            v6459 = v5992;
            v6460 = v5993;
            v6461 = v5994;
            v6462 = v5995;
            v6463 = v5996;
        }
    } else {
        v6457 = v5990;
        v6458 = v5991;
        v6459 = v5992;
        v6460 = v5993;
        v6461 = v5994;
        v6462 = v5995;
        v6463 = v5996;
    }
    float v6465, v6466, v6467, v6468, v6469, v6470, v10599;
    if (v4241) {
        uint v10439 = (v10161 + 1u) * 100u;
        uint v10440 = (rawShifts >> 26u) & 12u;
        uint v10441 = 0x7fffffc0u - v10440;
        uint v10442 = data1.Load(min(v10439, v10441) + v10440);
        uint v10443 = data1.Load((min((v10439 + 8u), v10441)) + v10440);
        uint v10444 = data1.Load((min((v10439 + 32u), v10441)) + v10440);
        uint3 v10682 = read3(data1, v10440, v10439 + 52u);
        uint4 v10683 = read4(data1, v10440, v10439 + 68u);
        uint4 v10684 = read4(data1, v10440, v10439 + 84u);
        if ((v10443 | v10442) != 0u) {
            uint v10445 = v10684.w & 255u;
            float v10592, v10593, v10594, v10595, v10596, v10597, v10598;
            if ((255u == v10445) || (v10445 == input.color0.x)) {
                float v10582, v10583, v10584, v10585;
                if (v10442 == 0u) {
                    v10582 = 0.0f;
                    v10583 = v6460;
                    v10584 = v6461;
                    v10585 = v6462;
                } else {
                    float v10448, v10449, v10450, v10451;
                    if ((v10683.w & 0x100000u) == 0u) {
                        Texture2D<float4> v10446 = ResourceDescriptorHeap[textureSlot(v10442)];
                        float4 v10447 = v10446.Sample(v10085, float2(input.t2.z, input.t2.w));
                        v10448 = v10447.x;
                        v10449 = v10447.y;
                        v10450 = v10447.z;
                        v10451 = v10447.w;
                    } else {
                        v10448 = (0.003921569f * (float(v10442 & 255u)));
                        v10449 = (0.003921569f * (float((v10442 >> 8u) & 255u)));
                        v10450 = (0.003921569f * (float((v10442 >> 16u) & 255u)));
                        v10451 = (0.003921569f * (float(v10442 >> 24u)));
                    }
                    float v10452 = (0.003921569f * v10451) * (float(v10444 >> 24u));
                    if ((v10683.w & 4096u) != 0u) {
                        v10582 = v10452;
                        v10583 = v6460;
                        v10584 = v6461;
                        v10585 = v6462;
                    } else {
                        float v10468, v10469, v10470, v10471, v10472, v10473, v10474;
                        if (v10682.y < 0x1000000u) {
                            v10468 = 0.0f;
                            v10469 = 0.0f;
                            v10470 = 0.0f;
                            v10471 = 0.0f;
                            v10472 = v10448;
                            v10473 = v10450;
                            v10474 = v10449;
                        } else {
                            float v10453 = float(v10682.y & 255u);
                            float v10454 = float((v10682.y >> 8u) & 255u);
                            float v10455 = float((v10682.y >> 16u) & 255u);
                            float v10461, v10462, v10463;
                            if (!(0.5f > v10449)) {
                                float v10460 = (v10449 + -0.5f) * 2.0f;
                                v10461 = (mad(((float(v10682.z & 255u)) - v10453), v10460, v10453));
                                v10462 = (mad(((float((v10682.z >> 8u) & 255u)) - v10454), v10460, v10454));
                                v10463 = (mad(((float((v10682.z >> 16u) & 255u)) - v10455), v10460, v10455));
                            } else {
                                float v10456 = float(v10682.x & 255u);
                                float v10457 = float((v10682.x >> 8u) & 255u);
                                float v10458 = float((v10682.x >> 16u) & 255u);
                                float v10459 = v10449 + v10449;
                                v10461 = (mad((v10453 - v10456), v10459, v10456));
                                v10462 = (mad((v10454 - v10457), v10459, v10457));
                                v10463 = (mad((v10455 - v10458), v10459, v10458));
                            }
                            float v10464 = 0.003921569f * (float(v10682.y >> 24u));
                            float v10465 = (0.003921569f * v10463) * v10464;
                            float v10466 = (0.003921569f * v10462) * v10464;
                            float v10467 = (0.003921569f * v10461) * v10464;
                            v10468 = v10465;
                            v10469 = v10452;
                            v10470 = v10466;
                            v10471 = v10467;
                            v10472 = v10467;
                            v10473 = v10465;
                            v10474 = v10466;
                        }
                        float v10551, v10552, v10553, v10554, v10493, v10494, v10495, v10496;
                        float v10498, v10500, v10502, v10518, v10520, v10522, v10523, v10524;
                        float v10525, v10526, v10527, v10528, v10529, v10530, v10531, v10532;
                        float v10533, v10505, v10507, v10509, v10510, v10511, v10512, v10513;
                        float v10514, v10515, v10516, v10535, v10536, v10537, v10538, v10539;
                        float v10540, v10541, v10542, v10543, v10544, v10545, v10546, v10547;
                        float v10548, v10549, v10550;
                        uint v10497, v10499, v10501, v10517, v10519, v10521, v10504, v10506;
                        uint v10508, v10534;
                        bool v10503;
                        if (v10683.y < 0x1000000u) {
                            if (v10684.y < 0x1000000u) {
                                v10551 = v10452;
                                v10552 = v10472;
                                v10553 = v10473;
                                v10554 = v10474;
                            } else {
                                v10493 = v10468;
                                v10494 = v10469;
                                v10495 = v10470;
                                v10496 = v10471;
                                v10497 = v10684.y & 255u;
                                v10498 = float(v10497);
                                v10499 = (v10684.y >> 8u) & 255u;
                                v10500 = float(v10499);
                                v10501 = (v10684.y >> 16u) & 255u;
                                v10502 = float(v10501);
                                v10503 = !(0.5f > v10449);
                                if (v10503) {
                                    v10517 = (v10684.z >> 16u) & 255u;
                                    v10518 = float(v10517);
                                    v10519 = (v10684.z >> 8u) & 255u;
                                    v10520 = float(v10519);
                                    v10521 = v10684.z & 255u;
                                    v10522 = float(v10521);
                                    v10523 = v10449 + -0.5f;
                                    v10524 = v10523 * 2.0f;
                                    v10525 = v10518 - v10502;
                                    v10526 = v10520 - v10500;
                                    v10527 = v10522 - v10498;
                                    v10528 = mad(v10525, v10524, v10502);
                                    v10529 = mad(v10526, v10524, v10500);
                                    v10530 = mad(v10527, v10524, v10498);
                                    v10531 = v10528;
                                    v10532 = v10529;
                                    v10533 = v10530;
                                } else {
                                    v10504 = v10684.x & 255u;
                                    v10505 = float(v10504);
                                    v10506 = (v10684.x >> 8u) & 255u;
                                    v10507 = float(v10506);
                                    v10508 = (v10684.x >> 16u) & 255u;
                                    v10509 = float(v10508);
                                    v10510 = v10449 + v10449;
                                    v10511 = v10498 - v10505;
                                    v10512 = v10500 - v10507;
                                    v10513 = v10502 - v10509;
                                    v10514 = mad(v10511, v10510, v10505);
                                    v10515 = mad(v10512, v10510, v10507);
                                    v10516 = mad(v10513, v10510, v10509);
                                    v10531 = v10516;
                                    v10532 = v10515;
                                    v10533 = v10514;
                                }
                                v10534 = v10684.y >> 24u;
                                v10535 = float(v10534);
                                v10536 = 0.003921569f * v10535;
                                v10537 = 0.003921569f * v10533;
                                v10538 = 0.003921569f * v10532;
                                v10539 = 0.003921569f * v10531;
                                v10540 = v10536 * v10450;
                                v10541 = -v10536;
                                v10542 = mad(v10541, v10450, 1.0f);
                                v10543 = v10540 * v10537;
                                v10544 = v10538 * v10540;
                                v10545 = v10539 * v10540;
                                v10546 = max(v10494, v10450);
                                v10547 = mad(v10542, v10496, v10543);
                                v10548 = mad(v10542, v10495, v10544);
                                v10549 = mad(v10542, v10493, v10545);
                                v10550 = min(v10546, v10452);
                                v10551 = v10550;
                                v10552 = v10547;
                                v10553 = v10549;
                                v10554 = v10548;
                            }
                        } else {
                            float v10475 = float(v10683.y & 255u);
                            float v10476 = float((v10683.y >> 8u) & 255u);
                            float v10477 = float((v10683.y >> 16u) & 255u);
                            float v10483, v10484, v10485;
                            if (!(0.5f > v10449)) {
                                float v10482 = (v10449 + -0.5f) * 2.0f;
                                v10483 = (mad(((float(v10683.z & 255u)) - v10475), v10482, v10475));
                                v10484 = (mad(((float((v10683.z >> 8u) & 255u)) - v10476), v10482, v10476));
                                v10485 = (mad(((float((v10683.z >> 16u) & 255u)) - v10477), v10482, v10477));
                            } else {
                                float v10478 = float(v10683.x & 255u);
                                float v10479 = float((v10683.x >> 8u) & 255u);
                                float v10480 = float((v10683.x >> 16u) & 255u);
                                float v10481 = v10449 + v10449;
                                v10483 = (mad((v10475 - v10478), v10481, v10478));
                                v10484 = (mad((v10476 - v10479), v10481, v10479));
                                v10485 = (mad((v10477 - v10480), v10481, v10480));
                            }
                            float v10486 = 0.003921569f * (float(v10683.y >> 24u));
                            float v10487 = v10486 * v10448;
                            float v10488 = mad(-v10486, v10448, 1.0f);
                            float v10489 = min(max(v10469, v10448), v10452);
                            float v10490 = mad(v10488, v10468, ((0.003921569f * v10485) * v10487));
                            float v10491 = mad(v10488, v10470, ((0.003921569f * v10484) * v10487));
                            float v10492 = mad(v10488, v10471, (v10487 * (0.003921569f * v10483)));
                            if (v10684.y < 0x1000000u) {
                                v10551 = v10489;
                                v10552 = v10492;
                                v10553 = v10490;
                                v10554 = v10491;
                            } else {
                                v10493 = v10490;
                                v10494 = v10489;
                                v10495 = v10491;
                                v10496 = v10492;
                                v10497 = v10684.y & 255u;
                                v10498 = float(v10497);
                                v10499 = (v10684.y >> 8u) & 255u;
                                v10500 = float(v10499);
                                v10501 = (v10684.y >> 16u) & 255u;
                                v10502 = float(v10501);
                                v10503 = !(0.5f > v10449);
                                if (v10503) {
                                    v10517 = (v10684.z >> 16u) & 255u;
                                    v10518 = float(v10517);
                                    v10519 = (v10684.z >> 8u) & 255u;
                                    v10520 = float(v10519);
                                    v10521 = v10684.z & 255u;
                                    v10522 = float(v10521);
                                    v10523 = v10449 + -0.5f;
                                    v10524 = v10523 * 2.0f;
                                    v10525 = v10518 - v10502;
                                    v10526 = v10520 - v10500;
                                    v10527 = v10522 - v10498;
                                    v10528 = mad(v10525, v10524, v10502);
                                    v10529 = mad(v10526, v10524, v10500);
                                    v10530 = mad(v10527, v10524, v10498);
                                    v10531 = v10528;
                                    v10532 = v10529;
                                    v10533 = v10530;
                                } else {
                                    v10504 = v10684.x & 255u;
                                    v10505 = float(v10504);
                                    v10506 = (v10684.x >> 8u) & 255u;
                                    v10507 = float(v10506);
                                    v10508 = (v10684.x >> 16u) & 255u;
                                    v10509 = float(v10508);
                                    v10510 = v10449 + v10449;
                                    v10511 = v10498 - v10505;
                                    v10512 = v10500 - v10507;
                                    v10513 = v10502 - v10509;
                                    v10514 = mad(v10511, v10510, v10505);
                                    v10515 = mad(v10512, v10510, v10507);
                                    v10516 = mad(v10513, v10510, v10509);
                                    v10531 = v10516;
                                    v10532 = v10515;
                                    v10533 = v10514;
                                }
                                v10534 = v10684.y >> 24u;
                                v10535 = float(v10534);
                                v10536 = 0.003921569f * v10535;
                                v10537 = 0.003921569f * v10533;
                                v10538 = 0.003921569f * v10532;
                                v10539 = 0.003921569f * v10531;
                                v10540 = v10536 * v10450;
                                v10541 = -v10536;
                                v10542 = mad(v10541, v10450, 1.0f);
                                v10543 = v10540 * v10537;
                                v10544 = v10538 * v10540;
                                v10545 = v10539 * v10540;
                                v10546 = max(v10494, v10450);
                                v10547 = mad(v10542, v10496, v10543);
                                v10548 = mad(v10542, v10495, v10544);
                                v10549 = mad(v10542, v10493, v10545);
                                v10550 = min(v10546, v10452);
                                v10551 = v10550;
                                v10552 = v10547;
                                v10553 = v10549;
                                v10554 = v10548;
                            }
                        }
                        float v10555 = data1.Load<float>((min((v10439 + 64u), v10441)) + v10440);
                        float v10571, v10572, v10573;
                        if (v10555 == 1.0f) {
                            v10571 = v10552;
                            v10572 = v10553;
                            v10573 = v10554;
                        } else {
                            float v10556 = max(v10554, v10553);
                            float v10557 = min(v10554, v10553);
                            bool v10558 = v10554 < v10553;
                            float v10559 = min(v10552, v10556);
                            float v10560 = max(v10552, v10556);
                            float v10561 = v10560 - min(v10559, v10557);
                            float v10562 = (v10552 < v10556) ? (v10558 ? 0.6666667f : -0.33333334f) : (v10558 ? -1.0f : 0.0f);
                            precise float v10563 = 1.0f / (1e-10f + v10560);
                            precise float v10564 = 1.0f / mad(6.0f, v10561, 1e-10f);
                            precise float v10565 = v10561 * v10563;
                            float v10566 = v10555 * ((v10561 == 0.0f) ? 0.0f : v10565);
                            float v10567 = abs(mad((v10559 - v10557), v10564, v10562));
                            float v10568 = mad((-1.0f + (saturate((abs(mad(v10567, 6.0f, -3.0f))) + -1.0f))), v10566, 1.0f);
                            float v10569 = mad((-1.0f + (saturate(2.0f - (abs(mad(6.0f, v10567, -2.0f)))))), v10566, 1.0f);
                            float v10570 = mad((-1.0f + (saturate(2.0f - (abs(mad(6.0f, v10567, -4.0f)))))), v10566, 1.0f);
                            v10571 = (v10568 * v10560);
                            v10572 = (v10570 * v10560);
                            v10573 = (v10569 * v10560);
                        }
                        float v10574 = float((v10684.w >> 8u) & 255u);
                        float v10575 = 1.0f - v10551;
                        bool v10576 = (v10683.w & 0x10000u) == 0u;
                        float v10577 = 0.003921569f * v10574;
                        float v10578 = mad(-0.003921569f, v10574, 1.0f);
                        float v10579 = v10571 * mad(v10577, v6462, v10578);
                        float v10580 = v10573 * mad(v10577, v6460, v10578);
                        float v10581 = v10572 * mad(v10577, v6461, v10578);
                        v10582 = v10551;
                        v10583 = (mad(v10575, v6460, (v10576 ? (v10580 * v10551) : v10580)));
                        v10584 = (mad(v10575, v6461, (v10576 ? (v10581 * v10551) : v10581)));
                        v10585 = (mad(v10575, v6462, (v10576 ? (v10579 * v10551) : v10579)));
                    }
                }
                if (v10443 == 0u) {
                    v10592 = v6457;
                    v10593 = v6458;
                    v10594 = v6459;
                    v10595 = v10583;
                    v10596 = v10584;
                    v10597 = v10585;
                    v10598 = v6463;
                } else {
                    float v10588, v10589, v10590;
                    if ((v10683.w & 0x400000u) == 0u) {
                        Texture2D<float4> v10586 = ResourceDescriptorHeap[textureSlot(v10443)];
                        float4 v10587 = v10586.Sample(samp2, float2(input.t2.z, input.t2.w));
                        v10588 = v10587.x;
                        v10589 = v10587.y;
                        v10590 = v10587.z;
                    } else {
                        v10588 = (0.003921569f * (float(v10443 & 255u)));
                        v10589 = (0.003921569f * (float((v10443 >> 8u) & 255u)));
                        v10590 = (0.003921569f * (float((v10443 >> 16u) & 255u)));
                    }
                    float v10591 = 1.0f - v10582;
                    v10592 = (mad(v10588, v10582, (v10591 * v6457)));
                    v10593 = (mad(v10589, v10582, (v10591 * v6458)));
                    v10594 = (mad(v10590, v10582, (v10591 * v6459)));
                    v10595 = v10583;
                    v10596 = v10584;
                    v10597 = v10585;
                    v10598 = ((0.1f >= v10582) ? v6463 : 0.49411765f);
                }
            } else {
                v10592 = v6457;
                v10593 = v6458;
                v10594 = v6459;
                v10595 = v6460;
                v10596 = v6461;
                v10597 = v6462;
                v10598 = v6463;
            }
            v6465 = v10592;
            v6466 = v10593;
            v6467 = v10594;
            v6468 = v10595;
            v6469 = v10596;
            v6470 = v10597;
            v10599 = v10598;
        } else {
            v6465 = v6457;
            v6466 = v6458;
            v6467 = v6459;
            v6468 = v6460;
            v6469 = v6461;
            v6470 = v6462;
            v10599 = v6463;
        }
    } else {
        v6465 = v6457;
        v6466 = v6458;
        v6467 = v6459;
        v6468 = v6460;
        v6469 = v6461;
        v6470 = v6462;
        v10599 = v6463;
    }
    uint v6475 = (v73 >> 16u) * 416u;
    uint v10600 = (rawShifts >> 24u) & 12u;
    uint v6480 = data2.Load((v6475 + 364u) + v10600);
    float v6798, v6799, v6800, v6801, v6802, v6803, v6804, v6805;
    float v6806;
    if ((v6480 & 2u) == 0u) {
        v6798 = v6466;
        v6799 = 0.0f;
        v6800 = v6467;
        v6801 = 0.0f;
        v6802 = 0.0f;
        v6803 = 0.0f;
        v6804 = v6468;
        v6805 = v6469;
        v6806 = v6470;
    } else {
        float4 v6502 = data8.Sample(samp1, float2(v10103, v10100));
        float v6589, v6590, v6591, v6592, v6593, v6594, v6595, v6596;
        float v6597;
        if (f16tof32(0u) < input.t3.w) {
            float v10601 = 0.5f * input.t3.w;
            float v10602 = mad(0.0721f, v6469, (mad(0.2125f, v6470, (0.7154f * v6468))));
            float3 v6513 = data2.Load<float3>((v6475 + 20u) + v10600);
            precise float v10603 = 1.0f / max(1e-06f, v10602);
            float2 v6519 = data2.Load<float2>((v6475 + 260u) + v10600);
            float2 v6524 = data2.Load<float2>((v6475 + 228u) + v10600);
            float v10604 = v6519.x * mad(v6502.y, 2.0f, -1.0f);
            float v6528 = v6519.x * mad(v6502.x, 2.0f, -1.0f);
            float v6537 = mad(0.0721f, v6513.z, (mad(0.2125f, v6513.x, (0.7154f * v6513.y))));
            float v10605 = (v10601 * (saturate(10.0f * mad(input.t3.w, -v6537, v10602)))) * (mad(saturate(v10602), 2.0f, 1.0f));
            float v6560 = mad((-1.0f + (saturate((v6537 * input.t3.w) * v10603))), saturate(v10605), 1.0f);
            float v10606 = sqrt(max(0.0001f, (mad(-v6528, v6528, mad(-v10604, v10604, 1.0f)))));
            float v6563 = -v6560;
            float v6573 = saturate(input.t3.w);
            v6589 = mad(v6573, (mad((v6524.y - v6524.x), v6502.z, (v6524.x - v6466))), v6466);
            v6590 = (mad(v10606, input.t1.z, (mad(v6528, input.t5.z, (v10604 * v121)))));
            v6591 = mad(-v6573, v6467, v6467);
            v6592 = mad(v10606, input.t1.y, (mad(v6528, input.t5.y, (v10604 * v120))));
            v6593 = mad(v10606, input.t1.x, (mad(v6528, input.t5.x, (v10604 * v119))));
            v6594 = (saturate(input.t3.w * v6519.y));
            v6595 = (mad(mad(v6563, v6468, v6513.y), input.t3.w, (v6560 * v6468)));
            v6596 = (mad(mad(v6563, v6469, v6513.z), input.t3.w, (v6560 * v6469)));
            v6597 = (mad(mad(v6563, v6470, v6513.x), input.t3.w, (v6560 * v6470)));
        } else {
            v6589 = v6466;
            v6590 = 0.0f;
            v6591 = v6467;
            v6592 = 0.0f;
            v6593 = 0.0f;
            v6594 = 0.0f;
            v6595 = v6468;
            v6596 = v6469;
            v6597 = v6470;
        }
        float3 v6600 = data2.Load<float3>((v6475 + 196u) + v10600);
        float v6610 = mad(v6600.z, (saturate(100.0f * input.t7.y)), (mad(v6600.x, input.t7.x, (v6600.y * input.t7.y))));
        float v6673;
        if (abs(v6610) > 0.0f) {
            float v6624 = data2.Load<float>((v6475 + 176u) + v10600);
            float4 v6617 = data7.Sample(samp1, float2(v10103, v10100));
            uint v6626 = uint(v6624);
            float4 v6635 = data2.Load<float4>((v6475 + 292u) + v10600);
            float v6632 = (v6626 == 3u) ? v6617.w : ((v6626 == 2u) ? v6617.z : ((v6626 == 1u) ? v6617.y : v6617.x));
            float v6642 = saturate(1.14f * (-0.125f + v6632));
            float v6643 = -v6642;
            float v6645 = mad(v6643, v6600.x, 1.0f);
            float v6648 = mad(v6643, v6600.y, 1.0f);
            float v6644 = mad(v6643, v6600.z, 1.0f);
            float v6658 = mad((mad(v6642, v6600.x, (-(v6635.x * mad(v6645, v6645, -v6645))))), input.t7.x, (v6600.z * v6642));
            precise float v6666 = 1.0f / v6635.z;
            float v6661 = mad((mad(v6642, v6600.y, (-(v6635.y * mad(v6648, v6648, -v6648))))), input.t7.y, v6658);
            float v6664 = saturate(mad(-v6635.x, mad(v6644, v6644, -v6644), v6661));
            precise float v6667 = v6666 * v6664;
            float v6669 = saturate((v6664 == 0.0f) ? 0.0f : v6667);
            v6673 = ((v6635.w < v6669) ? v6669 : 0.0f);
        } else {
            v6673 = 0.0f;
        }
        float v6787, v6788, v6789, v6790, v6791, v6792, v6793, v6794;
        float v6795;
        if ((0.0f < v6673) || (0.0f > v6673)) {
            float v10607 = 0.5f * v6673;
            float v10608 = mad(0.0721f, v6596, (mad(0.2125f, v6597, (0.7154f * v6595))));
            float3 v10609 = data2.Load<float3>((v6475 + 164u) + v10600);
            precise float v10610 = 1.0f / max(1e-06f, v10608);
            float2 v6687 = data2.Load<float2>((v6475 + 260u) + v10600);
            float3 v6692 = data2.Load<float3>((v6475 + 228u) + v10600);
            float v6699 = v6687.x * mad(v6502.y, 2.0f, -1.0f);
            float v6697 = v6687.x * mad(v6502.x, 2.0f, -1.0f);
            float v10611 = mad(0.0721f, v10609.z, (mad(0.2125f, v10609.x, (0.7154f * v10609.y))));
            float v6706 = mad(v6697, input.t5.z, (v6699 * v121));
            float v10612 = mad(v6697, input.t5.x, (v6699 * v119));
            float v6709 = mad(v6697, input.t5.y, (v6699 * v120));
            float v10613 = v6692.y - v6692.x;
            float v10614 = (v10607 * (saturate(10.0f * mad(v6673, -v10611, v10608)))) * (mad(saturate(v10608), 2.0f, 1.0f));
            float v6732 = mad((-1.0f + (saturate((v10611 * v6673) * v10610))), saturate(v10614), 1.0f);
            float v10615 = sqrt(max(0.0001f, (mad(-v6697, v6697, mad(-v6699, v6699, 1.0f)))));
            float v10616 = v6692.x - v6589;
            float v10617 = v6732 * v6596;
            float v10618 = v6732 * v6595;
            float v10619 = v6732 * v6597;
            float v6733 = -v6732;
            float v10620 = mad(v6733, v6596, v10609.z);
            float v10621 = mad(v6733, v6595, v10609.y);
            float v10622 = mad(v6733, v6597, v10609.x);
            float v6757 = saturate(v6687.y * v6673);
            float v6744 = saturate(v6692.z * v6673);
            float v6758 = v6757 + v6594;
            float v6760 = mad(v10615, input.t1.z, v6706);
            float v6759 = mad(v10615, input.t1.y, v6709);
            float v6742 = mad(v10615, input.t1.x, v10612);
            float v6745 = mad(v6744, mad(v10613, v6502.z, v10616), v6589);
            float v6747 = mad(-v6744, v6591, v6591);
            float v6749 = mad(v10620, v6673, v10617);
            float v6751 = mad(v10621, v6673, v10618);
            float v6753 = mad(v10622, v6673, v10619);
#else
#ifdef GBUFFER_EXTENDED
            Texture2DArray<float4> v3669 = ResourceDescriptorHeap[textureSlot(v3654.y)];
            float4 v10022 = v3669.Sample(samp1, float3(input.t18.z, input.t18.w, 0.0f));
            bool v10023 = (0.0f < v10022.z) || ((0.0f < v10022.x) || (0.0f < v10022.y));
            float v3814, v3815, v3816;
            if (v10023) {
                Texture2DArray<float4> v3685 = ResourceDescriptorHeap[textureSlot(v3654.z)];
                float4 v3686 = v3685.SampleLevel(samp0, float3(input.t18.z, input.t18.w, 0.0f), 0.0f);
#else
            float v3664 = f16tof32(0u);
            Texture2DArray<float4> v3669 = ResourceDescriptorHeap[textureSlot(v3654.y)];
            float4 v3670 = v3669.Sample(samp1, float3(input.t15.z, input.t15.w, v3664));
            float v3814, v3815, v3816;
            if ((0.0f < v3670.z) || ((0.0f < v3670.x) || (0.0f < v3670.y))) {
                Texture2DArray<float4> v3685 = ResourceDescriptorHeap[textureSlot(v3654.z)];
                float4 v3686 = v3685.SampleLevel(samp0, float3(input.t15.z, input.t15.w, v3664), 0.0f);
#endif
                uint v3692 = (v3659.z >> 8u) & 255u;
                uint v3693 = v3692 + 0xffffffffu;
                uint v3694 = asuint(min(asint(v3693), asint(asuint(int(mad(255.0f, v3686.z, -1.0f))))));
                uint v3696 = (rawShifts >> 24u) & 12u;
                uint v3697 = 0x7fffffc0u - v3696;
                uint v3700 = asuint(min(asint(v3693), asint(asuint(int(mad(255.0f, v3686.x, -1.0f))))));
                uint v3701 = asuint(max(0, asint(v3700)));
                uint v3707 = data2.Load((min((v3701 << 2u), v3697)) + v3696);
                uint v3711 = asuint(min(asint(v3693), asint(asuint(int(mad(255.0f, v3686.y, -1.0f))))));
                uint v3712 = asuint(max(0, asint(v3711)));
                uint v3716 = data2.Load((min((v3712 << 2u), v3697)) + v3696);
                uint v3718 = asuint(max(0, asint(v3694)));
                uint v3724 = data2.Load((min((v3718 << 2u), v3697)) + v3696);
                uint v3731 = data2.Load((min(((v3692 + (v3712 >> 1u)) << 2u), v3697)) + v3696);
                uint v3738 = data2.Load((min(((v3692 + (v3701 >> 1u)) << 2u), v3697)) + v3696);
                uint v3743 = data2.Load((min(((v3692 + (v3718 >> 1u)) << 2u), v3697)) + v3696);
#ifdef GBUFFER_EXTENDED
                float v3747 = (((0 > asint(v3700)) && v10023) ? 0.0f : 1.0f) * v10022.x;
                float v3750 = (((0 > asint(v3711)) && v10023) ? 0.0f : 1.0f) * v10022.y;
                float v3753 = (((0 > asint(v3694)) && v10023) ? 0.0f : 1.0f) * v10022.z;
#else
                float v3747 = ((0 > asint(v3700)) ? 0.0f : 1.0f) * v3670.x;
                float v3750 = ((0 > asint(v3711)) ? 0.0f : 1.0f) * v3670.y;
                float v3753 = ((0 > asint(v3694)) ? 0.0f : 1.0f) * v3670.z;
#endif
                uint v3755 = 16u & (v3712 << 4u);
                float v3761 = mad(mad(-0.003921569f, v3750, -0.0f), (float((v3731 >> (8u | v3755)) & 255u)), 1.0f);
                uint v3763 = 16u & (v3701 << 4u);
                float v3769 = mad(mad(-0.003921569f, v3747, -0.0f), (float((v3738 >> (8u | v3763)) & 255u)), 1.0f);
                uint v3771 = 16u & (v3718 << 4u);
                float v3777 = mad(mad(-0.003921569f, v3753, -0.0f), (float((v3743 >> (8u | v3771)) & 255u)), 1.0f);
                float v3783 = mad((0.003921569f * float((v3738 >> v3763) & 255u)), v3747, ((0.003921569f * float((v3731 >> v3755) & 255u)) * v3750));
                float v3785 = 0.003921569f * (v3761 * v3750);
                float v3793 = 0.003921569f * (v3769 * v3747);
                float v3796 = mad(v3793, (float(v3707 & 255u)), (v3785 * (float(v3716 & 255u))));
                float v3799 = mad(v3793, (float((v3707 >> 8u) & 255u)), (v3785 * (float((v3716 >> 8u) & 255u))));
                float v3802 = mad((0.003921569f * float((v3743 >> v3771) & 255u)), v3753, v3783);
                float v3804 = 0.003921569f * (v3777 * v3753);
                v3814 = (saturate(mad(v3804, (float((v3724 >> 8u) & 255u)), v3799)));
                v3815 = v3802;
                v3816 = (saturate(mad(v3804, (float(v3724 & 255u)), v3796)));
            } else {
                v3814 = 0.0f;
                v3815 = 0.0f;
                v3816 = 0.0f;
            }
            Texture2DArray<float4> v3821 = ResourceDescriptorHeap[textureSlot(v3654.w)];
#ifdef GBUFFER_EXTENDED
            float4 v3822 = v3821.Sample(samp1, float3(input.t18.z, input.t18.w, 0.0f));
            float4 v3826 = v3821.Sample(samp1, float3(input.t18.z, input.t18.w, 1.0f));
#else
            float4 v3822 = v3821.Sample(samp1, float3(input.t15.z, input.t15.w, v3664));
            float4 v3826 = v3821.Sample(samp1, float3(input.t15.z, input.t15.w, f16tof32(15360u)));
#endif
            float v3831 = saturate(1.0f - v3815);
            float v3836 = mad((-0.5f + v3822.y), v3816, (mad(v3831, (-0.5f + v3650.y), 0.5f)));
            float v3838 = mad((-0.5f + v3822.x), v3816, (mad(v3831, (-0.5f + v3650.x), 0.5f)));
            v3846 = (mad((-0.5f + v3826.x), v3814, v3838));
            v3847 = (mad((-0.5f + v3826.y), v3814, v3836));
        }
    }
    float4 v3851 = cb129[3u + zero];
    bool v3855 = (v3851.w < 1.0f) || (v3851.w > 1.0f);
    float v3856 = mad(v3846, 2.0f, -1.0f);
    float v3858 = mad(v3847, 2.0f, -1.0f);
    float v3861 = mad(-v3856, v3856, mad(-v3858, v3858, 1.0f));
    float v3863 = v3855 ? (v3851.w * v3856) : v3856;
    uint v3865 = (v10.x >> 5u) << 2u;
    uint v3867 = descriptors.Load(v3865 + 80u);
    uint v3873 = buf(v3867).base;
    uint v3874 = 0x7fffffc0u - v3873;
#ifdef GBUFFER_EXTENDED
    uint v10024 = v52.w + v1436;
    ByteAddressBuffer v3882 = ResourceDescriptorHeap[buf(v3867).slot];
    uint v3883 = v3882.Load((min((1940u + v10024), v3874)) + v3873);
    float v3887 = rsqrt(max(mad(input.t5.z, input.t5.z, v1513), 1.1754944e-38f));
    float v3891 = sqrt(max(0.0001f, v3861));
    float v3894 = rsqrt(max(mad(input.t1.z, input.t1.z, v1515), 1.1754944e-38f));
    float v3895 = v3894 * input.t1.z;
    float v3898 = v3855 ? (v3851.w * v3858) : v3858;
    float v3901 = v3894 * input.t1.y;
    float v10025 = rsqrt(max(mad(input.t6.z, input.t6.z, v10005), 1.1754944e-38f));
    float v3909 = mad((v10025 * input.t6.y), v3898, (mad(v3891, v3901, ((v3887 * input.t5.y) * v3863))));
    float v3912 = v3894 * input.t1.x;
    float v3915 = mad((v10025 * input.t6.x), v3898, (mad(v3891, v3912, ((v3887 * input.t5.x) * v3863))));
    float v3917 = mad((v10025 * input.t6.z), v3898, (mad(v3891, v3895, ((v3887 * input.t5.z) * v3863))));
    float v3921 = max((mad(v3917, v3917, (mad(v3915, v3915, (v3909 * v3909))))), 1.1754944e-38f);
    float v3922 = rsqrt(v3921);
    float v3923 = v3917 * v3922;
    float v3924 = v3909 * v3922;
    float v3926 = v3915 * v3922;
    float v4067 = mad(v3923, input.t13.z, (mad(v3926, input.t13.x, (v3924 * input.t13.y))));
    Texture2D<float4> v3932 = ResourceDescriptorHeap[NonUniformResourceIndex(textureSlot(v3883))];
    float4 v3933 = v3932.Sample(v3649, float2(v1441, v1440));
    uint v3937 = descriptors.Load(v3865 + 328u);
    ByteAddressBuffer v3944 = ResourceDescriptorHeap[buf(v3937).slot];
    uint4 v3945 = dimensions(v3944);
    uint v3950 = buf(v3937).base;
    uint v3952 = descriptors.Load(v3865 + 572u);
    Texture2D<float4> v3957 = ResourceDescriptorHeap[(min((v3952 & 0xfffffffu), 0xf423fu))];
    uint4 v3958 = dimensions(v3957);
    float v3964 = v3882.Load<float>((min((272u + v10024), v3874)) + v3873);
    float2 v3969 = v3882.Load<float2>((min((528u + v10024), v3874)) + v3873);
    float2 v3975 = v3882.Load<float2>((min((656u + v10024), v3874)) + v3873);
    float4 v3978 = v3957.Sample(v1489, float2(input.t18.x, input.t18.y));
    uint4 v9101 = read4(v3882, v3873, v52.w + 3820u);
    float v3987 = asfloat(v9101.x);
    float v3992 = asfloat(v9101.y);
    float v3997 = asfloat(v9101.z);
    float v4002 = asfloat(v9101.w);
    uint v4008 = stream130.Load(72u + ((rawShifts >> 2u) & 12u));
    float4 v4012 = data10.Sample(v3649, float2(input.t18.x, input.t18.y));
#else
    ByteAddressBuffer v3882 = ResourceDescriptorHeap[buf(v3867).slot];
    uint v3883 = v3882.Load((min((1940u + v1478), v3874)) + v3873);
    float v3887 = rsqrt(max(mad(input.t5.z, input.t5.z, v1513), 1.1754944e-38f));
    float v3891 = sqrt(max(0.0001f, v3861));
    float v3894 = rsqrt(max(mad(input.t1.z, input.t1.z, v1515), 1.1754944e-38f));
    float v3895 = v3894 * input.t1.z;
    float v3898 = v3855 ? (v3851.w * v3858) : v3858;
    float v3901 = v3894 * input.t1.y;
    float v3906 = max((mad(v119, v119, (mad(v121, v121, (v120 * v120))))), 1.1754944e-38f);
    float v3907 = rsqrt(v3906);
    float v3909 = mad((v3907 * v120), v3898, (mad(v3891, v3901, ((v3887 * input.t5.y) * v3863))));
    float v3912 = v3894 * input.t1.x;
    float v3915 = mad((v3907 * v121), v3898, (mad(v3891, v3912, ((v3887 * input.t5.x) * v3863))));
    float v3917 = mad((v3907 * v119), v3898, (mad(v3891, v3895, ((v3887 * input.t5.z) * v3863))));
    float v3921 = max((mad(v3917, v3917, (mad(v3915, v3915, (v3909 * v3909))))), 1.1754944e-38f);
    float v3922 = rsqrt(v3921);
    float v3923 = v3917 * v3922;
    float v3924 = v3909 * v3922;
    float v3926 = v3915 * v3922;
    float v3928 = mad(v3923, v108, (mad(v3926, v101, (v3924 * v106))));
    Texture2D<float4> v3932 = ResourceDescriptorHeap[NonUniformResourceIndex(textureSlot(v3883))];
    float4 v3933 = v3932.Sample(v3649, float2(v1441, v1440));
    uint v3937 = descriptors.Load(v3865 + 328u);
    ByteAddressBuffer v3944 = ResourceDescriptorHeap[buf(v3937).slot];
    uint4 v3945 = dimensions(v3944);
    uint v3950 = buf(v3937).base;
    uint v3952 = descriptors.Load(v3865 + 572u);
    Texture2D<float4> v3957 = ResourceDescriptorHeap[(min((v3952 & 0xfffffffu), 0xf423fu))];
    uint4 v3958 = dimensions(v3957);
    float v3964 = v3882.Load<float>((min((272u + v1478), v3874)) + v3873);
    float2 v3969 = v3882.Load<float2>((min((528u + v1478), v3874)) + v3873);
    float2 v3975 = v3882.Load<float2>((min((656u + v1478), v3874)) + v3873);
    float4 v3978 = v3957.Sample(v1489, float2(input.t15.x, input.t15.y));
    uint4 v9101 = read4(v3882, v3873, v52.w + 3820u);
    float v3987 = asfloat(v9101.x);
    float v3992 = asfloat(v9101.y);
    float v3997 = asfloat(v9101.z);
    float v4002 = asfloat(v9101.w);
    uint v4008 = stream130.Load(72u + ((rawShifts >> 2u) & 12u));
    float4 v4012 = data10.Sample(v3649, float2(input.t15.x, input.t15.y));
#endif
    uint v4021 = min((((v78 & 65535u) << 8u) + (v4008 << 2u)), (0x7fffffc0u - v3950));
    uint v4023 = v3944.Load(v4021 + v3950);
    uint v4028 = asuint(v3969.y);
    bool v4030 = 0.0f > (mad(v3975.y, v3969.x, (-(v3975.x * v3969.y))));
    uint v4032 = asuint(v3969.x);
    float v4036 = asfloat(v4030 ? (v4028 ^ 0x80000000u) : v4028);
    float v4039 = rsqrt(mad(v4036, v4036, (v3975.y * v3975.y)));
    precise float v4040 = v4039 * v3975.y;
    float v4042 = mad(v3933.x, 2.0f, -1.0f);
    bool v4043 = v4042 == 0.0f;
    precise float v4044 = v4039 * v4042;
    float v4047 = asfloat(v4030 ? (v4032 ^ 0x80000000u) : v4032);
    float v4050 = rsqrt(mad(v4047, v4047, (v3975.x * v3975.x)));
    precise float v4051 = v4050 * v4042;
    precise float v4053 = v4050 * v3975.x;
    float v4056 = mad(v3933.y, 2.0f, -1.0f);
    float v4057 = mad(((v3975.y == 0.0f) ? 0.0f : v4040), v4056, ((v4043 ? 0.0f : v4044) * v4036));
    float v4059 = mad(((v3975.x == 0.0f) ? 0.0f : v4053), v4056, ((v4043 ? 0.0f : v4051) * v4047));
#ifdef GBUFFER_EXTENDED
    float v4071 = mad(v3923, input.t19.z, (mad(v3926, input.t19.x, (v3924 * input.t19.y))));
    float v3928 = mad(v3923, v3895, (mad(v3926, v3912, (v3924 * v3901))));
    float v4072 = 1.0f + v3928;
    float v4073 = (mad(v4067, (-(v3964 * v4059)), (-(v4071 * (v3964 * v4057))))) + v4072;
    float v4074 = v4073 * v4067;
    precise float v4076 = 1.0f / v4072;
    precise float v4077 = v4074 * v4076;
    float v4079 = v4073 * v4071;
    precise float v4081 = v4079 * v4076;
    float v4083 = mad(v3964, v4059, ((v4074 == 0.0f) ? 0.0f : v4077));
    float v4084 = mad(v3964, v4057, ((v4079 == 0.0f) ? 0.0f : v4081));
    float v4088 = v3997 * v3978.w;
    float v4095 = mad(mad(v4012.z, 2.0f, -v4073), v4088, (-1.0f + v4073));
    float v4094 = mad((mad(2.0f, v4012.x, (-1.0f - v4083))), v4088, v4083);
    float v4089 = mad((mad(2.0f, v4012.y, (-1.0f - v4084))), v4088, v4084);
#else
    float v4067 = mad(v3923, v93, (mad(v3926, v117, (v3924 * v123))));
    float v4071 = mad(v3923, v3895, (mad(v3926, v3912, (v3924 * v3901))));
    float v4072 = 1.0f + v4071;
    float v4073 = (mad(v4067, (-(v3964 * v4059)), (-(v3928 * (v3964 * v4057))))) + v4072;
    float v4074 = v4073 * v4067;
    precise float v4076 = 1.0f / v4072;
    precise float v4077 = v4074 * v4076;
    float v4079 = v4073 * v3928;
    precise float v4081 = v4079 * v4076;
    float v4083 = mad(v3964, v4059, ((v4074 == 0.0f) ? 0.0f : v4077));
    float v4084 = mad(v3964, v4057, ((v4079 == 0.0f) ? 0.0f : v4081));
    float v4088 = v3997 * v3978.w;
    float v4089 = mad(mad(v4012.z, 2.0f, -v4073), v4088, (-1.0f + v4073));
    float v4094 = mad((mad(2.0f, v4012.x, (-1.0f - v4083))), v4088, v4083);
    float v4095 = mad((mad(2.0f, v4012.y, (-1.0f - v4084))), v4088, v4084);
#endif
    uint v4136, v4137, v4138, v4139, v4140;
    if (asint(v4023) < 0) {
        v4136 = 0u;
        v4137 = ((v3958.x - 1u) << 30u);
        v4138 = (0x90000facu | ((v3958.w - 1u) << 16u));
        v4139 = 0u;
        v4140 = 0u;
    } else {
        uint v4099 = (rawShifts >> 26u) & 12u;
        uint v4100 = 0x7fffffc0u - v4099;
        uint v4101 = v4023 * 100u;
        uint3 v9102 = read3(data1, v4099, v4101);
        uint v4119 = data1.Load((min((v4101 + 32u), v4100)) + v4099);
        uint v4124 = data1.Load((min((v4101 + 80u), v4100)) + v4099);
        v4136 = v9102.x;
        v4137 = v9102.y;
        v4138 = v4119;
        v4139 = v4124;
        v4140 = (((v9102.z | v9102.x) != 0u) ? 0xffffffffu : 0u);
    }
#ifdef GBUFFER_EXTENDED
    float v4238, v4239, v4240;
    if ((v4137 == 0u) || (0xffffffffu != v4140)) {
#else
    uint v4235, v4236, v4237;
    float v4238, v4239, v4240;
    if ((v4137 == 0u) || (0xffffffffu != v4140)) {
        v4235 = v4136;
        v4236 = v4137;
        v4237 = v4138;
#endif
        v4238 = v4095;
        v4239 = v4089;
        v4240 = v4094;
    } else {
        float v4161;
        if ((v4139 & 0x100000u) == 0u) {
            Texture2D<float4> v4157 = ResourceDescriptorHeap[textureSlot(v4136)];
            float4 v4158 = v4157.Sample(samp2, float2(input.t2.x, input.t2.y));
            v4161 = v4158.w;
        } else {
            v4161 = (0.003921569f * (float(v4136 >> 24u)));
        }
        float v4165 = (0.003921569f * v4161) * (float(v4138 >> 24u));
#ifdef GBUFFER_EXTENDED
        float v4230, v4231, v4232;
        if (0.0f < v4165) {
            float v4190, v4191;
            if ((v4139 & 0x200000u) == 0u) {
                Texture2D<float4> v4182 = ResourceDescriptorHeap[textureSlot(v4137)];
                float4 v4183 = v4182.Sample(samp2, float2(input.t2.x, input.t2.y));
                v4190 = v4183.x;
                v4191 = v4183.y;
            } else {
#else
        uint v4227, v4228, v4229;
        float v4230, v4231, v4232;
        if (0.0f < v4165) {
            uint v4187, v4188, v4189;
            float v4190, v4191;
            if ((v4139 & 0x200000u) == 0u) {
                Texture2D<float4> v4182 = ResourceDescriptorHeap[textureSlot(v4137)];
                float4 v4183 = v4182.Sample(samp2, float2(input.t2.x, input.t2.y));
                v4187 = 146u;
                v4188 = 0xc00000u;
                v4189 = 0u;
                v4190 = v4183.x;
                v4191 = v4183.y;
            } else {
                v4187 = v4136;
                v4188 = v4137;
                v4189 = v4138;
#endif
                v4190 = (0.003921569f * (float(v4137 & 255u)));
                v4191 = (0.003921569f * (float((v4137 >> 8u) & 255u)));
            }
            float v4192 = mad(v4191, 2.0f, -1.0f);
            float v4193 = mad(v4190, 2.0f, -1.0f);
            float v4201 = sqrt(max(0.0001f, (mad(-v4193, v4193, mad(-v4192, v4192, 1.0f)))));
            float v4211, v4212, v4213;
            if ((v4139 & 512u) == 0u) {
                v4211 = v4095;
                v4212 = v4089;
                v4213 = v4094;
            } else {
#ifdef GBUFFER_EXTENDED
                v4211 = (mad((v4201 - v4095), v4165, v4095));
                v4212 = (mad((v4192 - v4089), v4165, v4089));
                v4213 = (mad((v4193 - v4094), v4165, v4094));
            }
            if ((v4139 & 32768u) == 0u) {
                v4230 = v4211;
                v4231 = mad(v4192, v4165, v4212);
                v4232 = mad(v4193, v4165, v4213);
            } else {
                v4230 = (mad((v4201 - v3928), v4165, v3928));
                v4231 = (mad((v4192 - v4071), v4165, v4071));
                v4232 = (mad((v4193 - v4067), v4165, v4067));
            }
        } else {
            v4230 = v4095;
            v4231 = v4089;
            v4232 = v4094;
        }
#else
                v4211 = (mad((v4192 - v4095), v4165, v4095));
                v4212 = (mad((v4201 - v4089), v4165, v4089));
                v4213 = (mad((v4193 - v4094), v4165, v4094));
            }
            if ((v4139 & 32768u) == 0u) {
                v4227 = v4187;
                v4228 = v4188;
                v4229 = v4189;
                v4230 = mad(v4192, v4165, v4211);
                v4231 = v4212;
                v4232 = mad(v4193, v4165, v4213);
            } else {
                v4227 = v4187;
                v4228 = v4188;
                v4229 = v4189;
                v4230 = (mad((v4192 - v3928), v4165, v3928));
                v4231 = (mad((v4201 - v4071), v4165, v4071));
                v4232 = (mad((v4193 - v4067), v4165, v4067));
            }
        } else {
            v4227 = v4136;
            v4228 = v4137;
            v4229 = v4138;
            v4230 = v4095;
            v4231 = v4089;
            v4232 = v4094;
        }
        v4235 = v4227;
        v4236 = v4228;
        v4237 = v4229;
#endif
        v4238 = v4230;
        v4239 = v4231;
        v4240 = v4232;
    }
    bool v4241 = asint(v4023) > -1;
    uint v4277, v4278, v4279, v4280, v4281;
    if (v4241) {
        uint v4245 = (rawShifts >> 26u) & 12u;
        uint v4246 = 0x7fffffc0u - v4245;
        uint v4248 = (v4023 + 1u) * 100u;
        uint3 v9103 = read3(data1, v4245, v4248);
        uint v4266 = data1.Load((min((v4248 + 32u), v4246)) + v4245);
        uint v4271 = data1.Load((min((v4248 + 80u), v4246)) + v4245);
        v4277 = v9103.x;
        v4278 = v9103.y;
        v4279 = v4266;
        v4280 = v4271;
        v4281 = (((v9103.z | v9103.x) != 0u) ? 0xffffffffu : 0u);
    } else {
#ifdef GBUFFER_EXTENDED
        v4277 = v4136;
        v4278 = v4137;
        v4279 = v4138;
#else
        v4277 = v4235;
        v4278 = v4236;
        v4279 = v4237;
#endif
        v4280 = v4139;
        v4281 = 0u;
    }
    float v4368, v4369, v4370;
    if ((v4278 == 0u) || (0xffffffffu != v4281)) {
        v4368 = v4238;
        v4369 = v4239;
        v4370 = v4240;
    } else {
        float v4300;
        if ((v4280 & 0x100000u) == 0u) {
            Texture2D<float4> v4296 = ResourceDescriptorHeap[textureSlot(v4277)];
            float4 v4297 = v4296.Sample(samp2, float2(input.t2.z, input.t2.w));
            v4300 = v4297.w;
        } else {
            v4300 = (0.003921569f * (float(v4277 >> 24u)));
        }
        float v4304 = (0.003921569f * v4300) * (float(v4279 >> 24u));
        float v4363, v4364, v4365;
        if (0.0f < v4304) {
            float v4326, v4327;
            if ((v4280 & 0x200000u) == 0u) {
                Texture2D<float4> v4321 = ResourceDescriptorHeap[textureSlot(v4278)];
                float4 v4322 = v4321.Sample(samp2, float2(input.t2.z, input.t2.w));
                v4326 = v4322.x;
                v4327 = v4322.y;
            } else {
                v4326 = (0.003921569f * (float(v4278 & 255u)));
                v4327 = (0.003921569f * (float((v4278 >> 8u) & 255u)));
            }
            float v4328 = mad(v4327, 2.0f, -1.0f);
            float v4329 = mad(v4326, 2.0f, -1.0f);
            float v4337 = sqrt(max(0.0001f, (mad(-v4329, v4329, mad(-v4328, v4328, 1.0f)))));
            float v4347, v4348, v4349;
            if ((v4280 & 512u) == 0u) {
                v4347 = v4238;
                v4348 = v4239;
                v4349 = v4240;
            } else {
#ifdef GBUFFER_EXTENDED
                v4347 = (mad((v4337 - v4238), v4304, v4238));
                v4348 = (mad((v4328 - v4239), v4304, v4239));
                v4349 = (mad((v4329 - v4240), v4304, v4240));
            }
            if ((v4280 & 32768u) == 0u) {
                v4363 = v4347;
                v4364 = mad(v4328, v4304, v4348);
                v4365 = mad(v4329, v4304, v4349);
            } else {
                v4363 = (mad((v4337 - v3928), v4304, v3928));
                v4364 = (mad((v4328 - v4071), v4304, v4071));
#else
                v4347 = (mad((v4328 - v4238), v4304, v4238));
                v4348 = (mad((v4337 - v4239), v4304, v4239));
                v4349 = (mad((v4329 - v4240), v4304, v4240));
            }
            if ((v4280 & 32768u) == 0u) {
                v4363 = mad(v4328, v4304, v4347);
                v4364 = v4348;
                v4365 = mad(v4329, v4304, v4349);
            } else {
                v4363 = (mad((v4328 - v3928), v4304, v3928));
                v4364 = (mad((v4337 - v4071), v4304, v4071));
#endif
                v4365 = (mad((v4329 - v4067), v4304, v4067));
            }
        } else {
            v4363 = v4238;
            v4364 = v4239;
            v4365 = v4240;
        }
        v4368 = v4363;
        v4369 = v4364;
        v4370 = v4365;
    }
#ifdef GBUFFER_EXTENDED
    float v4376 = mad(v4368, v3901, (mad(v4369, input.t19.y, (v4370 * input.t13.y))));
    float v4414 = mad(v4368, v3912, (mad(v4369, input.t19.x, (v4370 * input.t13.x))));
    uint v4378 = (v10.x >> 5u) << 2u;
    uint v4379 = v4378 + 80u;
    uint v4380 = descriptors.Load(v4379);
    uint v4386 = buf(v4380).base;
    uint v4387 = 0x7fffffc0u - v4386;
    uint v10026 = v52.w + v1436;
    ByteAddressBuffer v4395 = ResourceDescriptorHeap[buf(v4380).slot];
    float v4396 = v4395.Load<float>((min((276u + v10026), v4387)) + v4386);
    Texture2D<float4> v4401 = ResourceDescriptorHeap[textureSlot(v9100.z)];
    float4 v4402 = v4401.Sample(v1489, float2(input.t0.x, input.t0.y));
    float v4410 = v4395.Load<float>((min((v52.w + 3836u), v4387)) + v4386);
    float v4375 = mad(v4368, v3895, (mad(v4369, input.t19.z, (v4370 * input.t13.z))));
#else
    float v4375 = mad(v4369, v3895, (mad(v4368, v108, (v4370 * v93))));
    float v4376 = mad(v4369, v3901, (mad(v4368, v106, (v4370 * v123))));
    uint v4378 = (v10.x >> 5u) << 2u;
    uint v4379 = v4378 + 80u;
    uint v4380 = descriptors.Load(v4379);
    uint v4386 = buf(v4380).base;
    uint v4387 = 0x7fffffc0u - v4386;
    ByteAddressBuffer v4395 = ResourceDescriptorHeap[buf(v4380).slot];
    float v4396 = v4395.Load<float>((min((276u + v1478), v4387)) + v4386);
    Texture2D<float4> v4401 = ResourceDescriptorHeap[textureSlot(v9100.z)];
    float4 v4402 = v4401.Sample(v1489, float2(input.t0.x, input.t0.y));
    float v4410 = v4395.Load<float>((min((v52.w + 3836u), v4387)) + v4386);
    float v4414 = mad(v4369, v3912, (mad(v4368, v101, (v4370 * v117))));
#endif
    float v4415 = -0.49411765f + v4402.w;
    float v4416 = v4410 * v4415;
    float v4419 = mad(v4410, v4415, 0.49411765f);
    float v4512, v4513, v4514;
    if (abs(v4396) > 0.0f) {
        bool v4423 = 0.5f > v1490.y;
        float v4424 = v4423 ? v1490.y : (1.0f - v1490.y);
        uint v4425 = descriptors.Load(v4379);
        uint v4431 = buf(v4425).base;
        uint v4432 = 0x7fffffc0u - v4431;
        ByteAddressBuffer v4440 = ResourceDescriptorHeap[buf(v4425).slot];
#ifdef GBUFFER_EXTENDED
        float v4441 = v4440.Load<float>((min((148u + v10026), v4432)) + v4431);
#else
        float v4441 = v4440.Load<float>((min((148u + v1478), v4432)) + v4431);
#endif
        float v4446 = v4440.Load<float>((min((v52.w + 3608u), v4432)) + v4431);
        precise float v4451 = (log2(v4424 + v4424)) * v4441;
        float v4453 = exp2((v4441 == 0.0f) ? 0.0f : v4451);
        precise float v4455 = 0.5f * v4453;
        float v4456 = v4423 ? v4455 : mad(v4453, -0.5f, 1.0f);
        precise float v4461 = 2.4f * (log2(0.94786733f * (0.055f + v4456)));
        float v4464 = (0.04045f < v4456) ? exp2(v4461) : (0.07739938f * v4456);
        precise float v4466 = v4464 * v3643;
        float v4467 = (v3643 == 0.0f) ? 0.0f : v4466;
        precise float v4469 = v4464 * v3641;
        float v4470 = (v3641 == 0.0f) ? 0.0f : v4469;
        precise float v4472 = 1.0f / v4446;
        precise float v4473 = v4467 * v4472;
        precise float v4476 = v4464 * v3642;
        float v4477 = (v3642 == 0.0f) ? 0.0f : v4476;
        precise float v4479 = v4470 * v4472;
        precise float v4482 = 1.0f - v4464;
        precise float v4485 = v4477 * v4472;
        precise float v4489 = 1.0f / (1.0f - v4446);
        float v4490 = mad((-(v4482 * (1.0f - v3642))), v4489, 1.0f);
        float v4496 = (v4446 > v3643) ? ((v4467 == 0.0f) ? 0.0f : v4473) : (mad((-(v4482 * (1.0f - v3643))), v4489, 1.0f));
        float v4504 = (v4446 > v3641) ? ((v4470 == 0.0f) ? 0.0f : v4479) : (mad((-(v4482 * (1.0f - v3641))), v4489, 1.0f));
        v4512 = (mad((v4504 - v3641), v4396, v3641));
        v4513 = (mad((((v4446 > v3642) ? ((v4477 == 0.0f) ? 0.0f : v4485) : v4490) - v3642), v4396, v3642));
        v4514 = (mad((v4496 - v3643), v4396, v3643));
    } else {
        v4512 = v3641;
        v4513 = v3642;
        v4514 = v3643;
    }
    uint v4515 = descriptors.Load(v4379);
    uint v4521 = buf(v4515).base;
    ByteAddressBuffer v4530 = ResourceDescriptorHeap[buf(v4515).slot];
#ifdef GBUFFER_EXTENDED
    float v4531 = v4530.Load<float>((min((280u + v10026), (0x7fffffc0u - v4521))) + v4521);
#else
    float v4531 = v4530.Load<float>((min((280u + v1478), (0x7fffffc0u - v4521))) + v4521);
#endif
    float v4571, v4572, v4573;
    if (abs(v4531) > 0.0f) {
        uint v4537 = descriptors.Load(v4379);
        uint v4543 = buf(v4537).base;
        ByteAddressBuffer v4552 = ResourceDescriptorHeap[buf(v4537).slot];
        float v4553 = v4552.Load<float>((min((v52.w + 3612u), (0x7fffffc0u - v4543))) + v4543);
        float v4560 = (saturate(mad(v4553, -2.0f, mad(2.0f, v1490.z, v4514)))) - v4514;
        float v4565 = (saturate(mad(v4553, -2.0f, mad(2.0f, v1490.z, v4512)))) - v4512;
        v4571 = mad(v4565, v4531, v4512);
        v4572 = (mad((saturate(mad(v4553, -2.0f, mad(2.0f, v1490.z, v4513))) - v4513), v4531, v4513));
        v4573 = mad(v4560, v4531, v4514);
    } else {
        v4571 = v4512;
        v4572 = v4513;
        v4573 = v4514;
    }
#ifdef GBUFFER_EXTENDED
    float v4840, v4841, v4842, v4843;
    if (v3997 <= 0.0f) {
        v4840 = v4571;
        v4841 = v4572;
        v4842 = v4573;
        v4843 = v3997;
    } else {
        float v4834, v4835, v4836;
        if (0.0f < v4088) {
            uint v4579 = descriptors.Load(v4379);
            uint v4585 = buf(v4579).base;
            uint v4586 = 0x7fffffc0u - v4585;
            ByteAddressBuffer v4591 = ResourceDescriptorHeap[buf(v4579).slot];
            uint v4595 = v4591.Load((min((v52.w + 3780u), v4586)) + v4585);
            if (v4595 < 0x1000000u) {
#else
    uint v4839;
    float v4840, v4841, v4842, v4843;
    if (v3997 <= 0.0f) {
        v4839 = 0u;
        v4840 = v4571;
        v4841 = v4572;
        v4842 = v4573;
        v4843 = v3997;
    } else {
        uint v4833;
        float v4834, v4835, v4836;
        if (0.0f < v4088) {
            uint v4579 = descriptors.Load(v4379);
            uint v4585 = buf(v4579).base;
            uint v4586 = 0x7fffffc0u - v4585;
            ByteAddressBuffer v4591 = ResourceDescriptorHeap[buf(v4579).slot];
            uint v4595 = v4591.Load((min((v52.w + 3780u), v4586)) + v4585);
            if (v4595 < 0x1000000u) {
                v4833 = 0u;
#endif
                v4834 = v4571;
                v4835 = v4572;
                v4836 = v4573;
            } else {
                bool v4599 = 0.5f > v3978.y;
                float v4601 = float(v4595 & 255u);
                float v4603 = float((v4595 >> 8u) & 255u);
                float v4605 = float((v4595 >> 16u) & 255u);
                float v4646, v4647, v4648;
                if (v4599) {
                    uint v4630 = v4591.Load((min((v52.w + 3776u), v4586)) + v4585);
                    float v4633 = float(v4630 & 255u);
                    float v4635 = v3978.y + v3978.y;
                    float v4638 = float((v4630 >> 8u) & 255u);
                    float v4642 = float((v4630 >> 16u) & 255u);
                    v4646 = (mad((v4605 - v4642), v4635, v4642));
                    v4647 = (mad((v4603 - v4638), v4635, v4638));
                    v4648 = (mad((v4601 - v4633), v4635, v4633));
                } else {
                    uint v4610 = v4591.Load((min((v52.w + 3784u), v4586)) + v4585);
                    float v4616 = (v3978.y + -0.5f) * 2.0f;
                    v4646 = (mad(((float((v4610 >> 16u) & 255u)) - v4605), v4616, v4605));
                    v4647 = (mad(((float((v4610 >> 8u) & 255u)) - v4603), v4616, v4603));
                    v4648 = (mad(((float(v4610 & 255u)) - v4601), v4616, v4601));
                }
                float v4650 = float(v4595 >> 24u);
                float v4652 = mad(-0.003921569f, v4650, 1.0f) * v3978.y;
                float v4654 = 0.003921569f * v4650;
                float v4655 = mad((0.003921569f * v4646), v4654, v4652);
                uint v4656 = descriptors.Load(v4379);
                uint v4662 = buf(v4656).base;
                uint v4663 = 0x7fffffc0u - v4662;
                ByteAddressBuffer v4668 = ResourceDescriptorHeap[buf(v4656).slot];
                uint v4672 = v4668.Load((min((v52.w + 3796u), v4663)) + v4662);
                float v4675 = float((v4672 >> 16u) & 255u);
                float v4677 = float((v4672 >> 8u) & 255u);
                float v4679 = float(v4672 & 255u);
                float v4681 = mad((0.003921569f * v4647), v4654, v4652);
                float v4683 = mad((0.003921569f * v4648), v4654, v4652);
                float v4724, v4725, v4726;
                if (v4599) {
                    uint v4708 = v4668.Load((min((v52.w + 3792u), v4663)) + v4662);
                    float v4711 = float(v4708 & 255u);
                    float v4713 = v3978.y + v3978.y;
                    float v4716 = float((v4708 >> 8u) & 255u);
                    float v4720 = float((v4708 >> 16u) & 255u);
                    v4724 = (mad((v4675 - v4720), v4713, v4720));
                    v4725 = (mad((v4677 - v4716), v4713, v4716));
                    v4726 = (mad((v4679 - v4711), v4713, v4711));
                } else {
                    uint v4688 = v4668.Load((min((v52.w + 3800u), v4663)) + v4662);
                    float v4694 = (v3978.y + -0.5f) * 2.0f;
                    v4724 = (mad(((float((v4688 >> 16u) & 255u)) - v4675), v4694, v4675));
                    v4725 = (mad(((float((v4688 >> 8u) & 255u)) - v4677), v4694, v4677));
                    v4726 = (mad(((float(v4688 & 255u)) - v4679), v4694, v4679));
                }
                float v4729 = 0.003921569f * (float(v4672 >> 24u));
                float v4731 = mad(-v4729, v3978.x, 1.0f);
                float v4732 = v4729 * v3978.x;
                float v4737 = mad(v4731, v4683, (v4732 * (0.003921569f * v4726)));
                float v4740 = mad(v4731, v4681, ((0.003921569f * v4725) * v4732));
                float v4741 = mad(v4731, v4655, ((0.003921569f * v4724) * v4732));
                uint v4742 = descriptors.Load(v4379);
                uint v4748 = buf(v4742).base;
                uint v4749 = 0x7fffffc0u - v4748;
#ifdef GBUFFER_EXTENDED
                ByteAddressBuffer v4755 = ResourceDescriptorHeap[buf(v4742).slot];
                uint v4759 = v4755.Load((min((v52.w + 3812u), v4749)) + v4748);
                float v4762 = float((v4759 >> 16u) & 255u);
                float v4764 = float((v4759 >> 8u) & 255u);
                float v4766 = float(v4759 & 255u);
                float v4806, v4807, v4808;
                if (v4599) {
                    uint v4790 = v4755.Load((min((v52.w + 3808u), v4749)) + v4748);
#else
                uint v4750 = v52.w + 3808u;
                ByteAddressBuffer v4755 = ResourceDescriptorHeap[buf(v4742).slot];
                uint v4759 = v4755.Load((min((v52.w + 3812u), v4749)) + v4748);
                float v4762 = float((v4759 >> 16u) & 255u);
                float v4764 = float((v4759 >> 8u) & 255u);
                float v4766 = float(v4759 & 255u);
                float v4806, v4807, v4808;
                if (v4599) {
                    uint v4790 = v4755.Load(min(v4750, v4749) + v4748);
#endif
                    float v4793 = float(v4790 & 255u);
                    float v4795 = v3978.y + v3978.y;
                    float v4798 = float((v4790 >> 8u) & 255u);
                    float v4802 = float((v4790 >> 16u) & 255u);
                    v4806 = (mad((v4762 - v4802), v4795, v4802));
                    v4807 = (mad((v4764 - v4798), v4795, v4798));
                    v4808 = (mad((v4766 - v4793), v4795, v4793));
                } else {
                    uint v4771 = v4755.Load((min((v52.w + 3816u), v4749)) + v4748);
                    float v4777 = (v3978.y + -0.5f) * 2.0f;
                    v4806 = (mad(((float((v4771 >> 16u) & 255u)) - v4762), v4777, v4762));
                    v4807 = (mad(((float((v4771 >> 8u) & 255u)) - v4764), v4777, v4764));
                    v4808 = (mad(((float(v4771 & 255u)) - v4766), v4777, v4766));
                }
                float v4811 = 0.003921569f * (float(v4759 >> 24u));
                float v4813 = mad(-v4811, v3978.z, 1.0f);
                float v4814 = v4811 * v3978.z;
                float v4817 = 1.0f - v4088;
                float v4827 = mad((mad(v4813, v4737, (v4814 * (0.003921569f * v4808)))), v4088, (v4817 * v4573));
                float v4829 = mad((mad(v4813, v4740, ((0.003921569f * v4807) * v4814))), v4088, (v4817 * v4571));
                float v4830 = mad((mad(v4813, v4741, ((0.003921569f * v4806) * v4814))), v4088, (v4817 * v4572));
#ifdef GBUFFER_EXTENDED
                v4834 = v4829;
                v4835 = v4830;
                v4836 = v4827;
            }
        } else {
            v4834 = v4571;
            v4835 = v4572;
            v4836 = v4573;
        }
#else
                v4833 = v4750;
                v4834 = v4829;
                v4835 = v4830;
                v4836 = v4827;
            }
        } else {
            v4833 = 0u;
            v4834 = v4571;
            v4835 = v4572;
            v4836 = v4573;
        }
        v4839 = v4833;
#endif
        v4840 = v4834;
        v4841 = v4835;
        v4842 = v4836;
        v4843 = v4088;
    }
    uint v4844 = descriptors.Load(v4379);
    uint v4850 = buf(v4844).base;
    uint v4851 = 0x7fffffc0u - v4850;
    ByteAddressBuffer v4859 = ResourceDescriptorHeap[buf(v4844).slot];
    uint v4860 = v4859.Load((min((v52.w + 3644u), v4851)) + v4850);
    float v4865 = v4859.Load<float>((min((v52.w + 3632u), v4851)) + v4850);
    float v4870 = v4865 * v4402.x;
    uint v4940;
    float v4941, v4942, v4943;
    if (v4870 > (0.003921569f * (float((v4860 >> 16u) & 255u)))) {
        float v4875 = float(v4860 & 255u);
        float v4876 = mad(-0.003921569f, v4875, v4402.x);
        uint v4877 = descriptors.Load(v4379);
        uint v4885 = v52.w + 3636u;
        ByteAddressBuffer v4892 = ResourceDescriptorHeap[buf(v4877).slot];
        uint2 v9104 = read2(v4892, (buf(v4877).base), v52.w + 3636u);
        precise float v4905 = 1.0f / (0.003921569f * ((float((v4860 >> 8u) & 255u)) - v4875));
        precise float v4906 = v4876 * v4905;
        float v4908 = saturate((v4876 == 0.0f) ? 0.0f : v4906);
        float v4911 = (v4908 * v4908) * mad(-2.0f, v4908, 3.0f);
        float v4915 = float(v9104.x & 255u);
        float v4921 = float((v9104.x >> 8u) & 255u);
        float v4923 = mad(v4911, ((float((v9104.y >> 8u) & 255u)) - v4921), v4921);
        float v4927 = float((v9104.x >> 16u) & 255u);
        float v4935 = mad(0.003921569f, (mad(v4911, ((float((v9104.y >> 16u) & 255u)) - v4927), v4927)), -v4841);
        v4940 = v4885;
        v4941 = (mad(mad(0.003921569f, v4923, -v4840), v4870, v4840));
        v4942 = mad(v4935, v4870, v4841);
        v4943 = (mad(mad(0.003921569f, (mad(v4911, ((float(v9104.y & 255u)) - v4915), v4915)), -v4842), v4870, v4842));
    } else {
        v4940 = v4860;
        v4941 = v4840;
        v4942 = v4841;
        v4943 = v4842;
    }
#ifdef GBUFFER_EXTENDED
    uint v10028;
    float v4983;
    if (v3992 == 0.0f) {
        v10028 = 0u;
        v4983 = v1593;
    } else {
        float v4949 = (1.0f - v4402.y) * (1.0f - v1593);
        uint v4950 = descriptors.Load(v4379);
        uint v4956 = buf(v4950).base;
        uint v10027 = v52.w + 3604u;
        ByteAddressBuffer v4965 = ResourceDescriptorHeap[buf(v4950).slot];
        float v4966 = v4965.Load<float>((min(v10027, (0x7fffffc0u - v4956))) + v4956);
        precise float v4970 = 1.0f / (1.0f - v4966);
        float v4972 = v4402.y * v1593;
        precise float v4974 = 1.0f / v4966;
        precise float v4975 = v4972 * v4974;
        float v4978 = (v4966 > v1593) ? ((v4972 == 0.0f) ? 0.0f : v4975) : mad(-v4949, v4970, 1.0f);
        v10028 = v10027;
        v4983 = (mad(v3992, (v4978 - v1593), v1593));
    }
    uint v5391, v5392, v5393, v10034;
    float v5394, v5395, v5396;
    if (v1605) {
        uint v4987 = descriptors.Load(v4379);
        uint v4993 = buf(v4987).base;
        uint v4994 = 0x7fffffc0u - v4993;
        ByteAddressBuffer v5002 = ResourceDescriptorHeap[buf(v4987).slot];
        float v10029 = v5002.Load<float>(min(v10006, v4994) + v4993);
        uint4 v5003 = v5002.Load4((min((2192u + v10026), v4994)) + v4993);
        float4 v5053 = sampleLayer((asuint(v10029) << 5u), (v5003.x << 4u), float2(input.t11.x, input.t11.y));
        uint v10030 = descriptors.Load(v4379);
        uint v10031 = buf(v10030).base;
        ByteAddressBuffer v10032 = ResourceDescriptorHeap[buf(v10030).slot];
        uint3 v10033 = v10032.Load3((min((2068u + v10026), (0x7fffffc0u - v10031))) + v10031);
        float4 v5098 = sampleLayer((v10033.x << 5u), (v5003.y << 4u), float2(input.t11.z, input.t11.w));
        float4 v5143 = sampleLayer((v10033.y << 5u), (v5003.z << 4u), float2(input.t17.x, input.t17.y));
        float4 v5189 = sampleLayer((v10033.z << 5u), (v5003.w << 4u), float2(input.t17.z, input.t17.w));
        uint v5204 = descriptors.Load(v4379);
        uint v5210 = buf(v5204).base;
        uint v5211 = 0x7fffffc0u - v5210;
        ByteAddressBuffer v5219 = ResourceDescriptorHeap[buf(v5204).slot];
        uint v5220 = v5219.Load((min((796u + v10026), v5211)) + v5210);
        uint v5225 = v5219.Load((min((1052u + v10026), v5211)) + v5210);
        uint v5230 = v5219.Load((min((1308u + v10026), v5211)) + v5210);
        uint v5235 = v5219.Load((min((1564u + v10026), v5211)) + v5210);
        uint v5240 = v5219.Load((min((2588u + v10026), v5211)) + v5210);
        uint v5249 = v5219.Load((min((3100u + v10026), v5211)) + v5210);
        uint v5254 = v5219.Load((min((3228u + v10026), v5211)) + v5210);
        float v5259 = (0.003921569f * (float((v5240 >> 8u) & 255u))) * (mad(0.003921569f, (float(v5240 & 255u)), -v4983));
        float v5263 = mad(0.003921569f, (float((v5240 >> 16u) & 255u)), -v1568);
        float v5266 = (1u == ((v5220 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v5268 = mad(mad(v5266, -2.0f, 1.0f), v5053.x, v5266);
        float v5271 = (1u == ((v5225 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v5273 = mad(mad(v5271, -2.0f, 1.0f), v5098.x, v5271);
        uint v5277 = v5219.Load((min((2844u + v10026), v5211)) + v5210);
        uint v5282 = v5219.Load((min((2716u + v10026), v5211)) + v5210);
        uint v5287 = v5219.Load((min((3356u + v10026), v5211)) + v5210);
        uint v5292 = v5219.Load((min((3484u + v10026), v5211)) + v5210);
        float v5294 = mad(v5259, v5268, v4983);
        float v5300 = mad((0.003921569f * (float(v5249 & 255u))), mad(v5268, -0.5f, -v4416), v4419);
        uint v5304 = v5219.Load((min((2972u + v10026), v5211)) + v5210);
#else
    float v4983;
    if (v3992 == 0.0f) {
        v4983 = v1593;
    } else {
        float v4949 = (1.0f - v4402.y) * (1.0f - v1593);
        uint v4950 = descriptors.Load(v4379);
        uint v4956 = buf(v4950).base;
        ByteAddressBuffer v4965 = ResourceDescriptorHeap[buf(v4950).slot];
        float v4966 = v4965.Load<float>((min((v52.w + 3604u), (0x7fffffc0u - v4956))) + v4956);
        precise float v4970 = 1.0f / (1.0f - v4966);
        float v4972 = v4402.y * v1593;
        precise float v4974 = 1.0f / v4966;
        precise float v4975 = v4972 * v4974;
        float v4978 = (v4966 > v1593) ? ((v4972 == 0.0f) ? 0.0f : v4975) : mad(-v4949, v4970, 1.0f);
        v4983 = (mad(v3992, (v4978 - v1593), v1593));
    }
    uint v5391, v5392, v5393;
    float v5394, v5395, v5396;
    if (v1605) {
        uint v4987 = descriptors.Load(v4379);
        uint v4993 = buf(v4987).base;
        uint v4994 = 0x7fffffc0u - v4993;
        ByteAddressBuffer v5002 = ResourceDescriptorHeap[buf(v4987).slot];
        uint4 v5003 = v5002.Load4((min((2192u + v1478), v4994)) + v4993);
        uint4 v5011 = v5002.Load4((min((2064u + v1478), v4994)) + v4993);
        float4 v5053 = sampleLayer((v5011.x << 5u), (v5003.x << 4u), float2(input.t8.x, input.t8.y));
        float4 v5098 = sampleLayer((v5011.y << 5u), (v5003.y << 4u), float2(input.t8.z, input.t8.w));
        float4 v5143 = sampleLayer((v5011.z << 5u), (v5003.z << 4u), float2(input.t14.x, input.t14.y));
        float4 v5189 = sampleLayer((v5011.w << 5u), (v5003.w << 4u), float2(input.t14.z, input.t14.w));
        uint v5204 = descriptors.Load(v4379);
        uint v5210 = buf(v5204).base;
        uint v5211 = 0x7fffffc0u - v5210;
        ByteAddressBuffer v5219 = ResourceDescriptorHeap[buf(v5204).slot];
        uint v5220 = v5219.Load((min((796u + v1478), v5211)) + v5210);
        uint v5225 = v5219.Load((min((1052u + v1478), v5211)) + v5210);
        uint v5230 = v5219.Load((min((1308u + v1478), v5211)) + v5210);
        uint v5235 = v5219.Load((min((1564u + v1478), v5211)) + v5210);
        uint v5240 = v5219.Load((min((2588u + v1478), v5211)) + v5210);
        uint v5249 = v5219.Load((min((3100u + v1478), v5211)) + v5210);
        uint v5254 = v5219.Load((min((3228u + v1478), v5211)) + v5210);
        float v5259 = (0.003921569f * (float((v5240 >> 8u) & 255u))) * (mad(0.003921569f, (float(v5240 & 255u)), -v4983));
        float v5263 = mad(0.003921569f, (float((v5240 >> 16u) & 255u)), -v1568);
        float v5266 = (1u == ((v5220 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v5268 = mad(mad(v5266, -2.0f, 1.0f), v5053.x, v5266);
        float v5271 = (1u == ((v5225 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v5273 = mad(mad(v5271, -2.0f, 1.0f), v5098.x, v5271);
        uint v5277 = v5219.Load((min((2844u + v1478), v5211)) + v5210);
        uint v5282 = v5219.Load((min((2716u + v1478), v5211)) + v5210);
        uint v5287 = v5219.Load((min((3356u + v1478), v5211)) + v5210);
        uint v5292 = v5219.Load((min((3484u + v1478), v5211)) + v5210);
        float v5294 = mad(v5259, v5268, v4983);
        float v5300 = mad((0.003921569f * (float(v5249 & 255u))), mad(v5268, -0.5f, -v4416), v4419);
        uint v5304 = v5219.Load((min((2972u + v1478), v5211)) + v5210);
#endif
        float v5308 = (1u == ((v5230 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v5310 = mad(mad(v5308, -2.0f, 1.0f), v5143.x, v5308);
        float v5315 = mad(((0.003921569f * (float(v5240 >> 24u))) * v5268), v5263, v1568);
        float v5321 = mad((0.003921569f * (mad(v5273, -0.5f, 0.49411765f) - v5300)), (float(v5254 & 255u)), v5300);
        float v5326 = 0.003921569f * v5273;
        float v5333 = mad(0.003921569f, (float((v5282 >> 16u) & 255u)), -v5315);
        float v5336 = (1u == ((v5235 >> 2u) & 1u)) ? 1.0f : 0.0f;
        float v5338 = mad(mad(v5336, -2.0f, 1.0f), v5189.x, v5336);
        float v5339 = mad((v5326 * (float((v5282 >> 8u) & 255u))), (mad(0.003921569f, (float(v5282 & 255u)), -v5294)), v5294);
        float v5343 = mad((v5326 * (float(v5282 >> 24u))), v5333, v5315);
        float v5349 = mad((0.003921569f * (mad(v5310, -0.5f, 0.49411765f) - v5321)), (float(v5287 & 255u)), v5321);
        float v5353 = mad(0.003921569f, (float(v5277 & 255u)), -v5339);
        float v5358 = 0.003921569f * v5310;
        float v5365 = mad((v5358 * (float(v5277 >> 24u))), (mad(0.003921569f, (float((v5277 >> 16u) & 255u)), -v5343)), v5343);
        float v5366 = mad((v5358 * (float((v5277 >> 8u) & 255u))), v5353, v5339);
        float v5372 = mad((0.003921569f * (mad(v5338, -0.5f, 0.49411765f) - v5349)), (float(v5292 & 255u)), v5349);
        float v5376 = mad(0.003921569f, (float((v5304 >> 16u) & 255u)), -v5365);
        float v5383 = 0.003921569f * v5338;
        float v5388 = mad((v5383 * (float((v5304 >> 8u) & 255u))), (mad(0.003921569f, (float(v5304 & 255u)), -v5366)), v5366);
        v5391 = 0u;
        v5392 = 0u;
        v5393 = 0u;
#ifdef GBUFFER_EXTENDED
        v10034 = 0u;
        v5394 = (mad((v5383 * (float(v5304 >> 24u))), v5376, v5365));
        v5395 = v5388;
        v5396 = v5372;
    } else {
        v5391 = v10028;
        v5392 = v4940;
        v5393 = v4280;
        v10034 = ((max(v3945.x, v3950) - v3950) >> 8u);
        v5394 = v1568;
        v5395 = v4983;
        v5396 = v4419;
    }
    uint v5397 = descriptors.Load(v4379);
    ByteAddressBuffer v5404 = ResourceDescriptorHeap[buf(v5397).slot];
    uint4 v5405 = dimensions(v5404);
    uint v5410 = buf(v5397).base;
    uint v5411 = 0x7fffffc0u - v5410;
    float v5415 = v5404.Load<float>((min((3648u + v10026), v5411)) + v5410);
    float v5420 = v5404.Load<float>((min((20u + v10026), v5411)) + v5410);
    float v5423 = v4002 * (v5415 * v4402.z);
    uint v5464, v5465, v5466, v5467, v5468, v5477, v10038;
    float v5469, v5470, v5471, v5472;
    if (0.0f < v4843) {
        uint v5430 = descriptors.Load(v4378 + 640u);
        Texture2D<float4> v5435 = ResourceDescriptorHeap[(min((v5430 & 0xfffffffu), 0xf423fu))];
        uint4 v5436 = dimensions(v5435);
        uint v5442 = v5436.x - 1u;
        float4 v5445 = v5435.Sample(v1489, float2(input.t18.x, input.t18.y));
        float v5449 = 1.0f - v4843;
        float v10035 = mad((0.49411765f - v5396), v4843, v5396);
        float v10036 = mad(v5445.y, v4843, (v5395 * v5449));
        float v10037 = mad(mad(v5445.z, v1542, -v1542), v4843, v1542);
        v5464 = (v5442 << 30u);
        v5465 = (((v5442 >> 2u) & 16383u) | ((v5436.y - 1u) << 14u));
        v5466 = (0x90000facu | ((v5436.w - 1u) << 16u));
        v5467 = 0u;
        v5468 = 0u;
        v5477 = 0u;
        v10038 = 0u;
        v5469 = (mad(v5445.x, v4843, (v5394 * v5449)));
        v5470 = v10036;
        v5471 = v10037;
        v5472 = v10035;
    } else {
        v5464 = 0u;
        v5465 = (max(v5405.x, v5410) - v5410);
        v5466 = 0u;
        v5467 = v5391;
        v5468 = v5392;
        v5477 = v5393;
        v10038 = v10034;
        v5469 = v5394;
        v5470 = v5395;
        v5471 = v1542;
        v5472 = v5396;
    }
    uint v5562, v5563, v5564, v5565, v5566, v5567, v5568, v5569;
    uint v5570, v5573, v5574, v5575, v5576, v5571, v5572, v5577;
#else
        v5394 = (mad((v5383 * (float(v5304 >> 24u))), v5376, v5365));
        v5395 = v5388;
        v5396 = v5372;
    } else {
        v5391 = v4940;
        v5392 = v4839;
        v5393 = v4280;
        v5394 = v1568;
        v5395 = v4983;
        v5396 = v4419;
    }
    uint v5397 = descriptors.Load(v4379);
    ByteAddressBuffer v5404 = ResourceDescriptorHeap[buf(v5397).slot];
    uint4 v5405 = dimensions(v5404);
    uint v5410 = buf(v5397).base;
    uint v5411 = 0x7fffffc0u - v5410;
    float v5415 = v5404.Load<float>((min((3648u + v1478), v5411)) + v5410);
    float v5420 = v5404.Load<float>((min((20u + v1478), v5411)) + v5410);
    float v5423 = v4002 * (v5415 * v4402.z);
    uint v5464, v5465, v5466, v5467, v5468;
    float v5469, v5470, v5471, v5472;
    if (0.0f < v4843) {
        uint v5430 = descriptors.Load(v4378 + 640u);
        Texture2D<float4> v5435 = ResourceDescriptorHeap[(min((v5430 & 0xfffffffu), 0xf423fu))];
        uint4 v5436 = dimensions(v5435);
        uint v5442 = v5436.x - 1u;
        float4 v5445 = v5435.Sample(v1489, float2(input.t15.x, input.t15.y));
        float v5449 = 1.0f - v4843;
        v5464 = (v5442 << 30u);
        v5465 = (((v5442 >> 2u) & 16383u) | ((v5436.y - 1u) << 14u));
        v5466 = (0x90000facu | ((v5436.w - 1u) << 16u));
        v5467 = 0u;
        v5468 = 0u;
        v5469 = (mad(v5445.x, v4843, (v5394 * v5449)));
        v5470 = (mad(v5445.y, v4843, (v5395 * v5449)));
        v5471 = (mad(mad(v5445.z, v1542, -v1542), v4843, v1542));
        v5472 = (mad((0.49411765f - v5396), v4843, v5396));
    } else {
        v5464 = 0u;
        v5465 = (max(v5405.x, v5410) - v5410);
        v5466 = 0u;
        v5467 = v5391;
        v5468 = v5392;
        v5469 = v5394;
        v5470 = v5395;
        v5471 = v1542;
        v5472 = v5396;
    }
    uint v5562, v5563, v5564, v5565, v5566, v5567, v5568, v5569;
    uint v5570, v5571, v5572, v5573, v5574, v5575, v5576, v5577;
#endif
    if (v4241) {
        uint v5481 = (rawShifts >> 26u) & 12u;
        uint v5482 = 0x7fffffc0u - v5481;
        uint v5483 = v4023 * 100u;
        uint v5486 = data1.Load(min(v5483, v5482) + v5481);
        uint v5491 = data1.Load((min((v5483 + 8u), v5482)) + v5481);
        uint v5496 = data1.Load((min((v5483 + 32u), v5482)) + v5481);
        uint4 v9105 = read4(data1, v5481, v5483 + 52u);
        uint4 v9106 = read4(data1, v5481, v5483 + 68u);
        uint4 v9107 = read4(data1, v5481, v5483 + 84u);
        uint v5560 = ((v5491 | v5486) != 0u) ? 0xffffffffu : 0u;
        v5562 = v9105.x;
        v5563 = v9105.y;
        v5564 = v9105.z;
        v5565 = v9105.w;
        v5566 = v9106.x;
        v5567 = v9106.y;
        v5568 = v9106.z;
        v5569 = v9106.w;
        v5570 = v5486;
#ifdef GBUFFER_EXTENDED
        v5573 = v9107.x;
        v5574 = v9107.y;
        v5575 = v9107.z;
        v5576 = v9107.w;
        v5571 = v5491;
        v5572 = v5496;
        v5577 = v5560;
    } else {
        v5562 = 0u;
        v5563 = v5464;
        v5564 = v5465;
        v5565 = v5466;
        v5566 = v5467;
        v5567 = 0u;
        v5568 = v5468;
        v5569 = 0u;
        v5570 = 0u;
        v5573 = v5477;
        v5574 = 0u;
        v5575 = v10038;
        v5576 = 0u;
        v5571 = v5476;
        v5572 = v10010;
        v5577 = 0u;
    }
    SamplerState v5579 = SamplerDescriptorHeap[80u];
    uint v5981, v5982, v5983, v5984, v5985, v5986, v5987, v5988;
    uint v5989, v10045, v10046, v10047;
    float v5990, v5991, v5992, v5993, v5994, v5995, v5996;
    if (0xffffffffu == v5577) {
        uint v5583 = v5576 & 255u;
        uint v5964, v5965, v5966, v5967, v5968, v5969, v5970, v5971;
        uint v5972, v5973, v5974, v5975;
        float v5976, v5977, v5978, v5979, v10042, v10043, v10044;
        if ((255u == v5583) || (v5583 == input.color0.x)) {
            uint v5898, v5899;
            float v5901, v5902, v5903, v5904;
            if (v5570 == 0u) {
                v5898 = v5562;
                v5899 = v5563;
                v5901 = 0.0f;
                v5902 = v4941;
                v5903 = v4942;
                v5904 = v4943;
            } else {
                float v5618, v5619, v5620, v5621;
                if ((v5569 & 0x100000u) == 0u) {
                    Texture2D<float4> v5610 = ResourceDescriptorHeap[textureSlot(v5570)];
                    float4 v5611 = v5610.Sample(v5579, float2(input.t2.x, input.t2.y));
                    v5618 = v5611.x;
                    v5619 = v5611.y;
                    v5620 = v5611.z;
                    v5621 = v5611.w;
                } else {
                    v5618 = (0.003921569f * (float(v5570 & 255u)));
                    v5619 = (0.003921569f * (float((v5570 >> 8u) & 255u)));
                    v5620 = (0.003921569f * (float((v5570 >> 16u) & 255u)));
                    v5621 = (0.003921569f * (float(v5570 >> 24u)));
                }
                float v5627 = (0.003921569f * v5621) * (float(v5572 >> 24u));
                if ((v5569 & 4096u) != 0u) {
                    v5898 = v5562;
                    v5899 = v5563;
#else
        v5571 = v5491;
        v5572 = v5496;
        v5573 = v9107.x;
        v5574 = v9107.y;
        v5575 = v9107.z;
        v5576 = v9107.w;
        v5577 = v5560;
    } else {
        uint v5476 = (max(v3945.x, v3950) - v3950) >> 8u;
        uint v5477 = asuint(v3992);
        uint v5478 = asuint(v3997);
        v5562 = 0u;
        v5563 = v5464;
        v5564 = v5465;
        v5565 = v5466;
        v5566 = v5467;
        v5567 = 0u;
        v5568 = v5468;
        v5569 = 0u;
        v5570 = 0u;
        v5571 = v5477;
        v5572 = v5478;
        v5573 = v5393;
        v5574 = 0u;
        v5575 = v5476;
        v5576 = 0u;
        v5577 = 0u;
    }
    SamplerState v5579 = SamplerDescriptorHeap[80u];
    uint v5981, v5982, v5983, v5984, v5985, v5986, v5987, v5988;
    uint v5989;
    float v5990, v5991, v5992, v5993, v5994, v5995, v5996;
    if (0xffffffffu == v5577) {
        uint v5583 = v5576 & 255u;
        uint v5964, v5965, v5966, v5967, v5968, v5969, v5970, v5971;
        uint v5972;
        float v5973, v5974, v5975, v5976, v5977, v5978, v5979;
        if ((255u == v5583) || (v5583 == input.color0.x)) {
            uint v5898, v5899, v5900;
            float v5901, v5902, v5903, v5904;
            if (v5570 == 0u) {
                v5898 = v5562;
                v5899 = v5563;
                v5900 = v5570;
                v5901 = 0.0f;
                v5902 = v4941;
                v5903 = v4942;
                v5904 = v4943;
            } else {
                uint v5617;
                float v5618, v5619, v5620, v5621;
                if ((v5569 & 0x100000u) == 0u) {
                    Texture2D<float4> v5610 = ResourceDescriptorHeap[textureSlot(v5570)];
                    float4 v5611 = v5610.Sample(v5579, float2(input.t2.x, input.t2.y));
                    v5617 = 0u;
                    v5618 = v5611.x;
                    v5619 = v5611.y;
                    v5620 = v5611.z;
                    v5621 = v5611.w;
                } else {
                    v5617 = v5570;
                    v5618 = (0.003921569f * (float(v5570 & 255u)));
                    v5619 = (0.003921569f * (float((v5570 >> 8u) & 255u)));
                    v5620 = (0.003921569f * (float((v5570 >> 16u) & 255u)));
                    v5621 = (0.003921569f * (float(v5570 >> 24u)));
                }
                float v5627 = (0.003921569f * v5621) * (float(v5572 >> 24u));
                if ((v5569 & 4096u) != 0u) {
                    v5898 = v5562;
                    v5899 = v5563;
                    v5900 = v5617;
#endif
                    v5901 = v5627;
                    v5902 = v4941;
                    v5903 = v4942;
                    v5904 = v4943;
                } else {
                    float v5682, v5683, v5684, v5685, v5686, v5687, v5688;
                    if (v5563 < 0x1000000u) {
                        v5682 = 0.0f;
                        v5683 = 0.0f;
                        v5684 = 0.0f;
                        v5685 = 0.0f;
                        v5686 = v5618;
                        v5687 = v5620;
                        v5688 = v5619;
                    } else {
                        float v5632 = float(v5563 & 255u);
                        float v5634 = float((v5563 >> 8u) & 255u);
                        float v5636 = float((v5563 >> 16u) & 255u);
                        float v5668, v5669, v5670;
                        if (!(0.5f > v5619)) {
                            float v5657 = (v5619 + -0.5f) * 2.0f;
                            v5668 = (mad(((float(v5564 & 255u)) - v5632), v5657, v5632));
                            v5669 = (mad(((float((v5564 >> 8u) & 255u)) - v5634), v5657, v5634));
                            v5670 = (mad(((float((v5564 >> 16u) & 255u)) - v5636), v5657, v5636));
                        } else {
                            float v5640 = float(v5562 & 255u);
                            float v5642 = v5619 + v5619;
                            float v5645 = float((v5562 >> 8u) & 255u);
                            float v5649 = float((v5562 >> 16u) & 255u);
                            v5668 = (mad((v5632 - v5640), v5642, v5640));
                            v5669 = (mad((v5634 - v5645), v5642, v5645));
                            v5670 = (mad((v5636 - v5649), v5642, v5649));
                        }
                        float v5674 = 0.003921569f * (float(v5563 >> 24u));
                        float v5677 = (0.003921569f * v5670) * v5674;
                        float v5678 = (0.003921569f * v5669) * v5674;
                        float v5679 = (0.003921569f * v5668) * v5674;
                        v5682 = v5677;
                        v5683 = v5627;
                        v5684 = v5678;
                        v5685 = v5679;
                        v5686 = v5679;
                        v5687 = v5677;
                        v5688 = v5678;
                    }
                    float v5818, v5819, v5820, v5821, v5755, v5756, v5757, v5758;
                    float v5760, v5762, v5764, v5782, v5783, v5784, v5785, v5786;
                    float v5788, v5789, v5790, v5792, v5793, v5794, v5796, v5797;
                    float v5798, v5768, v5769, v5770, v5771, v5773, v5774, v5775;
                    float v5777, v5778, v5779, v5800, v5801, v5802, v5803, v5804;
                    float v5805, v5806, v5807, v5808, v5809, v5810, v5811, v5812;
                    float v5813, v5814, v5815;
                    uint v5759, v5761, v5763, v5781, v5787, v5791, v5767, v5772;
                    uint v5776, v5799;
                    bool v5765;
                    if (v5567 < 0x1000000u) {
                        if (v5574 < 0x1000000u) {
                            v5818 = v5627;
                            v5819 = v5686;
                            v5820 = v5687;
                            v5821 = v5688;
                        } else {
                            v5755 = v5682;
                            v5756 = v5683;
                            v5757 = v5684;
                            v5758 = v5685;
                            v5759 = v5574 & 255u;
                            v5760 = float(v5759);
                            v5761 = (v5574 >> 8u) & 255u;
                            v5762 = float(v5761);
                            v5763 = (v5574 >> 16u) & 255u;
                            v5764 = float(v5763);
                            v5765 = !(0.5f > v5619);
                            if (v5765) {
                                v5781 = (v5575 >> 16u) & 255u;
                                v5782 = float(v5781);
                                v5783 = v5782 - v5764;
                                v5784 = v5619 + -0.5f;
                                v5785 = v5784 * 2.0f;
                                v5786 = mad(v5783, v5785, v5764);
                                v5787 = (v5575 >> 8u) & 255u;
                                v5788 = float(v5787);
                                v5789 = v5788 - v5762;
                                v5790 = mad(v5789, v5785, v5762);
                                v5791 = v5575 & 255u;
                                v5792 = float(v5791);
                                v5793 = v5792 - v5760;
                                v5794 = mad(v5793, v5785, v5760);
                                v5796 = v5786;
                                v5797 = v5790;
                                v5798 = v5794;
                            } else {
                                v5767 = v5573 & 255u;
                                v5768 = float(v5767);
                                v5769 = v5760 - v5768;
                                v5770 = v5619 + v5619;
                                v5771 = mad(v5769, v5770, v5768);
                                v5772 = (v5573 >> 8u) & 255u;
                                v5773 = float(v5772);
                                v5774 = v5762 - v5773;
                                v5775 = mad(v5774, v5770, v5773);
                                v5776 = (v5573 >> 16u) & 255u;
                                v5777 = float(v5776);
                                v5778 = v5764 - v5777;
                                v5779 = mad(v5778, v5770, v5777);
                                v5796 = v5779;
                                v5797 = v5775;
                                v5798 = v5771;
                            }
                            v5799 = v5574 >> 24u;
                            v5800 = float(v5799);
                            v5801 = 0.003921569f * v5800;
                            v5802 = v5801 * v5620;
                            v5803 = 0.003921569f * v5796;
                            v5804 = v5803 * v5802;
                            v5805 = max(v5756, v5620);
                            v5806 = 0.003921569f * v5798;
                            v5807 = v5802 * v5806;
                            v5808 = -v5801;
                            v5809 = mad(v5808, v5620, 1.0f);
                            v5810 = mad(v5809, v5758, v5807);
                            v5811 = 0.003921569f * v5797;
                            v5812 = v5811 * v5802;
                            v5813 = mad(v5809, v5757, v5812);
                            v5814 = mad(v5809, v5755, v5804);
                            v5815 = min(v5805, v5627);
                            v5818 = v5815;
                            v5819 = v5810;
                            v5820 = v5814;
                            v5821 = v5813;
                        }
                    } else {
                        float v5692 = float(v5567 & 255u);
                        float v5694 = float((v5567 >> 8u) & 255u);
                        float v5696 = float((v5567 >> 16u) & 255u);
                        float v5728, v5729, v5730;
                        if (!(0.5f > v5619)) {
                            float v5717 = (v5619 + -0.5f) * 2.0f;
                            v5728 = (mad(((float(v5568 & 255u)) - v5692), v5717, v5692));
                            v5729 = (mad(((float((v5568 >> 8u) & 255u)) - v5694), v5717, v5694));
                            v5730 = (mad(((float((v5568 >> 16u) & 255u)) - v5696), v5717, v5696));
                        } else {
                            float v5700 = float(v5566 & 255u);
                            float v5702 = v5619 + v5619;
                            float v5705 = float((v5566 >> 8u) & 255u);
                            float v5709 = float((v5566 >> 16u) & 255u);
                            v5728 = (mad((v5692 - v5700), v5702, v5700));
                            v5729 = (mad((v5694 - v5705), v5702, v5705));
                            v5730 = (mad((v5696 - v5709), v5702, v5709));
                        }
                        float v5733 = 0.003921569f * (float(v5567 >> 24u));
                        float v5735 = mad(-v5733, v5618, 1.0f);
                        float v5736 = v5733 * v5618;
                        float v5741 = mad(v5735, v5682, ((0.003921569f * v5730) * v5736));
                        float v5744 = mad(v5735, v5684, ((0.003921569f * v5729) * v5736));
                        float v5745 = mad(v5735, v5685, (v5736 * (0.003921569f * v5728)));
                        float v5748 = min(max(v5683, v5618), v5627);
                        if (v5574 < 0x1000000u) {
                            v5818 = v5748;
                            v5819 = v5745;
                            v5820 = v5741;
                            v5821 = v5744;
                        } else {
                            v5755 = v5741;
                            v5756 = v5748;
                            v5757 = v5744;
                            v5758 = v5745;
                            v5759 = v5574 & 255u;
                            v5760 = float(v5759);
                            v5761 = (v5574 >> 8u) & 255u;
                            v5762 = float(v5761);
                            v5763 = (v5574 >> 16u) & 255u;
                            v5764 = float(v5763);
                            v5765 = !(0.5f > v5619);
                            if (v5765) {
                                v5781 = (v5575 >> 16u) & 255u;
                                v5782 = float(v5781);
                                v5783 = v5782 - v5764;
                                v5784 = v5619 + -0.5f;
                                v5785 = v5784 * 2.0f;
                                v5786 = mad(v5783, v5785, v5764);
                                v5787 = (v5575 >> 8u) & 255u;
                                v5788 = float(v5787);
                                v5789 = v5788 - v5762;
                                v5790 = mad(v5789, v5785, v5762);
                                v5791 = v5575 & 255u;
                                v5792 = float(v5791);
                                v5793 = v5792 - v5760;
                                v5794 = mad(v5793, v5785, v5760);
                                v5796 = v5786;
                                v5797 = v5790;
                                v5798 = v5794;
                            } else {
                                v5767 = v5573 & 255u;
                                v5768 = float(v5767);
                                v5769 = v5760 - v5768;
                                v5770 = v5619 + v5619;
                                v5771 = mad(v5769, v5770, v5768);
                                v5772 = (v5573 >> 8u) & 255u;
                                v5773 = float(v5772);
                                v5774 = v5762 - v5773;
                                v5775 = mad(v5774, v5770, v5773);
                                v5776 = (v5573 >> 16u) & 255u;
                                v5777 = float(v5776);
                                v5778 = v5764 - v5777;
                                v5779 = mad(v5778, v5770, v5777);
                                v5796 = v5779;
                                v5797 = v5775;
                                v5798 = v5771;
                            }
                            v5799 = v5574 >> 24u;
                            v5800 = float(v5799);
                            v5801 = 0.003921569f * v5800;
                            v5802 = v5801 * v5620;
                            v5803 = 0.003921569f * v5796;
                            v5804 = v5803 * v5802;
                            v5805 = max(v5756, v5620);
                            v5806 = 0.003921569f * v5798;
                            v5807 = v5802 * v5806;
                            v5808 = -v5801;
                            v5809 = mad(v5808, v5620, 1.0f);
                            v5810 = mad(v5809, v5758, v5807);
                            v5811 = 0.003921569f * v5797;
                            v5812 = v5811 * v5802;
                            v5813 = mad(v5809, v5757, v5812);
                            v5814 = mad(v5809, v5755, v5804);
                            v5815 = min(v5805, v5627);
                            v5818 = v5815;
                            v5819 = v5810;
                            v5820 = v5814;
                            v5821 = v5813;
                        }
                    }
                    float v5822 = asfloat(v5565);
                    float v5870, v5871, v5872;
                    if (v5822 == 1.0f) {
                        v5870 = v5819;
                        v5871 = v5820;
                        v5872 = v5821;
                    } else {
                        bool v5825 = v5821 < v5820;
                        float v5826 = max(v5821, v5820);
                        float v5828 = min(v5819, v5826);
                        float v5829 = min(v5821, v5820);
                        float v5833 = (v5819 < v5826) ? (v5825 ? 0.6666667f : -0.33333334f) : (v5825 ? -1.0f : 0.0f);
                        float v5835 = max(v5819, v5826);
                        float v5836 = v5835 - min(v5828, v5829);
                        precise float v5839 = 1.0f / (1e-10f + v5835);
                        precise float v5840 = v5836 * v5839;
                        precise float v5843 = 1.0f / mad(6.0f, v5836, 1e-10f);
                        float v5845 = v5822 * ((v5836 == 0.0f) ? 0.0f : v5840);
                        float v5846 = abs(mad((v5828 - v5829), v5843, v5833));
                        float v5852 = mad((-1.0f + (saturate(2.0f - (abs(mad(6.0f, v5846, -4.0f)))))), v5845, 1.0f);
                        float v5859 = mad((-1.0f + (saturate(2.0f - (abs(mad(6.0f, v5846, -2.0f)))))), v5845, 1.0f);
                        float v5866 = mad((-1.0f + (saturate((abs(mad(v5846, 6.0f, -3.0f))) + -1.0f))), v5845, 1.0f);
                        v5870 = (v5866 * v5835);
                        v5871 = (v5852 * v5835);
                        v5872 = (v5859 * v5835);
                    }
                    float v5874 = float((v5576 >> 8u) & 255u);
                    float v5875 = mad(-0.003921569f, v5874, 1.0f);
                    float v5876 = 0.003921569f * v5874;
                    float v5879 = v5870 * mad(v5876, v4943, v5875);
                    float v5881 = v5872 * mad(v5876, v4941, v5875);
                    float v5882 = v5871 * mad(v5876, v4942, v5875);
                    bool v5885 = (v5569 & 0x10000u) == 0u;
                    float v5887 = 1.0f - v5818;
                    v5898 = 0u;
                    v5899 = 0u;
#ifndef GBUFFER_EXTENDED
                    v5900 = v5617;
#endif
                    v5901 = v5818;
                    v5902 = (mad(v5887, v4941, (v5885 ? (v5881 * v5818) : v5881)));
                    v5903 = (mad(v5887, v4942, (v5885 ? (v5882 * v5818) : v5882)));
                    v5904 = (mad(v5887, v4943, (v5885 ? (v5879 * v5818) : v5879)));
                }
            }
            if (v5571 == 0u) {
                v5964 = v5898;
                v5965 = v5899;
                v5966 = v5564;
                v5967 = v5565;
                v5968 = v5566;
                v5969 = v5567;
                v5970 = v5568;
                v5971 = v5569;
#ifdef GBUFFER_EXTENDED
                v5972 = v5573;
                v5973 = v5574;
                v5974 = v5575;
                v5975 = v5576;
                v5976 = v5469;
                v5977 = v5470;
                v5978 = v5471;
                v5979 = v5902;
                v10042 = v5903;
                v10043 = v5904;
                v10044 = v5472;
            } else {
                uint v5907 = v5569 & 0x400000u;
                uint v5942, v5943, v5944, v5945, v5946, v5947, v5948, v5949;
                uint v10039, v10040, v10041, v5900;
#else
                v5972 = v5900;
                v5973 = v5469;
                v5974 = v5470;
                v5975 = v5471;
                v5976 = v5902;
                v5977 = v5903;
                v5978 = v5904;
                v5979 = v5472;
            } else {
                uint v5907 = v5569 & 0x400000u;
                uint v5942, v5943, v5944, v5945, v5946, v5947, v5948, v5949;
#endif
                float v5950, v5951, v5952;
                if (v5907 == 0u) {
                    Texture2D<float4> v5923 = ResourceDescriptorHeap[textureSlot(v5571)];
                    uint4 v5924 = dimensions(v5923);
                    uint v5930 = v5924.x - 1u;
                    float4 v5933 = v5923.Sample(samp2, float2(input.t2.x, input.t2.y));
                    v5942 = 0u;
                    v5943 = (v5930 << 30u);
                    v5944 = (((v5930 >> 2u) & 16383u) | ((v5924.y - 1u) << 14u));
                    v5945 = (0x90000facu | ((v5924.w - 1u) << 16u));
                    v5946 = 0u;
                    v5947 = 0u;
                    v5948 = 0u;
                    v5949 = 0u;
#ifdef GBUFFER_EXTENDED
                    v10039 = 146u;
                    v10040 = 0xc00000u;
                    v10041 = 0x18500000u;
                    v5900 = 0u;
#endif
                    v5950 = v5933.x;
                    v5951 = v5933.y;
                    v5952 = v5933.z;
                } else {
                    float v5916 = 0.003921569f * (float(v5571 & 255u));
                    float v5917 = 0.003921569f * (float((v5571 >> 8u) & 255u));
                    float v5918 = 0.003921569f * (float((v5571 >> 16u) & 255u));
                    v5942 = v5907;
                    v5943 = v5899;
                    v5944 = v5564;
                    v5945 = v5565;
                    v5946 = v5566;
                    v5947 = v5567;
                    v5948 = v5568;
                    v5949 = v5569;
#ifdef GBUFFER_EXTENDED
                    v10039 = v5573;
                    v10040 = v5574;
                    v10041 = v5575;
                    v5900 = v5576;
#endif
                    v5950 = v5916;
                    v5951 = v5917;
                    v5952 = v5918;
                }
                float v5953 = 1.0f - v5901;
                float v5958 = (0.1f >= v5901) ? v5472 : 0.49411765f;
                float v5959 = mad(v5950, v5901, (v5953 * v5469));
                float v5960 = mad(v5951, v5901, (v5953 * v5470));
                float v5961 = mad(v5952, v5901, (v5953 * v5471));
                v5964 = v5942;
                v5965 = v5943;
                v5966 = v5944;
                v5967 = v5945;
                v5968 = v5946;
                v5969 = v5947;
                v5970 = v5948;
                v5971 = v5949;
#ifdef GBUFFER_EXTENDED
                v5972 = v10039;
                v5973 = v10040;
                v5974 = v10041;
                v5975 = v5900;
                v5976 = v5959;
                v5977 = v5960;
                v5978 = v5961;
                v5979 = v5902;
                v10042 = v5903;
                v10043 = v5904;
                v10044 = v5958;
#else
                v5972 = v5900;
                v5973 = v5959;
                v5974 = v5960;
                v5975 = v5961;
                v5976 = v5902;
                v5977 = v5903;
                v5978 = v5904;
                v5979 = v5958;
#endif
            }
        } else {
            v5964 = v5562;
            v5965 = v5563;
            v5966 = v5564;
            v5967 = v5565;
            v5968 = v5566;
            v5969 = v5567;
            v5970 = v5568;
            v5971 = v5569;
#ifdef GBUFFER_EXTENDED
            v5972 = v5573;
            v5973 = v5574;
            v5974 = v5575;
            v5975 = v5576;
            v5976 = v5469;
            v5977 = v5470;
            v5978 = v5471;
            v5979 = v4941;
            v10042 = v4942;
            v10043 = v4943;
            v10044 = v5472;
#else
            v5972 = v5570;
            v5973 = v5469;
            v5974 = v5470;
            v5975 = v5471;
            v5976 = v4941;
            v5977 = v4942;
            v5978 = v4943;
            v5979 = v5472;
#endif
        }
        v5981 = v5964;
        v5982 = v5965;
        v5983 = v5966;
        v5984 = v5967;
        v5985 = v5968;
        v5986 = v5969;
        v5987 = v5970;
        v5988 = v5971;
        v5989 = v5972;
#ifdef GBUFFER_EXTENDED
        v10045 = v5973;
        v10046 = v5974;
        v10047 = v5975;
        v5990 = v5976;
        v5991 = v5977;
        v5992 = v5978;
        v5993 = v5979;
        v5994 = v10042;
        v5995 = v10043;
        v5996 = v10044;
    } else {
        v5981 = v5562;
        v5982 = v5563;
        v5983 = v5564;
        v5984 = v5565;
        v5985 = v5566;
        v5986 = v5567;
        v5987 = v5568;
        v5988 = v5569;
        v5989 = v5573;
        v10045 = v5574;
        v10046 = v5575;
        v10047 = v5576;
        v5990 = v5469;
        v5991 = v5470;
        v5992 = v5471;
        v5993 = v4941;
        v5994 = v4942;
        v5995 = v4943;
        v5996 = v5472;
    }
    uint v6082, v6083, v6084, v6085, v6086, v6087, v6088, v6089;
    uint v6092, v6090, v6093, v6094, v6095, v6096, v6091, v6097;
#else
        v5990 = v5973;
        v5991 = v5974;
        v5992 = v5975;
        v5993 = v5976;
        v5994 = v5977;
        v5995 = v5978;
        v5996 = v5979;
    } else {
        v5981 = v5562;
        v5982 = v5563;
        v5983 = v5564;
        v5984 = v5565;
        v5985 = v5566;
        v5986 = v5567;
        v5987 = v5568;
        v5988 = v5569;
        v5989 = v5570;
        v5990 = v5469;
        v5991 = v5470;
        v5992 = v5471;
        v5993 = v4941;
        v5994 = v4942;
        v5995 = v4943;
        v5996 = v5472;
    }
    uint v6082, v6083, v6084, v6085, v6086, v6087, v6088, v6089;
    uint v6090, v6091, v6092, v6093, v6094, v6095, v6096, v6097;
#endif
    if (v4241) {
        uint v6000 = (rawShifts >> 26u) & 12u;
        uint v6001 = 0x7fffffc0u - v6000;
        uint v6003 = (v4023 + 1u) * 100u;
        uint v6006 = data1.Load(min(v6003, v6001) + v6000);
        uint v6011 = data1.Load((min((v6003 + 8u), v6001)) + v6000);
        uint v6016 = data1.Load((min((v6003 + 32u), v6001)) + v6000);
        uint4 v9108 = read4(data1, v6000, v6003 + 52u);
        uint4 v9109 = read4(data1, v6000, v6003 + 68u);
        uint4 v9110 = read4(data1, v6000, v6003 + 84u);
        uint v6080 = ((v6011 | v6006) != 0u) ? 0xffffffffu : 0u;
        v6082 = v9108.x;
        v6083 = v9108.y;
        v6084 = v9108.z;
        v6085 = v9108.w;
        v6086 = v9109.x;
        v6087 = v9109.y;
        v6088 = v9109.z;
        v6089 = v9109.w;
#ifdef GBUFFER_EXTENDED
        v6092 = v6016;
        v6090 = v6006;
        v6093 = v9110.x;
        v6094 = v9110.y;
        v6095 = v9110.z;
        v6096 = v9110.w;
        v6091 = v6011;
#else
        v6090 = v6006;
        v6091 = v6011;
        v6092 = v6016;
        v6093 = v9110.x;
        v6094 = v9110.y;
        v6095 = v9110.z;
        v6096 = v9110.w;
#endif
        v6097 = v6080;
    } else {
        v6082 = v5981;
        v6083 = v5982;
        v6084 = v5983;
        v6085 = v5984;
        v6086 = v5985;
        v6087 = v5986;
        v6088 = v5987;
        v6089 = v5988;
#ifdef GBUFFER_EXTENDED
        v6092 = 0u;
        v6090 = 0u;
        v6093 = v5989;
        v6094 = v10045;
        v6095 = v10046;
        v6096 = v10047;
        v6091 = v4023;
#else
        v6090 = v5989;
        v6091 = v5571;
        v6092 = v5572;
        v6093 = v5573;
        v6094 = v5574;
        v6095 = v5575;
        v6096 = v5576;
#endif
        v6097 = 0u;
    }
    float v6465, v6466, v6467, v6468, v6469, v6470, v6471;
    if (0xffffffffu == v6097) {
        uint v6101 = v6096 & 255u;
        float v6457, v6458, v6459, v6460, v6461, v6462, v6463;
        if ((255u == v6101) || (v6101 == input.color0.x)) {
            float v6415, v6416, v6417, v6418;
            if (v6090 == 0u) {
                v6415 = 0.0f;
                v6416 = v5993;
                v6417 = v5994;
                v6418 = v5995;
            } else {
                float v6135, v6136, v6137, v6138;
                if ((v6089 & 0x100000u) == 0u) {
                    Texture2D<float4> v6128 = ResourceDescriptorHeap[textureSlot(v6090)];
                    float4 v6129 = v6128.Sample(v5579, float2(input.t2.z, input.t2.w));
                    v6135 = v6129.x;
                    v6136 = v6129.y;
                    v6137 = v6129.z;
                    v6138 = v6129.w;
                } else {
                    v6135 = (0.003921569f * (float(v6090 & 255u)));
                    v6136 = (0.003921569f * (float((v6090 >> 8u) & 255u)));
                    v6137 = (0.003921569f * (float((v6090 >> 16u) & 255u)));
                    v6138 = (0.003921569f * (float(v6090 >> 24u)));
                }
                float v6144 = (0.003921569f * v6138) * (float(v6092 >> 24u));
                if ((v6089 & 4096u) != 0u) {
                    v6415 = v6144;
                    v6416 = v5993;
                    v6417 = v5994;
                    v6418 = v5995;
                } else {
                    float v6199, v6200, v6201, v6202, v6203, v6204, v6205;
                    if (v6083 < 0x1000000u) {
                        v6199 = 0.0f;
                        v6200 = 0.0f;
                        v6201 = 0.0f;
                        v6202 = 0.0f;
                        v6203 = v6135;
                        v6204 = v6137;
                        v6205 = v6136;
                    } else {
                        float v6149 = float(v6083 & 255u);
                        float v6151 = float((v6083 >> 8u) & 255u);
                        float v6153 = float((v6083 >> 16u) & 255u);
                        float v6185, v6186, v6187;
                        if (!(0.5f > v6136)) {
                            float v6174 = (v6136 + -0.5f) * 2.0f;
                            v6185 = (mad(((float(v6084 & 255u)) - v6149), v6174, v6149));
                            v6186 = (mad(((float((v6084 >> 8u) & 255u)) - v6151), v6174, v6151));
                            v6187 = (mad(((float((v6084 >> 16u) & 255u)) - v6153), v6174, v6153));
                        } else {
                            float v6157 = float(v6082 & 255u);
                            float v6159 = v6136 + v6136;
                            float v6162 = float((v6082 >> 8u) & 255u);
                            float v6166 = float((v6082 >> 16u) & 255u);
                            v6185 = (mad((v6149 - v6157), v6159, v6157));
                            v6186 = (mad((v6151 - v6162), v6159, v6162));
                            v6187 = (mad((v6153 - v6166), v6159, v6166));
                        }
                        float v6191 = 0.003921569f * (float(v6083 >> 24u));
                        float v6194 = (0.003921569f * v6187) * v6191;
                        float v6195 = (0.003921569f * v6186) * v6191;
                        float v6196 = (0.003921569f * v6185) * v6191;
                        v6199 = v6194;
                        v6200 = v6144;
                        v6201 = v6195;
                        v6202 = v6196;
                        v6203 = v6196;
                        v6204 = v6194;
                        v6205 = v6195;
                    }
                    float v6335, v6336, v6337, v6338, v6272, v6273, v6274, v6275;
                    float v6277, v6279, v6281, v6299, v6300, v6301, v6302, v6303;
                    float v6305, v6306, v6307, v6309, v6310, v6311, v6313, v6314;
                    float v6315, v6285, v6286, v6287, v6288, v6290, v6291, v6292;
                    float v6294, v6295, v6296, v6317, v6318, v6319, v6320, v6321;
                    float v6322, v6323, v6324, v6325, v6326, v6327, v6328, v6329;
                    float v6330, v6331, v6332;
                    uint v6276, v6278, v6280, v6298, v6304, v6308, v6284, v6289;
                    uint v6293, v6316;
                    bool v6282;
                    if (v6087 < 0x1000000u) {
                        if (v6094 < 0x1000000u) {
                            v6335 = v6144;
                            v6336 = v6203;
                            v6337 = v6204;
                            v6338 = v6205;
                        } else {
                            v6272 = v6199;
                            v6273 = v6200;
                            v6274 = v6201;
                            v6275 = v6202;
                            v6276 = v6094 & 255u;
                            v6277 = float(v6276);
                            v6278 = (v6094 >> 8u) & 255u;
                            v6279 = float(v6278);
                            v6280 = (v6094 >> 16u) & 255u;
                            v6281 = float(v6280);
                            v6282 = !(0.5f > v6136);
                            if (v6282) {
                                v6298 = (v6095 >> 16u) & 255u;
                                v6299 = float(v6298);
                                v6300 = v6299 - v6281;
                                v6301 = v6136 + -0.5f;
                                v6302 = v6301 * 2.0f;
                                v6303 = mad(v6300, v6302, v6281);
                                v6304 = (v6095 >> 8u) & 255u;
                                v6305 = float(v6304);
                                v6306 = v6305 - v6279;
                                v6307 = mad(v6306, v6302, v6279);
                                v6308 = v6095 & 255u;
                                v6309 = float(v6308);
                                v6310 = v6309 - v6277;
                                v6311 = mad(v6310, v6302, v6277);
                                v6313 = v6303;
                                v6314 = v6307;
                                v6315 = v6311;
                            } else {
                                v6284 = v6093 & 255u;
                                v6285 = float(v6284);
                                v6286 = v6277 - v6285;
                                v6287 = v6136 + v6136;
                                v6288 = mad(v6286, v6287, v6285);
                                v6289 = (v6093 >> 8u) & 255u;
                                v6290 = float(v6289);
                                v6291 = v6279 - v6290;
                                v6292 = mad(v6291, v6287, v6290);
                                v6293 = (v6093 >> 16u) & 255u;
                                v6294 = float(v6293);
                                v6295 = v6281 - v6294;
                                v6296 = mad(v6295, v6287, v6294);
                                v6313 = v6296;
                                v6314 = v6292;
                                v6315 = v6288;
                            }
                            v6316 = v6094 >> 24u;
                            v6317 = float(v6316);
                            v6318 = 0.003921569f * v6317;
                            v6319 = v6318 * v6137;
                            v6320 = 0.003921569f * v6313;
                            v6321 = v6320 * v6319;
                            v6322 = max(v6273, v6137);
                            v6323 = 0.003921569f * v6315;
                            v6324 = v6319 * v6323;
                            v6325 = -v6318;
                            v6326 = mad(v6325, v6137, 1.0f);
                            v6327 = mad(v6326, v6275, v6324);
                            v6328 = 0.003921569f * v6314;
                            v6329 = v6328 * v6319;
                            v6330 = mad(v6326, v6274, v6329);
                            v6331 = mad(v6326, v6272, v6321);
                            v6332 = min(v6322, v6144);
                            v6335 = v6332;
                            v6336 = v6327;
                            v6337 = v6331;
                            v6338 = v6330;
                        }
                    } else {
                        float v6209 = float(v6087 & 255u);
                        float v6211 = float((v6087 >> 8u) & 255u);
                        float v6213 = float((v6087 >> 16u) & 255u);
                        float v6245, v6246, v6247;
                        if (!(0.5f > v6136)) {
                            float v6234 = (v6136 + -0.5f) * 2.0f;
                            v6245 = (mad(((float(v6088 & 255u)) - v6209), v6234, v6209));
                            v6246 = (mad(((float((v6088 >> 8u) & 255u)) - v6211), v6234, v6211));
                            v6247 = (mad(((float((v6088 >> 16u) & 255u)) - v6213), v6234, v6213));
                        } else {
                            float v6217 = float(v6086 & 255u);
                            float v6219 = v6136 + v6136;
                            float v6222 = float((v6086 >> 8u) & 255u);
                            float v6226 = float((v6086 >> 16u) & 255u);
                            v6245 = (mad((v6209 - v6217), v6219, v6217));
                            v6246 = (mad((v6211 - v6222), v6219, v6222));
                            v6247 = (mad((v6213 - v6226), v6219, v6226));
                        }
                        float v6250 = 0.003921569f * (float(v6087 >> 24u));
                        float v6252 = mad(-v6250, v6135, 1.0f);
                        float v6253 = v6250 * v6135;
                        float v6258 = mad(v6252, v6199, ((0.003921569f * v6247) * v6253));
                        float v6261 = mad(v6252, v6201, ((0.003921569f * v6246) * v6253));
                        float v6262 = mad(v6252, v6202, (v6253 * (0.003921569f * v6245)));
                        float v6265 = min(max(v6200, v6135), v6144);
                        if (v6094 < 0x1000000u) {
                            v6335 = v6265;
                            v6336 = v6262;
                            v6337 = v6258;
                            v6338 = v6261;
                        } else {
                            v6272 = v6258;
                            v6273 = v6265;
                            v6274 = v6261;
                            v6275 = v6262;
                            v6276 = v6094 & 255u;
                            v6277 = float(v6276);
                            v6278 = (v6094 >> 8u) & 255u;
                            v6279 = float(v6278);
                            v6280 = (v6094 >> 16u) & 255u;
                            v6281 = float(v6280);
                            v6282 = !(0.5f > v6136);
                            if (v6282) {
                                v6298 = (v6095 >> 16u) & 255u;
                                v6299 = float(v6298);
                                v6300 = v6299 - v6281;
                                v6301 = v6136 + -0.5f;
                                v6302 = v6301 * 2.0f;
                                v6303 = mad(v6300, v6302, v6281);
                                v6304 = (v6095 >> 8u) & 255u;
                                v6305 = float(v6304);
                                v6306 = v6305 - v6279;
                                v6307 = mad(v6306, v6302, v6279);
                                v6308 = v6095 & 255u;
                                v6309 = float(v6308);
                                v6310 = v6309 - v6277;
                                v6311 = mad(v6310, v6302, v6277);
                                v6313 = v6303;
                                v6314 = v6307;
                                v6315 = v6311;
                            } else {
                                v6284 = v6093 & 255u;
                                v6285 = float(v6284);
                                v6286 = v6277 - v6285;
                                v6287 = v6136 + v6136;
                                v6288 = mad(v6286, v6287, v6285);
                                v6289 = (v6093 >> 8u) & 255u;
                                v6290 = float(v6289);
                                v6291 = v6279 - v6290;
                                v6292 = mad(v6291, v6287, v6290);
                                v6293 = (v6093 >> 16u) & 255u;
                                v6294 = float(v6293);
                                v6295 = v6281 - v6294;
                                v6296 = mad(v6295, v6287, v6294);
                                v6313 = v6296;
                                v6314 = v6292;
                                v6315 = v6288;
                            }
                            v6316 = v6094 >> 24u;
                            v6317 = float(v6316);
                            v6318 = 0.003921569f * v6317;
                            v6319 = v6318 * v6137;
                            v6320 = 0.003921569f * v6313;
                            v6321 = v6320 * v6319;
                            v6322 = max(v6273, v6137);
                            v6323 = 0.003921569f * v6315;
                            v6324 = v6319 * v6323;
                            v6325 = -v6318;
                            v6326 = mad(v6325, v6137, 1.0f);
                            v6327 = mad(v6326, v6275, v6324);
                            v6328 = 0.003921569f * v6314;
                            v6329 = v6328 * v6319;
                            v6330 = mad(v6326, v6274, v6329);
                            v6331 = mad(v6326, v6272, v6321);
                            v6332 = min(v6322, v6144);
                            v6335 = v6332;
                            v6336 = v6327;
                            v6337 = v6331;
                            v6338 = v6330;
                        }
                    }
                    float v6339 = asfloat(v6085);
                    float v6387, v6388, v6389;
                    if (v6339 == 1.0f) {
                        v6387 = v6336;
                        v6388 = v6337;
                        v6389 = v6338;
                    } else {
                        bool v6342 = v6338 < v6337;
                        float v6343 = max(v6338, v6337);
                        float v6345 = min(v6336, v6343);
                        float v6346 = min(v6338, v6337);
                        float v6350 = (v6336 < v6343) ? (v6342 ? 0.6666667f : -0.33333334f) : (v6342 ? -1.0f : 0.0f);
                        float v6352 = max(v6336, v6343);
                        float v6353 = v6352 - min(v6345, v6346);
                        precise float v6356 = 1.0f / (1e-10f + v6352);
                        precise float v6357 = v6353 * v6356;
                        precise float v6360 = 1.0f / mad(6.0f, v6353, 1e-10f);
                        float v6362 = v6339 * ((v6353 == 0.0f) ? 0.0f : v6357);
                        float v6363 = abs(mad((v6345 - v6346), v6360, v6350));
                        float v6369 = mad((-1.0f + (saturate(2.0f - (abs(mad(6.0f, v6363, -4.0f)))))), v6362, 1.0f);
                        float v6376 = mad((-1.0f + (saturate(2.0f - (abs(mad(6.0f, v6363, -2.0f)))))), v6362, 1.0f);
                        float v6383 = mad((-1.0f + (saturate((abs(mad(v6363, 6.0f, -3.0f))) + -1.0f))), v6362, 1.0f);
                        v6387 = (v6383 * v6352);
                        v6388 = (v6369 * v6352);
                        v6389 = (v6376 * v6352);
                    }
                    float v6391 = float((v6096 >> 8u) & 255u);
                    float v6392 = mad(-0.003921569f, v6391, 1.0f);
                    float v6393 = 0.003921569f * v6391;
                    float v6396 = v6387 * mad(v6393, v5995, v6392);
                    float v6398 = v6389 * mad(v6393, v5993, v6392);
                    float v6399 = v6388 * mad(v6393, v5994, v6392);
                    bool v6402 = (v6089 & 0x10000u) == 0u;
                    float v6404 = 1.0f - v6335;
                    v6415 = v6335;
                    v6416 = (mad(v6404, v5993, (v6402 ? (v6398 * v6335) : v6398)));
                    v6417 = (mad(v6404, v5994, (v6402 ? (v6399 * v6335) : v6399)));
                    v6418 = (mad(v6404, v5995, (v6402 ? (v6396 * v6335) : v6396)));
                }
            }
            if (v6091 == 0u) {
                v6457 = v5990;
                v6458 = v5991;
                v6459 = v5992;
                v6460 = v6416;
                v6461 = v6417;
                v6462 = v6418;
                v6463 = v5996;
            } else {
                float v6443, v6444, v6445;
                if ((v6089 & 0x400000u) == 0u) {
                    Texture2D<float4> v6437 = ResourceDescriptorHeap[textureSlot(v6091)];
                    float4 v6438 = v6437.Sample(samp2, float2(input.t2.z, input.t2.w));
                    v6443 = v6438.x;
                    v6444 = v6438.y;
                    v6445 = v6438.z;
                } else {
                    v6443 = (0.003921569f * (float(v6091 & 255u)));
                    v6444 = (0.003921569f * (float((v6091 >> 8u) & 255u)));
                    v6445 = (0.003921569f * (float((v6091 >> 16u) & 255u)));
                }
                float v6446 = 1.0f - v6415;
                v6457 = (mad(v6443, v6415, (v6446 * v5990)));
                v6458 = (mad(v6444, v6415, (v6446 * v5991)));
                v6459 = (mad(v6445, v6415, (v6446 * v5992)));
                v6460 = v6416;
                v6461 = v6417;
                v6462 = v6418;
                v6463 = ((0.1f >= v6415) ? v5996 : 0.49411765f);
            }
        } else {
            v6457 = v5990;
            v6458 = v5991;
            v6459 = v5992;
            v6460 = v5993;
            v6461 = v5994;
            v6462 = v5995;
            v6463 = v5996;
        }
        v6465 = v6457;
        v6466 = v6458;
        v6467 = v6459;
        v6468 = v6460;
        v6469 = v6461;
        v6470 = v6462;
        v6471 = v6463;
    } else {
        v6465 = v5990;
        v6466 = v5991;
        v6467 = v5992;
        v6468 = v5993;
        v6469 = v5994;
        v6470 = v5995;
        v6471 = v5996;
    }
    uint v6473 = (rawShifts >> 28u) & 12u;
    uint v6475 = (v73 >> 16u) * 416u;
    uint v6480 = data0.Load((v6475 + 364u) + v6473);
    float v6798, v6799, v6800, v6801, v6802, v6803, v6804, v6805;
    float v6806;
    if ((v6480 & 2u) == 0u) {
        v6798 = v6466;
        v6799 = 0.0f;
#ifdef GBUFFER_EXTENDED
        v6800 = 0.0f;
        v6801 = v6467;
        v6802 = 0.0f;
        v6803 = 0.0f;
        v6804 = v6468;
        v6805 = v6469;
        v6806 = v6470;
    } else {
        uint4 v6486 = asuint(cb129[7u + zero]);
        bool v6493 = (asfloat(v6486.y) == 0.0f) || (asfloat(v6486.x) == 0.0f);
        float v6497 = (asfloat(v6493 ? 0x40000000u : v6486.y)) * input.t0.y;
        float v6499 = (asfloat(v6493 ? 0x40000000u : v6486.x)) * input.t0.x;
        float4 v6502 = data7.Sample(samp1, float2(v6499, v6497));
        float v6589, v6590, v6592, v6591, v6593, v6594, v6595, v6596;
        float v6597;
        if (0.0f < input.t3.w) {
#else
        v6800 = v6467;
        v6801 = 0.0f;
        v6802 = 0.0f;
        v6803 = 0.0f;
        v6804 = v6468;
        v6805 = v6469;
        v6806 = v6470;
    } else {
        uint4 v6486 = asuint(cb129[7u + zero]);
        bool v6493 = (asfloat(v6486.x) == 0.0f) || (asfloat(v6486.y) == 0.0f);
        float v6497 = (asfloat(v6493 ? 0x40000000u : v6486.y)) * input.t0.y;
        float v6499 = (asfloat(v6493 ? 0x40000000u : v6486.x)) * input.t0.x;
        float4 v6502 = data7.Sample(samp1, float2(v6499, v6497));
        float v6589, v6590, v6591, v6592, v6593, v6594, v6595, v6596;
        float v6597;
        if (f16tof32(0u) < input.t3.w) {
#endif
            float3 v6513 = data0.Load<float3>((v6475 + 20u) + v6473);
            float2 v6519 = data0.Load<float2>((v6475 + 260u) + v6473);
            float2 v6524 = data0.Load<float2>((v6475 + 228u) + v6473);
            float v6528 = v6519.x * mad(v6502.x, 2.0f, -1.0f);
            float v6531 = v6519.x * mad(v6502.y, 2.0f, -1.0f);
            float v6534 = mad(-v6528, v6528, mad(-v6531, v6531, 1.0f));
            float v6537 = mad(0.0721f, v6513.z, (mad(0.2125f, v6513.x, (0.7154f * v6513.y))));
            float v6541 = mad(0.0721f, v6469, (mad(0.2125f, v6470, (0.7154f * v6468))));
            precise float v6543 = 1.0f / max(1e-06f, v6541);
            float v6544 = (v6537 * input.t3.w) * v6543;
            float v6550 = (0.5f * input.t3.w) * (saturate(10.0f * mad(input.t3.w, -v6537, v6541)));
            float v6560 = mad((-1.0f + saturate(v6544)), (saturate(v6550 * (mad(saturate(v6541), 2.0f, 1.0f)))), 1.0f);
#ifdef GBUFFER_EXTENDED
            float v10048 = mad(v6528, input.t5.z, (v6531 * input.t6.z));
            float v6563 = -v6560;
            float v6568 = mad(mad(v6563, v6470, v6513.x), input.t3.w, (v6560 * v6470));
            float v6571 = mad(mad(v6563, v6468, v6513.y), input.t3.w, (v6560 * v6468));
            float v6572 = mad(mad(v6563, v6469, v6513.z), input.t3.w, (v6560 * v6469));
            float v6573 = saturate(input.t3.w);
            float v10049 = mad(v6573, (mad((v6524.y - v6524.x), v6502.z, (v6524.x - v6466))), v6466);
            float v6581 = sqrt(max(0.0001f, v6534));
            float v10050 = mad(v6581, input.t1.x, (mad(v6528, input.t5.x, (v6531 * input.t6.x))));
            float v10051 = mad(v6581, input.t1.y, (mad(v6528, input.t5.y, (v6531 * input.t6.y))));
            v6589 = v10049;
            v6590 = mad(v6581, input.t1.z, v10048);
            v6592 = v10051;
            v6591 = mad(-v6573, v6467, v6467);
            v6593 = v10050;
            v6594 = (saturate(v6519.y * input.t3.w));
            v6595 = v6571;
            v6596 = v6572;
            v6597 = v6568;
        } else {
            v6589 = v6466;
            v6590 = 0.0f;
            v6592 = 0.0f;
            v6591 = v6467;
            v6593 = 0.0f;
            v6594 = 0.0f;
            v6595 = v6468;
            v6596 = v6469;
            v6597 = v6470;
        }
        float3 v6600 = data0.Load<float3>((v6475 + 196u) + v6473);
        float v6610 = mad(v6600.z, (saturate(100.0f * input.t8.x)), (mad(v6600.x, input.t7.x, (v6600.y * input.t8.x))));
#else
            float v6563 = -v6560;
            float v6568 = mad(mad(v6563, v6470, v6513.x), input.t3.w, (v6560 * v6470));
            float v6571 = mad(mad(v6563, v6468, v6513.y), input.t3.w, (v6560 * v6468));
            float v6572 = mad(mad(v6563, v6469, v6513.z), input.t3.w, (v6560 * v6469));
            float v6573 = saturate(input.t3.w);
            float v6581 = sqrt(max(0.0001f, v6534));
            v6589 = mad(v6573, (mad((v6524.y - v6524.x), v6502.z, (v6524.x - v6466))), v6466);
            v6590 = mad(v6581, input.t1.z, (mad(v6528, input.t5.z, (v6531 * v119))));
            v6591 = mad(-v6573, v6467, v6467);
            v6592 = (mad(v6581, input.t1.y, (mad(v6528, input.t5.y, (v6531 * v120)))));
            v6593 = (mad(v6581, input.t1.x, (mad(v6528, input.t5.x, (v6531 * v121)))));
            v6594 = saturate(input.t3.w * v6519.y);
            v6595 = v6571;
            v6596 = v6572;
            v6597 = v6568;
        } else {
            v6589 = v6466;
            v6590 = 0.0f;
            v6591 = v6467;
            v6592 = 0.0f;
            v6593 = 0.0f;
            v6594 = 0.0f;
            v6595 = v6468;
            v6596 = v6469;
            v6597 = v6470;
        }
        float3 v6600 = data0.Load<float3>((v6475 + 196u) + v6473);
        float v6610 = mad(v6600.z, (saturate(100.0f * input.t7.y)), (mad(v6600.x, input.t7.x, (v6600.y * input.t7.y))));
#endif
        float v6673;
        if (abs(v6610) > 0.0f) {
            float4 v6617 = data6.Sample(samp1, float2(v6499, v6497));
            float v6624 = data0.Load<float>((v6475 + 176u) + v6473);
            uint v6626 = uint(v6624);
            float v6632 = (v6626 == 3u) ? v6617.w : ((v6626 == 2u) ? v6617.z : ((v6626 == 1u) ? v6617.y : v6617.x));
            float4 v6635 = data0.Load<float4>((v6475 + 292u) + v6473);
            float v6642 = saturate(1.14f * (-0.125f + v6632));
            float v6643 = -v6642;
            float v6644 = mad(v6643, v6600.z, 1.0f);
            float v6645 = mad(v6643, v6600.x, 1.0f);
            float v6648 = mad(v6643, v6600.y, 1.0f);
            float v6658 = mad((mad(v6642, v6600.x, (-(v6635.x * mad(v6645, v6645, -v6645))))), input.t7.x, (v6600.z * v6642));
#ifdef GBUFFER_EXTENDED
            float v6661 = mad((mad(v6642, v6600.y, (-(v6635.y * mad(v6648, v6648, -v6648))))), input.t8.x, v6658);
#else
            float v6661 = mad((mad(v6642, v6600.y, (-(v6635.y * mad(v6648, v6648, -v6648))))), input.t7.y, v6658);
#endif
            float v6664 = saturate(mad(-v6635.x, mad(v6644, v6644, -v6644), v6661));
            precise float v6666 = 1.0f / v6635.z;
            precise float v6667 = v6666 * v6664;
            float v6669 = saturate((v6664 == 0.0f) ? 0.0f : v6667);
            v6673 = ((v6635.w < v6669) ? v6669 : 0.0f);
        } else {
            v6673 = 0.0f;
        }
        float v6787, v6788, v6789, v6790, v6791, v6792, v6793, v6794;
        float v6795;
        if ((0.0f < v6673) || (0.0f > v6673)) {
            float3 v6681 = data0.Load<float3>((v6475 + 164u) + v6473);
            float2 v6687 = data0.Load<float2>((v6475 + 260u) + v6473);
            float3 v6692 = data0.Load<float3>((v6475 + 228u) + v6473);
            float v6697 = v6687.x * mad(v6502.x, 2.0f, -1.0f);
            float v6699 = v6687.x * mad(v6502.y, 2.0f, -1.0f);
            float v6704 = mad(-v6697, v6697, mad(-v6699, v6699, 1.0f));
#ifdef GBUFFER_EXTENDED
            float v10052 = mad(v6697, input.t5.z, (v6699 * input.t6.z));
            float v6712 = mad(0.0721f, v6681.z, (mad(0.2125f, v6681.x, (0.7154f * v6681.y))));
            float v6716 = mad(0.0721f, v6596, (mad(0.2125f, v6597, (0.7154f * v6595))));
            precise float v6718 = 1.0f / max(1e-06f, v6716);
            float v6728 = ((0.5f * v6673) * (saturate(10.0f * mad(v6673, -v6712, v6716)))) * (mad(saturate(v6716), 2.0f, 1.0f));
            float v6732 = mad((-1.0f + saturate((v6712 * v6673) * v6718)), saturate(v6728), 1.0f);
            float v10053 = mad(v6697, input.t5.y, (v6699 * input.t6.y));
            float v6733 = -v6732;
            float v6744 = saturate(v6692.z * v6673);
            float v6745 = mad(v6744, (mad((v6692.y - v6692.x), v6502.z, (v6692.x - v6589))), v6589);
            float v6747 = mad(-v6744, v6591, v6591);
            float v10054 = sqrt(max(0.0001f, v6704));
            float v6742 = mad(v10054, input.t1.x, (mad(v6697, input.t5.x, (v6699 * input.t6.x))));
            float v6749 = mad(mad(v6733, v6596, v6681.z), v6673, (v6732 * v6596));
            float v6751 = mad(mad(v6733, v6595, v6681.y), v6673, (v6732 * v6595));
            float v6753 = mad(mad(v6733, v6597, v6681.x), v6673, (v6732 * v6597));
            float v6759 = mad(v10054, input.t1.y, v10053);
            float v6760 = mad(v10054, input.t1.z, v10052);
            float v6757 = saturate(v6687.y * v6673);
            float v6758 = v6757 + v6594;
#else
            float v6706 = mad(v6697, input.t5.z, (v6699 * v119));
            float v6709 = mad(v6697, input.t5.y, (v6699 * v120));
            float v6712 = mad(0.0721f, v6681.z, (mad(0.2125f, v6681.x, (0.7154f * v6681.y))));
            float v6716 = mad(0.0721f, v6596, (mad(0.2125f, v6597, (0.7154f * v6595))));
            precise float v6718 = 1.0f / max(1e-06f, v6716);
            float v6728 = ((0.5f * v6673) * (saturate(10.0f * mad(v6673, -v6712, v6716)))) * (mad(saturate(v6716), 2.0f, 1.0f));
            float v6732 = mad((-1.0f + saturate((v6712 * v6673) * v6718)), saturate(v6728), 1.0f);
            float v6733 = -v6732;
            float v6741 = sqrt(max(0.0001f, v6704));
            float v6742 = mad(v6741, input.t1.x, (mad(v6697, input.t5.x, (v6699 * v121))));
            float v6744 = saturate(v6692.z * v6673);
            float v6745 = mad(v6744, (mad((v6692.y - v6692.x), v6502.z, (v6692.x - v6589))), v6589);
            float v6747 = mad(-v6744, v6591, v6591);
            float v6749 = mad(mad(v6733, v6596, v6681.z), v6673, (v6732 * v6596));
            float v6751 = mad(mad(v6733, v6595, v6681.y), v6673, (v6732 * v6595));
            float v6753 = mad(mad(v6733, v6597, v6681.x), v6673, (v6732 * v6597));
            float v6757 = saturate(v6687.y * v6673);
            float v6758 = v6757 + v6594;
            float v6759 = mad(v6741, input.t1.y, v6709);
            float v6760 = mad(v6741, input.t1.z, v6706);
#endif
#endif
            float v6782, v6783, v6784;
            if (abs(v6594) > 0.0f) {
                precise float v6764 = 1.0f / v6758;
                precise float v6765 = v6757 * v6764;
                float v6766 = (v6757 == 0.0f) ? 0.0f : v6765;
                float v6768 = mad(v6766, (v6759 - v6592), v6592);
                float v6770 = mad(v6766, (v6742 - v6593), v6593);
                float v6772 = mad(v6766, (v6760 - v6590), v6590);
                float v6776 = max((mad(v6772, v6772, (mad(v6770, v6770, (v6768 * v6768))))), 1.1754944e-38f);
                float v6777 = rsqrt(v6776);
                v6782 = (v6770 * v6777);
#ifdef GBUFFER_DIRECT
                v6783 = (v6768 * v6777);
                v6784 = (v6772 * v6777);
            } else {
                v6782 = v6742;
                v6783 = v6759;
                v6784 = v6760;
            }
            v6787 = v6745;
            v6788 = v6784;
            v6789 = v6747;
            v6790 = v6783;
            v6791 = v6782;
            v6792 = saturate(v6758);
            v6793 = v6751;
            v6794 = v6749;
            v6795 = v6753;
        } else {
            v6787 = v6589;
            v6788 = v6590;
            v6789 = v6591;
            v6790 = v6592;
#elif defined(GBUFFER_EXTENDED)
                v6783 = (v6772 * v6777);
                v6784 = (v6768 * v6777);
            } else {
                v6782 = v6742;
                v6783 = v6760;
                v6784 = v6759;
            }
            v6787 = v6745;
            v6788 = v6783;
            v6789 = v6784;
            v6790 = v6747;
            v6791 = v6782;
            v6792 = saturate(v6758);
            v6793 = v6751;
            v6794 = v6749;
            v6795 = v6753;
        } else {
            v6787 = v6589;
            v6788 = v6590;
            v6789 = v6592;
            v6790 = v6591;
#else
                v6783 = (v6768 * v6777);
                v6784 = (v6772 * v6777);
            } else {
                v6782 = v6742;
                v6783 = v6759;
                v6784 = v6760;
            }
            v6787 = v6745;
            v6788 = v6784;
            v6789 = v6747;
            v6790 = v6783;
            v6791 = v6782;
            v6792 = saturate(v6758);
            v6793 = v6751;
            v6794 = v6749;
            v6795 = v6753;
        } else {
            v6787 = v6589;
            v6788 = v6590;
            v6789 = v6591;
            v6790 = v6592;
#endif
            v6791 = v6593;
            v6792 = v6594;
            v6793 = v6595;
            v6794 = v6596;
            v6795 = v6597;
        }
        v6798 = v6787;
        v6799 = v6788;
        v6800 = v6789;
        v6801 = v6790;
        v6802 = v6791;
        v6803 = v6792;
        v6804 = v6793;
        v6805 = v6794;
        v6806 = v6795;
    }
#ifdef GBUFFER_DIRECT
    float v6810 = mad(v6803, (v6801 - v4376), v4376);
    float v6812 = mad(v6803, (v6802 - v4414), v4414);
    float v6814 = mad(v6803, (v6799 - v4375), v4375);
    float4 v6816 = data2.Load<float4>(v6475 + v10600);
    uint v6827 = asuint(v6816.x);
    float v6824 = max((mad(v6814, v6814, (mad(v6812, v6812, (v6810 * v6810))))), 1.1754944e-38f);
    float v6825 = rsqrt(v6824);
    float v6830 = v6812 * v6825;
    float v6831 = v6810 * v6825;
    float v6826 = v6814 * v6825;
    float v6985, v6986, v6987;
    if ((v6827 & 1u) == 0u) {
        v6985 = v6804;
        v6986 = v6805;
        v6987 = v6806;
    } else {
        float v10623 = input.t9.z - v6816.y;
        float v6850 = asfloat(v6827 & 0xfffffffeu);
        float v10624 = input.t9.z - v6850;
        uint v10625 = (rawShifts & 3u) << 2u;
        uint2 v6835 = stream128.Load2(1492u + v10625);
        uint v10626 = (v6835.x >> 16u) & 32767u;
        float v6846 = 3.051851e-06f * (float(asint((v6835.y >> 16u) & 32767u)));
        float v6843 = 1.5259022e-06f * (float(asint(v6835.y & 65535u)));
        float v6847 = max(v6846, v6843);
        float v6858 = ((0.0f > (abs(v10623) - v6847)) ? 1.0f : 0.0f) + ((0.0f > (abs(v10624) - v6847)) ? 1.0f : 0.0f);
        float v6980, v6981, v6982;
        if (0.0f < v6858) {
            float v6909 = 3.051851e-05f * (float(asint(v10626)));
            float v6906 = 1.5259022e-05f * (float(asint(v6835.x & 65535u)));
            uint v6863 = descriptors.Load(v4378 + 440u);
            Texture2D<float4> v6868 = ResourceDescriptorHeap[(min((v6863 & 0xfffffffu), 0xf423fu))];
            uint4 v6869 = dimensions(v6868);
            uint v6874 = v6869.x - 1u;
            uint v6876 = ((v6874 >> 2u) & 16383u) | ((v6869.y - 1u) << 14u);
            float v6881 = 100.0f * input.t9.x;
            precise float v6886 = 1.0f / (float(asint((((v6874 & 3u) | (v6876 << 2u)) & 65535u) + 1u)));
            precise float v6895 = 1.0f / (float(asint(((v6876 >> 14u) & 65535u) + 1u)));
            float v6890 = 100.0f * input.t9.y;
            precise float v6887 = v6881 * v6886;
            precise float v6896 = v6890 * v6895;
            float4 v6898 = v6868.SampleLevel(samp1, float2(((v6881 == 0.0f) ? 0.0f : v6887), ((v6890 == 0.0f) ? 0.0f : v6896)), 0.0f);
            float v6902 = v6816.z - v6816.w;
            float v6901 = mad(0.02f, v6898.x, (-0.01f + input.t9.z));
            float v6934;
            if (0.0f >= v6902) {
                v6934 = 0.0f;
            } else {
                float v6911 = v6901 - v6850;
                float v6916 = v6902 - v6909;
                precise float v6918 = 1.0f / v6906;
                precise float v6923 = 1.0f / (mad(((0.0f < v6911) ? 0.0f : 1.0f), (v6846 - v6843), v6843));
                precise float v6919 = v6916 * v6918;
                float v6921 = abs(v6911);
#else
#ifdef GBUFFER_EXTENDED
    float v6810 = mad(v6803, (v6800 - v4376), v4376);
#else
    float v6810 = mad(v6803, (v6801 - v4376), v4376);
#endif
    float v6812 = mad(v6803, (v6802 - v4414), v4414);
    float v6814 = mad(v6803, (v6799 - v4375), v4375);
    float4 v6816 = data0.Load<float4>(v6475 + v6473);
    float v6824 = max((mad(v6814, v6814, (mad(v6812, v6812, (v6810 * v6810))))), 1.1754944e-38f);
    float v6825 = rsqrt(v6824);
    float v6826 = v6814 * v6825;
    uint v6827 = asuint(v6816.x);
    float v6830 = v6810 * v6825;
    float v6831 = v6812 * v6825;
    float v6985, v6986, v6987;
    if ((v6827 & 1u) == 0u) {
        v6985 = v6804;
        v6986 = v6805;
        v6987 = v6806;
    } else {
        uint v6833 = rawShifts & 12u;
        uint2 v6835 = stream129.Load2(1492u + v6833);
#ifdef GBUFFER_EXTENDED
        float v6850 = asfloat(v6827 & 0xfffffffeu);
        float v6843 = 1.5259022e-06f * (float(asint(v6835.y & 65535u)));
        float v6846 = 3.051851e-06f * (float(asint((v6835.y >> 16u) & 32767u)));
        float v6847 = max(v6846, v6843);
        float v6858 = ((0.0f > ((abs(input.t12.z - v6816.y)) - v6847)) ? 1.0f : 0.0f) + ((0.0f > ((abs(input.t12.z - v6850)) - v6847)) ? 1.0f : 0.0f);
        float v6980, v6981, v6982;
        if (0.0f < v6858) {
            uint v6863 = descriptors.Load(v4378 + 440u);
            Texture2D<float4> v6868 = ResourceDescriptorHeap[(min((v6863 & 0xfffffffu), 0xf423fu))];
            uint4 v6869 = dimensions(v6868);
            uint v6874 = v6869.x - 1u;
            uint v6876 = ((v6874 >> 2u) & 16383u) | ((v6869.y - 1u) << 14u);
            float v10055 = 100.0f * input.t12.y;
            precise float v10056 = 1.0f / (float(asint(((v6876 >> 14u) & 65535u) + 1u)));
            precise float v10057 = v10055 * v10056;
            float v10058 = (v10055 == 0.0f) ? 0.0f : v10057;
            float v6881 = 100.0f * input.t12.x;
            precise float v6886 = 1.0f / (float(asint((((v6874 & 3u) | (v6876 << 2u)) & 65535u) + 1u)));
            precise float v6887 = v6881 * v6886;
            float4 v10059 = v6868.SampleLevel(samp1, float2(((v6881 == 0.0f) ? 0.0f : v6887), v10058), 0.0f);
            float v6901 = mad(0.02f, v10059.x, (-0.01f + input.t12.z));
#else
        float v6843 = 1.5259022e-06f * (float(asint(v6835.y & 65535u)));
        float v6846 = 3.051851e-06f * (float(asint((v6835.y >> 16u) & 32767u)));
        float v6847 = max(v6846, v6843);
        float v6850 = asfloat(v6827 & 0xfffffffeu);
        float v6858 = ((0.0f > ((abs(input.t9.z - v6816.y)) - v6847)) ? 1.0f : 0.0f) + ((0.0f > ((abs(input.t9.z - v6850)) - v6847)) ? 1.0f : 0.0f);
        float v6980, v6981, v6982;
        if (0.0f < v6858) {
            uint v6863 = descriptors.Load(v4378 + 440u);
            Texture2D<float4> v6868 = ResourceDescriptorHeap[(min((v6863 & 0xfffffffu), 0xf423fu))];
            uint4 v6869 = dimensions(v6868);
            uint v6874 = v6869.x - 1u;
            uint v6876 = ((v6874 >> 2u) & 16383u) | ((v6869.y - 1u) << 14u);
            float v6881 = 100.0f * input.t9.x;
            precise float v6886 = 1.0f / (float(asint((((v6874 & 3u) | (v6876 << 2u)) & 65535u) + 1u)));
            precise float v6887 = v6881 * v6886;
            float v6888 = (v6881 == 0.0f) ? 0.0f : v6887;
            float v6890 = 100.0f * input.t9.y;
            precise float v6895 = 1.0f / (float(asint(((v6876 >> 14u) & 65535u) + 1u)));
            precise float v6896 = v6890 * v6895;
            float4 v6898 = v6868.SampleLevel(samp1, float2(v6888, ((v6890 == 0.0f) ? 0.0f : v6896)), 0.0f);
            float v6901 = mad(0.02f, v6898.x, (-0.01f + input.t9.z));
#endif
            float v6902 = v6816.z - v6816.w;
            float v6906 = 1.5259022e-05f * (float(asint(v6835.x & 65535u)));
            float v6909 = 3.051851e-05f * (float(asint((v6835.x >> 16u) & 32767u)));
            float v6934;
            if (0.0f >= v6902) {
                v6934 = 0.0f;
            } else {
                float v6911 = v6901 - v6850;
                float v6916 = v6902 - v6909;
                precise float v6918 = 1.0f / v6906;
                precise float v6919 = v6916 * v6918;
                float v6921 = abs(v6911);
                precise float v6923 = 1.0f / (mad(((0.0f < v6911) ? 0.0f : 1.0f), (v6846 - v6843), v6843));
#endif
                precise float v6924 = v6921 * v6923;
                float v6927 = 1.0f - (saturate((v6921 == 0.0f) ? 0.0f : v6924));
                float v6931 = ((v6927 * v6927) * (saturate((v6916 == 0.0f) ? 0.0f : v6919))) * v6927;
                v6934 = v6931;
            }
            float v6960;
            if (v6816.y >= 1.0f) {
                v6960 = 0.0f;
            } else {
                float v6937 = v6901 - v6816.y;
#ifdef GBUFFER_DIRECT
                precise float v6949 = 1.0f / v6906;
                precise float v6944 = 1.0f / (mad(((0.0f < v6937) ? 0.0f : 1.0f), (v6846 - v6843), v6843));
                float v6942 = abs(v6937);
                precise float v6945 = v6942 * v6944;
                float v6947 = v6816.w - v6909;
                precise float v6950 = v6947 * v6949;
                float v6953 = 1.0f - (saturate((v6942 == 0.0f) ? 0.0f : v6945));
                float v6957 = ((v6953 * v6953) * (saturate((v6947 == 0.0f) ? 0.0f : v6950))) * v6953;
                v6960 = v6957;
            }
            float v6964 = data2.Load<float>((v6475 + 104u) + v10600);
            float3 v6967 = stream128.Load<float3>(884u + v10625);
#else
#ifdef GBUFFER_EXTENDED
                float v10060 = v6816.w - v6909;
                precise float v10061 = 1.0f / v6906;
                precise float v10062 = v10060 * v10061;
                float v6942 = abs(v6937);
                precise float v6944 = 1.0f / (mad(((0.0f < v6937) ? 0.0f : 1.0f), (v6846 - v6843), v6843));
                precise float v6945 = v6942 * v6944;
                float v6953 = 1.0f - (saturate((v6942 == 0.0f) ? 0.0f : v6945));
                v6960 = (((v6953 * v6953) * saturate((v10060 == 0.0f) ? 0.0f : v10062)) * v6953);
#else
                float v6942 = abs(v6937);
                precise float v6944 = 1.0f / (mad(((0.0f < v6937) ? 0.0f : 1.0f), (v6846 - v6843), v6843));
                precise float v6945 = v6942 * v6944;
                float v6947 = v6816.w - v6909;
                precise float v6949 = 1.0f / v6906;
                precise float v6950 = v6947 * v6949;
                float v6953 = 1.0f - (saturate((v6942 == 0.0f) ? 0.0f : v6945));
                float v6957 = ((v6953 * v6953) * (saturate((v6947 == 0.0f) ? 0.0f : v6950))) * v6953;
                v6960 = v6957;
#endif
            }
            float v6964 = data0.Load<float>((v6475 + 104u) + v6473);
            float3 v6967 = stream129.Load<float3>(884u + v6833);
#endif
            float v6972 = v6964 * (0.1f * max(v6934, v6960));
            v6980 = (mad((v6967.y - v6804), v6972, v6804));
            v6981 = (mad((v6967.z - v6805), v6972, v6805));
            v6982 = (mad((v6967.x - v6806), v6972, v6806));
        } else {
            v6980 = v6804;
            v6981 = v6805;
            v6982 = v6806;
        }
        v6985 = v6980;
        v6986 = v6981;
        v6987 = v6982;
    }
#ifdef GBUFFER_DIRECT
    uint v10627 = rawShifts & 12u;
    uint v7059;
    float v7060, v7061, v7062, v7063, v7064, v7065, v7066;
    if (v3987 < v6800) {
        float v7025 = sqrt(v6987);
        float v7030 = sqrt(v6985);
        float v7035 = sqrt(v6986);
        uint v10628 = data0.Load((min((3648u + (v52.w + (4u | v1438))), v10074)) + v10073);
        uint v7023 = data0.Load((min((3648u + (v52.w + (8u | v1438))), v10074)) + v10073);
        float v7042 = 0.003921569f * (float((v7023 >> 8u) & 255u));
        float v7048 = 0.003921569f * (float((v7023 >> 16u) & 255u));
        v7059 = 8u;
        v7060 = (0.003921569f * (float(v7023 & 255u)));
        v7061 = ((mad(mad(0.003921569f, (float((v10628 >> 16u) & 255u)), -v7035), v7042, v7035)) * v6800);
        v7062 = ((mad(mad(0.003921569f, (float((v10628 >> 8u) & 255u)), -v7030), v7042, v7030)) * v6800);
        v7063 = ((mad(mad(0.003921569f, (float(v10628 & 255u)), -v7025), v7042, v7025)) * v6800);
        v7064 = (v7048 * v6985);
        v7065 = (v7048 * v6986);
        v7066 = (v7048 * v6987);
    } else {
        float v6995 = stream129.Load<float>(308u + v10627);
        v7059 = 0u;
        v7060 = v6995;
        v7061 = 0.0f;
        v7062 = 0.0f;
        v7063 = 0.0f;
        v7064 = v6985;
        v7065 = v6986;
        v7066 = v6987;
    }
    float v10629 = mad(0.04f, v10296, 0.04f);
    float v7069 = data2.Load<float>((v6475 + 32u) + v10600);
    uint v10630 = (rawShifts & 3u) << 2u;
    float4 v7073 = stream128.Load<float4>(312u + v10630);
    float v7096 = v7069 * v7066;
    precise float v7080 = v7073.y - v7073.x;
    float v7079 = input.pos.w - v7073.x;
    precise float v7081 = 1.0f / v7080;
    uint v7083 = asuint(v7081);
    float v7094 = 1.0f - (sqrt(abs(v7073.z)));
    float v7091 = v7069 * v7064;
    float v7086 = v7069 * v7065;
    float v7090 = (v7079 == 0.0f) ? 0.0f : ((asfloat(isinf(v7081) ? (0x7fffffffu & v7083) : v7083)) * v7079);
    float v7101;
    if (v7073.z > 0.0f) {
        precise float v7099 = 1.0f / v7094;
        v7101 = v7099;
    } else {
        v7101 = v7094;
    }
    float v7102 = saturate(v7090);
    precise float v7104 = (v7073.w - v7102) * v7101;
    bool v10631 = v7073.w > v7102;
    float v7105 = v7073.w * v7102;
    precise float v7108 = 1.0f / (v7104 + v7102);
    precise float v7109 = v7105 * v7108;
    precise float v7116 = 1.0f / ((1.000001f - v7102) - v7104);
    float v10632 = v10631 ? ((v7105 == 0.0f) ? 0.0f : v7109) : (mad(((1.0f - v7073.w) * (-1.0f + v7102)), v7116, 1.0f));
    float v7129 = mad(input.t4.z, input.t4.z, (mad(input.t4.x, input.t4.x, (input.t4.y * input.t4.y))));
    float v10633 = stream128.Load<float>(308u + v10630);
    float v7305 = min(1.0f, input.t1.w);
    float v7131 = rsqrt(max(v7129, 1.1754944e-38f));
    float v7307 = saturate(2.5f * v7305);
    float v10634 = stream128.Load<float>(304u + v10630);
    float v7300 = stream128.Load<float>(1488u + v10630);
    float v7138 = mad(input.t1.x, (-(input.t4.x * v7131)), (-(input.t1.y * (input.t4.y * v7131))));
    float v10635 = max(0.17364f, (mad((-input.t1.z), (input.t4.z * v7131), v7138)));
    float v7312 = v7300 * ((mad(mad(v7307, -0.23f, 0.36f), v7307, 0.57f)) * v7307);
    float v7313 = data0.Load<float>(v10073 + min(v52.w + 3660u + layerOffset(layerIndex), 0x7fffffc0u - v10073));
    float v7145 = (mad((v10633 - v10634), saturate(v10632), v10634)) * (-0.49411765f + v10599);
    float v7470, v7471, v7472;
    if (0.0f < v7312) {
        float v7318 = saturate(v7313 + 1.0f);
        uint4 v7320 = cb128[0u + zero];
        if ((v7320.z & 0x4000000u) == 0u) {
            precise float v10638 = 1.0f / (v10634 * -0.5f);
            uint2 v7423 = stream129.Load2(440u + v10627);
            uint v7427 = stream129.Load(376u + v10627);
            float2 v10639 = stream129.Load<float2>(416u + v10627);
            float v10640 = saturate(1.25f * (mad(max(-v7145, 0.0f), v10638, 1.0f)));
            float v10641 = mad(0.0721f, v7086, mad(0.2125f, v7096, (0.7154f * v7091)));
            float v10642 = f16tof32(v7423.y);
            precise float v7454 = (f16tof32(v7423.y >> 16u)) - v10642;
            float v7433 = f16tof32(v7427);
            float v7441 = f16tof32(v7423.x >> 16u);
            precise float v7455 = 1.0f / v7454;
            uint v7457 = asuint(v7455);
            float v7449 = (saturate((mad((1.0f - v7433), v10640, v7433)) * v7312)) - v10642;
            float v10643 = mad((mad(v10641, (v10639.x - v10639.y), (v10639.y - v7441))), v7318, (v7441 + -1.0f));
            float v7463 = (v7449 == 0.0f) ? 0.0f : ((asfloat(isinf(v7455) ? (0x7fffffffu & v7457) : v7457)) * v7449);
            float v7465 = mad(saturate(v7463), v10643, 1.0f);
            v7470 = (v7465 * v7091);
            v7471 = (v7465 * v7096);
            v7472 = (v7465 * v7086);
        } else {
            float v7331 = saturate(1.333333f * (-0.1f + v7305));
            uint v7327 = data2.Load((v6475 + 128u) + v10600);
            float v7334 = (mad(mad(v7331, 0.25f, -1.02f), v7331, 1.5f)) * v7331;
            float4 v7338 = stream129.Load<float4>(452u + v10627);
            float v7344 = float(v7327 & 255u);
            uint v10636 = (v7327 >> 16u) & 255u;
#else
    uint v7059;
    float v7060, v7061, v7062, v7063, v7064, v7065, v7066;
#ifdef GBUFFER_EXTENDED
    if (v3987 < v6801) {
        uint v6998 = descriptors.Load(v4379);
        uint v7004 = buf(v6998).base;
        uint v7005 = 0x7fffffc0u - v7004;
        ByteAddressBuffer v7015 = ResourceDescriptorHeap[buf(v6998).slot];
        uint v7016 = v7015.Load((min((3648u + (v52.w + (4u | v1436))), v7005)) + v7004);
        uint v7023 = v7015.Load((min((3648u + (v52.w + (8u | v1436))), v7005)) + v7004);
        float v7025 = sqrt(v6987);
        float v7034 = mad(0.003921569f, (float(v7016 & 255u)), -v7025);
        float v7030 = sqrt(v6985);
        float v7035 = sqrt(v6986);
        float v7042 = 0.003921569f * (float((v7023 >> 8u) & 255u));
        float v7045 = mad((mad(0.003921569f, (float((v7016 >> 16u) & 255u)), -v7035)), v7042, v7035);
        float v7048 = 0.003921569f * (float((v7023 >> 16u) & 255u));
        float v10063 = mad((mad(0.003921569f, (float((v7016 >> 8u) & 255u)), -v7030)), v7042, v7030) * v6801;
        v7059 = 8u;
        v7060 = (0.003921569f * (float(v7023 & 255u)));
        v7061 = (v7045 * v6801);
        v7062 = v10063;
        v7063 = (mad(v7034, v7042, v7025) * v6801);
#else
    if (v3987 < v6800) {
        uint v6998 = descriptors.Load(v4379);
        uint v7004 = buf(v6998).base;
        uint v7005 = 0x7fffffc0u - v7004;
        ByteAddressBuffer v7015 = ResourceDescriptorHeap[buf(v6998).slot];
        uint v7016 = v7015.Load((min((3648u + (v52.w + (4u | v1436))), v7005)) + v7004);
        uint v7023 = v7015.Load((min((3648u + (v52.w + (8u | v1436))), v7005)) + v7004);
        float v7025 = sqrt(v6987);
        float v7030 = sqrt(v6985);
        float v7034 = mad(0.003921569f, (float((v7016 >> 8u) & 255u)), -v7030);
        float v7035 = sqrt(v6986);
        float v7042 = 0.003921569f * (float((v7023 >> 8u) & 255u));
        float v7045 = mad((mad(0.003921569f, (float((v7016 >> 16u) & 255u)), -v7035)), v7042, v7035);
        float v7048 = 0.003921569f * (float((v7023 >> 16u) & 255u));
        float v7051 = mad((mad(0.003921569f, (float(v7016 & 255u)), -v7025)), v7042, v7025) * v6800;
        v7059 = 8u;
        v7060 = (0.003921569f * (float(v7023 & 255u)));
        v7061 = (v7045 * v6800);
        v7062 = (mad(v7034, v7042, v7030) * v6800);
        v7063 = v7051;
#endif
        v7064 = (v7048 * v6985);
        v7065 = (v7048 * v6986);
        v7066 = (v7048 * v6987);
    } else {
        float v6995 = stream128.Load<float>(308u + ((rawShifts & 3u) << 2u));
        v7059 = 0u;
        v7060 = v6995;
        v7061 = 0.0f;
        v7062 = 0.0f;
        v7063 = 0.0f;
        v7064 = v6985;
        v7065 = v6986;
        v7066 = v6987;
    }
    float v7069 = data0.Load<float>((v6475 + 32u) + v6473);
    uint v7071 = rawShifts & 12u;
    float4 v7073 = stream129.Load<float4>(312u + v7071);
    float v7079 = input.pos.w - v7073.x;
    precise float v7080 = v7073.y - v7073.x;
    precise float v7081 = 1.0f / v7080;
    uint v7083 = asuint(v7081);
    float v7086 = v7069 * v7065;
    float v7090 = (v7079 == 0.0f) ? 0.0f : ((asfloat(isinf(v7081) ? (0x7fffffffu & v7083) : v7083)) * v7079);
    float v7091 = v7069 * v7064;
    float v7094 = 1.0f - (sqrt(abs(v7073.z)));
    float v7096 = v7069 * v7066;
    float v7101;
    if (v7073.z > 0.0f) {
        precise float v7099 = 1.0f / v7094;
        v7101 = v7099;
    } else {
        v7101 = v7094;
    }
    float v7102 = saturate(v7090);
    precise float v7104 = (v7073.w - v7102) * v7101;
    float v7105 = v7073.w * v7102;
    precise float v7108 = 1.0f / (v7104 + v7102);
    precise float v7109 = v7105 * v7108;
    precise float v7116 = 1.0f / ((1.000001f - v7102) - v7104);
    float v7119 = (v7073.w > v7102) ? ((v7105 == 0.0f) ? 0.0f : v7109) : (mad(((1.0f - v7073.w) * (-1.0f + v7102)), v7116, 1.0f));
    float2 v7121 = stream129.Load<float2>(v7071 + 304u);
    float v7129 = mad(input.t4.z, input.t4.z, (mad(input.t4.x, input.t4.x, (input.t4.y * input.t4.y))));
    float v7131 = rsqrt(max(v7129, 1.1754944e-38f));
    float v7138 = mad(input.t1.x, (-(input.t4.x * v7131)), (-(input.t1.y * (input.t4.y * v7131))));
    float v7140 = mad((-input.t1.z), (input.t4.z * v7131), v7138);
    float v7145 = (mad((v7121.y - v7121.x), saturate(v7119), v7121.x)) * (-0.49411765f + v6471);
    float v7243;
#ifdef GBUFFER_EXTENDED
    if (1.0f > input.t1.w) {
        uint v7153 = data0.Load((v6475 + 408u) + v6473);
        uint v10064 = v7153 >> 16u;
        float v7156 = f16tof32(v10064);
#else
    if (f16tof32(15360u) > input.t1.w) {
        uint v7153 = data0.Load((v6475 + 408u) + v6473);
        float v7156 = f16tof32(v7153 >> 16u);
#endif
        if (0.001f >= v7156) {
            v7243 = input.t1.w;
        } else {
            uint v7160 = (rawShifts & 3u) << 2u;
            uint v7162 = stream128.Load(532u + v7160);
            float v7239;
            if ((v7162 & 4u) == 0u) {
                v7239 = 0.0f;
            } else {
                uint v7168 = stream128.Load(492u + v7160);
                float v7171 = f16tof32(v7168 >> 16u);
                precise float v7172 = v7171 * v7171;
                precise float v7174 = v7171 + 1.0f;
                precise float v7176 = 1.0f / mad(v7174, v7174, -v7172);
                uint v7178 = asuint(v7176);
                float v7185 = mad((-(asfloat(isinf(v7176) ? (0x7fffffffu & v7178) : v7178))), mad(-v7171, v7171, v7129), 1.0f);
                float v7186 = saturate(v7185);
                float v7236;
                if (0.001f < v7186) {
                    uint2 v7191 = stream128.Load2(480u + v7160);
                    uint v7195 = stream129.Load(1812u + v7071);
                    float v7198 = f16tof32(v7191.y >> 16u);
                    float v7199 = f16tof32(v7191.x);
                    float v7200 = mad(v7199, input.t0.y, v7198);
                    float v7202 = mad(v7199, input.t0.x, v7198);
                    float v7218;
                    if (v7195 == v32.x) {
                        float4 v7215 = data8.SampleLevel(samp1, float2(v7202, v7200), 0.0f);
                        v7218 = v7215.x;
                    } else {
                        float4 v7206 = data5.SampleLevel(samp1, float2(v7202, v7200), 0.0f);
                        v7218 = (mad(f16tof32(v7153), (v7206.x - v7206.w), v7206.w));
                    }
                    uint v7222 = stream128.Load(504u + v7160);
                    float v7228 = 20.0f * (mad((0.50392157f - (f16tof32(v7222 >> 16u))), v7156, -0.05f));
#ifdef GBUFFER_EXTENDED
                    float v7234 = (((v7186 * f16tof32(v10064)) * v7218) * saturate(v7228)) * (saturate(10.000001f * (0.5f + input.t1.z)));
#else
                    float v7234 = (((v7186 * v7156) * v7218) * saturate(v7228)) * (saturate(10.000001f * (0.5f + input.t1.z)));
#endif
                    v7236 = v7234;
                } else {
                    v7236 = 0.0f;
                }
                v7239 = v7236;
            }
            v7243 = max(v7239, input.t1.w);
        }
    } else {
        v7243 = input.t1.w;
    }
#ifdef GBUFFER_EXTENDED
    float v7300 = stream129.Load<float>(1488u + v7071);
    float v7305 = min(1.0f, v7243);
    float v7307 = saturate(2.5f * v7305);
    float v7312 = v7300 * ((mad(mad(v7307, -0.23f, 0.36f), v7307, 0.57f)) * v7307);
#else
    uint v7244 = descriptors.Load(v4379);
    uint v7250 = buf(v7244).base;
    ByteAddressBuffer v7259 = ResourceDescriptorHeap[buf(v7244).slot];
    float v7300 = stream129.Load<float>(1488u + v7071);
    float v7305 = min(1.0f, v7243);
    float v7307 = saturate(2.5f * v7305);
    float v7312 = v7300 * ((mad(mad(v7307, -0.23f, 0.36f), v7307, 0.57f)) * v7307);
    float v7313 = v7259.Load<float>(v7250 + min(v52.w + 3660u + layerOffset(layerIndex), 0x7fffffc0u - v7250));
#endif
    float v7470, v7471, v7472;
    if (0.0f < v7312) {
        float v7318 = saturate(v7313 + 1.0f);
        uint4 v7320 = cb128[0u + zero];
        if ((v7320.z & 0x4000000u) == 0u) {
            precise float v7416 = 1.0f / (v7121.x * -0.5f);
            float v7419 = mad(max(-v7145, 0.0f), v7416, 1.0f);
            uint v7421 = (rawShifts & 3u) << 2u;
            uint2 v7423 = stream128.Load2(440u + v7421);
            uint v7427 = stream128.Load(376u + v7421);
            float2 v7430 = stream128.Load<float2>(416u + v7421);
            float v7433 = f16tof32(v7427);
            float v7441 = f16tof32(v7423.x >> 16u);
            float v7446 = mad((mad(0.0721f, v7086, (mad(0.2125f, v7096, (0.7154f * v7091))))), (v7430.x - v7430.y), (v7430.y - v7441));
            float v7447 = saturate((mad((1.0f - v7433), (saturate(1.25f * v7419)), v7433)) * v7312);
            float v7448 = f16tof32(v7423.y);
            float v7449 = v7447 - v7448;
            precise float v7454 = (f16tof32(v7423.y >> 16u)) - v7448;
            precise float v7455 = 1.0f / v7454;
            uint v7457 = asuint(v7455);
            float v7463 = (v7449 == 0.0f) ? 0.0f : ((asfloat(isinf(v7455) ? (0x7fffffffu & v7457) : v7457)) * v7449);
            float v7465 = mad(saturate(v7463), (mad(v7446, v7318, (v7441 + -1.0f))), 1.0f);
            v7470 = (v7465 * v7091);
            v7471 = (v7465 * v7096);
            v7472 = (v7465 * v7086);
        } else {
            uint v7327 = data0.Load((v6475 + 128u) + v6473);
            float v7331 = saturate(1.333333f * (-0.1f + v7305));
            float v7334 = (mad(mad(v7331, 0.25f, -1.02f), v7331, 1.5f)) * v7331;
            float4 v7338 = stream128.Load<float4>(452u + ((rawShifts & 3u) << 2u));
            float v7344 = float(v7327 & 255u);
#endif
            float v7355;
            if (0.04045f < (0.003921569f * v7344)) {
                precise float v7352 = 2.4f * (log2(mad(v7344, 0.003717127f, 0.052132703f)));
                v7355 = exp2(v7352);
            } else {
                v7355 = (0.000303527f * v7344);
            }
            float v7357 = float((v7327 >> 8u) & 255u);
            float v7368;
            if (0.04045f < (0.003921569f * v7357)) {
                precise float v7365 = 2.4f * (log2(mad(v7357, 0.003717127f, 0.052132703f)));
                v7368 = exp2(v7365);
            } else {
                v7368 = (0.000303527f * v7357);
            }
#ifdef GBUFFER_DIRECT
            float v7370 = float(v10636);
            float v7381;
            if (0.04045f < (0.003921569f * v7370)) {
                precise float v7378 = 2.4f * (log2(mad(v7370, 0.003717127f, 0.052132703f)));
                v7381 = exp2(v7378);
            } else {
                v7381 = (0.000303527f * v7370);
            }
            float v7399 = v7334 - v7338.w;
            float4 v10637 = data10.Sample(samp2, float2(input.t0.x, input.t0.y));
            precise float v7386 = v7338.z - v7338.w;
            float v7392 = mad((mad(0.0721f, v7086, (mad(0.2125f, v7096, (0.7154f * v7091))))), (v7338.x - v7338.y), (v7338.y + -1.0f));
            precise float v7394 = 1.0f / v7386;
            uint v7396 = asuint(v7394);
            float v7403 = (v7399 == 0.0f) ? 0.0f : ((asfloat(isinf(v7394) ? (0x7fffffffu & v7396) : v7396)) * v7399);
            precise float v7408 = v7086 - v7381;
            precise float v7410 = v7091 - v7368;
            float v7407 = (mad((v7392 * v7318), saturate(v7403), 1.0f)) * (1.0f - v10637.x);
            precise float v7412 = v7096 - v7355;
            v7470 = mad(v7407, v7410, v7368);
            v7471 = mad(v7407, v7412, v7355);
            v7472 = mad(v7407, v7408, v7381);
        }
    } else {
        v7470 = v7091;
        v7471 = v7096;
        v7472 = v7086;
    }
    float v7476 = saturate(v10104);
    bool v7474 = abs(v4002) > 0.0f;
    uint v7478 = v7474 ? asuint(v5423) : asuint(v7476);
    uint v10644 = data2.Load((v6475 + 372u) + v10600);
    uint v7486 = stream129.Load(504u + v10627);
    uint v7489 = stream128.Load(1520u + v10630);
    float2 v7496 = stream132.Load<float2>(68u + ((rawShifts >> 6u) & 12u));
    float v7502 = (0.50392157f - (f16tof32(v7486 >> 16u))) * v7305;
    float v7505 = float((v7489 + 19u) & 63u);
    float v7511 = mad(0.06711056f, mad(5.588238f, v7505, input.pos.x), (0.00583715f * mad(5.588238f, v7505, input.pos.y)));
    float v7512 = frac(v7511);
    float v7516 = frac(52.982918f * ((v7512 >= 1.0f) ? 0.99999994f : v7512));
    float v7518 = (v7516 >= 1.0f) ? 0.99999994f : v7516;
    precise float v7522 = 1.0f / input.t13.z;
    precise float v7523 = input.t13.x * v7522;
    float v7524 = (input.t13.x == 0.0f) ? 0.0f : v7523;
    precise float v7527 = input.t13.y * v7522;
    float v7528 = (input.t13.y == 0.0f) ? 0.0f : v7527;
#else
            float v7370 = float((v7327 >> 16u) & 255u);
            float v7381;
            if (0.04045f < (0.003921569f * v7370)) {
                precise float v7378 = 2.4f * (log2(mad(v7370, 0.003717127f, 0.052132703f)));
                v7381 = exp2(v7378);
            } else {
                v7381 = (0.000303527f * v7370);
            }
            float4 v7384 = data9.Sample(samp2, float2(input.t0.x, input.t0.y));
            precise float v7386 = v7338.z - v7338.w;
            float v7392 = mad((mad(0.0721f, v7086, (mad(0.2125f, v7096, (0.7154f * v7091))))), (v7338.x - v7338.y), (v7338.y + -1.0f));
            precise float v7394 = 1.0f / v7386;
            uint v7396 = asuint(v7394);
            float v7399 = v7334 - v7338.w;
            float v7403 = (v7399 == 0.0f) ? 0.0f : ((asfloat(isinf(v7394) ? (0x7fffffffu & v7396) : v7396)) * v7399);
            float v7407 = (mad((v7392 * v7318), saturate(v7403), 1.0f)) * (1.0f - v7384.x);
#ifdef GBUFFER_EXTENDED
            precise float v7408 = v7091 - v7368;
            precise float v7410 = v7086 - v7381;
            precise float v7412 = v7096 - v7355;
            v7470 = mad(v7407, v7408, v7368);
            v7471 = mad(v7407, v7412, v7355);
            v7472 = mad(v7407, v7410, v7381);
#else
            precise float v7408 = v7086 - v7381;
            precise float v7410 = v7091 - v7368;
            precise float v7412 = v7096 - v7355;
            v7470 = mad(v7407, v7410, v7368);
            v7471 = mad(v7407, v7412, v7355);
            v7472 = mad(v7407, v7408, v7381);
#endif
        }
    } else {
        v7470 = v7091;
        v7471 = v7096;
        v7472 = v7086;
    }
    bool v7474 = abs(v4002) > 0.0f;
    float v7476 = saturate(v1598);
    uint v7478 = v7474 ? asuint(v5423) : asuint(v7476);
    uint v7481 = data0.Load((v6475 + 372u) + v6473);
    uint v7486 = stream128.Load(504u + ((rawShifts & 3u) << 2u));
    uint v7489 = stream129.Load(1520u + v7071);
    float2 v7496 = stream132.Load<float2>(68u + ((rawShifts >> 6u) & 12u));
    float v7502 = (0.50392157f - (f16tof32(v7486 >> 16u))) * v7305;
    float v7505 = float((v7489 + 19u) & 63u);
    float v7511 = mad(0.06711056f, mad(5.588238f, v7505, input.pos.x), (0.00583715f * mad(5.588238f, v7505, input.pos.y)));
    float v7512 = frac(v7511);
    float v7516 = frac(52.982918f * ((v7512 >= 1.0f) ? 0.99999994f : v7512));
    float v7518 = (v7516 >= 1.0f) ? 0.99999994f : v7516;
#ifdef GBUFFER_EXTENDED
    precise float v10065 = 1.0f / input.t16.x;
    precise float v10066 = input.t14.x * v10065;
    float v7524 = (input.t14.x == 0.0f) ? 0.0f : v10066;
    precise float v10067 = input.t15.x * v10065;
    float v7528 = (input.t15.x == 0.0f) ? 0.0f : v10067;
#else
    precise float v7522 = 1.0f / input.t13.z;
    precise float v7523 = input.t13.x * v7522;
    float v7524 = (input.t13.x == 0.0f) ? 0.0f : v7523;
    precise float v7527 = input.t13.y * v7522;
    float v7528 = (input.t13.y == 0.0f) ? 0.0f : v7527;
#endif
#endif
    uint v7529 = QuadReadAcrossX(v7478);
    float v7532 = asfloat(v7529) + (v7474 ? v5423 : v7476);
    uint v7534 = QuadReadAcrossY(asuint(v7532));
    float v7536 = v7532 + asfloat(v7534);
    float4 v7538 = cb129[4u + zero];
    float v7594, v7595;
    if (v7538.w <= 0.0f) {
        v7594 = v6798;
        v7595 = v7060;
    } else {
        uint v7542 = asuint(v6830);
        uint v7546 = asuint(v6831);
        uint v7550 = asuint(v6826);
#ifdef GBUFFER_DIRECT
        float v7567 = ddx_coarse(asfloat(v7546));
        float v7556 = ddy_coarse(asfloat(v7546));
        float v7558 = stream128.Load<float>(1568u + v10630);
        float v7570 = ddx_coarse(asfloat(v7542));
        float v7562 = ddy_coarse(asfloat(v7542));
        float v7575 = ddx_coarse(asfloat(v7550));
        float v7565 = ddy_coarse(asfloat(v7550));
        float v7578 = (mad(v7565, v7565, (mad(v7562, v7562, (v7556 * v7556))))) + (mad(v7575, v7575, (mad(v7570, v7570, (v7567 * v7567)))));
        float v7584 = sqrt(min(0.18f, (((v7538.w * 0.15915494f) * v7578) * (v7558 + 1.0f))));
        bool v7587 = 8u == v7059;
        v7594 = (v7587 ? v6798 : (saturate(v7584 + v6798)));
        v7595 = (v7587 ? (saturate(v7584 + v7060)) : v7060);
    }
    float v7665 = saturate(v10629);
    float v10645 = v7496.x * 0.5f;
    float v10646 = v7496.y * 0.5f;
    bool v7619 = 0.0f < v7536;
    float v10647 = 1.0f - v7594;
    float v7599 = v7524 - input.pos.x;
    float v7600 = v7528 - input.pos.y;
    bool v7621 = 8u == v7059;
    uint v10648 = (v10644 != 0u) ? 32u : 0u;
    bool v10649 = 0u != v7059;
    precise float v7611 = 1.0f / ((abs(v6831) + abs(v6830)) + abs(v6826));
    float v10650 = v7621 ? v7062 : 0.0f;
    float v10651 = v7621 ? v7061 : 0.0f;
    float v10652 = v7621 ? v7595 : 0.0f;
    float v10653 = max(max(v7471, v7470), v7472);
    precise float v7616 = 1.0f / ((2.879521f * v10635) * v10633);
    float v10654 = saturate(1.0f - v6465);
    float2 v7607 = stream128.Load<float2>(1728u + v10630);
    precise float v7613 = v6826 * -v7611;
    uint v7653 = asuint(saturate((v6826 == 0.0f) ? 0.0f : v7613));
    float v10655 = mad(v7518, 0.007843138f, -0.003921569f);
    bool v10656 = 0u == v7059;
    float v10657 = v7621 ? v7063 : 0.0f;
    precise float v7617 = v7145 * v7616;
    float v7618 = (v7145 == 0.0f) ? 0.0f : v7617;
    uint v10658 = asuint(v7618);
    float v10659 = saturate(v10655 + v7502);
    uint v7622 = v7621 ? 7u : (v7619 ? 5u : 0u);
    precise float v7624 = v6830 * v7611;
    float v7625 = (v6830 == 0.0f) ? 0.0f : v7624;
    float v10660 = v10654 * v7471;
    float v10661 = v10654 * v7470;
    float v10662 = v10654 * v7472;
    precise float v7639 = v7607.y - v7607.x;
    float v7632 = v10653 - v7607.x;
    float v10663 = 0.003921569f * (float(v10072.x & 255u));
    float v10664 = 0.003921569f * (float((v10072.x >> 8u) & 255u));
    uint v10665 = v7619 ? v7478 : (v10656 ? (asuint(mad(v7313, 0.5f, 0.5f))) : 0u);
    precise float v7640 = 1.0f / v7639;
    uint v7642 = asuint(v7640);
    float v7635 = v7599 + v10645;
    precise float v10666 = v6831 * v7611;
    float v10667 = (v6831 == 0.0f) ? 0.0f : v10666;
    bool v10668 = 0u == v7622;
    float v10669 = float(v10648 | v7622);
    float v7646 = v7600 + v10646;
    float v7650 = (v7632 == 0.0f) ? 0.0f : ((asfloat(isinf(v7640) ? (0x7fffffffu & v7642) : v7642)) * v7632);
    uint v7654 = v7653 ^ 0x80000000u;
    float v7663 = -saturate(v7650);
    float v7666 = mad(v7663, v7665, 1.0f);
    float v10670 = mad(2047.5f, (mad(v6830, v7611, (asfloat((0.0f <= v7625) ? v7653 : v7654)))), 2047.5f);
    float v7676 = mad((-mad(v7663, v7665, v7472)), v6465, v7666);
    float v10671 = sqrt(mad(v6465, -mad(v7663, v7665, v7471), v7666));
    float v10672 = 0.003921569f * v10669;
    uint v7698 = uint(v10670);
    float v10673 = mad((asfloat((0x80000000u & v10658) | (0x7fffffffu & (asuint(sqrt(abs(v7618))))))), 0.5f, 0.5f);
    uint v10674 = uint(mad(2047.5f, (mad(v6831, v7611, (asfloat((0.0f <= v10667) ? v7653 : v7654)))), 2047.5f));
    float v10675 = sqrt(mad(v6465, (-mad(v7663, v7665, v7470)), v7666));
    uint v7680 = (v10668 && v10649) ? 0x3f000000u : v10665;
    float v10676 = saturate(saturate(v10673) + v10655);

    // Keep the packed material bits and per-target rounding in form-0 order.
    output.rt0.x = v10660;
    output.rt0.y = v10661;
    output.rt0.z = v10662;
    output.rt0.w = v10672;
    uint v7705 = (v10674 << 12u) | v7698;
    output.rt1.x = v10647;
    output.rt1.y = (0.003921569f * (float(v7698 & 255u)));
    output.rt1.z = (0.003921569f * (float((v7705 >> 8u) & 255u)));
    output.rt1.w = (0.003921569f * (float((v7705 >> 16u) & 255u)));
    output.rt2.x = (sqrt(1.0f - v10671));
    output.rt2.y = (sqrt(1.0f - v10675));
    output.rt2.z = sqrt(1.0f - sqrt(v7676));
    output.rt2.w = asfloat(v7680);
    output.rt3.x = v10676;
    output.rt3.y = v10659;
    output.rt3.z = v10663;
    output.rt3.w = v10664;
    output.rt4.x = v7635;
    output.rt4.y = v7646;
    output.rt5.x = v10657;
    output.rt5.y = v10650;
    output.rt5.z = v10651;
    output.rt5.w = v10652;
#else
        float v7556 = ddy_coarse(asfloat(v7542));
        float v7558 = stream129.Load<float>(1568u + v7071);
        float v7562 = ddy_coarse(asfloat(v7546));
        float v7565 = ddy_coarse(asfloat(v7550));
        float v7567 = ddx_coarse(asfloat(v7542));
        float v7570 = ddx_coarse(asfloat(v7546));
        float v7575 = ddx_coarse(asfloat(v7550));
        float v7578 = (mad(v7565, v7565, (mad(v7562, v7562, (v7556 * v7556))))) + (mad(v7575, v7575, (mad(v7570, v7570, (v7567 * v7567)))));
        float v7584 = sqrt(min(0.18f, (((v7538.w * 0.15915494f) * v7578) * (v7558 + 1.0f))));
        bool v7587 = 8u == v7059;
        v7594 = (v7587 ? v6798 : (saturate(v7584 + v6798)));
        v7595 = (v7587 ? (saturate(v7584 + v7060)) : v7060);
    }
    float v7599 = v7524 - input.pos.x;
    float v7600 = v7528 - input.pos.y;
    float2 v7607 = stream129.Load<float2>(1728u + v7071);
    precise float v7611 = 1.0f / ((abs(v6830) + abs(v6831)) + abs(v6826));
    precise float v7613 = v6826 * -v7611;
    float v7614 = (v6826 == 0.0f) ? 0.0f : v7613;
#ifdef GBUFFER_EXTENDED
    bool v7621 = 8u == v7059;
    float v10068 = v7621 ? v7062 : 0.0f;
    precise float v7616 = 1.0f / ((2.879521f * max(0.17364f, v7140)) * v7121.y);
    precise float v7617 = v7145 * v7616;
    float v7618 = (v7145 == 0.0f) ? 0.0f : v7617;
    precise float v7624 = v6831 * v7611;
    float v7625 = (v6831 == 0.0f) ? 0.0f : v7624;
    float v7632 = (max(max(v7471, v7470), v7472)) - v7607.x;
    bool v7619 = 0.0f < v7536;
    uint v7633 = v7619 ? v7478 : ((0u == v7059) ? (asuint(mad(v7313, 0.5f, 0.5f))) : 0u);
    float v7635 = v7599 + (v7496.x * 0.5f);
    precise float v7637 = v6830 * v7611;
    float v10069 = (v6830 == 0.0f) ? 0.0f : v7637;
    precise float v7639 = v7607.y - v7607.x;
    precise float v7640 = 1.0f / v7639;
    uint v7642 = asuint(v7640);
    float v7646 = v7600 + (v7496.y * 0.5f);
    float v7650 = (v7632 == 0.0f) ? 0.0f : ((asfloat(isinf(v7640) ? (0x7fffffffu & v7642) : v7642)) * v7632);
    uint v7622 = v7621 ? 7u : (v7619 ? 5u : 0u);
    uint v7680 = ((0u == v7622) && (0u != v7059)) ? 0x3f000000u : v7633;
    uint v7653 = asuint(saturate(v7614));
    uint v7654 = v7653 ^ 0x80000000u;
    float v7659 = mad(v6831, v7611, (asfloat((0.0f <= v7625) ? v7653 : v7654)));
    float v7661 = mad(v6830, v7611, (asfloat((0.0f <= v10069) ? v7653 : v7654)));
    float v7663 = -saturate(v7650);
    float v7665 = saturate(mad(0.04f, v5420, 0.04f));
    float v7666 = mad(v7663, v7665, 1.0f);
    float v7676 = mad((-mad(v7663, v7665, v7472)), v6465, v7666);
    uint v7673 = (0x80000000u & asuint(v7618)) | (0x7fffffffu & (asuint(sqrt(abs(v7618)))));
#else
    precise float v7616 = 1.0f / ((2.879521f * max(0.17364f, v7140)) * v7121.y);
    precise float v7617 = v7145 * v7616;
    float v7618 = (v7145 == 0.0f) ? 0.0f : v7617;
    bool v7619 = 0.0f < v7536;
    bool v7621 = 8u == v7059;
    uint v7622 = v7621 ? 7u : (v7619 ? 5u : 0u);
    precise float v7624 = v6831 * v7611;
    float v7625 = (v6831 == 0.0f) ? 0.0f : v7624;
    float v7632 = (max(max(v7471, v7470), v7472)) - v7607.x;
    uint v7633 = v7619 ? v7478 : ((0u == v7059) ? (asuint(mad(v7313, 0.5f, 0.5f))) : 0u);
    float v7635 = v7599 + (v7496.x * 0.5f);
    precise float v7637 = v6830 * v7611;
    precise float v7639 = v7607.y - v7607.x;
    precise float v7640 = 1.0f / v7639;
    uint v7642 = asuint(v7640);
    float v7646 = v7600 + (v7496.y * 0.5f);
    float v7650 = (v7632 == 0.0f) ? 0.0f : ((asfloat(isinf(v7640) ? (0x7fffffffu & v7642) : v7642)) * v7632);
    uint v7653 = asuint(saturate(v7614));
    uint v7654 = v7653 ^ 0x80000000u;
    float v7659 = mad(v6831, v7611, (asfloat((0.0f <= v7625) ? v7653 : v7654)));
    float v7661 = mad(v6830, v7611, (asfloat((0.0f <= ((v6830 == 0.0f) ? 0.0f : v7637)) ? v7653 : v7654)));
    float v7663 = -saturate(v7650);
    float v7665 = saturate(mad(0.04f, v5420, 0.04f));
    float v7666 = mad(v7663, v7665, 1.0f);
    uint v7673 = (0x80000000u & asuint(v7618)) | (0x7fffffffu & (asuint(sqrt(abs(v7618)))));
    float v7676 = mad((-mad(v7663, v7665, v7472)), v6465, v7666);
    uint v7680 = ((0u == v7622) && (0u != v7059)) ? 0x3f000000u : v7633;
#endif
    float v7684 = mad(v7518, 0.007843138f, -0.003921569f);
    float v7685 = (saturate(mad(asfloat(v7673), 0.5f, 0.5f))) + v7684;
    float v7687 = saturate(1.0f - v6465);

    // Keep the packed material bits and per-target rounding in form-0 order.
    output.rt0.x = (v7687 * v7471);
    output.rt0.y = (v7687 * v7470);
    output.rt0.z = (v7687 * v7472);
    output.rt0.w = (0.003921569f * (float(((v7481 != 0u) ? 32u : 0u) | v7622)));
    output.rt1.x = (1.0f - v7594);
    uint v7698 = uint(mad(2047.5f, v7659, 2047.5f));
    output.rt1.y = (0.003921569f * (float(v7698 & 255u)));
    uint v7705 = ((uint(mad(2047.5f, v7661, 2047.5f))) << 12u) | v7698;
    output.rt1.z = (0.003921569f * (float((v7705 >> 8u) & 255u)));
    output.rt1.w = (0.003921569f * (float((v7705 >> 16u) & 255u)));
    float v7717 = sqrt(1.0f - (sqrt(mad(v6465, (-mad(v7663, v7665, v7471)), v7666))));
    output.rt2.x = v7717;
    float v7723 = sqrt(1.0f - (sqrt(mad(v6465, (-mad(v7663, v7665, v7470)), v7666))));
    output.rt2.y = v7723;
    output.rt2.z = (sqrt(1.0f - sqrt(v7676)));
    output.rt2.w = asfloat(v7680);
    output.rt3.x = saturate(v7685);
    output.rt3.y = (saturate(v7684 + v7502));
    output.rt3.z = (0.003921569f * (float(v32.x & 255u)));
    output.rt3.w = (0.003921569f * (float((v32.x >> 8u) & 255u)));
    output.rt4.x = v7635;
    output.rt4.y = v7646;
    output.rt5.x = (v7621 ? v7063 : 0.0f);
#ifdef GBUFFER_EXTENDED
    output.rt5.y = v10068;
#else
    output.rt5.y = (v7621 ? v7062 : 0.0f);
#endif
    output.rt5.z = (v7621 ? v7061 : 0.0f);
    output.rt5.w = (v7621 ? v7595 : 0.0f);
#endif
    return output;
}
