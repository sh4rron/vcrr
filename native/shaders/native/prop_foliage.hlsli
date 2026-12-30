// Branches and leaves of instanced props. Both frames follow the same chain of branches.
// Work in the rest pose until the last step, including for the trees attached to bones.
#include "words.hlsli"

cbuffer Roots : register(b0, space0) { uint4 c[5]; }
ByteAddressBuffer tables : register(t252, space1);
ByteAddressBuffer vertices_ : register(t3, space1);
ByteAddressBuffer wind_ : register(t128, space1);
ByteAddressBuffer volumes_ : register(t0, space2);
ByteAddressBuffer gusts_ : register(t1, space2);
Texture2D<float4> noise_ : register(t2, space2);
Texture1D<float4> curve_ : register(t3, space2);
Texture2D<float4> gustMap : register(t4, space2);
Texture3D<float4> boxNow : register(t5, space2);
Texture3D<float4> turbulence : register(t6, space2);
Texture2D<float4> pushMap : register(t7, space2);
Texture2D<float4> wideMap : register(t8, space2);
Texture3D<float4> midNow : register(t9, space2);
Texture3D<float4> overNow : register(t10, space2);
Texture3D<float4> altNow : register(t11, space2);
Texture3D<float4> boxThen : register(t12, space2);
Texture3D<float4> midThen : register(t13, space2);
Texture3D<float4> altThen : register(t14, space2);
Texture3D<float4> overThen : register(t15, space2);
SamplerState nearest : register(s0, space0);

struct Out {
    precise float4 pos : SV_Position;
    precise float4 t0 : TEXCOORD0;
    float3 t1 : TEXCOORD1;
    float c3 : COLOR3;
    float3 t11 : TEXCOORD11;
    float3 t2 : TEXCOORD2;
    float3 t3 : TEXCOORD3;
    float3 t4 : TEXCOORD4;
    nointerpolation uint t5 : TEXCOORD5;
    float4 c1 : COLOR1;
    precise float4 t6 : TEXCOORD6;
};

static const uint LIMIT = 2147483584u;
uint offsetOf(Buf b, uint at) { return min(at, LIMIT - b.base); }
uint wordAt(Buf b, uint at) { return b.L(offsetOf(b, at)); }
uint indexOf(uint w) { return min(w & 134217727u, 606782u); }
uint streamAt(uint w, uint i) { return ((w >> 3) & 60) * i + ((w >> 7) & 33554428u); }
float2 fraction(float2 p) { float2 f = frac(p); return select(f >= 1, 0.99999994, f); }
float rangeAt(float x, float low, float high) { return saturate(mul0(x - low, 1 / (high - low))); }
float along(float3 p, float3 q) { return mad(p.z, q.z, mad(p.x, q.x, p.y * q.y)); }
float dot3(float3 p, float3 q) { return mad(p.z, q.z, mad(p.y, q.y, p.x * q.x)); }
float3 crossed(float3 a, float3 b) { return mad(a.yzx, b.zxy, -(a.zxy * b.yzx)); }
float3 turned(float3 x, float3 y, float3 z, float3 p) { return mad(p.z, z, mad(p.y, y, p.x * x)); }
float3 unit(float3 v, bool previous) {
    float l = len2(v);
    return previous ? v * rsqrt(max(l, TINY)) : mul0(v, rsqrt(l));
}

// The ground and the wind volumes. Nine lanes fetch the nine rows at once.
// A partial wave can start anywhere (packed pieces, wind mask or box edge).
// Only broadcast from lanes we know participated in the load.
#define ROW(r, i) WaveReadLaneAt(r, i)
struct Volume { float3 origin; float2 scale; float3 gain; float4 height; float3 lo, inv, low, range; uint4 info; };
Volume volumeAt(uint i, uint shift, bool share) {
    Volume v;
    const uint at = i * 144;
    if (share) {
        const uint4 r = volumes_.Load4(shift + at + min(WaveGetLaneIndex(), 8) * 16);
        v.origin = asfloat(ROW(r, 0).xyz);
        v.scale = asfloat(ROW(r, 1).zw);
        v.gain = asfloat(ROW(r, 2).yzw);
        v.height = asfloat(ROW(r, 3));
        v.lo = asfloat(ROW(r, 4).xyz);
        v.inv = asfloat(ROW(r, 5).xyz);
        v.low = asfloat(ROW(r, 6).xyz);
        v.range = asfloat(ROW(r, 7).xyz);
        v.info = ROW(r, 8);
    } else {
        const uint o = shift + at;
        v.origin = asfloat(volumes_.Load3(o));
        v.scale = asfloat(volumes_.Load2(o + 24));
        v.gain = asfloat(volumes_.Load3(o + 36));
        v.height = asfloat(volumes_.Load4(o + 48));
        v.lo = asfloat(volumes_.Load3(o + 64));
        v.inv = asfloat(volumes_.Load3(o + 80));
        v.low = asfloat(volumes_.Load3(o + 96));
        v.range = asfloat(volumes_.Load3(o + 112));
        v.info = volumes_.Load4(o + 128);
    }
    return v;
}

float3 nearGround(float3 p, uint w, uint shift, bool oldField, bool previous, uint groundSlot, float3 base) {
    Texture2D<float4> ground = ResourceDescriptorHeap[groundSlot];
    SamplerState s64 = SamplerDescriptorHeap[64];
    uint2 size;
    ground.GetDimensions(size.x, size.y);
    const float3 origin = asfloat(wind_.Load3(w + 236)), scale = asfloat(wind_.Load3(w + 256));
    const float3 t = asfloat(wind_.Load3(w + 268)), fall = asfloat(wind_.Load3(w + 224));
    const uint count = wind_.Load(w), start = oldField ? count : 0;
    const float2 uv = float2(scale.y * (p.x - origin.x), mad(-(p.y - origin.y), scale.z, 1));
    const float4 g = ground.GatherRed(nearest, uv);
    const float2 f = fraction(mad((float2)(((size - 1) & 65535) + 1), uv, -0.5));
    const float dx = g.x - g.w, dz = g.z - g.w, row = mad(dz, f.x, g.w);
    const float z = mad(scale.x, mad(mad(g.y - g.x, f.x, g.x) - row, f.y, row), origin.z);
    const float nx = (t.x * -2) * mad(t.z * ((g.y - g.z) - dx), f.x, t.z * dx);
    const float ny = (t.y + t.y) * mad(mad(t.z, g.y, mad(-t.z, dz, -(t.z * g.x))), f.y, t.z * dz);
    const float nz = (t.y + t.y) * (t.x + t.x);
    const float3 normal = unit(float3(ny, nx, -nz), previous);

    float3 sum = 0;
    const bool share = (WaveActiveBallot(true).x & 511) == 511;
    const uint n = start < start + count ? min(count, 256u) : 0;
    [loop] for (uint i = 0; i < n; ++i) {
        const Volume v = volumeAt(start + i, shift, share);
        Texture2D<float4> map = ResourceDescriptorHeap[indexOf(v.info.w)];
        const float2 at = float2(v.scale.x * (p.x - v.origin.x), mad(-(p.y - v.origin.y), v.scale.y, 1));
        const float3 sample_ = map.SampleLevel(s64, at, asfloat(v.info.y) * (p.z - v.origin.z)).xyz;
        float3 d = mad(saturate((sample_ - v.lo) * v.inv), v.range, v.low);
        const float l = v.info.z == 2 ? len2(d) : mad(d.x, d.x, d.y * d.y);
        const float3 dir = mul0(d, 9.99999975e-05 < l ? rsqrt(l) : 0);
        if (v.info.z == 1 || v.info.z == 2) d.xy = dir.xy;
        if (v.info.z == 2) d.z = dir.z;
        const float up = saturate(((p.z - z) - v.height.z) * v.height.w);
        const float down = saturate((v.height.x + (z - p.z)) * v.height.y);
        const float flat = 0 < up ? v.gain.y * up : v.gain.x * down;
        const float weight = asfloat(v.info.x) * (1 > up ? 1.0 : 0.0);
        sum = mad(float3(flat * d.xy, (v.gain.z * d.z) * (1 - max(up, down))), weight, sum);
    }
    const float3 wind = sum + base, tangent = mad(normal, -along(normal, wind), wind);
    const float l = len2(tangent), speed = sqrt(dot3(wind, wind));
    const float3 flat = 0.00100000005 < l ? unit(tangent, previous) * speed : 0;
    return mad(fall.z * saturate((fall.x + (z - p.z)) * fall.y), flat - wind, wind);
}

// The gusts are 60 bytes each. The last load overlaps the third by a word.
// The current list is a promoted table SRV, the previous list is still behind a word.
uint4 gustRow(Buf oldList, bool oldField, uint shift, uint at) {
    if (oldField) return oldList.L4(at);
    return gusts_.Load4(shift + at);
}
float3 withGusts(float3 wind, float3 p, uint w, uint shift, Buf oldList, bool oldField, bool previous) {
    const uint count = min(wind_.Load(w + 284), 256u);
    SamplerState s66 = SamplerDescriptorHeap[66];
    float3 top = 0, blow = 0;
    if (count != 0) {
        const float4 a = asfloat(wind_.Load4(w + 184));
        const float3 b = asfloat(wind_.Load3(w + 200)), amp = asfloat(wind_.Load3(w + 212));
        const float3 wide = amp * wideMap.SampleLevel(s66, b.z * (p.xy - b.xy), 0).xyz;
        const float3 push = pushMap.SampleLevel(s66, a.z * (p.xy - a.xy), 0).xyz;
        const float2 off = a.w * mad(push.xy, 2, -1);
        const float3 much = 0.00100000005 < len2(push) ? unit(push, previous) : 0;
        const bool share = (WaveActiveBallot(true).x & 15) == 15;
        [loop] for (uint i = 0; i < count; ++i) {
            const uint at = i * 60;
            float4 g0, g1, g2, g3;
            if (share) {
                const float4 row = asfloat(gustRow(oldList, oldField, shift, at + min(44u, WaveGetLaneIndex() * 16)));
                g0 = ROW(row, 0); g1 = ROW(row, 1); g2 = ROW(row, 2); g3 = ROW(row, 3);
            } else {
                g0 = asfloat(gustRow(oldList, oldField, shift, at));
                g1 = asfloat(gustRow(oldList, oldField, shift, at + 16));
                g2 = asfloat(gustRow(oldList, oldField, shift, at + 32));
                g3 = asfloat(gustRow(oldList, oldField, shift, at + 44));
            }
            const float3 r = float3((p.xy - g0.xy) + off, p.z - g0.z);
            const float2 uv = g3.z * float2(mad(g2.w, r.z, mad(g2.y, r.x, g2.z * r.y)), mad(-g1.y, r.z, -mad(g0.w, r.x, g1.x * r.y)));
            const float3 e = (g3.w * wide) * gustMap.SampleLevel(s66, uv, 0).xyz;
            const float3 way = float3(g1.zw, g2.x);
            top = max(top, float3(e.xy * much.xy, previous ? e.z * much.z : mul0(e.z, much.z)));
            blow = select(abs(way) > abs(blow), way, blow);
        }
    }
    return mad((top.y + top.x) + top.z, blow, wind);
}
#undef ROW

float edge(float3 d) { return max(max(abs(d.x), abs(d.y)), abs(d.z)); }
float3 fieldAt(float3 p, uint shifts, bool oldField, bool previous, Buf oldList, uint groundSlot, float strength) {
    SamplerState s64 = SamplerDescriptorHeap[64];
    const uint w = ((shifts & 3) << 2) + (oldField ? 680 : 0);
    const uint flags = wind_.Load(w + 140);
    const bool other = (flags & 4) != 0;
    const float2 power = asfloat(wind_.Load2(w + 92));
    const float amount = power.x * strength, speed = asfloat(wind_.Load(w + 280));
    const float4 base = asfloat(wind_.Load4(w + 160));
    const float2 height = asfloat(wind_.Load2(w + 176)), scale = asfloat(wind_.Load2(w + 288));
    const float high = mad(height.y - height.x, saturate(base.w * p.z), height.x);
    const uint box = w + (other ? 488 : 296);
    const float3 q = asfloat(wind_.Load3(box + 36)) * (p - asfloat(wind_.Load3(box)));
    const float k = asfloat(wind_.Load(box + 52));
    const float3 d = mad(q, k, -0.5);
    const float3 mid = asfloat(wind_.Load(w + 444)) * (p - asfloat(wind_.Load3(w + 392)));
    const float3 midS = asfloat(wind_.Load3(w + 428)), m = mad(mid, midS, -0.5);
    float3 wind = 0;
    float cover = 0, over = 0;
    if (all(abs(d) <= 0.5)) {
        cover = saturate((other ? -10.0 : -5.0) * (-0.5 + edge(d)));
        if (other) {
            float4 g;
            if (oldField) g = altThen.SampleLevel(s64, k * q, 0);
            else g = altNow.SampleLevel(s64, k * q, 0);
            wind = g.xyz;
            over = saturate(g.w * amount);
        } else {
            if (oldField) wind = boxThen.SampleLevel(s64, k * q, 0).xyz;
            else wind = boxNow.SampleLevel(s64, k * q, 0).xyz;
            if ((flags & 2) != 0 && 0 < amount) {
                const float lg = log2(1 - turbulence.SampleLevel(s64, k * q, 0).x);
                const float ex = 1 / min(max(mad(-sqrt(len2(wind)), 1 / asfloat(wind_.Load(w + 372)), 2 - power.y), 0.00100000005), 1);
                over = saturate((1 - exp2(lg == 0 || ex == 0 ? 0 : lg * ex)) * amount);
            }
        }
    }
    if (0 < over) {
        const float3 u = asfloat(wind_.Load(w + 636)) * (asfloat(wind_.Load3(w + 620)) * (p - asfloat(wind_.Load3(w + 584))));
        float3 g;
        if (oldField) g = overThen.SampleLevel(s64, u, 0).xyz;
        else g = overNow.SampleLevel(s64, u, 0).xyz;
        wind = mad(scale.y * g - wind, over, wind);
        cover = 1;
    }
    if (1 > cover && all(abs(m) <= 0.5)) {
        float3 g;
        if (oldField) g = midThen.SampleLevel(s64, midS * mid, 0).xyz;
        else g = midNow.SampleLevel(s64, midS * mid, 0).xyz;
        const float3 e = mad(-high, base.xyz, g);
        wind = mad(mad(-e, scale.x, mad(-high, base.xyz, wind)), cover, mad(scale.x, e, base.xyz * high));
        cover = saturate(-10 * (-0.5 + edge(m)));
    }

    // The prop flag that forces the outer field also disables deformation at the caller.
    // Keep the ground and gust loops disjoint, so no volume lives across a gust sample.
    if (over == 0) {
        float3 low = 0;
        if (1 > cover) low = nearGround(p, w, (shifts >> 28) & 12, oldField, previous, groundSlot, base.xyz * high);
        if (1 > cover || !other) wind = withGusts(wind, p, w, (shifts >> 26) & 12, oldList, oldField, previous);
        if (1 > cover) wind = mad(wind - low, cover, low);
    }
    return speed * wind;
}

// Hashes use the low 24 bits of each factor, but all 32 bits in the xor steps.
static const uint MASK24 = 16777215u, K = 12616645u, C = 1013904223u;
static const float INV24 = 5.96046448e-08;
uint3 mix3(uint3 s) {
    s.x += (s.y & MASK24) * (s.z & MASK24);
    s.y += (s.x & MASK24) * (s.z & MASK24);
    s.z += (s.x & MASK24) * (s.y & MASK24);
    s ^= s >> 12;
    s.x = (s.x + s.y * s.z) & MASK24;
    s.y = (s.y + s.x * s.z) & MASK24;
    s.z = (s.z + s.x * s.y) & MASK24;
    return s;
}
uint2 mix2(uint seed) {
    uint a = (seed & MASK24) * K + C, b = (a & MASK24) * K + C;
    a += (b & MASK24) * K; b += (a & MASK24) * K;
    a ^= a >> 12; b ^= b >> 12;
    a += (b & MASK24) * K; b += (a & MASK24) * K;
    return (uint2(a, b) ^ (uint2(a, b) >> 12)) & MASK24;
}
uint3 treeHash(uint seed) {
    const uint a = (seed & MASK24) * K + C, b = (a & MASK24) * K;
    return mix3(uint3(a, b + C, ((b + 1289706101u) & MASK24) * K + C));
}
uint positionSeed(float3 at) {
    precise float3 p = 10 * at;
    uint3 h = (uint3)(int3)p * 2438952949u + C;
    h.x += h.y * h.z; h.y += h.x * h.z; h.z += h.x * h.y;
    h ^= h >> 16;
    return h.x + h.y * h.z;
}
float2 noiseDir(uint2 h) {
    const float2 d = mad(1.1920929e-07, (float2)h, -1);
    return mul0(d, rsqrt(mad(d.x, d.x, d.y * d.y)));
}

struct Pose { float3 x, y, z, origin, pos; };
Pose poseOf(Buf b, uint at, float3 origin, float2 sector) {
    const float4 a = asfloat(b.L4(min(b.base + at, LIMIT) - b.base));
    const float4 d = asfloat(b.L4(min(b.base + at + 16, LIMIT) - b.base));
    const float4 e = asfloat(b.L4(min(b.base + at + 32, LIMIT) - b.base));
    Pose r;
    r.x = a.xyz; r.y = d.xyz; r.z = e.xyz; r.origin = float3(a.w, d.w, e.w);
    const float2 block = trunc(0.03125 * r.origin.xy);
    r.pos = float3(mad(32, block - sector, mad(-32, block, r.origin.xy - origin.xy)), r.origin.z - origin.z);
    return r;
}
struct Air { float3 dir; float speed; };
float projected(float3 axis, float3 wind) {
    const float l = len2(axis);
    return 0 < l ? mul0(dot3(axis, wind), rsqrt(l)) : 0;
}
Air airIn(Pose r, float3 wind, bool previous) {
    const float3 a = float3(projected(r.x, wind), projected(r.y, wind), projected(r.z, wind));
    const float l = dot3(a, a);
    Air air;
    air.speed = sqrt(l);
    air.dir = 9.99999975e-05 < air.speed ? (previous ? a * rsqrt(max(l, TINY)) : mul0(a, rsqrt(l))) : 0;
    return air;
}

// Branch records are 80 bytes. The next branch gives the attachment point on this one.
// For the vertex's own branch take its projection along the undeformed axis instead.
struct Branch { uint header; uint4 params; float gain; float3 u, v; };
Branch branchAt(Buf tree, uint at) {
    Branch b;
    b.header = wordAt(tree, at);
    b.params = tree.L4(offsetOf(tree, at + 12));
    const float4 row = asfloat(tree.L4(offsetOf(tree, at + 28)));
    b.gain = row.x; b.u = row.yzw;
    b.v = asfloat(tree.L3(offsetOf(tree, at + 44)));
    return b;
}
float pointOn(Buf tree, uint at, float3 local) {
    const float3 origin = asfloat(tree.L3(offsetOf(tree, at + 56)));
    const float3 axis = asfloat(tree.L3(offsetOf(tree, at + 68)));
    return saturate(along(local - origin, axis));
}

// Displacement (s^2, s^4) and slope (s, s^3) of the eight bending profiles.
static const float4 profiles[8] = {
    float4(0.221874997, 0.754028976, 0.443749994, 3.0161159),
    float4(0.332599998, 0.398923993, 0.665199995, 1.59569597),
    float4(0.374570996, 0.129427999, 0.749141991, 0.517711997),
    float4(0.36481601, 0.0245769992, 0.72963202, 0.098307997),
    float4(0.300000012, 0, 0.600000024, 0),
    float4(0.219999999, -0.00999999978, 0.439999998, -0.0399999991),
    float4(0.119999997, -0.0199999996, 0.239999995, 0.0799999982),
    float4(0, 0, 0, 0)
};
struct Beam { float displacement, slope; float2 uv, dir, hz, range, amount; float amp; };
float2 pairOf(uint w) { return f16tof32(uint2(w, w >> 16)); }
Beam beamOf(Branch b, float s, float2 tree, uint idx, inout uint seed) {
    Beam beam;
    const uint2 h = mix2(seed + idx), g = mix2(h.x);
    seed = g.x;
    beam.uv = INV24 * ((float2)h + tree);
    beam.dir = noiseDir(g);
    beam.amp = f16tof32(b.params.x >> 16);
    beam.range = pairOf(b.params.y);
    beam.hz = pairOf(b.params.z) * 0.00999999978;
    beam.amount = pairOf(b.params.w);
    const float4 profile = profiles[bits(b.header, 8, 3)];
    const float s2 = s * s;
    beam.displacement = mad(profile.y, s2 * s2, s2 * profile.x);
    beam.slope = mul0(mad(s2, profile.w, profile.z) * s, 1 / max(9.99999975e-05, f16tof32(b.header >> 16)));
    return beam;
}
struct Basis { float3 x, y, z; };
Basis upright() {
    Basis r; r.x = float3(1, 0, 0); r.y = float3(0, 1, 0); r.z = float3(0, 0, 1); return r;
}
float3 bend(Branch branch_, Beam b, Air air, float time, float fade, bool previous, bool trunk, inout Basis frame) {
    SamplerState s65 = SamplerDescriptorHeap[65], s67 = SamplerDescriptorHeap[67];
    const float ratio = rangeAt(air.speed, b.range.x, b.range.y);
    float w;
    if (trunk) w = b.amp * ratio;
    else w = (b.amp * fade) * curve_.SampleLevel(s65, ratio, 0).x;
    const float2 first = noise_.SampleLevel(s67, mad(b.hz.x * time, b.dir, b.uv), 0).xy;
    const float2 second = noise_.SampleLevel(s67, mad(b.hz.y * time, b.dir, b.uv), 0).xy;
    const float2 noise = mad((second - first) * 2, w, mad(first, 2, -1)) * mad(w, b.amount.y - b.amount.x, b.amount.x);
    const float3 u = trunk ? branch_.u : turned(frame.x, frame.y, frame.z, branch_.u);
    const float3 v = trunk ? branch_.v : turned(frame.x, frame.y, frame.z, branch_.v);
    const float3 axis = crossed(u, v);
    const float2 force = mad(float2(along(u, air.dir), along(v, air.dir)), w * branch_.gain, noise);
    const float2 slope = b.slope * force, step_ = b.displacement * force;
    const float2 l = mad(slope, slope, 1);
    const float2 shift = select(abs(slope) > 0.00100000005,
        float2(mul0(step_.x, 1 / slope.x), mul0(step_.y, 1 / slope.y)) * (-1 + sqrt(l)), 0);
    const float3 dx = mad(shift.x, axis, -(step_.x * u)), dy = mad(shift.y, axis, -(step_.y * v));
    frame.x = unit(mad(-slope.x, axis, u), previous);
    frame.y = unit(mad(-slope.y, axis, v), previous);
    frame.z = unit(mad(slope.y, v, mad(slope.x, u, axis)), previous);
    return mad(-dy, rsqrt(l.y), -mul0(dx, rsqrt(l.x)));
}

// A tree's bend, and the leaf motion along the tangent, bitangent and normal.
// Keeping the latter in this basis lets us defer skinning and normal decoding.
struct Motion { float3 bend, flutter; };
float shelterAt(Buf canopy, float2 place, float2 origin) {
    float2 tile = (place - origin) * 0.001953125;
    if (all(tile >= 0) && all(tile < 2)) {
        const uint i = ((uint)tile.y << 1) + (uint)tile.x;
        Texture2D<float4> map = ResourceDescriptorHeap[NonUniformResourceIndex(indexOf(wordAt(canopy, 8 + i * 4)))];
        SamplerState s65 = SamplerDescriptorHeap[65];
        const float2 uv = fraction(tile);
        return 1 - map.SampleLevel(s65, float2(uv.x, 1 - uv.y), 0).y;
    }
    return 1;
}
float3 flutterAt(float3 wind, float fade, float time, float blue, float2 uv, float2 dir, float4 k80, float4 k96, float3 k112) {
    SamplerState s65 = SamplerDescriptorHeap[65], s67 = SamplerDescriptorHeap[67];
    const float t = mad(k112.z, blue, time);
    const float2 phase = (0.00999999978 * k80.zw) * t;
    const float3 a = noise_.SampleLevel(s67, mad(dir, phase.x, uv), 0).xyz;
    const float3 b = noise_.SampleLevel(s67, mad(dir, phase.y, uv), 0).xyz;
    const float r = rangeAt(sqrt(len2(wind)), k80.x, k80.y);
    const float w = saturate(curve_.SampleLevel(s65, r, 0).y * fade);
    const float3 lo = float3(k96.xz, k112.x), hi = float3(k96.yw, k112.y);
    return ((0.00999999978 * blue) * mad(w, (b - a) * 2, mad(a, 2, -1))) * mad(w, hi - lo, lo);
}

void motion(uint a0, uint shifts, Buf tree, Buf k, Buf cam, Buf jitter, Buf config, Buf types, uint typeAt,
            Pose now, Pose then, uint seed, float3 local, uint branchId, float2 leaf, out Motion cur, out Motion prev) {
    SamplerState s65 = SamplerDescriptorHeap[65];
    const Buf canopy = buf(tables.Load(a0 + 296)), oldList = buf(tables.Load(a0 + 248));
    const uint groundSlot = min(tables.Load(a0 + 588) & 268435455u, 999999u);
    const float2 time = asfloat(buf(tables.Load(a0 + 220)).L2(1544)) * 0.159154937;
    const float3 origin = asfloat(cam.L3(192));
    const float2 tile = asfloat(canopy.L2(0));
    const float strength = asfloat(k.L(72));
    const float start = asfloat(config.L(2032)) * asfloat(wordAt(types, typeAt + 52));
    const float inv = asfloat(wordAt(types, typeAt + 60));
    const float3 eye = asfloat(jitter.L3(84));

    ByteAddressBuffer nodes = ResourceDescriptorHeap[tree.slot];
    uint bytes;
    nodes.GetDimensions(bytes);
    const uint last = (max(bytes, tree.base) - tree.base) / 80 - 1;
    const float height = f16tof32(wordAt(tree, last * 80) >> 16);
    const uint3 hash = treeHash(seed);
    const float2 treeXY = (float2)hash.xy;
    precise float3 random = INV24 * (float3)hash;
    const Pose pose[2] = {now, then};
    float2 fade = 1, shelter;
    uint f;
    [unroll] for (f = 0; f < 2; ++f) {
        shelter[f] = shelterAt(canopy, pose[f].pos.xy - origin.xy, tile);
        if (!(0 >= start)) {
            const float d = sqrt(len2(pose[f].pos - eye)) - start;
            // The current distance has a separate multiply and add. The previous one uses mad.
            precise float q = -d * inv + 1;
            fade[f] = 1 - curve_.SampleLevel(s65, saturate(f == 0 ? q : mad(-d, inv, 1)), 0).z;
        }
    }

    // The two near samples see different fields. Both distant samples use this frame's
    // field at full height, even for the previous pose. Keep just one copy of the field
    // code and skip the distant work altogether for waves with no transition.
    float3 current = 0, earlier = 0, farNow = 0, farThen = 0;
    const uint passes = WaveActiveAnyTrue(any(1 > fade)) ? 4 : 2;
    [loop] for (uint pass = 0; pass < passes; ++pass) {
        const bool previous = (pass & 1) != 0;
        const bool trunk = pass >= 2;
        if (!trunk || 1 > (previous ? fade.y : fade.x)) {
            const float3 pos = previous ? then.pos : now.pos, up = previous ? then.z : now.z;
            const float3 p = mad(trunk ? height : height * 0.800000012, up, pos) - origin;
            const float3 v = fieldAt(p, shifts, pass == 1, previous, oldList, groundSlot, strength);
            if (pass == 0) current = v;
            else if (pass == 1) earlier = v;
            else if (pass == 2) farNow = v;
            else farThen = v;
        }
    }

    // Walk the ancestors once. Each 80-byte record, hash, attachment, and polynomial
    // serves both frames. Only the two deformed bases and displacements are carried.
    const uint own = branchId * 80;
    const uint depth = wordAt(tree, own) & 255;
    const uint2 chain = tree.L2(offsetOf(tree, own + 4));
    const float s = pointOn(tree, own, local);
    const Air air[2] = {airIn(now, current, false), airIn(then, earlier, true)};
    Basis basis[2] = {upright(), upright()};
    float3 delta[2] = {(float3)0, (float3)0};
    uint run = asuint(random.z), ancestors = chain.x;
    [loop] for (uint i = 0; i <= depth; ++i) {
        const uint idx = i == depth ? branchId : ancestors & 255;
        const Branch b = branchAt(tree, idx * 80);
        ancestors = i == 3 ? chain.y : ancestors >> 8;
        const uint next = i + 1 < depth ? ancestors & 255 : branchId;
        const float attached = i == depth ? s : f16tof32(wordAt(tree, next * 80 + 12));
        const Beam beam = beamOf(b, attached, treeXY, idx, run);
        [unroll] for (f = 0; f < 2; ++f) {
            const float3 step_ = bend(b, beam, air[f], time[f], fade[f], f != 0, false, basis[f]);
            delta[f] = mad(step_, i == 0 ? shelter[f] : 1, delta[f]);
        }
    }

    if (any(1 > fade)) {
        const Branch trunk = branchAt(tree, last * 80);
        run = asuint(random.z);
        const Beam beam = beamOf(trunk, pointOn(tree, last * 80, local), treeXY, last, run);
        [unroll] for (f = 0; f < 2; ++f) {
            if (1 > fade[f]) {
                const Air farAir = airIn(pose[f], f == 0 ? farNow : farThen, f != 0);
                Basis unused = upright();
                const float3 d = bend(trunk, beam, farAir, time.x, 1, f != 0, true, unused);
                delta[f] = mad(delta[f] - d, fade[f], d);
            }
        }
    }

    const float4 k80 = asfloat(k.L4(80)), k96 = asfloat(k.L4(96));
    const float3 k112 = asfloat(k.L3(112));
    const uint3 h = mix3((asuint(float3(random.xy, leaf.x)) & MASK24) * K + C);
    const float2 uv = INV24 * (float2)h.xy, dir = noiseDir(mix3(h * K + C).xy);
    cur.bend = delta[0]; prev.bend = delta[1];
    cur.flutter = flutterAt(current, fade.x, time.x, leaf.y, uv, dir, k80, k96, k112);
    prev.flutter = flutterAt(earlier, fade.y, time.y, leaf.y, uv, dir, k80, k96, k112);
}

// Packed normal and tangent. The angle in the 10-bit form is reduced in turns.
void directions(uint word, out float3 N, out float3 T) {
    if ((int)word < 0) {
        const float2 e = mad(0.00195503421, (float2)uint2(word & 1023, bits(word, 10, 10)), -1);
        const float z = (1 - abs(e.x)) - abs(e.y);
        const float3 v = float3(folded(e, z), z);
        const float l = rsqrt(len2(v));
        N = mul0(v, l);
        const float angle = mad((float)bits(word, 20, 10), 0.00614192151, -3.14159274);
        float a = mad(angle, 0.159154937, -trunc(0.159154937 * angle));
        a = (a - round(a)) * 6.28318548;
        const float sn = sin(a), cs = cos(a), sign_ = 0 <= N.z ? 1 : -1;
        const float q = 1 / mad(l, z, sign_), sx = sign_ * N.x, yq = mul0(N.y, q), xyq = yq * N.x;
        T = float3(mad(mad(mul0(N.x, q), sx, -1), cs, -(xyq * sn)),
                   mad(sign_ * xyq, cs, -(mad(yq, N.y, -sign_) * sn)), mad(sx, cs, -(N.y * sn)));
    } else {
        const float2 e = mad(0.00784313772, (float2)uint2(word & 255, bits(word, 8, 8)), -1);
        const float2 t = mad(0.0157480314, (float2)uint2(bits(word, 16, 7), bits(word, 23, 7)), -1);
        const float z = (1 - abs(e.x)) - abs(e.y), w = (1 - abs(t.x)) - abs(t.y);
        N = unit(float3(folded(e, z), z), false);
        T = unit(float3(folded(t, w), w), false);
    }
}

#ifdef SKINNED
struct Skin { float4 x, y, z; };
Skin boneAt(Buf bones, uint i) {
    Skin b;
    b.x = asfloat(bones.L4(offsetOf(bones, i * 48)));
    b.y = asfloat(bones.L4(offsetOf(bones, i * 48 + 16)));
    b.z = asfloat(bones.L4(offsetOf(bones, i * 48 + 32)));
    return b;
}
float3 rotateBone(Skin b, float3 p) { return float3(dot3(b.x.xyz, p), dot3(b.y.xyz, p), dot3(b.z.xyz, p)); }
void skin(Buf bones, uint2 base, uint i, float3 local, inout float3 N, inout float3 T, out float3 now, out float3 then) {
    const uint3 streams = vertices_.Load3(24);
    const uint w = vertices_.Load(streamAt(streams.x, i));
    const uint4 ids = vertices_.Load4(streamAt(streams.z, i));
    const uint4 bone = ((streams.z & 15) == 5 ? uint4(ids.x & 255, bits(ids.x, 8, 8), bits(ids.x, 16, 8), ids.x >> 24) : ids) & 4095;
    const float4 weights = float4(unorm8(w & 255), unorm8(bits(w, 8, 8)), unorm8(bits(w, 16, 8)), unorm8(w >> 24));
    Skin a = boneAt(bones, base.x + bone.x), b = boneAt(bones, base.y + bone.x);
    a.x *= weights.x; a.y *= weights.x; a.z *= weights.x;
    b.x *= weights.x; b.y *= weights.x; b.z *= weights.x;
    [unroll] for (uint j = 1; j < 4; ++j) {
        if (weights[j] == 0) break;
        const Skin c0 = boneAt(bones, base.x + bone[j]), c1 = boneAt(bones, base.y + bone[j]);
        a.x = mad(c0.x, weights[j], a.x); a.y = mad(c0.y, weights[j], a.y); a.z = mad(c0.z, weights[j], a.z);
        b.x = mad(c1.x, weights[j], b.x); b.y = mad(c1.y, weights[j], b.y); b.z = mad(c1.z, weights[j], b.z);
    }
    N = unit(rotateBone(a, N), false);
    T = unit(rotateBone(a, T), false);
    now = rotateBone(a, local) + float3(a.x.w, a.y.w, a.z.w);
    then = rotateBone(b, local) + float3(b.x.w, b.y.w, b.z.w);
}
#endif

float3 displaced(float3 local, Motion m, float3 N, float3 T, float3 B) {
    return local + mad(m.flutter.z, N, mad(m.flutter.x, T, mad(m.flutter.y, B, m.bend)));
}
float4 project(Buf cam, uint at, float3 p) {
    const float4 a = asfloat(cam.L4(at)), b = asfloat(cam.L4(at + 16));
    const float4 d = asfloat(cam.L4(at + 32)), e = asfloat(cam.L4(at + 48));
    return e + mad(d, p.z, mad(b, p.y, a * p.x));
}

[numthreads(128, 1, 1)]
[outputtopology("triangle")]
void main(uint tid : SV_GroupIndex, uint3 group : SV_GroupID, out vertices Out verts[128], out indices uint3 tris[128]) {
    const uint zero = c[4].y;
    const uint3 tabs = (c[2 + zero].xyz >> 5) << 2;
    const uint a0 = tabs.x, a1 = tabs.y, cmd = c[3 + zero].y, shifts = c[4 + zero].z;
    const uint gid = group.x & 33554431u, pack = cmd >> 29;
    const uint4 table0 = tables.Load4(a1);
#ifdef SKINNED
    const uint4 table4 = tables.Load4(a1 + 16), tail = tables.Load4(a1 + 36);
    const Buf transforms = buf(table4.y), mesh = buf(table4.z), jitter = buf(table4.w);
#else
    const uint3 table4 = tables.Load3(a1 + 16);
    const uint4 tail = tables.Load4(a1 + 28);
    const Buf transforms = buf(table4.x), mesh = buf(table4.y), jitter = buf(table4.z);
#endif
    const Buf tree = buf(table0.x), previous = buf(table0.z), prop = buf(table0.w);
    const Buf meta = buf(tail.x), cull = buf(tail.y), cam = cbv(tail.w);
    const Buf config = buf(tables.Load(a0 + 200));
    const uint4 head = mesh.L4(0);
    const uint pieces = head.x & 131071u;
    const uint first = gid << pack;
    uint subV = 0, subP = 0;
    if (pack != 0) {
        subV = tid / ((head.w & 127) + 1);
        subP = tid / (bits(head.w, 7, 7) + 1);
    }
    const uint slot = first + subV;
    uint listed = 0, entry = 0xffffffffu;
    const bool list = (cmd & 134217728u) != 0;
    const uint listAt = (cmd << 2) & 536870908u;
#ifdef SKINNED
    if (pack != 0 && list) listed = wordAt(buf(tables.Load(a0 + 344)), listAt) >> 15;
#else
    if ((cmd & 268435456u) != 0) {
        uint view = cmd & 1023, at = ((cmd >> 6) & 2097136u) + slot;
        bool valid = true;
        if (list) {
            const uint word = wordAt(buf(tables.Load(a0 + 344)), listAt);
            listed = pack != 0 ? word >> 15 : 0;
            valid = (word & 32767) != 32767;
            view = indexOf(config.L(2040));
            at = ((word & 32767) << 4) + (pack != 0 ? min(listed - 1, slot) : slot);
        }
        if (valid) {
            Buffer<float4> pieces_ = ResourceDescriptorHeap[view];
            entry = asuint(pieces_[min(at, 134217727u)].x);
        }
    }
#endif
    const uint instance = (int)entry >= 0 ? entry >> 16 : slot / pieces;
    const uint piece = (int)entry >= 0 ? entry & 65535 : slot - instance * pieces;
    const uint2 desc = mesh.L2(offsetOf(mesh, 12 + (piece << 4)));
    const uint metaWord = wordAt(meta, instance << 2), id = metaWord & 65535;
    const uint nv = (desc.x & 127) + 1, np = bits(desc.x, 7, 7) + 1;
    const uint many = pack != 0 ? min(first + (1u << pack), listed) - first : 1;
    const uint allV = many * nv, allP = many * np;
    const uint outV = WaveReadLaneFirst(allV), outP = WaveReadLaneFirst(allP);
    const bool none = ((outV - 1) | (outP - 1)) > 127;
    const uint idxHead = ((head.x << 4) & 2097136u) | 12;
    const uint vList = ((desc.x << 2) & 65536u) | (desc.y & 65535);
    const uint pList = ((desc.x << 1) & 65536u) | (desc.y >> 16);
    const uint vAt = ((tid - subV * nv + vList) << 1) + idxHead + (head.y << 2);
    const uint vWord = wordAt(mesh, vAt & 2147483644u), vtx = (vAt & 2) != 0 ? vWord >> 16 : vWord & 65535;
    const uint tri = wordAt(mesh, ((tid - subP * np + pList) << 2) + idxHead);
    const uint mask = cull.L((id >> 5) << 2) & (1u << (id & 31));

    // The descriptor follows the vertex slot. The primitive has its own quotient
    // and base vertex. Publish counts once and retire the triangle before any wind.
    SetMeshOutputCounts(none ? 1 : outV, none ? 1 : outP);
    if (tid < (none ? 1 : outP)) {
        uint3 t = uint3(tri & 127, bits(tri, 7, 7), bits(tri, 14, 7)) + subP * nv;
        tris[tid] = !none && tid < allP && all(t < outV) ? t : uint3(0, 0, 0);
    }
    if (none || tid >= outV) return;
    if (tid >= allV) {
        Out empty = (Out)0;
        empty.t0 = asfloat(uint4(subP, vList, pack != 0 ? subP * np : nv - 1, np - 1));
        verts[tid] = empty;
        return;
    }

    const uint4 headVB = vertices_.Load4(0), least = vertices_.Load4(96);
    const float4 scale = asfloat(vertices_.Load4(112));
    const uint2 raw = vertices_.Load2(streamAt(headVB.x, vtx));
    const uint3 rgb = vertices_.Load3(streamAt(headVB.y, vtx));
    const float3 col = (headVB.y & 15) == 6 ? float3(unorm8(rgb.x & 255), unorm8(bits(rgb.x, 8, 8)), unorm8(bits(rgb.x, 16, 8))) : asfloat(rgb);
    const uint branchId = (uint)mad(255, col.x, 0.5);
    const uint3 xyz = uint3(raw.x >> 8, (raw.x & 255) | ((raw.y << 8) & 16776960u), raw.y >> 16);
    const float3 decoded = mad((float3)xyz, scale.xyz, asfloat(least.xyz));
    const float3 local = least.w == 0 ? decoded.zyx : least.w == 1 ? decoded.yzx : decoded;
    const uint4 grid = cam.L4(208);
    const float2 sector = float2((int)(grid.w << 16) >> 16, (int)grid.w >> 16);
    const uint at = id << 6;
    const Pose now = poseOf(transforms, at, asfloat(grid.xyz), sector);
    const Pose then = poseOf(previous, at, asfloat(grid.xyz), sector);
    const uint extra = wordAt(transforms, at + 60);
    const bool perInstance = prop.L(36) != 0;
    const Buf types = buf(tables.Load(a0 + 100)), props = buf(tables.Load(a0 + 356));
    const uint typeAt = (wordAt(props, prop.L(20) * 48 + 36) & 65535) * 76;
    const bool still = abs(asfloat(prop.L(0))) > 0 || (perInstance && bits(extra, 16, 8) != 0);
    Motion cur = (Motion)0, prev = (Motion)0;
    [branch] if (!still && (wordAt(types, typeAt + 72) & 1) == 0) {
        const uint2 mode = prop.L2(40);
        precise float instanceSeed = 0.00392156886 * (float)(extra >> 24);
        const uint seed = perInstance ? asuint(instanceSeed) : (mode.x & 1) != 0 ? mode.y : positionSeed(now.origin);
        motion(a0, shifts, tree, cbv(tables.Load(tabs.z)), cam, jitter, config, types, typeAt,
               now, then, seed, local, branchId, col.yz, cur, prev);
    }

    // The two poses use the current tangent frame for flutter. The culling bit
    // replaces just the clip position, leaving every other export intact.
    const uint normal = vertices_.Load(streamAt(headVB.z, vtx));
    const uint2 uv = vertices_.Load2(streamAt(headVB.w, vtx));
    const uint alpha = vertices_.Load(streamAt(vertices_.Load(48), vtx));
    const uint tint = wordAt(transforms, at + 52);
    const float2 jitterScale = asfloat(jitter.L2(68));
    const float side = (normal & 1073741824u) != 0 ? -1 : 1;
    float3 N, T, p = local, q = local;
    directions(normal, N, T);
#ifdef SKINNED
    const uint2 defaults = buf(table0.y).L2(48);
    const uint2 bases = uint2(wordAt(buf(tables.Load(a1 + 32)), id << 2), wordAt(buf(table4.x), id << 2));
    skin(buf(tables.Load(a0 + 20)), select(bases == 0xffffffffu, defaults, bases), vtx, local, N, T, p, q);
#endif
    const float3 B = crossed(T, N) * side;
    p = displaced(p, cur, N, T, B);
    q = displaced(q, prev, N, T, B);
    const float3 world = turned(now.x, now.y, now.z, p) + now.pos;
    const float3 oldWorld = turned(then.x, then.y, then.z, q) + then.pos;
    const float4 clip = project(cam, 352, world), oldClip = project(cam, 416, oldWorld);
    const float3 view = turned(asfloat(cam.L3(0)), asfloat(cam.L3(16)), asfloat(cam.L3(32)), world) + asfloat(cam.L3(48));
    const float3 color = 0.00392156886 * (float3)uint3(tint & 255, bits(tint, 8, 8), bits(tint, 16, 8));
    const float opacity = (int)tint < 0 ? 0.00787401572 * (float)bits(tint, 24, 7) : 1;
    Out o;
    o.pos = mask != 0 ? float4(0, 0, 0, 1) : clip;
    o.t0 = float4((headVB.w & 15) == 2 ? asfloat(uv) : scale.w * float2(snorm16((int)(uv.x << 16) >> 16), snorm16((int)uv.x >> 16)), 1, 1);
    o.t1 = turned(now.x, now.y, now.z, N);
    o.c3 = 0.00392156886 * (float)bits(metaWord, 16, 8);
    o.t11 = view;
    o.t2 = turned(now.x, now.y, now.z, T);
    o.t3 = crossed(o.t2, o.t1) * side;
    o.t4 = world;
    o.t5 = id | ((branchId << 16) & 16711680u);
    o.c1 = float4(color, opacity * unorm8(alpha >> 24));
    o.t6 = float4(jitterScale * (oldClip.xy * float2(0.5, -0.5)), oldClip.zw);
    verts[tid] = o;
}
