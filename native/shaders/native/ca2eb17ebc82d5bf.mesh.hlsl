// BINDS: 1f074af35dc199ca
// Build: dxc -T ms_6_6 -E main -HV 2021 -O3 -Gis -Qstrip_reflect -validator-version 1.6 -WX -Fo "$env:TEMP\ca2eb17ebc82d5bf.mesh.obj" ca2eb17ebc82d5bf.mesh.hlsl
/*
Finish in x64 Developer PowerShell from shaders/native with SDK 10.0.26100.0 x64
dxc on PATH. Run the Build line first. As in build_gbuffer.py, restore contraction
only for explicit FMad and put TEXCOORD9 in 6.w. DXC omits empty PSG1. Insert it
before validation in a temporary copy of the SDK assembler driver.

$stem = "$env:TEMP\ca2eb17ebc82d5bf.mesh"
$asm = Get-Content -Raw ..\..\native\tools\meshes\asm.cpp
$part = @'
  std::vector<char> b0((char*)o->GetBufferPointer(), (char*)o->GetBufferPointer()+o->GetBufferSize());
  auto word = [&](size_t n)->UINT32& { return ((UINT32*)b0.data())[n]; };
  if (word(7)<4 || memcmp(b0.data()+word(11),"PSV0",4)) return 2;
  b0.insert(b0.begin()+44, 4, 0);
  UINT32 at=word(12)+4, empty[]={0x31475350,8,0,8};
  b0.insert(b0.begin()+at,(char*)empty,(char*)(empty+4));
  word(6)+=20; word(7)++; word(11)=at;
  for (UINT32 j=8;j<8+word(7);j++) if (j!=11) word(j)+=j<11?4:20;
  ComPtr<IDxcBlobEncoding> updated;
  if (FAILED(u->CreateBlob(b0.data(),(UINT32)b0.size(),DXC_CP_ACP,&updated))) return 3;
  o=updated;
'@
$hook = '  ComPtr<IDxcOperationResult> q;'
$asm.Replace($hook, $part + [char]10 + $hook) | Set-Content -Encoding ascii "$stem.cpp"
cl.exe /nologo /EHsc /O2 "$stem.cpp" "/Fo$stem.asm.obj" "/Fe$stem.exe"
$ir = (dxc -dumpbin "$stem.obj") -join [char]10
$ir = $ir -replace '(@dx\.op\.tertiary\.f32\(i32 46, [^)]+\)), !dx\.precise !\d+', '$1'
$ir = $ir.Replace('i8 1, i32 4, i8 3,', 'i8 1, i32 6, i8 3,')
$ir | Set-Content -Encoding ascii "$stem.ll"
& "$stem.exe" "$stem.ll" "$stem.dxil"
*/
// Wind-deformed palette mesh. Numbered intermediates track the form-0 wind walks.
#include "gbuffer_words.hlsli"

cbuffer Roots : register(b0) { uint4 root[5]; }
SamplerState smp0 : register(s0);
ByteAddressBuffer descriptors : register(t252, space1);
ByteAddressBuffer vertexData : register(t3, space1);
ByteAddressBuffer windData : register(t128, space1);
ByteAddressBuffer gusts : register(t1, space2);
ByteAddressBuffer volumes : register(t0, space2);
ByteAddressBuffer previousGusts : register(t2, space2);
static const uint LIMIT = 0x7fffffc0u;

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
    0xbf9f0000u, 0xbf9f0000u, 0xbf9f0000u,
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

float4 project(ByteAddressBuffer camera, uint at, float3 p)
{
    float4 x = camera.Load<float4>(at);
    float4 y = camera.Load<float4>(at + 16);
    float4 z = camera.Load<float4>(at + 32);
    float4 origin = camera.Load<float4>(at + 48);
    return origin + mad(z, p.z, mad(y, p.y, x * p.x));
}

// Current volumes start at zero. Previous volumes start at the supplied
// record count. Only the latter can reach the translated byte clamp.
float3 volumeWind(uint first, uint end, uint base, float3 position, float level, SamplerState sampler_)
{
    if (first >= end) return 0;
    uint count = min(256u, end - first);
    float3 sum = 0;
    [loop] for (uint step = 0; step < count; ++step) {
        uint offset = (first + step) * 144u;
        uint at = base + offset;
        float4 info, range;
        float3 origin, lower, scale, bias, gain, strength;
        float2 size;
        // Zero-based walks access at most 256 records plus a 0..12 byte shift.
        // Keep the fallback for wrapped or out-of-range previous offsets.
        if ((first == 0) | (offset <= LIMIT - base - 128u)) {
            info = volumes.Load<float4>(at + 128);
            origin = volumes.Load<float3>(at);
            size = volumes.Load<float2>(at + 24);
            strength = volumes.Load<float3>(at + 36);
            range = volumes.Load<float4>(at + 48);
            lower = volumes.Load<float3>(at + 64);
            scale = volumes.Load<float3>(at + 80);
            bias = volumes.Load<float3>(at + 96);
            gain = volumes.Load<float3>(at + 112);
        } else {
            uint limit = LIMIT - base;
            info = volumes.Load<float4>(base + min(offset + 128, limit));
            origin = volumes.Load<float3>(base + min(offset, limit));
            size = volumes.Load<float2>(base + min(offset + 24, limit));
            strength.xy = volumes.Load<float2>(base + min(offset + 36, limit));
            strength.z = volumes.Load<float>(base + min(offset + 44, limit));
            range.x = volumes.Load<float>(base + min(offset + 48, limit));
            range.yz = volumes.Load<float2>(base + min(offset + 52, limit));
            range.w = volumes.Load<float>(base + min(offset + 60, limit));
            lower = volumes.Load<float3>(base + min(offset + 64, limit));
            scale = volumes.Load<float3>(base + min(offset + 80, limit));
            bias = volumes.Load<float3>(base + min(offset + 96, limit));
            gain = volumes.Load<float3>(base + min(offset + 112, limit));
        }
        Texture2D<float4> field = ResourceDescriptorHeap[textureSlot(asuint(info.w))];
        float3 delta = position - origin;
        float2 uv = float2(size.x * delta.x, mad(-delta.y, size.y, 1.0f));
        float3 wind = field.SampleLevel(sampler_, uv, info.y * delta.z).xyz;
        wind = mad(saturate((wind - lower) * scale), gain, bias);
        uint mode = asuint(info.z);
        if (mode == 1u) {
            float d = mad(wind.x, wind.x, wind.y * wind.y);
            wind.xy = mul0(wind.xy, d > 0.0001f ? rsqrt(d) : 0.0f);
        } else if (mode == 2u) {
            float d = len2(wind);
            wind = mul0(wind, d > 0.0001f ? rsqrt(d) : 0.0f);
        }
        float hi = saturate(((position.z - level) - range.z) * range.w);
        float lo = saturate((range.x + (level - position.z)) * range.y);
        float weight = info.x * (hi < 1.0f ? 1.0f : 0.0f);
        float lateral = hi > 0 ? strength.y * hi : strength.x * lo;
        float vertical = (strength.z * wind.z) * (1.0f - max(hi, lo));
        sum = mad(float3(lateral * wind.xy, vertical), weight, sum);
    }
    return sum;
}

struct Vertex {
    precise float4 pos : SV_Position;
    float4 color0 : COLOR0;
    float4 color1 : COLOR1;
    float2 uv : TEXCOORD0;
    float2 uv1 : TEXCOORD11;
    float3 normal : TEXCOORD1;
    float4 tangent : TEXCOORD4;
    float3 world : TEXCOORD3;
    float scale : TEXCOORD9;
    float3 mask : TEXCOORD21;
    float4 prev : TEXCOORD10;
    nointerpolation float4 coverage : TEXCOORD17;
};

float4 unpackColor(uint w)
{
    float4 f = float4((w >> uint4(0, 8, 16, 24)) & 255u);
    // The split products already round to exactly one at 255.
    return f * 0.00390625f + f * 1.53186284e-05f;
}

float2 readUV(uint stream, uint index, float scale)
{
    uint at = streamAddress(stream, index);
    if ((stream & 15u) == 2u) return vertexData.Load<float2>(at);
    uint word = vertexData.Load(at);
    float2 f = float2(asint(word << 16u) >> 16, asint(word) >> 16);
    // Round-to-nearest is symmetric. Only -32768 falls outside [-1,1].
    return scale * max(-1.0f, f * 3.05175781e-05f + f * 9.31350996e-10f);
}

uint groupEntry(uint command, uint groupSlot, uint shift, uint tableAt, Buf scene, out uint limit)
{
    limit = 0;
    if (!(command & 0x10000000u)) return ~0u;
    uint slot = command & 1023u;
    uint index = ((command >> 6) & 0x1ffff0u) + groupSlot;
    if (command & 0x08000000u) {
        ByteAddressBuffer list = ResourceDescriptorHeap[scene.slot];
        uint entry = list.Load(min(scene.base + ((command << 2) & 0x1ffffffcu), LIMIT));
        if (shift) {
            limit = entry >> 15;
            groupSlot = min(groupSlot, limit - 1u);
        }
        if ((entry & 32767u) == 32767u) return ~0u;
        slot = textureSlot(buf(descriptors.Load(tableAt + 200)).L(2040));
        index = ((entry & 32767u) << 4) + groupSlot;
    }
    Buffer<float4> entries = ResourceDescriptorHeap[slot];
    return asuint(entries.Load(min(index, 0x07ffffffu)).x);
}

[numthreads(128, 1, 1)]
[outputtopology("triangle")]
void main(uint tid : SV_GroupIndex, uint3 group : SV_GroupID,
          out vertices Vertex verts[128], out indices uint3 tris[128])
{
    uint zero = root[4].y;
    uint4 tables = root[2 + zero];
    uint2 draw = root[3 + zero].yz;
    uint viewBits = root[4 + zero].z;
    uint volumeBase = (viewBits >> 28) & 12;
    uint3 tableAt = (tables.xyz >> 5) << 2;
    uint4 sceneViews = descriptors.Load4(tableAt.x + 344);
    uint4 meshViews = descriptors.Load4(tableAt.y + 8);
    Buf scene = buf(sceneViews.x), material = buf(sceneViews.w);
    Buf geometry = buf(meshViews.w);
    ByteAddressBuffer mesh = ResourceDescriptorHeap[geometry.slot];
    uint meshBase = geometry.base;
    uint2 header = mesh.Load2(meshBase);

    uint shift = draw.x >> 29;
    uint first = (group.x & 0x01ffffffu) << shift;
    uint vertexSlot = 0, primitiveSlot = 0;
    if (shift) {
        uint counts = mesh.Load(meshBase + 12);
        // Both divisors are in [1,128]. The two translated reciprocal
        // corrections reduce to exact integer division over these lanes.
        vertexSlot = tid / (1 + (counts & 127u));
        primitiveSlot = tid / (1 + bits(counts, 7, 7));
    }
    uint limit;
    uint groupSlot = first + vertexSlot;
    uint entry = groupEntry(draw.x, groupSlot, shift, tableAt.x, scene, limit);
    uint meshletIndex, instanceIndex;
    if (asint(entry) >= 0) {
        meshletIndex = entry & 65535u;
        instanceIndex = entry >> 16;
    } else {
        meshletIndex = groupRemainder(groupSlot, header.x & 131071u, instanceIndex);
    }

    uint2 piece = mesh.Load2(meshBase + min(12u + (meshletIndex << 4), LIMIT - meshBase));
    uint indexStart = ((header.x << 4) & 0x1ffff0u) | 12u;
    uint vertexStart = ((piece.x << 2) & 65536u) | (piece.y & 65535u);
    uint primitiveStart = ((piece.x << 1) & 65536u) | (piece.y >> 16);
    uint nv = (piece.x & 127u) + 1;
    uint np = bits(piece.x, 7, 7) + 1;
    uint copies = shift ? min(first + (1u << shift), limit) - first : 1u;
    uint vertexLimit = nv * copies, primitiveLimit = np * copies;
    uint waveVertices = WaveReadLaneFirst(vertexLimit);
    uint waveTriangles = WaveReadLaneFirst(primitiveLimit);

    // Keep only the packed triangle live across the two deformation paths.
    uint packed = 0;
    bool hasTriangle = tid < primitiveLimit;
    if (hasTriangle) {
        uint at = indexStart + ((primitiveStart + (tid - np * primitiveSlot)) << 2);
        uint word = mesh.Load(meshBase + min(at, LIMIT - meshBase));
        uint3 t = ((word >> uint3(0, 7, 14)) & 127u) + nv * primitiveSlot;
        packed = t.x | (t.y << 10) | (t.z << 20);
    }

    Vertex vertex = (Vertex)0;
    if (tid < vertexLimit) {
        uint vertexAt = indexStart + (header.y << 2) + ((vertexStart + (tid - nv * vertexSlot)) << 1);
        uint pair = mesh.Load(min((vertexAt & 0x7ffffffcu) + meshBase, LIMIT));
        uint vertexIndex = (vertexAt & 2u) ? pair >> 16 : pair & 65535u;
        uint4 streams = vertexData.Load4(0);
        float4 low = vertexData.Load<float4>(96), scale = vertexData.Load<float4>(112);
        uint2 xy = vertexData.Load2(streamAddress(streams.x, vertexIndex));
        uint3 xyz = uint3(xy.x >> 8, (xy.x & 255u) | ((xy.y << 8) & 0xffff00u), xy.y >> 16);
        float3 pos = mad(float3(xyz), scale.xyz, low.xyz);
        float3 local = asuint(low.w) == 0 ? pos.zyx : asuint(low.w) == 1 ? pos.yzx : pos;

        uint at = streamAddress(streams.y, vertexIndex);
        if ((streams.y & 15u) == 6u) vertex.color0 = unpackColor(vertexData.Load(at));
        else vertex.color0 = vertexData.Load<float4>(at);
        uint2 aux = vertexData.Load2(48);
        float weight = unpackColor(vertexData.Load(streamAddress(aux.y, vertexIndex))).x;
        uint id = buf(meshViews.y).L(20);
        uint materialWord = material.L(min(id * 48u + 4u, LIMIT - material.base));
        uint paletteWord = scene.L(min(draw.y + 8u, LIMIT - scene.base));
        SamplerState curveSampler = SamplerDescriptorHeap[65];
        SamplerState volumeSampler = SamplerDescriptorHeap[64];
        SamplerState fieldSampler = SamplerDescriptorHeap[66];
        SamplerState noiseSampler = SamplerDescriptorHeap[67];

        uint v654 = vertexData.Load(streamAddress(streams.z, vertexIndex));
        float normalZ, tangentZ, normalY, normalX, tangentY, tangentX;
        if ((0 > asint(v654))) {
            float v735 = mad(asfloat(0x3b002008u), float((1023u & v654)), -1.0f);
            float v736 = mad(asfloat(0x3b002008u), float(bits(v654, 10u, 10u)), -1.0f);
            float v737 = mad(float(bits(v654, 20u, 10u)), asfloat(0x3bc9422cu), asfloat(0xc0490fdbu));
            float v743 = ((1.0f - abs(v735)) - abs(v736));
            uint v747 = asuint(saturate((-v743)));
            uint v748 = (v747 ^ 0x80000000u);
            float v752 = (asfloat(select((0.0f <= v736), v748, v747)) + v736);
            float v755 = (asfloat(select((0.0f <= v735), v748, v747)) + v735);
            float v759 = rsqrt(mad(v743, v743, mad(v755, v755, (v752 * v752))));
            float v762 = select((v743 == 0.0f), 0.0f, (v759 * v743));
            float v765 = select((v752 == 0.0f), 0.0f, (v752 * v759));
            float v767 = mad(v737, asfloat(0x3e22f983u), (-trunc((asfloat(0x3e22f983u) * v737))));
            float v770 = select((v755 == 0.0f), 0.0f, (v755 * v759));
            float v772 = select((0.0f <= v762), 1.0f, -1.0f);
            float v776 = ((v767 - round(v767)) * asfloat(0x40c90fdbu));
            float v777 = sin(v776);
            float v778 = (v772 * v770);
            float v779 = (1.0f / mad(v759, v743, v772));
            float v780 = cos(v776);
            float v783 = select((v765 == 0.0f), 0.0f, (v765 * v779));
            float v787 = (v783 * v770);
            float v790 = mad(select((v770 == 0.0f), 0.0f, (v779 * v770)), v778, -1.0f);
            float v796 = mad(v790, v780, (-(v787 * v777)));
            float v798 = mad((v772 * v787), v780, (-(mad(v783, v765, (-v772)) * v777)));
            float v800 = mad(v778, v780, (-(v765 * v777)));
            normalZ = v762;
            tangentZ = v800;
            normalY = v765;
            normalX = v770;
            tangentY = v798;
            tangentX = v796;
        } else {
            float v665 = mad(asfloat(0x3c008081u), float((v654 & 255u)), -1.0f);
            float v667 = mad(asfloat(0x3c008081u), float(bits(v654, 8u, 8u)), -1.0f);
            float v668 = mad(asfloat(0x3c810204u), float(bits(v654, 16u, 7u)), -1.0f);
            float v671 = mad(asfloat(0x3c810204u), float(bits(v654, 23u, 7u)), -1.0f);
            float v676 = ((1.0f - abs(v665)) - abs(v667));
            float v678 = ((1.0f - abs(v668)) - abs(v671));
            uint v681 = asuint(saturate((-v676)));
            uint v684 = asuint(saturate((-v678)));
            uint v685 = (v681 ^ 0x80000000u);
            float v689 = (asfloat(select((0.0f <= v667), v685, v681)) + v667);
            uint v690 = (v684 ^ 0x80000000u);
            float v694 = (asfloat(select((0.0f <= v671), v690, v684)) + v671);
            float v698 = (asfloat(select((0.0f <= v665), v685, v681)) + v665);
            float v702 = (asfloat(select((0.0f <= v668), v690, v684)) + v668);
            float v708 = rsqrt(mad(v676, v676, mad(v698, v698, (v689 * v689))));
            float v709 = rsqrt(mad(v678, v678, mad(v702, v702, (v694 * v694))));
            float v712 = select((v698 == 0.0f), 0.0f, (v698 * v708));
            float v715 = select((v689 == 0.0f), 0.0f, (v689 * v708));
            float v718 = select((v676 == 0.0f), 0.0f, (v708 * v676));
            float v721 = select((v702 == 0.0f), 0.0f, (v702 * v709));
            float v724 = select((v694 == 0.0f), 0.0f, (v694 * v709));
            float v727 = select((v678 == 0.0f), 0.0f, (v709 * v678));
            normalZ = v718;
            tangentZ = v727;
            normalY = v715;
            normalX = v712;
            tangentY = v724;
            tangentX = v721;
        }
        bool flip = (1u == bits(v654, 30u, 1u));

        Buf instances = buf(descriptors.Load(tableAt.y + 28));
        uint instanceWord = instances.L(min(instanceIndex << 2, LIMIT - instances.base));
        Buf cameraView = cbv(descriptors.Load(tableAt.y + 44));
        ByteAddressBuffer cameraData = ResourceDescriptorHeap[cameraView.slot];
        float4 cameraOrigin = cameraData.Load<float4>(cameraView.base + 208);
        uint cells = asuint(cameraOrigin.w);
        float2 cell = float2(asint(cells << 16) >> 16, asint(cells) >> 16);
        Buf params = cbv(descriptors.Load(tableAt.z));
        ByteAddressBuffer paramData = ResourceDescriptorHeap[params.slot];
        uint windMode = paramData.Load(params.base + 36);
        uint instanceID = instanceWord & 65535u;
        uint instanceAlpha = bits(instanceWord, 16u, 8u);
        Buf current = buf(meshViews.z), history = buf(meshViews.x);
        ByteAddressBuffer transforms = ResourceDescriptorHeap[current.slot];
        ByteAddressBuffer priorTransforms = ResourceDescriptorHeap[history.slot];
        uint now = current.base + (instanceID << 6u);
        uint then = history.base + (instanceID << 6u);
        uint paletteRow = transforms.Load(min(now + 52u, LIMIT));
        uint windWord = transforms.Load(min(now + 60u, LIMIT));
        float4 worldX = transforms.Load<float4>(min(now, LIMIT));
        float4 worldY = transforms.Load<float4>(min(now + 16u, LIMIT));
        float4 worldZ = transforms.Load<float4>(min(now + 32u, LIMIT));
        float4 previousX = priorTransforms.Load<float4>(min(then, LIMIT));
        float4 previousY = priorTransforms.Load<float4>(min(then + 16u, LIMIT));
        float4 previousZ = priorTransforms.Load<float4>(min(then + 32u, LIMIT));
        float windWeight = asfloat(0x3b808081u) * float(bits(windWord, 16u, 8u));
        float windPhase = asfloat(0x3b808081u) * float(windWord >> 24u);
        float scaleSquared = len2(worldX.xyz);

        // Subtract whole 32-unit cells and their remainders separately.
        float4 origins = float4(worldX.w, worldY.w, previousX.w, previousY.w);
        float4 grid = trunc(0.03125f * origins);
        float4 relative = mad(32.0f, grid - cell.xyxy, mad(-32.0f, grid, origins - cameraOrigin.xyxy));
        float originX = relative.x, originY = relative.y, originZ = worldZ.w - cameraOrigin.z;
        float oldX = relative.z, oldY = relative.w, oldZ = previousZ.w - cameraOrigin.z;
        float oldLocalZ, oldLocalY, oldLocalX, localY, localX, localZ;

        // The two paths use different wind fields. Both compute current
        // and previous positions, with independent volume walks.
        if (windMode == 0u) {
            uint v5234 = descriptors.Load<uint>((tableAt.x + 588u));
            Texture2D<float4> v5239 = ResourceDescriptorHeap[min((v5234 & 0x0fffffffu), 999999u)];
            uint4 v5240 = dimensions(v5239);
            uint v5243 = (v5240.x - 1u);
            uint v5247 = (bits(v5243, 2u, 14u) | ((v5240.y - 1u) << 14u));
            float3 fieldOrigin = cameraData.Load<float3>(cameraView.base + 192);
            uint v5267 = ((viewBits & 3u) << 2u);
            float2 v5269 = windData.Load<float2>((176u + v5267));
            float3 v5273 = windData.Load<float3>((236u + v5267));
            float3 v5278 = windData.Load<float3>((256u + v5267));
            float4 v5283 = windData.Load<float4>((268u + v5267));
            float v5295 = float(asint((bits(v5247, 14u, 16u) + 1u)));
            float v5296 = float(asint(((((v5243 & 3u) | (v5247 << 2u)) & 65535u) + 1u)));
            uint v5297 = windData.Load<uint>(v5267);
            float4 v5300 = windData.Load<float4>((160u + v5267));
            float v5305 = (originX - fieldOrigin.x);
            float v5306 = (originY - fieldOrigin.y);
            float v5307 = (originZ - fieldOrigin.z);
            float v5309 = (v5283.y + v5283.y);
            float v5314 = (v5278.y * (v5305 - v5273.x));
            float v5316 = mad((-(v5306 - v5273.y)), v5278.z, 1.0f);
            float v5317 = (v5309 * (v5283.x + v5283.x));
            float4 v5319 = v5239.GatherRed(smp0, float2(v5314, v5316));
            float v5328 = frac(mad(v5296, v5314, -0.5f));
            float v5330 = select((v5328 >= 1.0f), 0.99999994f, v5328);
            float v5331 = frac(mad(v5295, v5316, -0.5f));
            float v5333 = select((v5331 >= 1.0f), 0.99999994f, v5331);
            float v5334 = mad((v5269.y - v5269.x), saturate((v5300.w * v5307)), v5269.x);
            float v5336 = (v5319.x - v5319.w);
            float v5337 = (v5319.z - v5319.w);
            float v5346 = mad(v5283.z, v5319.y, mad((-v5283.z), v5337, (-(v5283.z * v5319.x))));
            float v5348 = mad((v5283.z * ((v5319.y - v5319.z) - v5336)), v5330, (v5283.z * v5336));
            float v5351 = ((v5283.x * -2.0f) * v5348);
            float v5352 = mad(v5337, v5330, v5319.w);
            float v5353 = (v5309 * mad(v5346, v5333, (v5283.z * v5337)));
            float v5354 = (v5300.x * v5334);
            float v5355 = (v5300.y * v5334);
            float v5359 = mad((mad((v5319.y - v5319.x), v5330, v5319.x) - v5352), v5333, v5352);
            float v5361 = rsqrt(mad(v5317, v5317, mad(v5353, v5353, (v5351 * v5351))));
            float v5362 = (v5300.z * v5334);
            float v5363 = mad(v5278.x, v5359, v5273.z);
            float v5366 = select((v5353 == 0.0f), 0.0f, (v5353 * v5361));
            float v5369 = select((v5351 == 0.0f), 0.0f, (v5351 * v5361));
            float v5370 = (-v5317);
            float v5373 = select((v5370 == 0.0f), 0.0f, (v5361 * v5370));
            float3 windNow = volumeWind(0, v5297, volumeBase, float3(v5305, v5306, v5307), v5363, volumeSampler);
            float v5560 = (windNow.y + v5355);
            float v5561 = (windNow.x + v5354);
            float v5562 = (windNow.z + v5362);
            float v5566 = (-mad(v5373, v5562, mad(v5366, v5561, (v5369 * v5560))));
            float v5567 = mad(v5369, v5566, v5560);
            float v5568 = mad(v5366, v5566, v5561);
            float v5569 = mad(v5373, v5566, v5562);
            float v5572 = mad(v5569, v5569, mad(v5568, v5568, (v5567 * v5567)));
            bool v5573 = (asfloat(0x3a83126fu) < v5572);
            float v5575 = rsqrt(v5572);
            float v5587 = sqrt(mad(v5562, v5562, mad(v5560, v5560, (v5561 * v5561))));
            float v5588 = (select((v5568 == 0.0f), 0.0f, (v5575 * v5568)) * v5587);
            float v5590 = (select((v5567 == 0.0f), 0.0f, (v5575 * v5567)) * v5587);
            float v5592 = (select((v5569 == 0.0f), 0.0f, (v5575 * v5569)) * v5587);
            bool v5595 = (0.0f > local.x);
            float v5602 = select((local.y == 0.0f), 0.0f, (local.y * (1.0f / local.x)));
            float v5604 = frac((asfloat(0x3dcccccdu) * v5306));
            float v5608 = abs(v5602);
            bool v5611 = !(v5608 <= 1.0f);
            float v5613 = (asfloat(0x40490fdbu) * select((v5604 >= 1.0f), 0.99999994f, v5604));

            float2 v5627 = paramData.Load<float2>((params.base + 100u));
            float v5631 = paramData.Load<float>((params.base + 80u));
            float3 v5634 = windData.Load<float3>((224u + v5267));
            float2 times = asfloat(buf(descriptors.Load(tableAt.x + 220)).L2(1544));
            uint v5655 = select(v5611, asuint((1.0f / v5608)), (0x7fffffffu & asuint(v5602)));
            float v5657 = asfloat(v5655);
            float v5658 = (v5657 * v5657);
            float v5659 = mad(local.y, local.y, (local.x * local.x));
            bool v5662 = (0.0f > local.y);
            float v5663 = mad(mad(v5658, asfloat(0x3caaae5fu), asfloat(0xbdae5a36u)), v5658, asfloat(0x3e3876e2u));
            float v5668 = mad(mad(v5663, v5658, asfloat(0xbea91d04u)), v5658, asfloat(0x3f7ff738u));
            float v5670 = saturate((asfloat(0x7f800000u) * sqrt(v5659)));
            uint v5678 = select(v5611, asuint(mad((-v5657), v5668, asfloat(0x3fc90fdbu))), asuint((v5657 * v5668)));
            float v5680 = max(asfloat(0x3c23d70au), mad(v5670, (1.0f - v5627.x), v5627.x));
            uint v5683 = select(!(0.0f <= v5602), (v5678 ^ 0x80000000u), v5678);
            bool v5684 = (0.0f <= local.y);
            float v5687 = asfloat(v5683);
            float v5691 = mad(local.z, 0.5f, (-trunc((0.5f * local.z))));
            uint v5693 = select((v5684 & v5595), asuint((asfloat(0x40490fdbu) + v5687)), v5683);
            bool v5696 = (0.0f == local.x);
            float v5700 = frac((asfloat(0x3dcccccdu) * v5305));
            uint v5704 = select((v5662 & v5595), asuint((asfloat(0xc0490fdbu) + v5687)), v5693);
            float v5709 = (v5627.y * select((v5670 == 0.0f), 0.0f, (v5670 * (1.0f / v5680))));
            float v5710 = mad(asfloat(0x40490fdbu), select((v5700 >= 1.0f), 0.99999994f, v5700), v5613);
            uint v5717 = select((v5696 & v5684), 0x3fc90fdbu, select((v5696 & v5662), 0xbfc90fdbu, v5704));
            float3 v5719 = paramData.Load<float3>((params.base + 112u));
            float v5724 = (asfloat(0x3f490fdbu) * saturate(v5709));
            float v5728 = (asfloat(v5717) + sin(((v5691 - round(v5691)) * asfloat(0x40c90fdbu))));
            float v5729 = (v5634.z * saturate(((v5634.x + (v5363 - v5307)) * v5634.y)));
            float v5730 = (local.z - v5631);
            float v5731 = mad(worldZ.z, worldZ.z, mad(worldZ.x, worldZ.x, (worldZ.y * worldZ.y)));
            float v5732 = mad(v5724, v5728, mad(asfloat(0x3eb33333u), times.x, v5710));
            float v5739 = mad(worldY.z, worldY.z, mad(worldY.x, worldY.x, (worldY.y * worldY.y)));
            float v5741 = mad(v5732, asfloat(0x3e22f983u), (-trunc((asfloat(0x3e22f983u) * v5732))));
            float v5743 = (v5719.z * v5730);
            float v5744 = (v5283.w * mad(v5729, (select(v5573, v5588, 0.0f) - v5561), v5561));
            float v5749 = sin(((v5741 - round(v5741)) * asfloat(0x40c90fdbu)));
            float v5753 = select((v5743 == 0.0f), 0.0f, (v5743 * (1.0f / (-v5631))));
            float v5754 = saturate(v5753);
            float v5755 = (v5283.w * mad(v5729, (select(v5573, v5590, 0.0f) - v5560), v5560));
            float v5758 = (v5283.w * mad(v5729, (select(v5573, v5592, 0.0f) - v5562), v5562));
            float v5762 = mad((0.25f * v5744), v5749, v5744);
            float v5764 = max(asfloat(0x3c23d70au), mad(v5754, (1.0f - v5719.x), v5719.x));
            float v5766 = mad((0.25f * v5755), v5749, v5755);
            float v5769 = mad((0.25f * v5758), v5749, v5758);
            float v5773 = mad(worldY.z, v5769, mad(worldY.y, v5766, (v5762 * worldY.x)));
            float v5777 = mad(worldX.z, v5769, mad(worldX.y, v5766, (v5762 * worldX.x)));
            float v5782 = (v5719.y * select((v5754 == 0.0f), 0.0f, (v5754 * (1.0f / v5764))));
            float v5789 = mad(worldZ.z, v5769, mad(worldZ.y, v5766, (v5762 * worldZ.x)));
            float v5790 = select((0.0f < v5739), select((v5773 == 0.0f), 0.0f, (rsqrt(v5739) * v5773)), 0.0f);
            float v5791 = (v5790 * v5782);
            bool v5792 = (0.0f < v5731);
            float v5793 = select((0.0f < scaleSquared), select((v5777 == 0.0f), 0.0f, (rsqrt(scaleSquared) * v5777)), 0.0f);
            float v5794 = (v5793 * v5782);
            float v5798 = select((v5789 == 0.0f), 0.0f, (rsqrt(v5731) * v5789));
            float v5799 = (v5724 * v5728);
            float v5800 = mad(v5794, v5794, (v5791 * v5791));
            float v5855, v5856, v5857, v5858, v5859, v5860, v5861;
            if ((0.0f < v5800)) {
                float v5806 = rsqrt(max(asfloat(0x34000000u), mad(v5730, v5730, v5800)));
                float v5809 = select((v5730 == 0.0f), 0.0f, (v5806 * v5730));
                float v5812 = select((v5794 == 0.0f), 0.0f, (v5806 * v5794));
                float v5815 = select((v5791 == 0.0f), 0.0f, (v5806 * v5791));
                float v5816 = abs(v5730);
                float v5817 = (v5809 * v5816);
                float v5819 = select((0.0f <= v5817), 1.0f, -1.0f);
                float v5820 = (v5819 * v5812);
                float v5821 = (v5819 * v5815);
                float v5822 = (v5819 * v5809);
                float v5823 = (v5815 * v5816);
                float v5825 = mad(v5821, v5821, (v5820 * v5820));
                float v5827 = rsqrt(v5825);
                bool v5828 = (0.0f < sqrt(v5825));
                float v5832 = (-v5821);
                float v5838 = mad(local.y, v5832, (-(v5820 * local.x)));
                float v5839 = select(v5828, select((v5820 == 0.0f), 0.0f, (v5820 * v5827)), 0.0f);
                float v5841 = select(v5828, select((v5832 == 0.0f), 0.0f, (v5832 * v5827)), 0.0f);
                float v5842 = mad(v5841, local.x, (v5839 * local.y));
                float v5849 = mad(mad(v5841, (-v5842), local.x), v5822, (v5842 * v5841));
                float v5850 = mad(mad(v5842, (-v5839), local.y), v5822, (v5839 * v5842));
                float v5851 = (v5812 * v5816);
                float v5853 = mad(v5850, v5850, (v5849 * v5849));
                v5855 = v5823;
                v5856 = v5851;
                v5857 = v5817;
                v5858 = v5849;
                v5859 = v5838;
                v5860 = v5850;
                v5861 = v5853;
            } else {
                v5855 = 0.0f;
                v5856 = 0.0f;
                v5857 = v5730;
                v5858 = local.x;
                v5859 = 0.0f;
                v5860 = local.y;
                v5861 = v5659;
            }
            float v5862 = (oldX - fieldOrigin.x);
            float v5863 = (oldY - fieldOrigin.y);
            float v5865 = mad(v5859, v5859, v5861);
            float v5869 = sqrt(v5865);
            float v5870 = select(v5792, v5798, 0.0f);
            float2 v5873 = windData.Load<float2>((856u + v5267));
            float3 v5877 = windData.Load<float3>((916u + v5267));
            float3 v5882 = windData.Load<float3>((936u + v5267));
            float v5886 = max(asfloat(0x34000000u), mad(v5870, v5870, mad(v5793, v5793, (v5790 * v5790))));
            float v5887 = rsqrt(max(asfloat(0x34000000u), v5865));
            float4 v5889 = windData.Load<float4>((948u + v5267));
            float v5894 = rsqrt(v5886);
            float v5910 = (select((v5860 == 0.0f), 0.0f, (v5887 * v5860)) * select((v5790 == 0.0f), 0.0f, (v5894 * v5790)));
            float v5915 = mad((-(v5863 - v5877.y)), v5882.z, 1.0f);
            float v5916 = (v5882.y * (v5862 - v5877.x));
            float v5921 = mad(select((v5858 == 0.0f), 0.0f, (v5887 * v5858)), select((v5793 == 0.0f), 0.0f, (v5894 * v5793)), v5910);
            float4 v5923 = v5239.GatherRed(smp0, float2(v5916, v5915));
            float v5930 = mad(select((v5859 == 0.0f), 0.0f, (v5887 * v5859)), select((v5870 == 0.0f), 0.0f, (v5894 * v5870)), v5921);
            uint v5932 = windData.Load<uint>((680u + v5267));
            float4 v5935 = windData.Load<float4>((840u + v5267));
            float v5940 = frac(mad(v5296, v5916, -0.5f));
            float v5942 = select((v5940 >= 1.0f), 0.99999994f, v5940);
            float v5944 = saturate((1.5f + v5930));
            float v5945 = mad((v5790 * v5709), v5944, v5860);
            float v5946 = mad((v5793 * v5709), v5944, v5858);
            float v5947 = mad((v5870 * v5709), v5944, v5859);
            float v5949 = (v5923.x - v5923.w);
            float v5950 = (v5923.z - v5923.w);
            float v5958 = frac(mad(v5295, v5915, -0.5f));
            float v5960 = select((v5958 >= 1.0f), 0.99999994f, v5958);
            float v5964 = mad(v5889.z, v5923.y, mad((-v5889.z), v5950, (-(v5889.z * v5923.x))));
            float v5967 = mad((v5889.z * ((v5923.y - v5923.z) - v5949)), v5942, (v5889.z * v5949));
            float v5968 = (v5889.y + v5889.y);
            float v5972 = ((v5889.x * -2.0f) * v5967);
            float v5974 = mad(v5950, v5942, v5923.w);
            float v5975 = (v5968 * mad(v5964, v5960, (v5889.z * v5950)));
            float v5976 = (v5968 * (v5889.x + v5889.x));
            float v5978 = max(asfloat(0x34000000u), mad(v5947, v5947, mad(v5946, v5946, (v5945 * v5945))));
            float v5979 = (oldZ - fieldOrigin.z);
            float v5983 = rsqrt(v5978);
            float v5986 = mad((mad((v5923.y - v5923.x), v5942, v5923.x) - v5974), v5960, v5974);
            uint v5987 = (v5932 << 1u);
            float v5990 = mad((v5873.y - v5873.x), saturate((v5935.w * v5979)), v5873.x);
            float v5991 = mad(v5882.x, v5986, v5877.z);
            float v5992 = max(mad(v5976, v5976, mad(v5975, v5975, (v5972 * v5972))), TINY);
            float v5993 = rsqrt(v5992);
            float v6003 = (v5935.z * v5990);
            float v6004 = (v5935.y * v5990);
            float v6005 = (v5935.x * v5990);
            float v6006 = mad(select((v5947 == 0.0f), 0.0f, (v5983 * v5947)), v5869, (v5631 + v5857));
            float v6007 = mad(select((v5945 == 0.0f), 0.0f, (v5983 * v5945)), v5869, v5855);
            float v6008 = mad(select((v5946 == 0.0f), 0.0f, (v5983 * v5946)), v5869, v5856);
            float v6010 = (v5993 * (-v5976));
            float v6011 = (v5972 * v5993);
            float v6012 = (v5975 * v5993);
            float3 windThen = volumeWind(v5932, v5987, volumeBase, float3(v5862, v5863, v5979), v5991, volumeSampler);
            float v6199 = (windThen.y + v6004);
            float v6200 = (windThen.x + v6005);
            float v6201 = (windThen.z + v6003);
            float v6205 = (-mad(v6010, v6201, mad(v6012, v6200, (v6011 * v6199))));
            float v6206 = mad(v6011, v6205, v6199);
            float v6207 = mad(v6012, v6205, v6200);
            float v6208 = mad(v6010, v6205, v6201);
            float v6211 = mad(v6208, v6208, mad(v6207, v6207, (v6206 * v6206)));
            bool v6212 = (asfloat(0x3a83126fu) < v6211);
            float v6215 = rsqrt(max(v6211, TINY));
            float v6221 = sqrt(mad(v6201, v6201, mad(v6199, v6199, (v6200 * v6200))));
            float v6231 = frac((asfloat(0x3dcccccdu) * v5863));
            float v6234 = frac((asfloat(0x3dcccccdu) * v5862));
            float v6237 = (asfloat(0x40490fdbu) * select((v6231 >= 1.0f), 0.99999994f, v6231));
            float v6238 = mad(asfloat(0x40490fdbu), select((v6234 >= 1.0f), 0.99999994f, v6234), v6237);
            float v6239 = (select(v6212, ((v6215 * v6207) * v6221), 0.0f) - v6200);
            float3 v6241 = windData.Load<float3>((904u + v5267));
            float v6246 = (mad(asfloat(0x3eb33333u), times.y, v6238) + v5799);
            float v6251 = mad(previousX.z, previousX.z, mad(previousX.x, previousX.x, (previousX.y * previousX.y)));
            float v6254 = mad(v6246, asfloat(0x3e22f983u), (-trunc((asfloat(0x3e22f983u) * v6246))));
            float v6255 = (select(v6212, ((v6215 * v6206) * v6221), 0.0f) - v6199);
            float v6261 = sin(((v6254 - round(v6254)) * asfloat(0x40c90fdbu)));
            float v6262 = (v6241.z * saturate(((v6241.x + (v5991 - v5979)) * v6241.y)));
            float v6264 = (select(v6212, ((v6215 * v6208) * v6221), 0.0f) - v6201);
            float v6267 = (v5889.w * mad(v6262, v6239, v6200));
            float v6269 = (v5889.w * mad(v6262, v6255, v6199));
            float v6273 = (v5889.w * mad(v6262, v6264, v6201));
            float v6275 = mad(previousY.z, previousY.z, mad(previousY.x, previousY.x, (previousY.y * previousY.y)));
            float v6277 = mad((0.25f * v6267), v6261, v6267);
            float v6279 = mad((0.25f * v6269), v6261, v6269);
            float v6281 = mad(previousZ.z, previousZ.z, mad(previousZ.x, previousZ.x, (previousZ.y * previousZ.y)));
            float v6284 = mad((0.25f * v6273), v6261, v6273);
            float v6291 = mad(previousY.z, v6284, mad(previousY.y, v6279, (v6277 * previousY.x)));
            float v6292 = mad(previousX.z, v6284, mad(previousX.y, v6279, (v6277 * previousX.x)));
            float v6293 = mad(previousZ.z, v6284, mad(previousZ.y, v6279, (v6277 * previousZ.x)));
            float v6302 = select((0.0f < v6275), select((v6291 == 0.0f), 0.0f, (rsqrt(v6275) * v6291)), 0.0f);
            float v6303 = (v6302 * v5782);
            float v6306 = select((v6293 == 0.0f), 0.0f, (rsqrt(v6281) * v6293));
            float v6308 = select((0.0f < v6251), select((v6292 == 0.0f), 0.0f, (rsqrt(v6251) * v6292)), 0.0f);
            float v6309 = (v6308 * v5782);
            float v6310 = mad(v6309, v6309, (v6303 * v6303));
            float v6356, v6357, v6358, v6359, v6360, v6361, v6362;
            if ((0.0f < v6310)) {
                float v6316 = rsqrt(max(asfloat(0x34000000u), mad(v5730, v5730, v6310)));
                float v6317 = (v6316 * v6309);
                float v6318 = (v6316 * v6303);
                float v6319 = (v6316 * v5730);
                float v6320 = abs(v5730);
                float v6321 = (v6317 * v6320);
                float v6322 = (v6318 * v6320);
                float v6323 = (v6319 * v6320);
                float v6325 = select((0.0f <= v6323), 1.0f, -1.0f);
                float v6326 = (v6325 * v6317);
                float v6327 = (v6325 * v6318);
                float v6328 = (v6325 * v6319);
                float v6330 = mad(v6327, v6327, (v6326 * v6326));
                float v6332 = rsqrt(max(v6330, TINY));
                float v6334 = (-v6327);
                bool v6336 = (0.0f < sqrt(v6330));
                float v6338 = select(v6336, (v6326 * v6332), 0.0f);
                float v6340 = select(v6336, (v6334 * v6332), 0.0f);
                float v6341 = mad(v6340, local.x, (v6338 * local.y));
                float v6349 = mad(mad(v6340, (-v6341), local.x), v6328, (v6341 * v6340));
                float v6350 = mad(mad(v6341, (-v6338), local.y), v6328, (v6338 * v6341));
                float v6352 = mad(local.y, v6334, (-(v6326 * local.x)));
                float v6354 = mad(v6350, v6350, (v6349 * v6349));
                v6356 = v6350;
                v6357 = v6349;
                v6358 = v6354;
                v6359 = v6323;
                v6360 = v6322;
                v6361 = v6321;
                v6362 = v6352;
            } else {
                v6356 = local.y;
                v6357 = local.x;
                v6358 = v5659;
                v6359 = v5730;
                v6360 = 0.0f;
                v6361 = 0.0f;
                v6362 = 0.0f;
            }
            float v6365 = mad(v6362, v6362, v6358);
            float v6368 = select((0.0f < v6281), v6306, 0.0f);
            float v6370 = rsqrt(max(asfloat(0x34000000u), v6365));
            float v6371 = max(asfloat(0x34000000u), mad(v6368, v6368, mad(v6308, v6308, (v6302 * v6302))));
            float v6372 = rsqrt(v6371);
            float v6383 = mad((v6370 * v6357), (v6372 * v6308), ((v6370 * v6356) * (v6372 * v6302)));
            float v6386 = saturate((1.5f + mad((v6370 * v6362), (v6372 * v6368), v6383)));
            float v6387 = mad((v6302 * v5709), v6386, v6356);
            float v6388 = mad((v6308 * v5709), v6386, v6357);
            float v6389 = mad((v6368 * v5709), v6386, v6362);
            float v6393 = max(asfloat(0x34000000u), mad(v6389, v6389, mad(v6388, v6388, (v6387 * v6387))));
            float v6394 = sqrt(v6365);
            float v6396 = rsqrt(v6393);
            float v6400 = mad((v6396 * v6388), v6394, v6361);
            float v6401 = mad((v6396 * v6387), v6394, v6360);
            float v6402 = mad((v6396 * v6389), v6394, (v5631 + v6359));
            oldLocalZ = v6402;
            oldLocalY = v6401;
            oldLocalX = v6400;
            localY = v6007;
            localX = v6008;
            localZ = v6006;
        } else {
            Buf settings = buf(meshViews.y);
            uint useInstancePhase = settings.L(36);
            uint profileIndex = uint(mad(255.0f, weight, 0.5f));
            uint phaseSeed;
            if (useInstancePhase == 0u) {
                uint2 v1011 = settings.L2(40);
                if (((1u & v1011.x) == 1u)) {
                    phaseSeed = v1011.y;
                } else {
                    uint v1026 = (0x3c6ef35fu + (asuint(int((10.0f * worldY.w))) * 0x915f77f5u));
                    uint v1027 = (0x3c6ef35fu + (asuint(int((10.0f * worldZ.w))) * 0x915f77f5u));
                    uint v1029 = ((v1026 * v1027) + (asuint(int((10.0f * worldX.w))) * 0x915f77f5u));
                    uint v1030 = (v1029 + 0x3c6ef35fu);
                    uint v1032 = ((v1030 * v1027) + v1026);
                    uint v1036 = ((v1030 * v1032) + v1027);
                    uint v1042 = (((v1030 >> 16u) ^ v1030) + (((v1032 >> 16u) ^ v1032) * ((v1036 >> 16u) ^ v1036)));
                    phaseSeed = v1042;
                }
            } else {
                phaseSeed = asuint(windPhase);
            }
            float phaseOverride = asfloat(settings.L(0));
            float v1060 = select(flip, -1.0f, 1.0f);
            float v1061 = (mad(normalZ, tangentY, (-(normalY * tangentZ))) * v1060);
            float v1062 = (mad(normalX, tangentZ, (-(normalZ * tangentX))) * v1060);
            float v1063 = (mad(normalY, tangentX, (-(normalX * tangentY))) * v1060);
            float3 v1076 = paramData.Load<float3>(params.base + 160);
            bool hasOverride = ((abs(phaseOverride) > 0.0f) | ((useInstancePhase != 0u) & (abs(windWeight) > 0.0f)));
            float v3203, v3204, v3205, v3206, v3207, v3208, v3209, v3210, v3211, v3212;
            if (hasOverride) {
                v3203 = 0.0f;
                v3204 = 0.0f;
                v3205 = 0.0f;
                v3206 = 0.0f;
                v3207 = 0.0f;
                v3208 = 0.0f;
                v3209 = 0.0f;
                v3210 = 0.0f;
                v3211 = 0.0f;
                v3212 = 0.0f;
            } else {
                float3 fieldOrigin = cameraData.Load<float3>(cameraView.base + 192);
                Buf tiles = buf(descriptors.Load(tableAt.x + 296));
                float2 tileOrigin = asfloat(tiles.L2(0));
                float v1124 = (0.001953125f * ((originX - fieldOrigin.x) - tileOrigin.x));
                float v1125 = (0.001953125f * ((originY - fieldOrigin.y) - tileOrigin.y));
                float v1161;
                if (((0.0f <= v1125) & (0.0f <= v1124))) {
                    if (((2.0f > v1125) & (2.0f > v1124))) {
                        float v1138 = frac(v1124);
                        float v1144 = frac(v1125);
                        uint v1150 = min((8u + (((uint(v1125) << 1u) + uint(v1124)) << 2u)), (LIMIT - tiles.base));
                        uint v1152 = tiles.L(v1150);
                        Texture2D<float4> v1157 = ResourceDescriptorHeap[NonUniformResourceIndex(min((v1152 & 0x07ffffffu), 606782u))];
                        float4 v1158 = v1157.SampleLevel(curveSampler, float2(select((v1138 >= 1.0f), 0.99999994f, v1138), (1.0f - select((v1144 >= 1.0f), 0.99999994f, v1144))), 0.0f);
                        v1161 = v1158.y;
                    } else {
                        v1161 = 0.0f;
                    }
                } else {
                    v1161 = 0.0f;
                }
                Buf profile = buf(descriptors.Load(tableAt.y));
                ByteAddressBuffer profiles = ResourceDescriptorHeap[profile.slot];
                uint profileBase = profile.base;
                uint profileLimit = LIMIT - profileBase;
                uint v1181 = (((max(dimensions(profiles).x, profileBase) - profileBase) / 80u) + 0xffffffffu);
                uint v1186 = profiles.Load<uint>((min((v1181 * 80u), profileLimit) + profileBase));
                uint v1189 = ((viewBits & 3u) << 2u);
                uint v1191 = windData.Load<uint>((140u + v1189));
                float v1195 = (f16tof32((v1186 >> 16u)) * asfloat(0x3f4ccccdu));
                uint v1197 = bits(v1191, 2u, 1u);
                float v1201 = (mad(v1195, worldZ.x, originX) - fieldOrigin.x);
                float v1202 = (mad(v1195, worldZ.y, originY) - fieldOrigin.y);
                float v1203 = (mad(v1195, worldZ.z, originZ) - fieldOrigin.z);
                float v1328, v1329, v1330, v1331;
                if (((v1191 & 4u) == 0u)) {
                    float3 v1268 = windData.Load<float3>((296u + v1189));
                    float3 v1273 = windData.Load<float3>((332u + v1189));
                    float v1278 = windData.Load<float>((348u + v1189));
                    float v1283 = (v1273.x * (v1201 - v1268.x));
                    float v1284 = (v1273.y * (v1202 - v1268.y));
                    float v1285 = (v1273.z * (v1203 - v1268.z));
                    float v1286 = (v1278 * v1283);
                    float v1287 = mad(v1283, v1278, -0.5f);
                    float v1289 = (v1278 * v1284);
                    float v1290 = mad(v1284, v1278, -0.5f);
                    float v1292 = (v1278 * v1285);
                    float v1293 = mad(v1285, v1278, -0.5f);
                    uint v1297 = (0x7fffffffu & asuint(v1287));
                    uint v1300 = (0x7fffffffu & asuint(v1290));
                    uint v1303 = (0x7fffffffu & asuint(v1293));
                    bool v1305 = ((abs(v1293) <= 0.5f) & ((abs(v1290) <= 0.5f) & (abs(v1287) <= 0.5f)));
                    if (v1305) {
                        float v1312 = max(max(asfloat(v1297), asfloat(v1300)), asfloat(v1303));
                        float v1315 = saturate((-5.0f * (-0.5f + v1312)));
                        uint v1317 = descriptors.Load<uint>((tableAt.x + 492u));
                        Texture3D<float4> v1322 = ResourceDescriptorHeap[min((v1317 & 0x0fffffffu), 999999u)];
                        float4 v1323 = v1322.SampleLevel(volumeSampler, float3(v1286, v1289, v1292), 0.0f);
                        v1328 = v1323.x;
                        v1329 = v1323.y;
                        v1330 = v1323.z;
                        v1331 = v1315;
                    } else {
                        v1328 = 0.0f;
                        v1329 = 0.0f;
                        v1330 = 0.0f;
                        v1331 = 0.0f;
                    }
                } else {
                    float3 v1207 = windData.Load<float3>((488u + v1189));
                    float3 v1212 = windData.Load<float3>((524u + v1189));
                    float v1217 = (v1212.x * (v1201 - v1207.x));
                    float v1219 = windData.Load<float>((540u + v1189));
                    float v1221 = mad(v1217, v1219, -0.5f);
                    float v1223 = (v1219 * v1217);
                    uint v1224 = (0x7fffffffu & asuint(v1221));
                    float v1228 = (v1212.y * (v1202 - v1207.y));
                    float v1230 = mad(v1228, v1219, -0.5f);
                    float v1232 = (v1212.z * (v1203 - v1207.z));
                    float v1233 = (v1219 * v1228);
                    float v1236 = mad(v1232, v1219, -0.5f);
                    float v1238 = (v1219 * v1232);
                    uint v1239 = (0x7fffffffu & asuint(v1230));
                    uint v1242 = (0x7fffffffu & asuint(v1236));
                    bool v1244 = ((abs(v1236) <= 0.5f) & ((abs(v1230) <= 0.5f) & (abs(v1221) <= 0.5f)));
                    if (v1244) {
                        float v1251 = max(max(asfloat(v1224), asfloat(v1239)), asfloat(v1242));
                        float v1254 = saturate((-10.0f * (-0.5f + v1251)));
                        uint v1256 = descriptors.Load<uint>((tableAt.x + 736u));
                        Texture3D<float4> v1261 = ResourceDescriptorHeap[min((v1256 & 0x0fffffffu), 999999u)];
                        float4 v1262 = v1261.SampleLevel(volumeSampler, float3(v1223, v1233, v1238), 0.0f);
                        v1328 = v1262.x;
                        v1329 = v1262.y;
                        v1330 = v1262.z;
                        v1331 = v1254;
                    } else {
                        v1328 = 0.0f;
                        v1329 = 0.0f;
                        v1330 = 0.0f;
                        v1331 = 0.0f;
                    }
                }
                float v1435, v1436, v1437, v1438;
                if (!(1.0f > v1331)) {
                    v1435 = v1328;
                    v1436 = v1329;
                    v1437 = v1331;
                    v1438 = v1330;
                } else {
                    float3 v1335 = windData.Load<float3>((392u + v1189));
                    float v1340 = windData.Load<float>((444u + v1189));
                    float3 v1343 = windData.Load<float3>((428u + v1189));
                    float v1350 = (v1340 * (v1201 - v1335.x));
                    float v1351 = (v1340 * (v1202 - v1335.y));
                    float v1352 = (v1340 * (v1203 - v1335.z));
                    float v1353 = (v1343.x * v1350);
                    float v1354 = mad(v1350, v1343.x, -0.5f);
                    float v1356 = mad(v1351, v1343.y, -0.5f);
                    float v1358 = mad(v1352, v1343.z, -0.5f);
                    float v1360 = (v1343.y * v1351);
                    float v1361 = (v1343.z * v1352);
                    uint v1368 = (0x7fffffffu & asuint(v1354));
                    uint v1369 = (0x7fffffffu & asuint(v1356));
                    uint v1370 = (0x7fffffffu & asuint(v1358));
                    bool v1372 = ((abs(v1358) <= 0.5f) & ((abs(v1356) <= 0.5f) & (abs(v1354) <= 0.5f)));
                    if (v1372) {
                        float v1379 = max(max(asfloat(v1368), asfloat(v1369)), asfloat(v1370));
                        uint v1382 = descriptors.Load<uint>((tableAt.x + 620u));
                        Texture3D<float4> v1387 = ResourceDescriptorHeap[min((v1382 & 0x0fffffffu), 999999u)];
                        float4 v1388 = v1387.SampleLevel(volumeSampler, float3(v1353, v1360, v1361), 0.0f);
                        float4 v1393 = windData.Load<float4>((160u + v1189));
                        float2 v1399 = windData.Load<float2>((176u + v1189));
                        float v1403 = windData.Load<float>((288u + v1189));
                        float v1408 = mad((v1399.y - v1399.x), saturate((v1393.w * v1203)), v1399.x);
                        float v1410 = (-v1408);
                        float v1416 = mad(v1410, v1393.z, v1388.z);
                        float v1417 = mad(v1410, v1393.y, v1388.y);
                        float v1418 = mad(v1410, v1393.x, v1388.x);
                        float v1428 = mad(mad((-v1416), v1403, mad(v1410, v1393.z, v1330)), v1331, mad(v1403, v1416, (v1393.z * v1408)));
                        float v1429 = mad(mad((-v1418), v1403, mad(v1410, v1393.x, v1328)), v1331, mad(v1403, v1418, (v1393.x * v1408)));
                        float v1430 = mad(mad((-v1417), v1403, mad(v1410, v1393.y, v1329)), v1331, mad(v1403, v1417, (v1393.y * v1408)));
                        float v1432 = saturate((-10.0f * (-0.5f + v1379)));
                        v1435 = v1429;
                        v1436 = v1430;
                        v1437 = v1432;
                        v1438 = v1428;
                    } else {
                        v1435 = v1328;
                        v1436 = v1329;
                        v1437 = v1331;
                        v1438 = v1330;
                    }
                }
                bool v1440 = (1.0f > v1437);
                float v1715, v1716, v1717;
                if (select(v1440, false, (v1197 == 1u))) {
                    v1715 = v1435;
                    v1716 = v1436;
                    v1717 = v1438;
                } else {
                    float3 v1444 = windData.Load<float3>((184u + v1189));
                    float3 v1449 = windData.Load<float3>((200u + v1189));
                    float v1457 = (v1444.z * (v1201 - v1444.x));
                    float v1460 = (v1444.z * (v1202 - v1444.y));
                    uint v1462 = descriptors.Load<uint>((tableAt.x + 732u));
                    Texture2D<float4> v1467 = ResourceDescriptorHeap[min((v1462 & 0x0fffffffu), 999999u)];
                    float4 v1468 = v1467.SampleLevel(fieldSampler, float2((v1449.z * (v1201 - v1449.x)), (v1449.z * (v1202 - v1449.y))), 0.0f);
                    float3 v1473 = windData.Load<float3>((212u + v1189));
                    uint v1478 = windData.Load<uint>((284u + v1189));
                    float v1481 = (v1473.z * v1468.z);
                    float v1482 = (v1473.y * v1468.y);
                    float v1483 = (v1473.x * v1468.x);
                    float v1702, v1703, v1704, v1705, v1706, v1707;
                    if (v1478 == 0u) {
                        v1702 = 0.0f;
                        v1703 = 0.0f;
                        v1704 = 0.0f;
                        v1705 = 0.0f;
                        v1706 = 0.0f;
                        v1707 = 0.0f;
                    } else {
                        float v1486 = windData.Load<float>((196u + v1189));
                        uint v1489 = descriptors.Load<uint>((tableAt.x + 612u));
                        Texture2D<float4> v1494 = ResourceDescriptorHeap[min((v1489 & 0x0fffffffu), 999999u)];
                        float4 v1495 = v1494.SampleLevel(fieldSampler, float2(v1457, v1460), 0.0f);
                        float v1503 = (v1486 * mad(v1495.y, 2.0f, -1.0f));
                        float v1504 = (v1486 * mad(v1495.x, 2.0f, -1.0f));
                        float v1505 = mad(v1495.z, v1495.z, mad(v1495.x, v1495.x, (v1495.y * v1495.y)));
                        bool v1506 = (asfloat(0x3a83126fu) < v1505);
                        float v1507 = rsqrt(v1505);
                        uint v1510;
                        float v1511, v1512, v1513, v1514, v1515, v1516;
                        v1510 = 0u;
                        v1511 = 0.0f;
                        v1512 = 0.0f;
                        v1513 = 0.0f;
                        v1514 = 0.0f;
                        v1515 = 0.0f;
                        v1516 = 0.0f;
                        float v1678;
                        float v1688;
                        float v1692;
                        float v1693;
                        float v1694;
                        float v1695;
                        // The record index starts at zero and the watchdog caps it at 255.
                        uint gustBase = (viewBits >> 26) & 12u;
                        uint gustWord = descriptors.Load(tableAt.x + 724u);
                        Texture2D<float4> gustMap = ResourceDescriptorHeap[min(gustWord & 0x0fffffffu, 999999u)];
                        [loop] while (true) {
                            uint atGust = gustBase + v1510 * 60u;
                            float4 gustA = gusts.Load<float4>(atGust);
                            float4 gustB = gusts.Load<float4>(atGust + 16u);
                            float4 gustC = gusts.Load<float4>(atGust + 32u);
                            float2 gustD = gusts.Load<float2>(atGust + 52u);
                            float v1632 = (v1203 - gustA.z);
                            float v1633 = ((v1202 - gustA.y) + v1503);
                            float v1634 = ((v1201 - gustA.x) + v1504);
                            float v1641 = mad((-gustB.y), v1632, (-mad(gustA.w, v1634, (gustB.x * v1633))));
                            float v1644 = (gustD.x * mad(gustC.w, v1632, mad(gustC.y, v1634, (gustC.z * v1633))));
                            float4 v1652 = gustMap.SampleLevel(fieldSampler, float2(v1644, (gustD.x * v1641)), 0.0f);
                            float v1659 = select(v1506, select((v1495.x == 0.0f), 0.0f, (v1507 * v1495.x)), 0.0f);
                            float v1663 = select(v1506, select((v1495.y == 0.0f), 0.0f, (v1507 * v1495.y)), 0.0f);
                            float v1667 = select(v1506, select((v1495.z == 0.0f), 0.0f, (v1507 * v1495.z)), 0.0f);
                            uint v1674 = (v1510 + 1u);
                            float v1677 = ((gustD.y * v1481) * v1652.z);
                            v1678 = select((abs(gustB.z) > abs(v1516)), gustB.z, v1516);
                            v1688 = select((abs(gustB.w) > abs(v1513)), gustB.w, v1513);
                            v1692 = max(v1515, (((gustD.y * v1483) * v1652.x) * v1659));
                            v1693 = max(v1514, (((gustD.y * v1482) * v1652.y) * v1663));
                            v1694 = max(v1511, select((v1677 == 0.0f), 0.0f, (v1677 * v1667)));
                            v1695 = select((abs(gustC.x) > abs(v1512)), gustC.x, v1512);
                            if (((v1674 >= v1478) | (v1674 >= 256u))) break;
                            v1510 = v1674;
                            v1511 = v1694;
                            v1512 = v1695;
                            v1513 = v1688;
                            v1514 = v1693;
                            v1515 = v1692;
                            v1516 = v1678;
                        }
                        v1702 = v1694;
                        v1703 = v1695;
                        v1704 = v1688;
                        v1705 = v1693;
                        v1706 = v1692;
                        v1707 = v1678;
                    }
                    float v1709 = ((v1705 + v1706) + v1702);
                    float v1710 = mad(v1709, v1707, v1435);
                    float v1711 = mad(v1709, v1704, v1436);
                    float v1712 = mad(v1709, v1703, v1438);
                    v1715 = v1710;
                    v1716 = v1711;
                    v1717 = v1712;
                }
                float v2080, v2081, v2082;
                if (v1440) {
                    uint v1721 = descriptors.Load<uint>((tableAt.x + 588u));
                    Texture2D<float4> v1726 = ResourceDescriptorHeap[min((v1721 & 0x0fffffffu), 999999u)];
                    uint4 v1727 = dimensions(v1726);
                    uint v1730 = (v1727.x - 1u);
                    uint v1734 = (bits(v1730, 2u, 14u) | ((v1727.y - 1u) << 14u));
                    float2 v1736 = windData.Load<float2>((176u + v1189));
                    float3 v1740 = windData.Load<float3>((236u + v1189));
                    float3 v1745 = windData.Load<float3>((256u + v1189));
                    float3 v1750 = windData.Load<float3>((268u + v1189));
                    uint v1761 = windData.Load<uint>(v1189);
                    float v1763 = float(asint(((((v1730 & 3u) | (v1734 << 2u)) & 65535u) + 1u)));
                    float4 v1765 = windData.Load<float4>((160u + v1189));
                    float v1774 = (v1750.y + v1750.y);
                    float v1777 = (v1745.y * (v1201 - v1740.x));
                    float v1779 = mad((-(v1202 - v1740.y)), v1745.z, 1.0f);
                    float v1780 = (v1774 * (v1750.x + v1750.x));
                    float4 v1782 = v1726.GatherRed(smp0, float2(v1777, v1779));
                    float v1787 = mad(float(asint((bits(v1734, 14u, 16u) + 1u))), v1779, -0.5f);
                    float v1789 = frac(mad(v1763, v1777, -0.5f));
                    float v1791 = select((v1789 >= 1.0f), 0.99999994f, v1789);
                    float v1794 = frac(v1787);
                    float v1796 = select((v1794 >= 1.0f), 0.99999994f, v1794);
                    float v1797 = mad((v1736.y - v1736.x), saturate((v1765.w * v1203)), v1736.x);
                    float v1799 = (v1782.x - v1782.w);
                    float v1800 = (v1782.z - v1782.w);
                    float v1808 = mad(v1800, v1791, v1782.w);
                    float v1810 = (v1765.x * v1797);
                    float v1811 = mad(v1750.z, v1782.y, mad((-v1750.z), v1800, (-(v1750.z * v1782.x))));
                    float v1813 = mad((v1750.z * ((v1782.y - v1782.z) - v1799)), v1791, (v1750.z * v1799));
                    float v1816 = ((v1750.x * -2.0f) * v1813);
                    float v1817 = (v1774 * mad(v1811, v1796, (v1750.z * v1800)));
                    float v1820 = mad((mad((v1782.y - v1782.x), v1791, v1782.x) - v1808), v1796, v1808);
                    float v1821 = (v1765.z * v1797);
                    float v1823 = mad(v1745.x, v1820, v1740.z);
                    float v1825 = rsqrt(mad(v1780, v1780, mad(v1817, v1817, (v1816 * v1816))));
                    float v1826 = (v1765.y * v1797);
                    float v1829 = select((v1817 == 0.0f), 0.0f, (v1817 * v1825));
                    float v1832 = select((v1816 == 0.0f), 0.0f, (v1816 * v1825));
                    float v1833 = (-v1780);
                    float v1836 = select((v1833 == 0.0f), 0.0f, (v1825 * v1833));
                    float3 windNow = volumeWind(0, v1761, volumeBase, float3(v1201, v1202, v1203), v1823, volumeSampler);
                    float v2023 = (windNow.y + v1826);
                    float v2024 = (windNow.x + v1810);
                    float v2025 = (windNow.z + v1821);
                    float v2029 = (-mad(v1836, v2025, mad(v1829, v2024, (v1832 * v2023))));
                    float v2030 = mad(v1832, v2029, v2023);
                    float v2031 = mad(v1829, v2029, v2024);
                    float v2032 = mad(v1836, v2029, v2025);
                    float v2035 = mad(v2032, v2032, mad(v2031, v2031, (v2030 * v2030)));
                    bool v2036 = (asfloat(0x3a83126fu) < v2035);
                    float v2038 = rsqrt(v2035);
                    float v2050 = sqrt(mad(v2025, v2025, mad(v2023, v2023, (v2024 * v2024))));
                    float v2051 = (select((v2031 == 0.0f), 0.0f, (v2038 * v2031)) * v2050);
                    float v2053 = (select((v2030 == 0.0f), 0.0f, (v2038 * v2030)) * v2050);
                    float v2055 = (select((v2032 == 0.0f), 0.0f, (v2038 * v2032)) * v2050);
                    float3 v2062 = windData.Load<float3>((224u + v1189));
                    float v2069 = (v2062.z * saturate(((v2062.x + (v1823 - v1203)) * v2062.y)));
                    float v2070 = mad(v2069, (select(v2036, v2053, 0.0f) - v2023), v2023);
                    float v2071 = mad(v2069, (select(v2036, v2051, 0.0f) - v2024), v2024);
                    float v2072 = mad(v2069, (select(v2036, v2055, 0.0f) - v2025), v2025);
                    float v2076 = mad((v1716 - v2070), v1437, v2070);
                    float v2077 = mad((v1715 - v2071), v1437, v2071);
                    float v2078 = mad((v1717 - v2072), v1437, v2072);
                    v2080 = v2077;
                    v2081 = v2076;
                    v2082 = v2078;
                } else {
                    v2080 = v1715;
                    v2081 = v1716;
                    v2082 = v1717;
                }
                uint v2084 = ((phaseSeed & 0x00ffffffu) * 12616645u + 0x3c6ef35fu);
                uint v2089 = (v2084 & 0x00ffffffu);
                uint v2091 = (12616645u * v2089 + 0x3c6ef35fu);
                uint v2095 = (12616645u * ((v2089 * 12616645u + 0x4cdf5a75u) & 0x00ffffffu) + 0x3c6ef35fu);
                float v2096 = mad(worldY.z, worldY.z, mad(worldY.x, worldY.x, (worldY.y * worldY.y)));
                float v2097 = mad(worldZ.z, worldZ.z, mad(worldZ.x, worldZ.x, (worldZ.y * worldZ.y)));
                uint v2099 = (v2095 & 0x00ffffffu);
                uint v2100 = ((v2091 & 0x00ffffffu) * v2099 + v2084);
                float v2102 = windData.Load<float>((280u + v1189));
                uint v2104 = (profileIndex * 80u);

                float3 v2123 = profiles.Load<float3>((min((v2104 + 56u), profileLimit) + profileBase));
                float3 v2130 = profiles.Load<float3>((min((v2104 + 68u), profileLimit) + profileBase));
                uint v2136 = profiles.Load<uint>((min(v2104, profileLimit) + profileBase));
                uint v2140 = (min((v2104 + 44u), profileLimit) + profileBase);
                uint4 packedParams = read4(profiles, profileBase, v2104 + 12u);
                uint v2144 = packedParams.x, v2149 = packedParams.y, v2154 = packedParams.z, v2159 = packedParams.w;
                uint v2163 = (min((v2104 + 28u), profileLimit) + profileBase);
                uint v2166 = (min((v2104 + 32u), profileLimit) + profileBase);
                uint v2167 = (v2100 & 0x00ffffffu);
                uint v2168 = (v2167 * v2099 + v2091);
                uint v2172 = (v2167 * (v2168 & 0x00ffffffu) + v2095);
                float v2176 = (v2102 * v2080);
                uint v2178 = ((v2168 >> 12u) ^ v2168);
                float v2179 = (v2102 * v2082);
                uint v2181 = ((v2172 >> 12u) ^ v2172);
                float v2182 = (v2102 * v2081);
                uint v2185 = (v2181 & 0x00ffffffu);
                uint v2190 = ((v2178 * v2185 + ((v2100 >> 12u) ^ v2100)) & 0x00ffffffu);
                float v2192 = mad(worldY.z, v2179, mad(worldY.y, v2182, (v2176 * worldY.x)));
                float v2193 = mad(worldX.z, v2179, mad(worldX.y, v2182, (v2176 * worldX.x)));
                float v2194 = mad(worldZ.z, v2179, mad(worldZ.y, v2182, (v2176 * worldZ.x)));
                uint v2195 = ((v2190 * v2185 + v2178) & 0x00ffffffu);
                float v2202 = select((v2193 == 0.0f), 0.0f, (rsqrt(scaleSquared) * v2193));
                float v2207 = float(v2190);
                float v2208 = float(v2195);
                float v2209 = float((0x00ffffffu & (v2190 * v2195 + v2181)));
                uint v2211 = asuint((asfloat(0x33800000u) * v2207));
                uint v2213 = asuint((asfloat(0x33800000u) * v2208));
                uint v2215 = asuint((asfloat(0x33800000u) * v2209));
                float v2217 = select((0.0f < scaleSquared), v2202, 0.0f);
                float v2220 = (local.z - v2123.z);
                float v2222 = (1.0f - v1161);
                float v2223 = select((0.0f < v2096), select((v2192 == 0.0f), 0.0f, (rsqrt(v2096) * v2192)), 0.0f);
                float v2225 = mad((local.x - v2123.x), v2130.x, ((local.y - v2123.y) * v2130.y));
                float v2226 = select((0.0f < v2097), select((v2194 == 0.0f), 0.0f, (rsqrt(v2097) * v2194)), 0.0f);
                bool v2228 = ((v2136 & 255u) == 0u);
                float v2230 = saturate(mad(v2220, v2130.z, v2225));
                float v2248, v2249, v2250, v2251, v2252, v2253, v2254, v2255, v2256;
                if (v2228) {
                    float v2235 = mad(v2226, v2226, mad(v2223, v2223, (v2217 * v2217)));
                    float v2236 = rsqrt(v2235);
                    float v2237 = sqrt(v2235);
                    float v2240 = select((v2226 == 0.0f), 0.0f, (v2226 * v2236));
                    float v2243 = select((v2223 == 0.0f), 0.0f, (v2223 * v2236));
                    float v2246 = select((v2217 == 0.0f), 0.0f, (v2217 * v2236));
                    v2248 = v2237;
                    v2249 = 0.0f;
                    v2250 = 0.0f;
                    v2251 = 0.0f;
                    v2252 = v2240;
                    v2253 = v2243;
                    v2254 = v2246;
                    v2255 = 1.0f;
                    v2256 = 1.0f;
                } else {
                    v2248 = v2220;
                    v2249 = v1161;
                    v2250 = v2209;
                    v2251 = v2202;
                    v2252 = v2226;
                    v2253 = v2223;
                    v2254 = v2217;
                    v2255 = v2130.x;
                    v2256 = 0.0f;
                }
                uint v2746;
                float v2734, v2735, v2736, v2737, v2738, v2739, v2740, v2741, v2742, v2743, v2744, v2745, v2747, v2748, v2749, v2750;
                // The entire chain and its final blend share the curve, noise and clock.
                uint curveWord = descriptors.Load(tableAt.y + 40);
                uint noiseWord = descriptors.Load(tableAt.x + 480);
                Texture1D<float4> curve = ResourceDescriptorHeap[min(curveWord & 0x0fffffffu, 999999u)];
                Texture2D<float4> noise = ResourceDescriptorHeap[min(noiseWord & 0x0fffffffu, 999999u)];
                float windTime = asfloat(buf(descriptors.Load(tableAt.x + 220)).L(1544));
                if (v2228) {
                    v2734 = v2248;
                    v2735 = v2249;
                    v2736 = v2250;
                    v2737 = v2251;
                    v2738 = v2252;
                    v2739 = v2253;
                    v2740 = v2254;
                    v2741 = v2255;
                    v2742 = 0.0f;
                    v2743 = 0.0f;
                    v2744 = 0.0f;
                    v2745 = 0.0f;
                    v2746 = v2215;
                    v2747 = 0.0f;
                    v2748 = v2256;
                    v2749 = 0.0f;
                    v2750 = v2256;
                } else {
                    float v2259 = f16tof32(v2144);
                    float v2261 = mad(v2252, v2252, mad(v2253, v2253, (v2254 * v2254)));
                    float v2262 = rsqrt(v2261);

                    uint2 v2281 = profiles.Load<uint2>((min((v2104 + 4u), profileLimit) + profileBase));
                    float v2284 = sqrt(v2261);
                    float v2287 = select((v2254 == 0.0f), 0.0f, (v2254 * v2262));
                    float v2290 = select((v2253 == 0.0f), 0.0f, (v2253 * v2262));
                    float v2293 = select((v2252 == 0.0f), 0.0f, (v2252 * v2262));
                    bool v2294 = (asfloat(0x38d1b717u) < v2284);
                    uint v2297, v2302, v2307;
                    float v2298, v2299, v2300, v2301, v2303, v2304, v2305, v2306, v2308, v2309, v2310, v2311;
                    v2297 = 0u;
                    v2298 = 0.0f;
                    v2299 = 0.0f;
                    v2300 = 0.0f;
                    v2301 = 1.0f;
                    v2302 = v2281.x;
                    v2303 = 0.0f;
                    v2304 = 0.0f;
                    v2305 = 0.0f;
                    v2306 = 0.0f;
                    v2307 = v2215;
                    v2308 = 0.0f;
                    v2309 = 1.0f;
                    v2310 = 0.0f;
                    v2311 = 1.0f;
                    uint v2458;
                    float v2697;
                    float v2700;
                    float v2703;
                    float v2706;
                    float v2709;
                    float v2712;
                    float v2714;
                    float v2717;
                    float v2720;
                    float v2723;
                    float v2724;
                    float v2725;
                    [loop] while (true) {
                        uint v2312 = (255u & v2302);
                        uint v2313 = (v2297 + 1u);
                        uint v2314 = (v2312 * 80u);

                        uint4 v2330 = profiles.Load<uint4>((v2314 + profileBase));
                        float4 v2335 = profiles.Load<float4>(((v2314 + 16u) + profileBase));
                        uint v2337 = asuint(v2335.x);
                        uint v2339 = asuint(v2335.y);
                        uint v2341 = asuint(v2335.z);
                        float3 v2345 = profiles.Load<float3>(((v2314 + 32u) + profileBase));
                        float3 v2351 = profiles.Load<float3>(((v2314 + 44u) + profileBase));
                        uint v2384;
                        float v2385;
                        if ((asint(v2313) < asint((v2136 & 255u)))) {
                            uint v2361 = select((v2313 == 4u), v2281.y, (v2302 >> 8u));
                            uint v2380 = profiles.Load(profileBase + (255u & v2361) * 80u + 12u);
                            float v2382 = f16tof32(v2380);
                            v2384 = v2361;
                            v2385 = v2382;
                        } else {
                            v2384 = v2302;
                            v2385 = v2259;
                        }
                        uint v2389 = (12616645u * ((v2307 + v2312) & 0x00ffffffu) + 0x3c6ef35fu);
                        uint v2397 = (28u & (v2330.x >> 6u));
                        uint v2399 = (12616645u * (v2389 & 0x00ffffffu) + 0x3c6ef35fu);
                        uint v2402 = (12616645u * (v2399 & 0x00ffffffu) + v2389);
                        uint v2404 = (12616645u * (v2402 & 0x00ffffffu) + v2399);
                        uint v2408 = ((v2404 >> 12u) ^ v2404);
                        uint v2410 = (12616645u * (v2408 & 0x00ffffffu) + ((v2402 >> 12u) ^ v2402));
                        uint v2413 = (12616645u * (v2410 & 0x00ffffffu) + v2408);
                        uint v2415 = (((v2410 >> 12u) ^ v2410) & 0x00ffffffu);
                        uint v2416 = (12616645u * v2415 + 0x3c6ef35fu);
                        uint v2418 = (12616645u * (v2416 & 0x00ffffffu) + 0x3c6ef35fu);

                        uint v2439 = (12616645u * (v2418 & 0x00ffffffu) + v2416);
                        uint v2442 = (12616645u * (v2439 & 0x00ffffffu) + v2418);
                        float v2444 = (asfloat(0x33800000u) * (float(v2415) + v2207));
                        uint v2447 = ((v2442 >> 12u) ^ v2442);
                        float v2448 = (windTime * asfloat(0x3e22f983u));
                        uint v2450 = (12616645u * (v2447 & 0x00ffffffu) + ((v2439 >> 12u) ^ v2439));
                        float v2451 = ((f16tof32((v2339 >> 16u)) * asfloat(0x3c23d70au)) * v2448);
                        float v2452 = ((f16tof32(v2339) * asfloat(0x3c23d70au)) * v2448);
                        uint v2454 = (12616645u * (v2450 & 0x00ffffffu) + v2447);
                        v2458 = ((v2450 >> 12u) ^ v2450);
                        float v2465 = mad(asfloat(0x34000000u), float(((0x00ffffffu & v2454) ^ (v2454 >> 12u))), -1.0f);
                        float v2466 = mad(asfloat(0x34000000u), float((0x00ffffffu & v2458)), -1.0f);
                        float v2470 = f16tof32(v2337);
                        float v2473 = (v2284 - v2470);
                        float v2477 = (float(((0x00ffffffu & v2413) ^ (v2413 >> 12u))) + v2208);
                        float v2478 = rsqrt(mad(v2466, v2466, (v2465 * v2465)));
                        float v2479 = (asfloat(0x33800000u) * v2477);
                        float v2482 = select((v2466 == 0.0f), 0.0f, (v2466 * v2478));
                        float v2485 = select((v2465 == 0.0f), 0.0f, (v2465 * v2478));
                        float v2488 = select((v2473 == 0.0f), 0.0f, (v2473 * (1.0f / (f16tof32((v2337 >> 16u)) - v2470))));

                        float4 v2503 = curve.SampleLevel(curveSampler, saturate(v2488), 0.0f);

                        float4 v2512 = noise.SampleLevel(noiseSampler, float2(mad(v2451, v2482, v2444), mad(v2451, v2485, v2479)), 0.0f);
                        float4 v2515 = noise.SampleLevel(noiseSampler, float2(mad(v2452, v2482, v2444), mad(v2452, v2485, v2479)), 0.0f);
                        float v2542 = mad(v2345.z, v2306, mad(v2345.y, v2309, (v2345.x * v2310)));
                        float v2546 = (v2385 * v2385);
                        float v2547 = mad(v2351.z, v2306, mad(v2351.y, v2309, (v2351.x * v2310)));
                        float v2550 = f16tof32(v2341);
                        float v2552 = select(v2294, v2290, 0.0f);
                        float v2554 = mad(v2345.z, v2304, mad(v2345.y, v2308, (v2345.x * v2311)));
                        float v2557 = mad(v2351.z, v2304, mad(v2351.y, v2308, (v2351.x * v2311)));
                        float v2558 = (1.0f / max(asfloat(0x38d1b717u), f16tof32((v2330.x >> 16u))));
                        float v2559 = mad(v2345.z, v2301, mad(v2345.y, v2303, (v2345.x * v2305)));
                        float v2560 = select(v2294, v2287, 0.0f);
                        float v2562 = mad(v2351.z, v2301, mad(v2351.y, v2303, (v2351.x * v2305)));
                        float v2564 = select(v2294, v2293, 0.0f);
                        float v2569 = (v2503.x * f16tof32((v2330.w >> 16u)));
                        float v2573 = mad(v2569, (f16tof32((v2341 >> 16u)) - v2550), v2550);
                        float v2579 = mad(v2546, asfloat(coefficients[((v2397 + 96u) >> 2u)]), asfloat(coefficients[((v2397 + 64u) >> 2u)]));
                        float v2580 = mad(((v2512.x - v2515.x) * 2.0f), v2569, mad(v2515.x, 2.0f, -1.0f));
                        float v2581 = (v2569 * v2335.w);
                        float v2582 = mad(((v2512.y - v2515.y) * 2.0f), v2569, mad(v2515.y, 2.0f, -1.0f));
                        float v2583 = (v2579 * v2385);
                        float v2591 = select((v2583 == 0.0f), 0.0f, (v2583 * v2558));
                        float v2592 = mad(mad(v2559, v2564, mad(v2554, v2560, (v2542 * v2552))), v2581, (v2580 * v2573));
                        float v2595 = mad(mad(v2562, v2564, mad(v2557, v2560, (v2547 * v2552))), v2581, (v2582 * v2573));
                        float v2597 = (v2591 * v2592);
                        float v2599 = mad(asfloat(coefficients[((v2397 + 32u) >> 2u)]), (v2546 * v2546), (v2546 * asfloat(coefficients[(v2397 >> 2u)])));
                        float v2601 = mad(v2562, v2542, (-(v2547 * v2559)));
                        float v2602 = (v2591 * v2595);
                        float v2604 = mad(v2557, v2559, (-(v2562 * v2554)));
                        float v2605 = mad(v2597, v2597, 1.0f);
                        float v2607 = (v2599 * v2592);
                        float v2608 = mad(v2602, v2602, 1.0f);
                        float v2613 = mad(v2547, v2554, (-(v2557 * v2542)));
                        float v2614 = (v2599 * v2595);
                        float v2615 = (-v2597);
                        float v2616 = mad(v2604, v2615, v2542);
                        float v2617 = mad(v2602, v2547, mad(v2597, v2542, v2604));
                        float v2619 = (-v2602);
                        float v2620 = mad(v2604, v2619, v2547);
                        float v2625 = mad(v2602, v2557, mad(v2597, v2554, v2601));
                        float v2629 = mad(v2601, v2619, v2557);
                        float v2631 = mad(v2601, v2615, v2554);
                        float v2633 = (select((v2607 == 0.0f), 0.0f, (v2607 * (1.0f / v2597))) * (-1.0f + sqrt(v2605)));
                        float v2640 = mad(v2613, v2615, v2559);
                        float v2642 = mad(v2602, v2562, mad(v2597, v2559, v2613));
                        float v2644 = mad(v2613, v2619, v2562);
                        float v2648 = (select((v2614 == 0.0f), 0.0f, (v2614 * (1.0f / v2602))) * (-1.0f + sqrt(v2608)));
                        float v2652 = rsqrt(v2605);
                        float v2656 = rsqrt(v2608);
                        float v2658 = select((asfloat(0x3a83126fu) < abs(v2597)), v2633, 0.0f);
                        float v2660 = mad(v2658, v2601, (-(v2607 * v2554)));
                        float v2662 = mad(v2658, v2604, (-(v2607 * v2542)));
                        float v2664 = mad(v2658, v2613, (-(v2607 * v2559)));
                        float v2667 = rsqrt(mad(v2644, v2644, mad(v2629, v2629, (v2620 * v2620))));
                        float v2668 = select((asfloat(0x3a83126fu) < abs(v2602)), v2648, 0.0f);
                        float v2681 = rsqrt(mad(v2640, v2640, mad(v2631, v2631, (v2616 * v2616))));
                        float v2687 = mad((-mad(v2668, v2601, (-(v2614 * v2557)))), v2656, (-select((v2660 == 0.0f), 0.0f, (v2660 * v2652))));
                        float v2688 = rsqrt(mad(v2642, v2642, mad(v2625, v2625, (v2617 * v2617))));
                        float v2691 = mad((-mad(v2668, v2604, (-(v2614 * v2547)))), v2656, (-select((v2662 == 0.0f), 0.0f, (v2662 * v2652))));
                        float v2694 = mad((-mad(v2668, v2613, (-(v2614 * v2562)))), v2656, (-select((v2664 == 0.0f), 0.0f, (v2664 * v2652))));
                        v2697 = select((v2644 == 0.0f), 0.0f, (v2667 * v2644));
                        v2700 = select((v2620 == 0.0f), 0.0f, (v2667 * v2620));
                        v2703 = select((v2616 == 0.0f), 0.0f, (v2681 * v2616));
                        v2706 = select((v2640 == 0.0f), 0.0f, (v2681 * v2640));
                        v2709 = select((v2629 == 0.0f), 0.0f, (v2667 * v2629));
                        v2712 = select((v2631 == 0.0f), 0.0f, (v2681 * v2631));
                        float v2713 = select((v2297 == 0u), v2222, 1.0f);
                        v2714 = mad(v2694, v2713, v2299);
                        v2717 = select((v2642 == 0.0f), 0.0f, (v2688 * v2642));
                        v2720 = select((v2617 == 0.0f), 0.0f, (v2688 * v2617));
                        v2723 = select((v2625 == 0.0f), 0.0f, (v2688 * v2625));
                        v2724 = mad(v2691, v2713, v2300);
                        v2725 = mad(v2687, v2713, v2298);
                        if (v2313 == (v2136 & 255u)) break;
                        if (!(v2313 < 256u)) return;
                        v2297 = v2313;
                        v2298 = v2725;
                        v2299 = v2714;
                        v2300 = v2724;
                        v2301 = v2717;
                        v2302 = v2384;
                        v2303 = v2697;
                        v2304 = v2723;
                        v2305 = v2706;
                        v2306 = v2720;
                        v2307 = v2458;
                        v2308 = v2709;
                        v2309 = v2700;
                        v2310 = v2703;
                        v2311 = v2712;
                    }
                    v2734 = v2284;
                    v2735 = v2725;
                    v2736 = v2714;
                    v2737 = v2724;
                    v2738 = v2293;
                    v2739 = v2290;
                    v2740 = v2287;
                    v2741 = v2717;
                    v2742 = v2697;
                    v2743 = v2723;
                    v2744 = v2706;
                    v2745 = v2720;
                    v2746 = v2458;
                    v2747 = v2709;
                    v2748 = v2700;
                    v2749 = v2703;
                    v2750 = v2712;
                }
                float3 v2751 = profiles.Load<float3>(v2140);
                float v2755 = profiles.Load<float>(v2163);
                float3 v2757 = profiles.Load<float3>(v2166);
                float v2762 = f16tof32(v2149);
                float v2763 = (v2734 - v2762);
                uint v2765 = (12616645u * ((v2746 + profileIndex) & 0x00ffffffu) + 0x3c6ef35fu);
                uint v2767 = (12616645u * (v2765 & 0x00ffffffu) + 0x3c6ef35fu);
                uint v2769 = (12616645u * (v2767 & 0x00ffffffu) + v2765);
                uint v2771 = (12616645u * (v2769 & 0x00ffffffu) + v2767);

                uint v2793 = ((v2771 >> 12u) ^ v2771);
                uint v2795 = (12616645u * (v2793 & 0x00ffffffu) + ((v2769 >> 12u) ^ v2769));
                uint v2798 = (12616645u * (v2795 & 0x00ffffffu) + v2793);
                float v2801 = f16tof32((v2136 >> 16u));
                uint v2802 = (((v2795 >> 12u) ^ v2795) & 0x00ffffffu);
                uint v2803 = (12616645u * v2802 + 0x3c6ef35fu);
                uint v2805 = (12616645u * (v2803 & 0x00ffffffu) + 0x3c6ef35fu);
                uint v2807 = (12616645u * (v2805 & 0x00ffffffu) + v2803);
                uint v2809 = (12616645u * (v2807 & 0x00ffffffu) + v2805);
                uint v2813 = ((v2809 >> 12u) ^ v2809);
                uint v2815 = (12616645u * (v2813 & 0x00ffffffu) + ((v2807 >> 12u) ^ v2807));
                uint v2816 = (v2815 & 0x00ffffffu);
                uint v2817 = (12616645u * v2816 + v2813);
                float v2827 = mad(asfloat(0x34000000u), float((v2816 ^ (v2815 >> 12u))), -1.0f);
                float v2828 = mad(asfloat(0x34000000u), float(((0x00ffffffu & v2817) ^ (v2817 >> 12u))), -1.0f);
                float v2840 = rsqrt(mad(v2827, v2827, (v2828 * v2828)));
                float v2844 = (windTime * asfloat(0x3e22f983u));
                float v2847 = select((v2828 == 0.0f), 0.0f, (v2828 * v2840));
                float v2850 = select((v2827 == 0.0f), 0.0f, (v2827 * v2840));
                float v2853 = select((v2763 == 0.0f), 0.0f, (v2763 * (1.0f / (f16tof32((v2149 >> 16u)) - v2762))));

                float4 v2864 = curve.SampleLevel(curveSampler, saturate(v2853), 0.0f);
                float v2867 = (float(((0x00ffffffu & v2798) ^ (v2798 >> 12u))) + v2208);
                float v2868 = ((f16tof32(v2154) * asfloat(0x3c23d70au)) * v2844);
                float v2869 = ((f16tof32((v2154 >> 16u)) * asfloat(0x3c23d70au)) * v2844);
                float v2872 = (v2864.x * f16tof32((v2144 >> 16u)));
                float v2873 = (asfloat(0x33800000u) * (float(v2802) + v2207));
                float v2874 = (asfloat(0x33800000u) * v2867);

                float4 v2886 = noise.SampleLevel(noiseSampler, float2(mad(v2868, v2850, v2873), mad(v2868, v2847, v2874)), 0.0f);
                float4 v2891 = noise.SampleLevel(noiseSampler, float2(mad(v2869, v2850, v2873), mad(v2869, v2847, v2874)), 0.0f);
                bool v2900 = (asfloat(0x38d1b717u) < v2734);
                float v2901 = mad(((v2891.x - v2886.x) * 2.0f), v2872, mad(v2886.x, 2.0f, -1.0f));
                float v2903 = mad(((v2891.y - v2886.y) * 2.0f), v2872, mad(v2886.y, 2.0f, -1.0f));
                float v2908 = select(v2900, v2740, 0.0f);
                float v2910 = mad(v2757.z, v2741, mad(v2757.y, v2742, (v2744 * v2757.x)));
                float v2911 = mad(v2751.z, v2741, mad(v2751.y, v2742, (v2744 * v2751.x)));
                float v2912 = mad(v2757.z, v2743, mad(v2757.y, v2747, (v2750 * v2757.x)));
                float v2913 = mad(v2757.z, v2745, mad(v2757.y, v2748, (v2749 * v2757.x)));
                float v2916 = vertex.color0.z;
                float v2917 = mad(v1076.z, v2916, v2844);
                float v2920 = mad(v2751.z, v2743, mad(v2751.y, v2747, (v2750 * v2751.x)));
                uint v2924 = (12616645u * (v2213 & 0x00ffffffu) + 0x3c6ef35fu);
                float v2926 = select(v2900, v2738, 0.0f);
                float v2927 = sqrt(mad(v2179, v2179, mad(v2176, v2176, (v2182 * v2182))));
                uint v2931 = ((asuint(vertex.color0.y) & 0x00ffffffu) * 12616645u + 0x3c6ef35fu);
                float v2932 = mad(v2751.z, v2745, mad(v2751.y, v2748, (v2749 * v2751.x)));
                uint v2934 = (v2931 & 0x00ffffffu);
                uint v2935 = ((v2924 & 0x00ffffffu) * v2934 + (12616645u * (v2211 & 0x00ffffffu) + 0x3c6ef35fu));
                uint v2937 = (v2935 & 0x00ffffffu);
                uint v2938 = (v2937 * v2934 + v2924);
                float v2940 = mad(v2911, v2913, (-(v2932 * v2910)));
                uint v2944 = (v2937 * (v2938 & 0x00ffffffu) + v2931);
                float v2946 = mad(v2920, v2910, (-(v2911 * v2912)));
                float v2950 = mad(v2932, v2912, (-(v2920 * v2913)));
                float v2953 = f16tof32(v2159);
                float v2955 = mad(v2872, (f16tof32((v2159 >> 16u)) - v2953), v2953);
                float v2956 = select(v2900, v2739, 0.0f);
                float v2963 = (v2872 * v2755);
                float v2966 = mad(mad(v2910, v2926, mad(v2912, v2908, (v2913 * v2956))), v2963, (v2901 * v2955));
                float v2967 = mad(mad(v2911, v2926, mad(v2920, v2908, (v2932 * v2956))), v2963, (v2903 * v2955));
                uint v2969 = (28u & (v2136 >> 6u));
                float v2985 = (v2230 * v2230);
                float v2990 = mad(asfloat(coefficients[((v2969 + 32u) >> 2u)]), (v2985 * v2985), (v2985 * asfloat(coefficients[(v2969 >> 2u)])));
                float v2993 = mad(v2985, asfloat(coefficients[((v2969 + 96u) >> 2u)]), asfloat(coefficients[((v2969 + 64u) >> 2u)]));
                float v2995 = (v2990 * v2966);
                float v2996 = (v2993 * v2230);
                float v2998 = (v2990 * v2967);
                float v3001 = select((v2996 == 0.0f), 0.0f, (v2996 * (1.0f / max(asfloat(0x38d1b717u), v2801))));
                float v3002 = (v3001 * v2966);
                float v3003 = (v3001 * v2967);
                float v3004 = mad(v3002, v3002, 1.0f);
                float v3005 = mad(v3003, v3003, 1.0f);
                float v3012 = rsqrt(v3004);
                float v3020 = rsqrt(v3005);
                float v3023 = (select((v2995 == 0.0f), 0.0f, (v2995 * (1.0f / v3002))) * (-1.0f + sqrt(v3004)));
                float v3027 = (select((v2998 == 0.0f), 0.0f, (v2998 * (1.0f / v3003))) * (-1.0f + sqrt(v3005)));
                float v3028 = select((asfloat(0x3a83126fu) < abs(v3002)), v3023, 0.0f);
                float v3030 = mad(v3028, v2940, (-(v2995 * v2912)));

                float4 v3046 = paramData.Load<float4>((params.base + 128u));
                float v3049 = select((asfloat(0x3a83126fu) < abs(v3003)), v3027, 0.0f);
                float v3053 = mad(v3028, v2946, (-(v2995 * v2913)));
                float v3055 = mad(v3028, v2950, (-(v2995 * v2910)));
                float v3074 = mad((-mad(v3049, v2940, (-(v2998 * v2920)))), v3020, (-select((v3030 == 0.0f), 0.0f, (v3030 * v3012))));
                float v3077 = mad((-mad(v3049, v2946, (-(v2998 * v2932)))), v3020, (-select((v3053 == 0.0f), 0.0f, (v3053 * v3012))));
                uint v3079 = ((v2938 >> 12u) ^ v2938);
                float v3082 = mad((-mad(v3049, v2950, (-(v2998 * v2911)))), v3020, (-select((v3055 == 0.0f), 0.0f, (v3055 * v3012))));
                uint v3083 = ((v2944 >> 12u) ^ v2944);
                uint v3084 = (v3083 & 0x00ffffffu);
                uint v3086 = ((v3079 * v3084 + ((v2935 >> 12u) ^ v2935)) & 0x00ffffffu);
                uint v3088 = ((v3086 * v3084 + v3079) & 0x00ffffffu);
                uint v3091 = (12616645u * v3088 + 0x3c6ef35fu);
                uint v3094 = (12616645u * ((v3086 * v3088 + v3083) & 0x00ffffffu) + 0x3c6ef35fu);
                float v3096 = (asfloat(0x33800000u) * float(v3086));
                uint v3098 = (v3094 & 0x00ffffffu);
                uint v3099 = ((v3091 & 0x00ffffffu) * v3098 + (12616645u * v3086 + 0x3c6ef35fu));
                float v3100 = (asfloat(0x33800000u) * float(v3088));
                uint v3101 = (v3099 & 0x00ffffffu);
                uint v3102 = (v3101 * v3098 + v3091);
                uint v3105 = (v3101 * (v3102 & 0x00ffffffu) + v3094);
                uint v3109 = ((v3102 >> 12u) ^ v3102);
                float v3112 = ((asfloat(0x3c23d70au) * v3046.w) * v2917);
                uint v3113 = (((v3105 >> 12u) ^ v3105) & 0x00ffffffu);
                uint v3115 = ((v3109 * v3113 + ((v3099 >> 12u) ^ v3099)) & 0x00ffffffu);
                float v3120 = mad(asfloat(0x34000000u), float(v3115), -1.0f);
                float v3121 = mad(asfloat(0x34000000u), float((0x00ffffffu & (v3115 * v3113 + v3109))), -1.0f);
                float v3124 = rsqrt(mad(v3120, v3120, (v3121 * v3121)));
                float v3127 = select((v3120 == 0.0f), 0.0f, (v3120 * v3124));
                float v3130 = select((v3121 == 0.0f), 0.0f, (v3121 * v3124));
                float v3132 = ((asfloat(0x3c23d70au) * v3046.z) * v2917);
                float4 v3137 = noise.SampleLevel(noiseSampler, float2(mad(v3127, v3132, v3096), mad(v3130, v3132, v3100)), 0.0f);
                float4 v3144 = noise.SampleLevel(noiseSampler, float2(mad(v3127, v3112, v3096), mad(v3130, v3112, v3100)), 0.0f);
                float v3151 = (v2927 - v3046.x);
                float v3155 = select((v3151 == 0.0f), 0.0f, (v3151 * (1.0f / (v3046.y - v3046.x))));
                float4 v3157 = curve.SampleLevel(curveSampler, saturate(v3155), 0.0f);
                float4 v3160 = paramData.Load<float4>((params.base + 144u));
                float v3165 = saturate(v3157.y);
                float v3172 = (asfloat(0x3c23d70au) * v2916);
                float v3173 = select(v2228, v2222, 1.0f);
                float v3175 = mad(v3165, ((v3144.y - v3137.y) * 2.0f), mad(v3137.y, 2.0f, -1.0f));
                float v3176 = mad(v3165, ((v3144.x - v3137.x) * 2.0f), mad(v3137.x, 2.0f, -1.0f));
                float v3181 = mad(v3165, ((v3144.z - v3137.z) * 2.0f), mad(v3137.z, 2.0f, -1.0f));
                float v3189 = ((v3172 * v3175) * mad(v3165, (v3160.w - v3160.z), v3160.z));
                float v3190 = ((v3172 * v3176) * mad(v3165, (v3160.y - v3160.x), v3160.x));
                float v3191 = ((v3172 * v3181) * mad(v3165, (v1076.y - v1076.x), v1076.x));
                float v3195 = mad(v3190, tangentX, mad(v3189, v1061, mad(v3074, v3173, v2735)));
                float v3196 = mad(v3190, tangentY, mad(v3189, v1062, mad(v3077, v3173, v2737)));
                float v3197 = mad(v3190, tangentZ, mad(v3189, v1063, mad(v3082, v3173, v2736)));
                float v3198 = mad(v3191, normalX, v3195);
                float v3199 = mad(v3191, normalY, v3196);
                float v3200 = mad(v3191, normalZ, v3197);
                v3203 = v3198;
                v3204 = v3200;
                v3205 = v3199;
                v3206 = v2950;
                v3207 = v2801;
                v3208 = v2747;
                v3209 = v2748;
                v3210 = v2750;
                v3211 = v2913;
                v3212 = v2910;
            }
            float v3213 = (v3205 + local.y);
            float v3214 = (v3203 + local.x);
            float v3215 = (v3204 + local.z);
            float v5224, v5225, v5226;
            if (hasOverride) {
                v5224 = 0.0f;
                v5225 = 0.0f;
                v5226 = 0.0f;
            } else {
                float3 fieldOrigin = cameraData.Load<float3>(cameraView.base + 192);
                Buf tiles = buf(descriptors.Load(tableAt.x + 296));
                float2 tileOrigin = asfloat(tiles.L2(0));
                float v3257 = (0.001953125f * ((oldX - fieldOrigin.x) - tileOrigin.x));
                float v3258 = (0.001953125f * ((oldY - fieldOrigin.y) - tileOrigin.y));
                float v3294;
                if (((0.0f <= v3258) & (0.0f <= v3257))) {
                    if (((2.0f > v3258) & (2.0f > v3257))) {
                        float v3271 = frac(v3257);
                        float v3277 = frac(v3258);
                        uint v3283 = min((8u + (((uint(v3258) << 1u) + uint(v3257)) << 2u)), (LIMIT - tiles.base));
                        uint v3285 = tiles.L(v3283);
                        Texture2D<float4> v3290 = ResourceDescriptorHeap[NonUniformResourceIndex(min((v3285 & 0x07ffffffu), 606782u))];
                        float4 v3291 = v3290.SampleLevel(curveSampler, float2(select((v3271 >= 1.0f), 0.99999994f, v3271), (1.0f - select((v3277 >= 1.0f), 0.99999994f, v3277))), 0.0f);
                        v3294 = v3291.y;
                    } else {
                        v3294 = 0.0f;
                    }
                } else {
                    v3294 = 0.0f;
                }
                Buf profile = buf(descriptors.Load(tableAt.y));
                ByteAddressBuffer profiles = ResourceDescriptorHeap[profile.slot];
                uint profileBase = profile.base;
                uint profileLimit = LIMIT - profileBase;
                uint v3312 = (((max(dimensions(profiles).x, profileBase) - profileBase) / 80u) + 0xffffffffu);

                uint v3317 = profiles.Load<uint>((min((v3312 * 80u), profileLimit) + profileBase));
                uint v3320 = ((viewBits & 3u) << 2u);
                uint v3322 = windData.Load<uint>((820u + v3320));
                float v3326 = (f16tof32((v3317 >> 16u)) * asfloat(0x3f4ccccdu));
                uint v3328 = bits(v3322, 2u, 1u);
                float v3332 = (mad(v3326, previousZ.x, oldX) - fieldOrigin.x);
                float v3333 = (mad(v3326, previousZ.y, oldY) - fieldOrigin.y);
                float v3334 = (mad(v3326, previousZ.z, oldZ) - fieldOrigin.z);
                float v3459, v3460, v3461, v3462;
                if (((v3322 & 4u) == 0u)) {
                    float3 v3399 = windData.Load<float3>((976u + v3320));
                    float3 v3404 = windData.Load<float3>((1012u + v3320));
                    float v3409 = windData.Load<float>((1028u + v3320));
                    float v3414 = (v3404.x * (v3332 - v3399.x));
                    float v3415 = (v3404.y * (v3333 - v3399.y));
                    float v3416 = (v3404.z * (v3334 - v3399.z));
                    float v3417 = (v3409 * v3414);
                    float v3418 = mad(v3414, v3409, -0.5f);
                    float v3419 = (v3409 * v3415);
                    float v3420 = mad(v3415, v3409, -0.5f);
                    float v3421 = (v3409 * v3416);
                    float v3422 = mad(v3416, v3409, -0.5f);
                    bool v3430 = ((abs(v3422) <= 0.5f) & ((abs(v3420) <= 0.5f) & (abs(v3418) <= 0.5f)));
                    if (v3430) {
                        float v3442 = max(asfloat((0x7fffffffu & asuint(v3418))), asfloat((0x7fffffffu & asuint(v3420))));
                        float v3444 = (-0.5f + max(v3442, asfloat((0x7fffffffu & asuint(v3422)))));
                        float v3446 = saturate((-5.0f * v3444));
                        uint v3448 = descriptors.Load<uint>((tableAt.x + 540u));
                        Texture3D<float4> v3453 = ResourceDescriptorHeap[min((v3448 & 0x0fffffffu), 999999u)];
                        float4 v3454 = v3453.SampleLevel(volumeSampler, float3(v3417, v3419, v3421), 0.0f);
                        v3459 = v3454.x;
                        v3460 = v3454.y;
                        v3461 = v3454.z;
                        v3462 = v3446;
                    } else {
                        v3459 = 0.0f;
                        v3460 = 0.0f;
                        v3461 = 0.0f;
                        v3462 = 0.0f;
                    }
                } else {
                    float3 v3338 = windData.Load<float3>((1168u + v3320));
                    float3 v3343 = windData.Load<float3>((1204u + v3320));
                    float v3348 = (v3343.x * (v3332 - v3338.x));
                    float v3350 = windData.Load<float>((1220u + v3320));
                    float v3352 = mad(v3348, v3350, -0.5f);
                    float v3353 = (v3350 * v3348);
                    float v3357 = (v3343.y * (v3333 - v3338.y));
                    float v3359 = mad(v3357, v3350, -0.5f);
                    float v3360 = (v3343.z * (v3334 - v3338.z));
                    float v3361 = (v3350 * v3357);
                    float v3364 = mad(v3360, v3350, -0.5f);
                    float v3365 = (v3350 * v3360);
                    bool v3369 = ((abs(v3364) <= 0.5f) & ((abs(v3359) <= 0.5f) & (abs(v3352) <= 0.5f)));
                    if (v3369) {
                        float v3381 = max(asfloat((0x7fffffffu & asuint(v3352))), asfloat((0x7fffffffu & asuint(v3359))));
                        float v3383 = (-0.5f + max(v3381, asfloat((0x7fffffffu & asuint(v3364)))));
                        float v3385 = saturate((-10.0f * v3383));
                        uint v3387 = descriptors.Load<uint>((tableAt.x + 500u));
                        Texture3D<float4> v3392 = ResourceDescriptorHeap[min((v3387 & 0x0fffffffu), 999999u)];
                        float4 v3393 = v3392.SampleLevel(volumeSampler, float3(v3353, v3361, v3365), 0.0f);
                        v3459 = v3393.x;
                        v3460 = v3393.y;
                        v3461 = v3393.z;
                        v3462 = v3385;
                    } else {
                        v3459 = 0.0f;
                        v3460 = 0.0f;
                        v3461 = 0.0f;
                        v3462 = 0.0f;
                    }
                }
                float v3566, v3567, v3568, v3569;
                if (!(1.0f > v3462)) {
                    v3566 = v3459;
                    v3567 = v3460;
                    v3568 = v3462;
                    v3569 = v3461;
                } else {
                    float3 v3466 = windData.Load<float3>((1072u + v3320));
                    float v3471 = windData.Load<float>((1124u + v3320));
                    float3 v3474 = windData.Load<float3>((1108u + v3320));
                    float v3481 = (v3471 * (v3332 - v3466.x));
                    float v3482 = (v3471 * (v3333 - v3466.y));
                    float v3483 = (v3471 * (v3334 - v3466.z));
                    float v3484 = (v3474.x * v3481);
                    float v3485 = mad(v3481, v3474.x, -0.5f);
                    float v3486 = mad(v3482, v3474.y, -0.5f);
                    float v3487 = mad(v3483, v3474.z, -0.5f);
                    float v3488 = (v3474.y * v3482);
                    float v3489 = (v3474.z * v3483);
                    bool v3497 = ((abs(v3487) <= 0.5f) & ((abs(v3486) <= 0.5f) & (abs(v3485) <= 0.5f)));
                    if (v3497) {
                        float v3509 = max(asfloat((0x7fffffffu & asuint(v3485))), asfloat((0x7fffffffu & asuint(v3486))));
                        float v3511 = (-0.5f + max(v3509, asfloat((0x7fffffffu & asuint(v3487)))));
                        uint v3513 = descriptors.Load<uint>((tableAt.x + 388u));
                        Texture3D<float4> v3518 = ResourceDescriptorHeap[min((v3513 & 0x0fffffffu), 999999u)];
                        float4 v3519 = v3518.SampleLevel(volumeSampler, float3(v3484, v3488, v3489), 0.0f);
                        float4 v3524 = windData.Load<float4>((840u + v3320));
                        float2 v3530 = windData.Load<float2>((856u + v3320));
                        float v3534 = windData.Load<float>((968u + v3320));
                        float v3539 = mad((v3530.y - v3530.x), saturate((v3524.w * v3334)), v3530.x);
                        float v3541 = (-v3539);
                        float v3547 = mad(v3541, v3524.z, v3519.z);
                        float v3548 = mad(v3541, v3524.y, v3519.y);
                        float v3549 = mad(v3541, v3524.x, v3519.x);
                        float v3559 = mad(mad((-v3547), v3534, mad(v3541, v3524.z, v3461)), v3462, mad(v3534, v3547, (v3524.z * v3539)));
                        float v3560 = mad(mad((-v3549), v3534, mad(v3541, v3524.x, v3459)), v3462, mad(v3534, v3549, (v3524.x * v3539)));
                        float v3561 = mad(mad((-v3548), v3534, mad(v3541, v3524.y, v3460)), v3462, mad(v3534, v3548, (v3524.y * v3539)));
                        float v3563 = saturate((-10.0f * v3511));
                        v3566 = v3560;
                        v3567 = v3561;
                        v3568 = v3563;
                        v3569 = v3559;
                    } else {
                        v3566 = v3459;
                        v3567 = v3460;
                        v3568 = v3462;
                        v3569 = v3461;
                    }
                }
                bool v3571 = (1.0f > v3568);
                float v3839, v3840, v3841;
                if (select(v3571, false, (v3328 == 1u))) {
                    v3839 = v3566;
                    v3840 = v3567;
                    v3841 = v3569;
                } else {
                    float3 v3575 = windData.Load<float3>((864u + v3320));
                    float3 v3580 = windData.Load<float3>((880u + v3320));
                    float v3588 = (v3575.z * (v3332 - v3575.x));
                    float v3591 = (v3575.z * (v3333 - v3575.y));
                    uint v3593 = descriptors.Load<uint>((tableAt.x + 732u));
                    Texture2D<float4> v3598 = ResourceDescriptorHeap[min((v3593 & 0x0fffffffu), 999999u)];
                    float4 v3599 = v3598.SampleLevel(fieldSampler, float2((v3580.z * (v3332 - v3580.x)), (v3580.z * (v3333 - v3580.y))), 0.0f);
                    float3 v3604 = windData.Load<float3>((892u + v3320));
                    uint v3609 = windData.Load<uint>((964u + v3320));
                    float v3612 = (v3604.z * v3599.z);
                    float v3613 = (v3604.y * v3599.y);
                    float v3614 = (v3604.x * v3599.x);
                    float v3826, v3827, v3828, v3829, v3830, v3831;
                    if (v3609 == 0u) {
                        v3826 = 0.0f;
                        v3827 = 0.0f;
                        v3828 = 0.0f;
                        v3829 = 0.0f;
                        v3830 = 0.0f;
                        v3831 = 0.0f;
                    } else {
                        float v3617 = windData.Load<float>((876u + v3320));
                        uint v3620 = descriptors.Load<uint>((tableAt.x + 612u));
                        Texture2D<float4> v3625 = ResourceDescriptorHeap[min((v3620 & 0x0fffffffu), 999999u)];
                        float4 v3626 = v3625.SampleLevel(fieldSampler, float2(v3588, v3591), 0.0f);
                        float v3634 = (v3617 * mad(v3626.y, 2.0f, -1.0f));
                        float v3635 = (v3617 * mad(v3626.x, 2.0f, -1.0f));
                        float v3636 = mad(v3626.z, v3626.z, mad(v3626.x, v3626.x, (v3626.y * v3626.y)));
                        bool v3637 = (asfloat(0x3a83126fu) < v3636);
                        float v3639 = rsqrt(max(v3636, TINY));
                        uint v3642;
                        float v3643, v3644, v3645, v3646, v3647, v3648;
                        v3642 = 0u;
                        v3643 = 0.0f;
                        v3644 = 0.0f;
                        v3645 = 0.0f;
                        v3646 = 0.0f;
                        v3647 = 0.0f;
                        v3648 = 0.0f;
                        float v3804;
                        float v3812;
                        float v3816;
                        float v3817;
                        float v3818;
                        float v3819;
                        // The record index starts at zero and the watchdog caps it at 255.
                        uint gustBase = (viewBits >> 24) & 12u;
                        uint gustWord = descriptors.Load(tableAt.x + 724u);
                        Texture2D<float4> gustMap = ResourceDescriptorHeap[min(gustWord & 0x0fffffffu, 999999u)];
                        [loop] while (true) {
                            uint atGust = gustBase + v3642 * 60u;
                            float4 gustA = previousGusts.Load<float4>(atGust);
                            float4 gustB = previousGusts.Load<float4>(atGust + 16u);
                            float4 gustC = previousGusts.Load<float4>(atGust + 32u);
                            float2 gustD = previousGusts.Load<float2>(atGust + 52u);
                            float v3764 = (v3334 - gustA.z);
                            float v3765 = ((v3333 - gustA.y) + v3634);
                            float v3766 = ((v3332 - gustA.x) + v3635);
                            float v3773 = mad((-gustB.y), v3764, (-mad(gustA.w, v3766, (gustB.x * v3765))));
                            float v3776 = (gustD.x * mad(gustC.w, v3764, mad(gustC.y, v3766, (gustC.z * v3765))));
                            float4 v3784 = gustMap.SampleLevel(fieldSampler, float2(v3776, (gustD.x * v3773)), 0.0f);
                            uint v3800 = (v3642 + 1u);
                            v3804 = select((abs(gustB.z) > abs(v3648)), gustB.z, v3648);
                            float v3808 = (((gustD.y * v3614) * v3784.x) * select(v3637, (v3639 * v3626.x), 0.0f));
                            float v3809 = (((gustD.y * v3613) * v3784.y) * select(v3637, (v3639 * v3626.y), 0.0f));
                            float v3810 = (((gustD.y * v3612) * v3784.z) * select(v3637, (v3639 * v3626.z), 0.0f));
                            v3812 = select((abs(gustB.w) > abs(v3645)), gustB.w, v3645);
                            v3816 = max(v3647, v3808);
                            v3817 = max(v3646, v3809);
                            v3818 = max(v3643, v3810);
                            v3819 = select((abs(gustC.x) > abs(v3644)), gustC.x, v3644);
                            if (((v3800 >= v3609) | (v3800 >= 256u))) break;
                            v3642 = v3800;
                            v3643 = v3818;
                            v3644 = v3819;
                            v3645 = v3812;
                            v3646 = v3817;
                            v3647 = v3816;
                            v3648 = v3804;
                        }
                        v3826 = v3818;
                        v3827 = v3819;
                        v3828 = v3812;
                        v3829 = v3817;
                        v3830 = v3816;
                        v3831 = v3804;
                    }
                    float v3833 = ((v3829 + v3830) + v3826);
                    float v3834 = mad(v3833, v3831, v3566);
                    float v3835 = mad(v3833, v3828, v3567);
                    float v3836 = mad(v3833, v3827, v3569);
                    v3839 = v3834;
                    v3840 = v3835;
                    v3841 = v3836;
                }
                float v4196, v4197, v4198;
                if (v3571) {
                    uint v3845 = descriptors.Load<uint>((tableAt.x + 588u));
                    Texture2D<float4> v3850 = ResourceDescriptorHeap[min((v3845 & 0x0fffffffu), 999999u)];
                    uint4 v3851 = dimensions(v3850);
                    uint v3854 = (v3851.x - 1u);
                    uint v3858 = (bits(v3854, 2u, 14u) | ((v3851.y - 1u) << 14u));
                    float3 v3860 = windData.Load<float3>((916u + v3320));
                    float3 v3865 = windData.Load<float3>((936u + v3320));
                    float3 v3870 = windData.Load<float3>((948u + v3320));
                    uint v3877 = windData.Load<uint>((680u + v3320));
                    float v3881 = (v3865.y * (v3332 - v3860.x));
                    float v3883 = mad((-(v3333 - v3860.y)), v3865.z, 1.0f);
                    float4 v3884 = v3850.GatherRed(smp0, float2(v3881, v3883));
                    float v3895 = float(asint(((((v3854 & 3u) | (v3858 << 2u)) & 65535u) + 1u)));
                    float4 v3897 = windData.Load<float4>((840u + v3320));
                    float2 v3903 = windData.Load<float2>((856u + v3320));
                    uint v3906 = (v3877 << 1u);
                    float v3907 = mad(float(asint((bits(v3858, 14u, 16u) + 1u))), v3883, -0.5f);
                    float v3910 = frac(v3907);
                    float v3912 = select((v3910 >= 1.0f), 0.99999994f, v3910);
                    float v3913 = frac(mad(v3895, v3881, -0.5f));
                    float v3915 = select((v3913 >= 1.0f), 0.99999994f, v3913);
                    float v3917 = (v3884.x - v3884.w);
                    float v3918 = (v3884.z - v3884.w);
                    float v3928 = mad(v3918, v3915, v3884.w);
                    float v3929 = mad(v3870.z, v3884.y, mad((-v3870.z), v3918, (-(v3870.z * v3884.x))));
                    float v3931 = mad((v3870.z * ((v3884.y - v3884.z) - v3917)), v3915, (v3870.z * v3917));
                    float v3932 = (v3870.y + v3870.y);
                    float v3936 = ((v3870.x * -2.0f) * v3931);
                    float v3938 = (v3932 * mad(v3929, v3912, (v3870.z * v3918)));
                    float v3939 = (v3932 * (v3870.x + v3870.x));
                    float v3944 = mad((mad((v3884.y - v3884.x), v3915, v3884.x) - v3928), v3912, v3928);
                    float v3946 = mad((v3903.y - v3903.x), saturate((v3897.w * v3334)), v3903.x);
                    float v3947 = mad(v3865.x, v3944, v3860.z);
                    float v3949 = (v3897.x * v3946);
                    float v3950 = (v3897.y * v3946);
                    float v3951 = (v3897.z * v3946);
                    float v3952 = max(mad(v3939, v3939, mad(v3938, v3938, (v3936 * v3936))), TINY);
                    float v3953 = rsqrt(v3952);
                    float v3955 = (v3953 * (-v3939));
                    float v3956 = (v3938 * v3953);
                    float v3957 = (v3936 * v3953);
                    float3 windThen = volumeWind(v3877, v3906, volumeBase, float3(v3332, v3333, v3334), v3947, volumeSampler);
                    float v4144 = (windThen.y + v3950);
                    float v4145 = (windThen.x + v3949);
                    float v4146 = (windThen.z + v3951);
                    float v4150 = (-mad(v3955, v4146, mad(v3956, v4145, (v3957 * v4144))));
                    float v4151 = mad(v3957, v4150, v4144);
                    float v4152 = mad(v3956, v4150, v4145);
                    float v4153 = mad(v3955, v4150, v4146);
                    float v4156 = mad(v4153, v4153, mad(v4152, v4152, (v4151 * v4151)));
                    bool v4157 = (asfloat(0x3a83126fu) < v4156);
                    float v4160 = rsqrt(max(v4156, TINY));
                    float v4166 = sqrt(mad(v4146, v4146, mad(v4144, v4144, (v4145 * v4145))));
                    float v4174 = (select(v4157, ((v4160 * v4153) * v4166), 0.0f) - v4146);
                    float v4175 = (select(v4157, ((v4160 * v4151) * v4166), 0.0f) - v4144);
                    float v4176 = (select(v4157, ((v4160 * v4152) * v4166), 0.0f) - v4145);
                    float3 v4178 = windData.Load<float3>((904u + v3320));
                    float v4185 = (v4178.z * saturate(((v4178.x + (v3947 - v3334)) * v4178.y)));
                    float v4186 = mad(v4185, v4175, v4144);
                    float v4187 = mad(v4185, v4176, v4145);
                    float v4188 = mad(v4185, v4174, v4146);
                    float v4192 = mad((v3840 - v4186), v3568, v4186);
                    float v4193 = mad((v3839 - v4187), v3568, v4187);
                    float v4194 = mad((v3841 - v4188), v3568, v4188);
                    v4196 = v4193;
                    v4197 = v4192;
                    v4198 = v4194;
                } else {
                    v4196 = v3839;
                    v4197 = v3840;
                    v4198 = v3841;
                }
                uint v4200 = ((phaseSeed & 0x00ffffffu) * 12616645u + 0x3c6ef35fu);
                uint v4204 = (v4200 & 0x00ffffffu);
                uint v4206 = (12616645u * v4204 + 0x3c6ef35fu);
                uint v4211 = (12616645u * ((v4204 * 12616645u + 0x4cdf5a75u) & 0x00ffffffu) + 0x3c6ef35fu);
                float v4212 = mad(previousX.z, previousX.z, mad(previousX.x, previousX.x, (previousX.y * previousX.y)));
                float v4213 = mad(previousY.z, previousY.z, mad(previousY.x, previousY.x, (previousY.y * previousY.y)));
                float v4214 = mad(previousZ.z, previousZ.z, mad(previousZ.x, previousZ.x, (previousZ.y * previousZ.y)));
                uint v4216 = (v4211 & 0x00ffffffu);
                uint v4217 = ((v4206 & 0x00ffffffu) * v4216 + v4200);
                float v4219 = windData.Load<float>((960u + v3320));
                uint v4221 = (profileIndex * 80u);
                float3 v4225 = profiles.Load<float3>((min((v4221 + 56u), profileLimit) + profileBase));
                float3 v4232 = profiles.Load<float3>((min((v4221 + 68u), profileLimit) + profileBase));
                uint v4238 = profiles.Load<uint>((min(v4221, profileLimit) + profileBase));
                uint4 packedParams = read4(profiles, profileBase, v4221 + 12u);
                uint v4243 = packedParams.x, v4248 = packedParams.y, v4253 = packedParams.z, v4258 = packedParams.w;
                uint v4260 = (v4217 & 0x00ffffffu);
                uint v4261 = (v4260 * v4216 + v4206);
                uint v4266 = (v4260 * (v4261 & 0x00ffffffu) + v4211);
                float v4270 = (v4219 * v4196);
                uint v4272 = ((v4261 >> 12u) ^ v4261);
                float v4273 = (v4219 * v4198);
                uint v4276 = ((v4266 >> 12u) ^ v4266);
                float v4277 = (v4219 * v4197);
                uint v4280 = (v4276 & 0x00ffffffu);
                uint v4285 = ((v4272 * v4280 + ((v4217 >> 12u) ^ v4217)) & 0x00ffffffu);
                float v4287 = mad(previousX.z, v4273, mad(previousX.y, v4277, (v4270 * previousX.x)));
                float v4288 = mad(previousY.z, v4273, mad(previousY.y, v4277, (v4270 * previousY.x)));
                float v4289 = mad(previousZ.z, v4273, mad(previousZ.y, v4277, (v4270 * previousZ.x)));
                uint v4290 = ((v4285 * v4280 + v4272) & 0x00ffffffu);
                float v4294 = select((v4287 == 0.0f), 0.0f, (rsqrt(v4212) * v4287));
                float v4297 = select((v4288 == 0.0f), 0.0f, (rsqrt(v4213) * v4288));
                float v4301 = select((v4289 == 0.0f), 0.0f, (rsqrt(v4214) * v4289));
                float v4302 = float((0x00ffffffu & (v4285 * v4290 + v4276)));
                float v4304 = select((0.0f < v4212), v4294, 0.0f);
                float v4307 = (local.z - v4225.z);
                float v4309 = select((0.0f < v4213), v4297, 0.0f);
                float v4311 = mad((local.x - v4225.x), v4232.x, ((local.y - v4225.y) * v4232.y));
                float v4312 = select((0.0f < v4214), v4301, 0.0f);
                uint v4313 = (v4238 & 255u);
                bool v4314 = (v4313 == 0u);
                float v4315 = mad(v4307, v4232.z, v4311);
                float v4328, v4329, v4330, v4331, v4332, v4333, v4334, v4335, v4336, v4337, v4338, v4339, v4340, v4341, v4342, v4343;
                if (v4314) {
                    float v4320 = mad(v4312, v4312, mad(v4309, v4309, (v4304 * v4304)));
                    float v4322 = rsqrt(max(v4320, TINY));
                    float v4323 = sqrt(v4320);
                    float v4324 = (v4312 * v4322);
                    float v4325 = (v4309 * v4322);
                    float v4326 = (v4304 * v4322);
                    v4328 = 0.0f;
                    v4329 = 0.0f;
                    v4330 = 0.0f;
                    v4331 = v4323;
                    v4332 = v4324;
                    v4333 = v4325;
                    v4334 = v4326;
                    v4335 = 0.0f;
                    v4336 = 1.0f;
                    v4337 = 0.0f;
                    v4338 = 1.0f;
                    v4339 = 0.0f;
                    v4340 = 0.0f;
                    v4341 = 0.0f;
                    v4342 = 1.0f;
                    v4343 = 0.0f;
                } else {
                    v4328 = v3294;
                    v4329 = v4301;
                    v4330 = v4302;
                    v4331 = v4307;
                    v4332 = v4312;
                    v4333 = v4309;
                    v4334 = v4304;
                    v4335 = v4294;
                    v4336 = v4297;
                    v4337 = v3206;
                    v4338 = v3207;
                    v4339 = v3208;
                    v4340 = v3209;
                    v4341 = v3210;
                    v4342 = v3211;
                    v4343 = v3212;
                }
                float v4344 = float(v4285);
                float v4345 = float(v4290);
                uint v4347 = asuint((asfloat(0x33800000u) * v4302));
                float v4348 = (1.0f - v3294);
                uint v4766;
                float v4753, v4754, v4755, v4756, v4757, v4758, v4759, v4760, v4761, v4762, v4763, v4764, v4765, v4767, v4768, v4769;
                // The entire chain and its final blend share the curve, noise and clock.
                uint curveWord = descriptors.Load(tableAt.y + 40);
                uint noiseWord = descriptors.Load(tableAt.x + 480);
                Texture1D<float4> curve = ResourceDescriptorHeap[min(curveWord & 0x0fffffffu, 999999u)];
                Texture2D<float4> noise = ResourceDescriptorHeap[min(noiseWord & 0x0fffffffu, 999999u)];
                float windTime = asfloat(buf(descriptors.Load(tableAt.x + 220)).L(1548));
                if (v4314) {
                    v4753 = v4328;
                    v4754 = v4329;
                    v4755 = v4330;
                    v4756 = v4331;
                    v4757 = v4332;
                    v4758 = v4333;
                    v4759 = v4334;
                    v4760 = v4335;
                    v4761 = v4336;
                    v4762 = v4337;
                    v4763 = v4338;
                    v4764 = v4339;
                    v4765 = v4340;
                    v4766 = v4347;
                    v4767 = v4341;
                    v4768 = v4342;
                    v4769 = v4343;
                } else {
                    float v4351 = f16tof32(v4243);
                    float v4353 = mad(v4332, v4332, mad(v4333, v4333, (v4334 * v4334)));
                    float v4355 = rsqrt(max(v4353, TINY));
                    uint2 v4359 = profiles.Load<uint2>((min((v4221 + 4u), profileLimit) + profileBase));
                    float v4362 = sqrt(v4353);
                    float v4363 = (v4334 * v4355);
                    float v4364 = (v4333 * v4355);
                    float v4365 = (v4332 * v4355);
                    bool v4366 = (asfloat(0x38d1b717u) < v4362);
                    uint v4369, v4373, v4380;
                    float v4370, v4371, v4372, v4374, v4375, v4376, v4377, v4378, v4379, v4381, v4382, v4383;
                    v4369 = 0u;
                    v4370 = 0.0f;
                    v4371 = 0.0f;
                    v4372 = 0.0f;
                    v4373 = v4359.x;
                    v4374 = 0.0f;
                    v4375 = 1.0f;
                    v4376 = 0.0f;
                    v4377 = 1.0f;
                    v4378 = 0.0f;
                    v4379 = 0.0f;
                    v4380 = v4347;
                    v4381 = 0.0f;
                    v4382 = 1.0f;
                    v4383 = 0.0f;
                    uint v4499;
                    float v4732;
                    float v4733;
                    float v4734;
                    float v4735;
                    float v4736;
                    float v4737;
                    float v4738;
                    float v4739;
                    float v4740;
                    float v4742;
                    float v4743;
                    float v4744;
                    [loop] while (true) {
                        uint v4384 = (255u & v4373);
                        uint v4385 = (v4369 + 1u);
                        uint v4386 = (v4384 * 80u);
                        uint4 v4388 = profiles.Load<uint4>((v4386 + profileBase));
                        float4 v4393 = profiles.Load<float4>(((v4386 + 16u) + profileBase));
                        float3 v4400 = profiles.Load<float3>(((v4386 + 32u) + profileBase));
                        float3 v4406 = profiles.Load<float3>(((v4386 + 44u) + profileBase));
                        uint v4424;
                        float v4425;
                        if ((asint(v4385) < asint(v4313))) {
                            uint v4415 = select((v4385 == 4u), v4359.y, (v4373 >> 8u));
                            uint v4420 = profiles.Load<uint>(((((255u & v4415) * 80u) + 12u) + profileBase));
                            float v4422 = f16tof32(v4420);
                            v4424 = v4415;
                            v4425 = v4422;
                        } else {
                            v4424 = v4373;
                            v4425 = v4351;
                        }
                        uint v4426 = asuint(v4393.x);
                        uint v4427 = asuint(v4393.y);
                        uint v4428 = asuint(v4393.z);
                        uint v4432 = (12616645u * ((v4380 + v4384) & 0x00ffffffu) + 0x3c6ef35fu);
                        uint v4440 = (28u & (v4388.x >> 6u));
                        uint v4442 = (12616645u * (v4432 & 0x00ffffffu) + 0x3c6ef35fu);
                        uint v4445 = (12616645u * (v4442 & 0x00ffffffu) + v4432);
                        uint v4447 = (12616645u * (v4445 & 0x00ffffffu) + v4442);
                        uint v4451 = ((v4447 >> 12u) ^ v4447);
                        uint v4453 = (12616645u * (v4451 & 0x00ffffffu) + ((v4445 >> 12u) ^ v4445));
                        uint v4456 = (12616645u * (v4453 & 0x00ffffffu) + v4451);
                        uint v4458 = (((v4453 >> 12u) ^ v4453) & 0x00ffffffu);
                        uint v4459 = (12616645u * v4458 + 0x3c6ef35fu);
                        uint v4461 = (12616645u * (v4459 & 0x00ffffffu) + 0x3c6ef35fu);

                        uint v4480 = (12616645u * (v4461 & 0x00ffffffu) + v4459);
                        uint v4483 = (12616645u * (v4480 & 0x00ffffffu) + v4461);
                        float v4485 = (asfloat(0x33800000u) * (float(v4458) + v4344));
                        uint v4488 = ((v4483 >> 12u) ^ v4483);
                        float v4489 = (windTime * asfloat(0x3e22f983u));
                        uint v4491 = (12616645u * (v4488 & 0x00ffffffu) + ((v4480 >> 12u) ^ v4480));
                        float v4492 = ((f16tof32((v4427 >> 16u)) * asfloat(0x3c23d70au)) * v4489);
                        float v4493 = ((f16tof32(v4427) * asfloat(0x3c23d70au)) * v4489);
                        uint v4495 = (12616645u * (v4491 & 0x00ffffffu) + v4488);
                        v4499 = ((v4491 >> 12u) ^ v4491);
                        float v4506 = mad(asfloat(0x34000000u), float(((0x00ffffffu & v4495) ^ (v4495 >> 12u))), -1.0f);
                        float v4507 = mad(asfloat(0x34000000u), float((0x00ffffffu & v4499)), -1.0f);
                        float v4511 = f16tof32(v4426);
                        float v4514 = (v4362 - v4511);
                        float v4518 = (float(((0x00ffffffu & v4456) ^ (v4456 >> 12u))) + v4345);
                        float v4520 = rsqrt(max(mad(v4507, v4507, (v4506 * v4506)), TINY));
                        float v4521 = (asfloat(0x33800000u) * v4518);
                        float v4522 = (v4507 * v4520);
                        float v4523 = (v4506 * v4520);
                        float v4526 = select((v4514 == 0.0f), 0.0f, (v4514 * (1.0f / (f16tof32((v4426 >> 16u)) - v4511))));

                        float4 v4539 = curve.SampleLevel(curveSampler, saturate(v4526), 0.0f);

                        float4 v4548 = noise.SampleLevel(noiseSampler, float2(mad(v4492, v4522, v4485), mad(v4492, v4523, v4521)), 0.0f);
                        float4 v4551 = noise.SampleLevel(noiseSampler, float2(mad(v4493, v4522, v4485), mad(v4493, v4523, v4521)), 0.0f);
                        float v4578 = mad(v4400.z, v4379, mad(v4400.y, v4382, (v4400.x * v4383)));
                        float v4582 = (v4425 * v4425);
                        float v4583 = mad(v4406.z, v4379, mad(v4406.y, v4382, (v4406.x * v4383)));
                        float v4586 = f16tof32(v4428);
                        float v4588 = select(v4366, v4364, 0.0f);
                        float v4590 = mad(v4400.z, v4378, mad(v4400.y, v4381, (v4400.x * v4377)));
                        float v4593 = mad(v4406.z, v4378, mad(v4406.y, v4381, (v4406.x * v4377)));
                        float v4594 = (1.0f / max(asfloat(0x38d1b717u), f16tof32((v4388.x >> 16u))));
                        float v4595 = mad(v4400.z, v4375, mad(v4400.y, v4376, (v4400.x * v4374)));
                        float v4596 = select(v4366, v4363, 0.0f);
                        float v4598 = mad(v4406.z, v4375, mad(v4406.y, v4376, (v4406.x * v4374)));
                        float v4600 = select(v4366, v4365, 0.0f);
                        float v4606 = (v4539.x * f16tof32((v4388.w >> 16u)));
                        float v4610 = mad(v4606, (f16tof32((v4428 >> 16u)) - v4586), v4586);
                        float v4616 = mad(v4582, asfloat(coefficients[((v4440 + 96u) >> 2u)]), asfloat(coefficients[((v4440 + 64u) >> 2u)]));
                        float v4617 = mad(((v4548.x - v4551.x) * 2.0f), v4606, mad(v4551.x, 2.0f, -1.0f));
                        float v4618 = (v4606 * v4393.w);
                        float v4619 = mad(((v4548.y - v4551.y) * 2.0f), v4606, mad(v4551.y, 2.0f, -1.0f));
                        float v4624 = ((v4616 * v4425) * v4594);
                        float v4625 = mad(mad(v4595, v4600, mad(v4590, v4596, (v4578 * v4588))), v4618, (v4617 * v4610));
                        float v4629 = mad(v4598, v4578, (-(v4583 * v4595)));
                        float v4631 = mad(v4583, v4590, (-(v4593 * v4578)));
                        float v4632 = mad(mad(v4598, v4600, mad(v4593, v4596, (v4583 * v4588))), v4618, (v4619 * v4610));
                        float v4633 = (v4624 * v4625);
                        float v4637 = mad(v4593, v4595, (-(v4598 * v4590)));
                        float v4638 = (v4624 * v4632);
                        float v4639 = mad(v4633, v4633, 1.0f);
                        float v4641 = mad(asfloat(coefficients[((v4440 + 32u) >> 2u)]), (v4582 * v4582), (v4582 * asfloat(coefficients[(v4440 >> 2u)])));
                        float v4644 = mad(v4638, v4638, 1.0f);
                        float v4646 = (v4641 * v4625);
                        float v4648 = (-v4633);
                        float v4649 = mad(v4637, v4648, v4578);
                        float v4650 = (v4641 * v4632);
                        float v4651 = mad(v4638, v4583, mad(v4633, v4578, v4637));
                        float v4652 = (-v4638);
                        float v4653 = mad(v4637, v4652, v4583);
                        float v4659 = mad(v4638, v4593, mad(v4633, v4590, v4629));
                        float v4663 = mad(v4629, v4652, v4593);
                        float v4665 = mad(v4629, v4648, v4590);
                        float v4667 = (select((v4646 == 0.0f), 0.0f, (v4646 * (1.0f / v4633))) * (-1.0f + sqrt(v4639)));
                        float v4673 = mad(v4631, v4648, v4595);
                        float v4676 = mad(v4638, v4598, mad(v4633, v4595, v4631));
                        float v4678 = mad(v4631, v4652, v4598);
                        float v4682 = (select((v4650 == 0.0f), 0.0f, (v4650 * (1.0f / v4638))) * (-1.0f + sqrt(v4644)));
                        float v4686 = rsqrt(v4639);
                        float v4690 = rsqrt(v4644);
                        float v4692 = select((asfloat(0x3a83126fu) < abs(v4633)), v4667, 0.0f);
                        float v4694 = mad(v4692, v4629, (-(v4646 * v4590)));
                        float v4696 = mad(v4692, v4637, (-(v4646 * v4578)));
                        float v4698 = mad(v4692, v4631, (-(v4646 * v4595)));
                        float v4701 = max(mad(v4673, v4673, mad(v4665, v4665, (v4649 * v4649))), TINY);
                        float v4702 = rsqrt(v4701);
                        float v4703 = select((asfloat(0x3a83126fu) < abs(v4638)), v4682, 0.0f);
                        float v4714 = max(mad(v4678, v4678, mad(v4663, v4663, (v4653 * v4653))), TINY);
                        float v4715 = rsqrt(v4714);
                        float v4723 = mad((-mad(v4703, v4631, (-(v4650 * v4598)))), v4690, (-select((v4698 == 0.0f), 0.0f, (v4698 * v4686))));
                        float v4724 = max(mad(v4676, v4676, mad(v4659, v4659, (v4651 * v4651))), TINY);
                        float v4725 = rsqrt(v4724);
                        float v4728 = mad((-mad(v4703, v4629, (-(v4650 * v4593)))), v4690, (-select((v4694 == 0.0f), 0.0f, (v4694 * v4686))));
                        float v4731 = mad((-mad(v4703, v4637, (-(v4650 * v4583)))), v4690, (-select((v4696 == 0.0f), 0.0f, (v4696 * v4686))));
                        v4732 = (v4702 * v4673);
                        v4733 = (v4715 * v4678);
                        v4734 = (v4715 * v4653);
                        v4735 = (v4715 * v4663);
                        v4736 = (v4702 * v4649);
                        v4737 = (v4702 * v4665);
                        v4738 = (v4725 * v4676);
                        v4739 = (v4725 * v4651);
                        v4740 = (v4725 * v4659);
                        float v4741 = select((v4369 == 0u), v4348, 1.0f);
                        v4742 = mad(v4723, v4741, v4370);
                        v4743 = mad(v4731, v4741, v4371);
                        v4744 = mad(v4728, v4741, v4372);
                        if (v4385 == v4313) break;
                        if (!(v4385 < 256u)) return;
                        v4369 = v4385;
                        v4370 = v4742;
                        v4371 = v4743;
                        v4372 = v4744;
                        v4373 = v4424;
                        v4374 = v4732;
                        v4375 = v4738;
                        v4376 = v4733;
                        v4377 = v4737;
                        v4378 = v4740;
                        v4379 = v4739;
                        v4380 = v4499;
                        v4381 = v4735;
                        v4382 = v4734;
                        v4383 = v4736;
                    }
                    v4753 = v4742;
                    v4754 = v4743;
                    v4755 = v4744;
                    v4756 = v4362;
                    v4757 = v4365;
                    v4758 = v4364;
                    v4759 = v4363;
                    v4760 = v4732;
                    v4761 = v4738;
                    v4762 = v4733;
                    v4763 = v4737;
                    v4764 = v4740;
                    v4765 = v4739;
                    v4766 = v4499;
                    v4767 = v4735;
                    v4768 = v4734;
                    v4769 = v4736;
                }
                float v4783 = saturate(v4315);
                float3 v4784 = profiles.Load<float3>((min((v4221 + 44u), profileLimit) + profileBase));
                float v4788 = profiles.Load<float>((min((v4221 + 28u), profileLimit) + profileBase));
                float3 v4790 = profiles.Load<float3>((min((v4221 + 32u), profileLimit) + profileBase));
                float v4795 = f16tof32(v4248);
                float v4796 = (v4756 - v4795);
                uint v4798 = (12616645u * ((v4766 + profileIndex) & 0x00ffffffu) + 0x3c6ef35fu);
                uint v4800 = (12616645u * (v4798 & 0x00ffffffu) + 0x3c6ef35fu);
                uint v4802 = (12616645u * (v4800 & 0x00ffffffu) + v4798);
                uint v4804 = (12616645u * (v4802 & 0x00ffffffu) + v4800);

                uint v4824 = ((v4804 >> 12u) ^ v4804);
                uint v4826 = (12616645u * (v4824 & 0x00ffffffu) + ((v4802 >> 12u) ^ v4802));
                uint v4829 = (12616645u * (v4826 & 0x00ffffffu) + v4824);
                uint v4834 = (((v4826 >> 12u) ^ v4826) & 0x00ffffffu);
                uint v4835 = (12616645u * v4834 + 0x3c6ef35fu);
                uint v4838 = (12616645u * (v4835 & 0x00ffffffu) + 0x3c6ef35fu);
                uint v4840 = (12616645u * (v4838 & 0x00ffffffu) + v4835);
                uint v4842 = (12616645u * (v4840 & 0x00ffffffu) + v4838);
                uint v4846 = ((v4842 >> 12u) ^ v4842);
                uint v4848 = (12616645u * (v4846 & 0x00ffffffu) + ((v4840 >> 12u) ^ v4840));
                uint v4849 = (v4848 & 0x00ffffffu);
                uint v4850 = (12616645u * v4849 + v4846);
                float v4860 = mad(asfloat(0x34000000u), float((v4849 ^ (v4848 >> 12u))), -1.0f);
                float v4862 = mad(asfloat(0x34000000u), float(((0x00ffffffu & v4850) ^ (v4850 >> 12u))), -1.0f);
                float v4870 = (windTime * asfloat(0x3e22f983u));
                float v4875 = rsqrt(max(mad(v4860, v4860, (v4862 * v4862)), TINY));
                float v4877 = (v4862 * v4875);
                float v4878 = (v4860 * v4875);
                float v4881 = select((v4796 == 0.0f), 0.0f, (v4796 * (1.0f / (f16tof32((v4248 >> 16u)) - v4795))));

                float4 v4890 = curve.SampleLevel(curveSampler, saturate(v4881), 0.0f);
                float v4893 = (float(((0x00ffffffu & v4829) ^ (v4829 >> 12u))) + v4345);
                float v4894 = ((f16tof32(v4253) * asfloat(0x3c23d70au)) * v4870);
                float v4895 = ((f16tof32((v4253 >> 16u)) * asfloat(0x3c23d70au)) * v4870);
                float v4898 = (v4890.x * f16tof32((v4243 >> 16u)));
                float v4899 = (asfloat(0x33800000u) * (float(v4834) + v4344));
                float v4900 = (asfloat(0x33800000u) * v4893);

                float4 v4912 = noise.SampleLevel(noiseSampler, float2(mad(v4894, v4878, v4899), mad(v4894, v4877, v4900)), 0.0f);
                float4 v4917 = noise.SampleLevel(noiseSampler, float2(mad(v4895, v4878, v4899), mad(v4895, v4877, v4900)), 0.0f);
                bool v4926 = (asfloat(0x38d1b717u) < v4756);
                float v4927 = mad(((v4917.x - v4912.x) * 2.0f), v4898, mad(v4912.x, 2.0f, -1.0f));
                float v4929 = mad(((v4917.y - v4912.y) * 2.0f), v4898, mad(v4912.y, 2.0f, -1.0f));
                float v4936 = mad(v4790.z, v4761, mad(v4790.y, v4762, (v4760 * v4790.x)));
                float v4937 = mad(v4784.z, v4761, mad(v4784.y, v4762, (v4760 * v4784.x)));
                float v4938 = mad(v4790.z, v4764, mad(v4790.y, v4767, (v4763 * v4790.x)));
                uint v4939 = (28u & (v4238 >> 6u));
                float v4940 = mad(v4790.z, v4765, mad(v4790.y, v4768, (v4769 * v4790.x)));
                float v4943 = (v4898 * v4788);
                float v4946 = select(v4926, v4758, 0.0f);
                float v4948 = vertex.color0.z;
                float v4949 = mad(v1076.z, v4948, v4870);
                float v4950 = mad(v4784.z, v4764, mad(v4784.y, v4767, (v4763 * v4784.x)));
                float v4951 = mad(v4784.z, v4765, mad(v4784.y, v4768, (v4769 * v4784.x)));
                float v4952 = select(v4926, v4757, 0.0f);
                uint v4957 = (12616645u * (asuint((asfloat(0x33800000u) * v4345)) & 0x00ffffffu) + 0x3c6ef35fu);
                float v4959 = mad(v4937, v4940, (-(v4951 * v4936)));
                float v4961 = sqrt(mad(v4273, v4273, mad(v4270, v4270, (v4277 * v4277))));
                uint v4963 = (12616645u * (asuint((asfloat(0x33800000u) * v4344)) & 0x00ffffffu) + 0x3c6ef35fu);
                uint v4965 = ((asuint(vertex.color0.y) & 0x00ffffffu) * 12616645u + 0x3c6ef35fu);
                float v4967 = mad(v4950, v4936, (-(v4937 * v4938)));
                uint v4970 = (v4965 & 0x00ffffffu);
                uint v4971 = ((v4957 & 0x00ffffffu) * v4970 + v4963);
                float v4973 = mad(v4951, v4938, (-(v4950 * v4940)));
                float v4976 = f16tof32(v4258);
                uint v4978 = (v4971 & 0x00ffffffu);
                uint v4979 = (v4978 * v4970 + v4957);
                float v4981 = mad(v4898, (f16tof32((v4258 >> 16u)) - v4976), v4976);
                float v4982 = select(v4926, v4759, 0.0f);
                uint v4984 = (v4978 * (v4979 & 0x00ffffffu) + v4965);
                float v4994 = mad(mad(v4936, v4952, mad(v4938, v4982, (v4940 * v4946))), v4943, (v4927 * v4981));
                float v4995 = mad(mad(v4937, v4952, mad(v4950, v4982, (v4951 * v4946))), v4943, (v4929 * v4981));
                float v5011 = (v4783 * v4783);
                float v5016 = mad(asfloat(coefficients[((v4939 + 32u) >> 2u)]), (v5011 * v5011), (v5011 * asfloat(coefficients[(v4939 >> 2u)])));
                float v5019 = mad(v5011, asfloat(coefficients[((v4939 + 96u) >> 2u)]), asfloat(coefficients[((v4939 + 64u) >> 2u)]));
                float v5021 = (v5016 * v4994);
                float v5022 = (v5016 * v4995);
                float v5024 = (1.0f / max(asfloat(0x38d1b717u), f16tof32((v4238 >> 16u))));
                float v5025 = ((v5019 * v4783) * v5024);
                float v5026 = (v5025 * v4994);
                float v5027 = (v5025 * v4995);
                float v5028 = mad(v5026, v5026, 1.0f);
                float v5029 = mad(v5027, v5027, 1.0f);
                float v5036 = rsqrt(v5028);
                float v5044 = rsqrt(v5029);
                float v5047 = (select((v5021 == 0.0f), 0.0f, (v5021 * (1.0f / v5026))) * (-1.0f + sqrt(v5028)));
                float v5051 = (select((v5022 == 0.0f), 0.0f, (v5022 * (1.0f / v5027))) * (-1.0f + sqrt(v5029)));
                float v5052 = select((asfloat(0x3a83126fu) < abs(v5026)), v5047, 0.0f);
                float v5054 = mad(v5052, v4959, (-(v5021 * v4938)));

                float4 v5070 = paramData.Load<float4>((params.base + 128u));
                float v5073 = select((asfloat(0x3a83126fu) < abs(v5027)), v5051, 0.0f);
                float v5077 = mad(v5052, v4967, (-(v5021 * v4940)));
                float v5079 = mad(v5052, v4973, (-(v5021 * v4936)));
                float v5098 = mad((-mad(v5073, v4959, (-(v5022 * v4950)))), v5044, (-select((v5054 == 0.0f), 0.0f, (v5054 * v5036))));
                float v5101 = mad((-mad(v5073, v4967, (-(v5022 * v4951)))), v5044, (-select((v5077 == 0.0f), 0.0f, (v5077 * v5036))));
                uint v5103 = ((v4979 >> 12u) ^ v4979);
                float v5106 = mad((-mad(v5073, v4973, (-(v5022 * v4937)))), v5044, (-select((v5079 == 0.0f), 0.0f, (v5079 * v5036))));
                uint v5107 = ((v4984 >> 12u) ^ v4984);
                uint v5108 = (v5107 & 0x00ffffffu);
                uint v5110 = ((v5103 * v5108 + ((v4971 >> 12u) ^ v4971)) & 0x00ffffffu);
                uint v5112 = ((v5110 * v5108 + v5103) & 0x00ffffffu);
                uint v5115 = (12616645u * v5112 + 0x3c6ef35fu);
                uint v5118 = (12616645u * ((v5110 * v5112 + v5107) & 0x00ffffffu) + 0x3c6ef35fu);
                float v5120 = (asfloat(0x33800000u) * float(v5110));
                uint v5122 = (v5118 & 0x00ffffffu);
                uint v5123 = ((v5115 & 0x00ffffffu) * v5122 + (12616645u * v5110 + 0x3c6ef35fu));
                float v5124 = (asfloat(0x33800000u) * float(v5112));
                uint v5125 = (v5123 & 0x00ffffffu);
                uint v5126 = (v5125 * v5122 + v5115);
                uint v5129 = (v5125 * (v5126 & 0x00ffffffu) + v5118);
                uint v5133 = ((v5126 >> 12u) ^ v5126);
                float v5136 = ((asfloat(0x3c23d70au) * v5070.w) * v4949);
                uint v5137 = (((v5129 >> 12u) ^ v5129) & 0x00ffffffu);
                uint v5139 = ((v5133 * v5137 + ((v5123 >> 12u) ^ v5123)) & 0x00ffffffu);
                float v5144 = mad(asfloat(0x34000000u), float(v5139), -1.0f);
                float v5145 = mad(asfloat(0x34000000u), float((0x00ffffffu & (v5139 * v5137 + v5133))), -1.0f);
                float v5149 = rsqrt(max(mad(v5144, v5144, (v5145 * v5145)), TINY));
                float v5150 = (v5144 * v5149);
                float v5151 = (v5145 * v5149);
                float v5153 = ((asfloat(0x3c23d70au) * v5070.z) * v4949);
                float4 v5158 = noise.SampleLevel(noiseSampler, float2(mad(v5150, v5153, v5120), mad(v5151, v5153, v5124)), 0.0f);
                float4 v5165 = noise.SampleLevel(noiseSampler, float2(mad(v5150, v5136, v5120), mad(v5151, v5136, v5124)), 0.0f);
                float v5172 = (v4961 - v5070.x);
                float v5176 = select((v5172 == 0.0f), 0.0f, (v5172 * (1.0f / (v5070.y - v5070.x))));
                float4 v5178 = curve.SampleLevel(curveSampler, saturate(v5176), 0.0f);
                float4 v5181 = paramData.Load<float4>((params.base + 144u));
                float v5186 = saturate(v5178.y);
                float v5193 = (asfloat(0x3c23d70au) * v4948);
                float v5194 = select(v4314, v4348, 1.0f);
                float v5196 = mad(v5186, ((v5165.y - v5158.y) * 2.0f), mad(v5158.y, 2.0f, -1.0f));
                float v5197 = mad(v5186, ((v5165.x - v5158.x) * 2.0f), mad(v5158.x, 2.0f, -1.0f));
                float v5202 = mad(v5186, ((v5165.z - v5158.z) * 2.0f), mad(v5158.z, 2.0f, -1.0f));
                float v5210 = ((v5193 * v5196) * mad(v5186, (v5181.w - v5181.z), v5181.z));
                float v5211 = ((v5193 * v5197) * mad(v5186, (v5181.y - v5181.x), v5181.x));
                float v5215 = ((v5193 * v5202) * mad(v5186, (v1076.y - v1076.x), v1076.x));
                float v5216 = mad(v5211, tangentX, mad(v5210, v1061, mad(v5098, v5194, v4755)));
                float v5217 = mad(v5211, tangentY, mad(v5210, v1062, mad(v5101, v5194, v4754)));
                float v5218 = mad(v5211, tangentZ, mad(v5210, v1063, mad(v5106, v5194, v4753)));
                float v5219 = mad(v5215, normalX, v5216);
                float v5220 = mad(v5215, normalY, v5217);
                float v5221 = mad(v5215, normalZ, v5218);
                v5224 = v5221;
                v5225 = v5220;
                v5226 = v5219;
            }
            float v5227 = (v5226 + local.x);
            float v5228 = (v5225 + local.y);
            float v5229 = (v5224 + local.z);
            oldLocalZ = v5229;
            oldLocalY = v5228;
            oldLocalX = v5227;
            localY = v3213;
            localX = v3214;
            localZ = v3215;
        }

        // Finish both transforms after the wind walks so that the projection
        // rows and the UV streams are not live across the loops.
        float3 n = float3(normalX, normalY, normalZ);
        if (len2(n) < 0.1f) n = float3(0, 0, 1);
        n = mad(n.z, worldZ.xyz, mad(n.y, worldY.xyz, n.x * worldX.xyz));
        vertex.normal = halves(rsqrt(max(len2(n), TINY)) * n);
        float3 tangent = mad(tangentZ, worldZ.xyz, mad(tangentY, worldY.xyz, worldX.xyz * tangentX));
        vertex.tangent = float4(halves(tangent), flip ? -1.0f : 1.0f);
        vertex.world = mad(localZ, worldZ.xyz, mad(localY, worldY.xyz, localX * worldX.xyz))
                       + float3(originX, originY, originZ);
        float3 was = mad(oldLocalZ, previousZ.xyz, mad(oldLocalY, previousY.xyz, oldLocalX * previousX.xyz))
                     + float3(oldX, oldY, oldZ);
        vertex.scale = sqrt(scaleSquared);

        float4 clip = project(cameraData, cameraView.base + 352u, vertex.world);
        float4 previous = project(cameraData, cameraView.base + 416u, was);
        uint3 motionViews = descriptors.Load3(tableAt.y + 24u);
        float2 viewport = asfloat(buf(motionViews.x).L2(68));
        vertex.prev = float4(viewport * (float2(0.5f, -0.5f) * previous.xy), previous.zw);
        uint hidden = buf(motionViews.z).L((instanceID >> 5) << 2) & (1u << (instanceWord & 31u));
        vertex.pos = hidden ? float4(0, 0, 0, 1) : clip;
        if (!hasTriangle) packed = hidden;

        Texture1D<float4> palette = ResourceDescriptorHeap[textureSlot(paletteWord)];
        uint width = ((dimensions(palette).x - 1u) & 65535u) + 1u;
        uint shiftBits = width & 7u;
        uint rows = width >> (8u - shiftBits);
        uint row = asint(paletteRow) < 0 ? 0u : paletteRow >> 24;
        uint column = uint(mad(255.0f, vertex.color0.b, 0.5f));
        uint texel = (row >= rows ? rows - 1u : row) * (256u >> shiftBits) + column;
        vertex.color1 = palette.Load(int2(texel, 0));
        vertex.coverage = float4(asfloat(0x3b808081u) * float(instanceAlpha), float(instanceID), windWeight, windPhase);
        vertex.mask = unpackColor(vertexData.Load(streamAddress(aux.x, vertexIndex))).rgb;

        float2 uv = readUV(streams.w, vertexIndex, scale.w);
        float2 uv1 = readUV(vertexData.Load(16), vertexIndex, scale.w);
        float selector = paramData.Load<float>(params.base + 172);
        float3 u = float3(1, 0, 0), v = float3(0, 1, 0);
        if (!(selector < 0)) {
            Buf rowsView = buf(descriptors.Load(tableAt.x + 192u));
            ByteAddressBuffer uvData = ResourceDescriptorHeap[rowsView.slot];
            uint offset = (materialWord >> 16) * 96u + uint(selector) * 12u;
            // Both UV sets share the same two rows. Keep the per-word
            // clamp and uint wrap fallback in read3 for boundary cases.
            u = asfloat(read3(uvData, rowsView.base, offset));
            v = asfloat(read3(uvData, rowsView.base, offset + 48u));
        }
        float2 col0 = float2(u.x, v.x), col1 = float2(u.y, v.y), bias = float2(u.z, v.z);
        vertex.uv = mad(col0, uv.x, mad(col1, uv.y, bias));
        vertex.uv1 = mad(col0, uv1.x, mad(col1, uv1.y, bias));
    } else {
        // When a lane has fewer local vertices than the first lane, the
        // packed program passes through these words in the unused slots.
        vertex.color0 = asfloat(uint4(np * primitiveSlot, primitiveSlot, piece.x << 1, piece.y >> 16));
        vertex.mask.xy = asfloat(uint2(np - 1u, primitiveSlot));
    }

    bool invalid = ((waveVertices - 1u) >= 128u) | ((waveTriangles - 1u) >= 128u);
    uint vertexCount = invalid ? 1u : waveVertices;
    uint triangleCount = invalid ? 1u : waveTriangles;
    SetMeshOutputCounts(vertexCount, triangleCount);
    if (tid < triangleCount) {
        uint3 t = (packed >> uint3(0, 10, 20)) & 1023u;
        // Testing against the validated count also enforces the 128 limit.
        bool valid = !invalid & (asint(packed) >= 0) & all(t < vertexCount);
        tris[tid] = valid ? t : uint3(0, 0, 0);
    }
    if (!invalid & (tid < vertexCount)) verts[tid] = vertex;
}
