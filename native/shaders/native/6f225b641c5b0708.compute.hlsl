// BINDS: 44623b1c6730c931
// CS_TransmissionVolumetrics_Tiled_LocalLights. One 8x8 tile in two Ada waves.
// Offsets in the march refer to the full-grid program in water_transmission.hlsli.
// Preserve its floating-point evaluation, light order and per-lane slice writes.
cbuffer UserData : register(b0, space0) { uint4 ud[3]; };

ByteAddressBuffer table_lists : register(t252, space1);
ByteAddressBuffer view_shifts : register(t253, space1);

SamplerState samp_a : register(s0, space0);              // 0x92, 0x00c00000, 0x14000000, 0
SamplerState samp_b : register(s1, space0);              // 0x92, 0x00c00000, 0x14500000, 0
SamplerState samp_e : register(s2, space0);              // 0, 0x00c00000, 0x18500000, 0
SamplerState samp_d : register(s3, space0);              // 0x1b6, 0x00c00000, 0x18500000, 0
SamplerComparisonState samp_f : register(s4, space0);    // 0x3092, 0x00c00000, 0x18500000, 0
SamplerState samp_c : register(s5, space0);              // 0x92, 0x00c00000, 0x18500000, 0

static const uint NULL_SLOT = 999999u;
static const uint HEAP_VIEW_SLOT = 606783u;
static const uint TITLE_LIMIT = 606782u;
static const uint MAX_BYTE = 2147483584u;
static const uint MAX_ELEMENT = 134217727u;

// ---- views ----
uint entry(uint table, uint b) { return table_lists.Load(((table + b) >> 5u) << 2u); }   // below 2^29: no bound
static uint3 tables;
// The tile list at B+0x40 shifts the subsequent views by one descriptor.
uint tbl_b(uint b) { return entry(tables.y, b < 0x40u ? b : b + 0x20u); }
// A constant view (README "Descriptors"): its dwords as raw bytes.
struct Cbv { uint slot; uint base; };
Cbv cbv(uint e)
{
    Cbv c;
    bool placed = (e >> 31u) != 0u;
    c.slot = min(placed ? HEAP_VIEW_SLOT : e, NULL_SLOT);
    c.base = placed ? (e << 4u) : 0u;
    return c;
}
uint cbv_u(Cbv c, uint off)
{
    ByteAddressBuffer b = ResourceDescriptorHeap[c.slot];
    return b.Load((min(c.base + off, MAX_BYTE) >> 2u) << 2u);
}
float cbv_f(Cbv c, uint off) { return asfloat(cbv_u(c, off)); }

// Both base and off are 16-byte aligned. The row either fits entirely
// below MAX_BYTE or every component clamps to that same dword.
float4 cbv_row(Cbv c, uint off)
{
    ByteAddressBuffer b = ResourceDescriptorHeap[c.slot];
    uint a = min(c.base + off, MAX_BYTE);
    uint4 v = b.Load4(a);
    return asfloat(a == MAX_BYTE ? v.xxxx : v);
}

// A buffer view read by scalar loads: a constant view where the word is placed (bit 31), else a raw view
// read at the console's byte offset plus the view's shift (t253).
struct Raw { uint slot; uint shift; };
Raw raw(uint e)
{
    Raw r;
    bool placed = (e >> 31u) != 0u;
    r.slot = min(placed ? HEAP_VIEW_SLOT : e, NULL_SLOT);
    r.shift = placed ? (e << 4u) : view_shifts.Load(min(min(e, 2097151u) << 2u, MAX_BYTE));
    return r;
}
uint raw_u(Raw r, uint off)
{
    uint a = off + r.shift;
    ByteAddressBuffer b = ResourceDescriptorHeap[r.slot];
    return b.Load((min(a < r.shift ? off : a, MAX_BYTE) >> 2u) << 2u);
}
float raw_f(Raw r, uint off) { return asfloat(raw_u(r, off)); }

// Coalesce within an aligned record block only. A placed shift is a multiple
// of 16, so a wrap affects the entire block. Raw shifts (0,4,8,12) can
// straddle MAX_BYTE. Repeat the last legal dword just as raw_u does. At
// uint wrap with a small shift, the original offsets already exceed MAX_BYTE.
uint4 raw_block(Raw r, uint off) // off divisible by 16
{
    uint a = min(max(off, off + r.shift), MAX_BYTE);
    ByteAddressBuffer b = ResourceDescriptorHeap[r.slot];
    uint4 v = b.Load4(a);
    v.y = a == MAX_BYTE ? v.x : v.y;
    v.z = a >= MAX_BYTE - 4u ? v.y : v.z;
    v.w = a >= MAX_BYTE - 8u ? v.z : v.w;
    return v;
}

uint2 raw_pair(Raw r, uint off) // off divisible by 8 (shadow stride 0x88)
{
    uint a = min(max(off, off + r.shift), MAX_BYTE);
    ByteAddressBuffer b = ResourceDescriptorHeap[r.slot];
    uint2 v = b.Load2(a);
    return a == MAX_BYTE ? v.xx : v;
}

uint heap_index(uint w) { return min((w << 5u) >> 5u, TITLE_LIMIT); }   // s_load_dwordx8 s[6:7] + (w << 5)

// ---- the console's arithmetic ----
float lmul(float a, float b) { float r = a * b; return (a == 0.0f || b == 0.0f) ? 0.0f : r; }   // v_mul_legacy_f32
float fmin_c(float a, float b) { uint o = asuint(a) | asuint(b); float r = min(a, b); return (o & 0x7fffffffu) == 0u ? asfloat(o) : r; }
float fmax_c(float a, float b) { uint o = asuint(a) | asuint(b); float r = max(a, b); return (o & 0x7fffffffu) == 0u ? asfloat(asuint(a) & asuint(b)) : r; }
float med3(float a, float b, float c) { float lo = min(a, b); float r = isnan(a) ? min(lo, c) : max(lo, min(max(a, b), c)); return r; }
float fract_c(float x) { float f = frac(x); return f >= 1.0f ? asfloat(0x3f7fffffu) : f; }
float rcp_c(float x) { float r = 1.0f / x; return r; }
float sat(float x) { float r = saturate(x); return r; }
float h_lo(uint w) { return f16tof32(w); }
float h_hi(uint w) { return f16tof32(w >> 16u); }
float ubyte(uint w, uint n) { return float((w >> (8u * n)) & 0xffu); }
uint mad_u24(uint a, uint b, uint c) { return (a & 0xffffffu) * (b & 0xffffffu) + c; }
uint mulhi_u32(uint a, uint b) { return uint((uint64_t(a) * uint64_t(b)) >> 32u); }
// v_sin_f32 / v_cos_f32: the argument in turns.
float sin_c(float x) { float f = x - round(x); f = x == 0.0f ? x : f; float r = sin(f * 6.283185482025146484375f); return abs(f) == 0.5f ? 0.0f : r; }
float cos_c(float x) { float f = x - round(x); f = x == 0.0f ? x : f; float r = cos(f * 6.283185482025146484375f); return abs(f) == 0.25f ? 0.0f : r; }

// v_cvt_f16_f32 (round to nearest even), the bits.
uint f16_bits(float f)
{
    uint x = asuint(f);
    uint s = (x >> 16u) & 0x8000u;
    uint a = x & 0x7fffffffu;
    if (a > 0x7f800000u) return s | 0x7e00u | ((a >> 13u) & 0x3ffu);
    if (a >= 0x477ff000u) return s | 0x7c00u;
    if (a < 0x38800000u) {
        uint e = a >> 23u;
        uint sh = min(126u - e, 31u);
        uint m = e == 0u ? 0u : ((a & 0x7fffffu) | 0x800000u);
        uint r = m >> sh;
        uint rem = m & ((1u << sh) - 1u);
        uint half_ = 1u << (sh - 1u);
        r += (rem > half_ || (rem == half_ && (r & 1u) != 0u)) ? 1u : 0u;
        return s | r;
    }
    uint b = a - 0x38000000u;
    return s | ((b + 0xfffu + ((b >> 13u) & 1u)) >> 13u);
}

// The console's unsigned division sequence (0x2d54-0x2db0: v_rcp_iflag_f32 of the divisor, two corrections).
uint udiv_c(uint n, uint d)
{
    float r = rcp_c(float(d));
    uint k = uint(lmul(asfloat(0x4f7ffffeu), r));
    k += mulhi_u32(k, (0u - d) * k);
    uint q = mulhi_u32(n, k);
    uint rem = n - q * d;
    if (rem >= d) { rem -= d; q += 1u; }
    if (rem >= d) q += 1u;
    return q;
}

// The views, each read from its table once at the start: the tables' lists do not change within a
// dispatch. A slot keeps its bound min(word, 999999).
static Raw rA_0;
static Raw rA_20;
static Raw rA_80;
static Raw rA_120;
static Raw rA_180;
static Raw rA_1e0;
static Raw rA_200;
static Raw rA_220;
static Raw rA_240;
static Raw rB_0;
static Raw rB_40;
static Cbv cA_980;
static Cbv cA_9a0;
static Cbv cA_9c0;
static Cbv cA_9e0;
static Cbv cB_280;
static Cbv cB_2a0;
static Cbv cB_2c0;
static Cbv cB_2e0;
static uint sA_c0;
static uint sA_2c0;
static uint sA_2e0;
static uint sA_3e0;
static uint sA_440;
static uint sA_4a0;
static uint sA_4e0;
static uint sA_5a0;
static uint sA_660;
static uint sA_680;
static uint sA_700;
static uint sA_780;
static uint sA_800;
static uint sA_880;
static uint sA_8a0;
static uint sA_8c0;
static uint sA_8e0;
static uint sA_900;
static uint sA_920;
static uint sB_60;
static uint sB_80;
static uint sB_a0;
static uint sB_c0;
static uint sB_e0;
static uint sB_100;
static uint sB_140;
static uint sB_160;
static uint sB_1a0;
static uint sB_1c0;
static uint sB_1e0;
static uint sB_200;
static uint sB_240;
static uint sB_260;

// Two waves, each with one writer. A wave broadcasts from one address per
// field. Alternate the two 14-dword sets so no writer can catch a reader
// before the next barrier. All 28 words occupy distinct banks on Ada.
groupshared uint g_meet[2][2][7];
static uint wave_id;
static uint meet_set;
static uint peer;

void meet_put(uint k, uint v) { g_meet[meet_set][wave_id][k] = v; }
uint meet_get(uint w, uint k) { return g_meet[meet_set][w][k]; }

// Finish the wave operations before electing a single writer for all fields.
bool group_any(bool b)
{
    bool anyLane = WaveActiveAnyTrue(b);
    if (WaveIsFirstLane()) meet_put(0u, uint(anyLane));
    GroupMemoryBarrierWithGroupSync();
    uint votes = uint(anyLane) | meet_get(peer, 0u);
    meet_set ^= 1u;
    return votes != 0u;
}

// The least of lo and the greatest of hi over the lanes in act.
uint2 group_min_max(bool act, uint lo, uint hi)
{
    uint waveLo = WaveActiveMin(act ? lo : 0xffffffffu);
    uint waveHi = WaveActiveMax(act ? hi : 0u);
    if (WaveIsFirstLane()) {
        meet_put(0u, waveLo);
        meet_put(1u, waveHi);
    }
    GroupMemoryBarrierWithGroupSync();
    uint2 r = uint2(min(waveLo, meet_get(peer, 0u)),
                    max(waveHi, meet_get(peer, 1u)));
    meet_set ^= 1u;
    return r;
}

// Sum s, t and lane counts within each wave, then combine both partials.
struct Sums { float3 s, t; float n; };
Sums group_sums(bool consume, bool act, float3 s, float3 t)
{
    uint3 waveS = asuint(WaveActiveSum(act ? s : 0.0f));
    uint3 waveT = asuint(WaveActiveSum(act ? t : 0.0f));
    uint waveCount = WaveActiveCountBits(act);
    if (WaveIsFirstLane()) {
        meet_put(0u, waveS.x);
        meet_put(1u, waveS.y);
        meet_put(2u, waveS.z);
        meet_put(3u, waveT.x);
        meet_put(4u, waveT.y);
        meet_put(5u, waveT.z);
        meet_put(6u, waveCount);
    }
    GroupMemoryBarrierWithGroupSync();
    // Only the elected slice writer consumes the final two partial sums.
    Sums r = (Sums)0;
    [branch]
    if (consume) {
        // Keep the local wave's partial in registers. Each reduction is
        // still a single FP32 addition of exactly the same two partials.
        r.s = asfloat(waveS) + asfloat(uint3(meet_get(peer, 0u), meet_get(peer, 1u), meet_get(peer, 2u)));
        r.t = asfloat(waveT) + asfloat(uint3(meet_get(peer, 3u), meet_get(peer, 4u), meet_get(peer, 5u)));
        r.n = float(waveCount + meet_get(peer, 6u));
    }
    meet_set ^= 1u;
    return r;
}

// ---- what every lane of a copy computes before the march, without the other lanes (0x194-0x1f64) ----
struct Setup
{
    uint2 gridPixel;
    float gridNear;
    uint px, py;
    float u, v;
    bool noDepth;                    // transmittance output test (0x57f4)
    float z21;                       // the near distance (LDS key 0x3b4)
    float dist;                      // the far distance (LDS key 0x408)
    float dlim;                      // the march's length
    float dither;
    float3 n;                        // the normalised ray
    float posx, posy, posz;          // z21 * ray
    float3 p0;                       // the near point less B+0x2a0 [0xc0..0xc8]
    float pl2;                       // |pos|^2
    float d37;
    float3 view;
    float mskv;
    float3 sa, ea, sb, eb;
    float sck;
    float bitf, bitn;
    float g750;
    float ph_a, ph_b, ph_c;
    float ph_da, ph_db, ph_dc;
    float sun_r, sun_g, sun_b;       // 0x1d78, 0x1d7c, 0x1e30 (first-lane reads 0x1e5c, 0x1da0, 0x1e54)
    float s46;
    float j67, j68, j69, j70;
    float wave_k;
    float s86;
    float lim;                       // 0x1c0c-0x1c98
    bool ds_in;                      // 0x166c
    float ds_t7, ds_p7, ds_ramp;     // at 0x1ba4
    uint ds_supply;                  // what the lanes outside 0x166c hold where the quad is read (0x15f8)
    uint fx, fy;
    bool below;                      // 0x1f14
    // values of the scalar registers
    float s75;                       // 0.5 - B+0x280 [0x158]
    float4 a20, a230;                // B+0x280 0x20..0x2c, 0x230..0x23c
    float3 b170;                     // B+0x2c0 0x170..0x178
    float fog_a, fog_b;              // B+0x2c0 0xc8, 0xcc
    float s72;                       // B+0x2c0 0xd0
    float surf;                      // the water's level the depth is measured from (0x2074)
    bool go;                         // the lane marches (0x428)
    float amb;                       // B+0x2c0 0x8c
    float s48, s49;                  // A+0x980 0xab8, 0xabc
    float3 sun_dir;                  // A+0x180 0xec..0xf4
    float c760y, c760z, c760w;       // A+0x980 0x764..0x76c
    float s59, s60, s73;             // A+0x980 0x75c, 0x778, 0x794
    bool fog, f3c, depthClip, fadeOn, threeCascades, f778;
};

Setup setup(uint2 p, float2 uv, float4 g160, float4 g, float m18, bool front)
{
    Setup k;
    Cbv b2c0 = cB_2c0;
    Raw b40 = rB_40;
    Raw a180 = rA_180;
    Raw a1e0 = rA_1e0;
    Cbv a980 = cA_980;

    k.px = p.x;
    k.py = p.y;
    k.u = uv.x;
    k.v = uv.y;

    // 0x200-0x274: the least of the four depths (0 taken as 1) and its texel's offset.
    float c19 = g.x != 0.0f ? g.x : 1.0f;
    float c20 = g.y != 0.0f ? g.y : 1.0f;
    float cz = g.z != 0.0f ? g.z : 1.0f;
    float cw = g.w != 0.0f ? g.w : 1.0f;
    float d21 = fmin_c(fmin_c(fmin_c(c19, c20), cz), cw);     // 0x220, 0x22c
    bool e0 = c19 == d21, e1 = c20 == d21, e2 = cz == d21, e3 = cw == d21;   // 0x230, 0x234, 0x248, 0x260
    float o19 = e0 ? -0.5f : 0.0f;                              // 0x23c
    float o20 = (e1 || e0) ? 0.5f : 0.0f;                       // 0x244, 0x24c
    o19 = (e2 || e1) ? 0.5f : o19;                                // 0x254, 0x258
    float off33 = e3 ? -0.5f : o19;                             // 0x268: the u offset
    float off34 = (e3 || e2) ? -0.5f : o20;                     // 0x270, 0x274: the v offset
    float4 projection = asfloat(raw_block(b40, 0x40u));
    float b4c = projection.w, b50 = raw_f(b40, 0x50u);
    float ou = mad(b4c, off33, k.u);                            // 0x2b0, 0x38c
    float ov = mad(b50, off34, k.v);                            // 0x2b8, 0x394
    float d20 = 0.0f;                                           // 0x2d0, 0x2f4
    uint marks = 1u;                                              // 0x330
    if (front) {                                                  // 0x27c
        Texture2D<float4> tc0 = ResourceDescriptorHeap[sB_c0];
        float w = tc0.SampleLevel(samp_a, float2(ou, ov), 0.0f).w;        // 0x2c8
        marks = (uint(lmul(asfloat(0x437f0000u), w)) >> 7u) & 1u;           // 0x2d8-0x2e4
    } else if (0.0f != m18) {                                     // 0x2fc
        float a = g160.x == 0.0f ? 1.0f : g160.x;
        float b = g160.y == 0.0f ? 1.0f : g160.y;
        float c = g160.z == 0.0f ? 1.0f : g160.z;
        float d = g160.w == 0.0f ? 1.0f : g160.w;
        d20 = fmin_c(fmin_c(fmin_c(a, b), c), d);                 // 0x320, 0x328
    }

    // 0x338-0x560: the distances, the ray, the dither.
    float4 b28 = asfloat(uint4(raw_pair(b40, 0x28u), raw_pair(b40, 0x30u)));
    Texture2D<float4> te0 = ResourceDescriptorHeap[sB_e0];
    Texture2D<float4> t60 = ResourceDescriptorHeap[sB_60];
    Texture2DArray<float4> noise = ResourceDescriptorHeap[sA_780];
    float s25e = te0.SampleLevel(samp_a, float2(k.u, k.v), 0.0f).y;               // 0x37c
    float2 depthPair = asfloat(raw_pair(b40, 0x8u));
    float b8 = depthPair.x, bc = depthPair.y;
    float k1 = bc + 1.0f;                                       // 0x384
    float depth19 = t60.SampleLevel(samp_a, float2(ou, ov), 0.0f).x;      // 0x3a0
    float r21 = rcp_c(k1 - d21);                                // 0x39c, 0x3ac
    k.z21 = lmul(b8, r21);                                        // 0x3b0
    d20 = fmax_c(d20, s25e);                                      // 0x3cc
    k.noDepth = 0.0f == fmax_c(depth19, d20);                     // 0x57f4, 0x5808
    float r20 = rcp_c(k1 - d20);                                // 0x3d0, 0x3e0
    float r19 = rcp_c(k1 - depth19);                              // 0x3dc, 0x3e4
    float z20 = lmul(b8, r20);                                  // 0x3e8
    float z19 = lmul(b8, r19);                                  // 0x3ec
    bool use20 = (0.0f != d20) && (d20 <= d21);                   // 0x3d4, 0x3f0, 0x3fc
    float dd = fmin_c(z19, z20);                                // 0x3f8
    k.dist = use20 ? dd : z19;                                    // 0x404
    k.go = marks != 0u;                                           // 0x428: a mark's lane keeps the defaults
    float nz = noise.Load(int4(k.px & 63u, k.py & 63u, 1, 0)).x;  // 0x494
    float4 bRow = asfloat(raw_block(b40, 0x10u));
    float b10 = bRow.x, b14 = bRow.y, b18 = bRow.z, b1c = bRow.w;
    float2 bPair = asfloat(raw_pair(b40, 0x20u));
    float b20 = bPair.x, b24 = bPair.y;
    float vf = 1.0f - k.v;                                      // 0x4a0
    float ndcx = mad(k.u, 2.0f, -1.0f);                         // 0x4ac
    float dl = k.dist - k.z21;                                  // 0x4bc
    float ndcy = mad(vf, 2.0f, -1.0f);                          // 0x4c0
    uint frame = cbv_u(b2c0, 0x0u) & 63u;                         // 0x4c8, 0x528
    float rx = mad(ndcy, b14, b18);                             // 0x4d0
    float ry = mad(ndcy, b20, b24);                             // 0x4d8
    float rz = mad(ndcy, b28.y, b28.z);                         // 0x4e4
    ry = mad(b1c, ndcx, ry);                                      // 0x4ec
    rx = mad(b10, ndcx, rx);                                      // 0x4f0
    rz = mad(b28.x, ndcx, rz);                                    // 0x504
    float l2 = lmul(ry, ry);                                    // 0x508
    k.posy = lmul(ry, k.z21);                                     // 0x514
    k.dlim = fmax_c(0.0f, dl);                                    // 0x518
    k.posz = lmul(rz, k.z21);                                     // 0x51c
    l2 = mad(rx, rx, l2);                                         // 0x520
    l2 = mad(rz, rz, l2);                                         // 0x52c
    float fr = float(frame & 0xffu);                            // 0x530
    float rl = rsqrt(l2);                                       // 0x53c
    k.posx = lmul(rx, k.z21);                                     // 0x540
    float nx = lmul(rl, rx);                                    // 0x548
    float ny = lmul(rl, ry);                                    // 0x54c
    float nzz = lmul(rl, rz);                                   // 0x550
    k.n = float3(nx, ny, nzz);
    float dn = mad(asfloat(0x3f1e377au), fr, nz);               // 0x558
    k.dither = fract_c(dn);                                       // 0x560

    // 0x814-0x9c0: the near point, the water's level, the water mask, the view, the sun's colour and phase.
    Cbv b2a0 = cB_2a0;
    Raw a220 = rA_220;
    Raw b0 = rB_0;
    float b44 = projection.y, b48 = projection.z;
    k.gridPixel = uint2(lmul(b44, k.u), lmul(b48, k.v));
    k.gridNear = b28.w;
    float3 c0 = cbv_row(b2a0, 0xc0u).xyz;
    float p0z = k.posz - c0.z;                                  // 0x830
    float p0x = k.posx - c0.x;                                  // 0x834
    float p0y = k.posy - c0.y;                                  // 0x838
    k.p0 = float3(p0x, p0y, p0z);
    // 0x83c-0x860: in front, the level is the near point's own; else B+0x2c0 [0xd8].
    k.surf = front ? p0z : cbv_f(b2c0, 0xd8u);
    float ws;
    if (front) {                                                  // 0x868
        Texture2D<float4> t1a0 = ResourceDescriptorHeap[sB_1a0];
        ws = t1a0.SampleLevel(samp_a, float2(ou, ov), 0.0f).y;    // 0x8b4
    } else {
        Texture2D<float4> t80 = ResourceDescriptorHeap[sB_80];
        ws = t80.SampleLevel(samp_a, float2(ou, ov), 0.0f).x;     // 0x90c
    }
    uint m = uint(lmul(asfloat(0x437f0000u), ws));                // 0x920, 0x92c
    int idx49 = -1;
    float mv = 0.0f;
    if ((m & 64u) == 0u) {                                        // 0x93c
        mv = sat(lmul(asfloat(0x3c820821u), float((m & 63u) & 0xffu)));   // 0x940, 0x948
        mv = lmul(mv, mv);                                        // 0x954
    } else {
        idx49 = int(m & 63u);                                     // 0x934
    }
    k.mskv = mv;
    float v2 = lmul(ny, ny);                                    // 0x974
    v2 = mad(nx, nx, v2);                                         // 0x9d0
    v2 = mad(nzz, nzz, v2);                                       // 0x9dc
    float vl = rsqrt(v2);                                       // 0x9e8
    float4 a0a = float4(cbv_row(b2a0, 0xa0u).xyz, 0.0f);
    k.sun_dir = float3(raw_f(a180, 0xecu), asfloat(raw_pair(a180, 0xf0u)));
    float4 sb0 = float4(raw_f(b0, 0x12cu), asfloat(raw_pair(b0, 0x130u)), 0.0f);
    float s55 = cbv_f(b2c0, 0xe8u);
    float vy = lmul(vl, ny);                                    // 0xa50
    float fogt = lmul(asfloat(0xb903126fu), c0.z);              // 0x9ec
    fogt = log2(fogt);                                            // 0xa0c
    float4 row730 = cbv_row(a980, 0x730u);
    uint s53 = asuint(row730.w);
    float3 c730 = row730.xyz;
    float3 c740 = cbv_row(a980, 0x740u).xyz;
    float gph = clamp(k.sun_dir.z, asfloat(0x38d1b717u), 1.0f);  // 0xa3c
    float a220_54 = raw_f(a220, 0x54u);
    float d37 = lmul(a0a.y, k.posy);                            // 0xa34
    float cs = lmul(k.sun_dir.y, vy);                           // 0xa68
    float omg = 1.0f - gph;                                     // 0xa5c
    fogt = lmul(0.25f, fogt);                                     // 0xa48
    float vx = lmul(vl, nx);                                    // 0xa38
    d37 = mad(k.posx, -a0a.x, -d37);                              // 0xa54
    float vz = lmul(vl, nzz);                                   // 0xa60
    k.view = float3(vx, vy, vz);
    float omg2 = lmul(omg, omg);                                // 0xa74
    fogt = exp2(fogt);                                            // 0xa64
    cs = mad(k.sun_dir.x, vx, cs);                                // 0xa80
    float g98 = lmul(asfloat(0x3f7ae148u), omg);                // 0xa78
    d37 = mad(-k.posz, a0a.z, d37);                               // 0xa6c
    k.d37 = d37;
    float omg4 = lmul(omg2, omg2);                              // 0xa8c
    cs = mad(k.sun_dir.z, vz, cs) * 2.0f;                         // 0xaa8 mul:2
    Texture1D<float4> t880 = ResourceDescriptorHeap[sA_880];
    float3 sunc = t880.SampleLevel(samp_b, fogt, 0.0f).xyz;       // 0xa94
    float sunk = mad(-omg4, g98, asfloat(0x3f7ae148u));         // 0xab0
    bool bit3_clear = (s53 & 8u) == 0u;                           // 0xa88, 0xac4
    bool f40 = (s53 & 40u) == 40u;
    bool f16 = (s53 & 16u) != 0u;

    // 0xacc-0x1130: the scattering colours, per lane: from the record of the mask's index, or from the maps.
    float3 sa, ea, sb, eb;
    float sck = 0.0f;
    uint bit2 = 0u;
    if (idx49 > -1) {
        // 0xad4-0xcfc
        sa = c730; ea = c740; sb = c730; eb = c740;
        if (!bit3_clear) {
            Raw a20 = rA_20;
            uint base = uint(idx49) * 64u;                        // buffer_load idxen: the translation's stride 64
            uint4 mask10 = raw_block(a20, base + 16u);
            uint w = mask10.z;                                    // 0xb44
            if (w != 0u) {
                float4 mask00 = asfloat(raw_block(a20, base));
                float4 mask20 = asfloat(raw_block(a20, base + 32u));
                float3 pp = mask00.xyz;
                float3 ss = float3(mask00.w, asfloat(mask10.xy));
                float4 rr = float4(asfloat(mask10.w), mask20.xyz);
                float3 qq = float3(mask20.w, asfloat(raw_pair(a20, base + 48u)));
                bool bit1 = ((w >> 1u) & 1u) == 1u;
                sa = pp; ea = ss;
                sb = bit1 ? rr.yzw : pp;
                eb = bit1 ? qq : ss;
                sck = bit1 ? rr.x : 0.0f;
                bit2 = (w >> 2u) & 1u;
            } else {
                sa = 0.0f; ea = 0.0f; sb = 0.0f; eb = 0.0f; sck = 0.0f; bit2 = 0u;
            }
        }
        if (f40) {
            sa = float3(lmul(c730.x, sa.x), lmul(c730.y, sa.y), lmul(c730.z, sa.z));
            ea = float3(lmul(c740.x, ea.x), lmul(c740.y, ea.y), lmul(c740.z, ea.z));
        }
        if (f16) {
            float4 c700 = cbv_row(a980, 0x700u);
            float3 c710 = cbv_row(a980, 0x710u).xyz;
            sa = float3(mad(c700.w, c700.x - sa.x, sa.x), mad(c700.w, c700.y - sa.y, sa.y), mad(c700.w, c700.z - sa.z, sa.z));
            ea = float3(mad(c700.w, c710.x - ea.x, ea.x), mad(c700.w, c710.y - ea.y, ea.y), mad(c700.w, c710.z - ea.z, ea.z));
        }
        ea = float3(fmax_c(ea.x, sa.x), fmax_c(ea.y, sa.y), fmax_c(ea.z, sa.z));   // 0xc54-0xc5c
        if (f40) {
            sb = float3(lmul(c730.x, sb.x), lmul(c730.y, sb.y), lmul(c730.z, sb.z));
            eb = float3(lmul(c740.x, eb.x), lmul(c740.y, eb.y), lmul(c740.z, eb.z));
        }
        if (f16) {
            float4 c700 = cbv_row(a980, 0x700u);
            float3 c710 = cbv_row(a980, 0x710u).xyz;
            sb = float3(mad(c700.w, c700.x - sb.x, sb.x), mad(c700.w, c700.y - sb.y, sb.y), mad(c700.w, c700.z - sb.z, sb.z));
            eb = float3(mad(c700.w, c710.x - eb.x, eb.x), mad(c700.w, c710.y - eb.y, eb.y), mad(c700.w, c710.z - eb.z, eb.z));
        }
        eb = float3(fmax_c(eb.x, sb.x), fmax_c(eb.y, sb.y), fmax_c(eb.z, sb.z));   // 0xcd8-0xce0
    } else {
        // 0xd08-0x1130
        sa = c730; sb = c740;
        if (!bit3_clear) {
            Cbv a9c0 = cA_9c0;
            int qxi = int(lmul(b44, k.u)) & 63;                   // 0xd58-0xd6c
            int qyi = int(lmul(b48, k.v)) & 63;
            float n2 = noise.Load(int4(qxi, qyi, 2, 0)).x;        // 0xd70
            float n1 = noise.Load(int4(qxi, qyi, 1, 0)).x;        // 0xd7c
            float pl = lmul(k.posy, k.posy);                    // 0xd9c
            pl = mad(k.posx, k.posx, pl);
            pl = mad(k.posz, k.posz, pl);
            pl = sqrt(pl);                                        // 0xdc8
            float2 jitter = cbv_row(b2c0, 0x90u).zw;
            float s76 = jitter.x, s77 = jitter.y;
            uint s16f = raw_u(a1e0, 0x5f0u) & 63u;                // 0xd4c, 0xda0
            float4 row0 = cbv_row(a9c0, 0x0u), row1 = cbv_row(a9c0, 0x10u);
            float c0_ = row0.x, c4 = row0.y, c8 = row0.z, cc = row0.w;
            float c10 = row1.x, c14 = row1.y, c18 = row1.z, c1c = row1.w;
            float jr = rcp_c(s77) * 4.0f;                       // 0xdd8
            float fr2 = float(s16f & 0xffu);                    // 0xda4
            pl = pl - s77;                                        // 0xde0
            jr = isinf(jr) ? abs(jr) : jr;                        // 0xde4-0xdf8
            jr = sat(lmul(jr, pl));                               // 0xe0c
            float r1c = rcp_c(c1c);                             // 0xe00
            float hx = lmul(c18, 0.5f);                         // 0xe04
            jr = lmul(s76, jr);                                   // 0xe18
            float r18 = rcp_c(c18);                             // 0xe14
            hx = rcp_c(hx);                                       // 0xe1c
            float j2 = mad(asfloat(0x3f1e377au), fr2, n2);      // 0xe24
            float j1 = mad(asfloat(0x3f1e377au), fr2, n1);      // 0xe30
            float rcc = rcp_c(cc);                              // 0xe38
            j2 = fract_c(j2);                                     // 0xe40
            j1 = fract_c(j1);                                     // 0xe44
            float r8 = rcp_c(c8);                               // 0xe48
            j2 = mad(j2, 2.0f, -1.0f);                            // 0xe54
            j1 = mad(j1, 2.0f, -1.0f);                            // 0xe5c
            float oy = mad(jr, j2, k.p0.y);                     // 0xe64
            float ox = mad(jr, j1, k.p0.x);                     // 0xe6c
            float ay = mad(-(oy - c4), rcc, 1.0f);              // 0xe74, 0xe8c
            float ax = lmul(ox - c0_, r8);                      // 0xe78, 0xe94
            float by = mad(-(oy - c14), r1c, 1.0f);             // 0xe7c, 0xe98
            float bx = lmul(ox - c10, r18);                     // 0xe80, 0xea0
            float ey = mad(c1c, -0.5f, oy);                     // 0xea8
            float ex = mad(c18, -0.5f, ox);                     // 0xebc
            Texture2D<float4> t440 = ResourceDescriptorHeap[sA_440];
            Texture2D<float4> t660 = ResourceDescriptorHeap[sA_660];
            Texture2D<float4> t3e0 = ResourceDescriptorHeap[sA_3e0];
            Texture2D<float4> t900 = ResourceDescriptorHeap[sA_900];
            float4 x440 = t440.SampleLevel(samp_b, float2(ax, ay), 0.0f);   // 0xeb0
            float4 x660 = t660.SampleLevel(samp_b, float2(bx, by), 0.0f);   // 0xec4
            float4 x3e0 = t3e0.SampleLevel(samp_b, float2(ax, ay), 0.0f);   // 0xed0
            float4 x900 = t900.SampleLevel(samp_b, float2(bx, by), 0.0f);   // 0xedc
            float hy = lmul(c1c, 0.5f);                         // 0xee8
            ex = ex - c10;                                        // 0xef0
            ey = ey - c14;                                        // 0xef4
            hy = rcp_c(hy);                                       // 0xef8
            float ux = sat(lmul(abs(ex), hx));                  // 0xefc
            float uy = sat(lmul(abs(ey), hy));                  // 0xf04
            float t = fmax_c(ux, uy);                           // 0xf0c
            t = t + asfloat(0xbf4ccccdu);                         // 0xf10
            t = sat(lmul(asfloat(0x40a00001u), t));               // 0xf18
            float t2 = lmul(t, t);                              // 0xf24
            t = mad(-2.0f, t, 3.0f);                              // 0xf28
            t = lmul(t2, t);                                      // 0xf30
            float4 a = float4(mad(t, x440.x - x660.x, x660.x), mad(t, x440.y - x660.y, x660.y),
                                mad(t, x440.z - x660.z, x660.z), mad(t, x440.w - x660.w, x660.w));   // 0xf38-0xf74
            float4 b = float4(mad(t, x3e0.x - x900.x, x900.x), mad(t, x3e0.y - x900.y, x900.y),
                                mad(t, x3e0.z - x900.z, x900.z), mad(t, x3e0.w - x900.w, x900.w));   // 0xf4c-0xf94
            sa = float3(lmul(a.x, a.w), lmul(a.y, a.w), lmul(a.z, a.w));    // 0xf9c-0xfa4
            sb = float3(lmul(b.x, b.w), lmul(b.y, b.w), lmul(b.z, b.w));    // 0xfa8-0xfb0
        }
        // 0xfb4
        if (f40) {
            sa = float3(lmul(c730.x, sa.x), lmul(c730.y, sa.y), lmul(c730.z, sa.z));
            sb = float3(lmul(c740.x, sb.x), lmul(c740.y, sb.y), lmul(c740.z, sb.z));
        }
        if (f16) {
            float4 c700 = cbv_row(a980, 0x700u);
            float3 c710 = cbv_row(a980, 0x710u).xyz;
            sa = float3(mad(c700.w, c700.x - sa.x, sa.x), mad(c700.w, c700.y - sa.y, sa.y), mad(c700.w, c700.z - sa.z, sa.z));
            sb = float3(mad(c700.w, c710.x - sb.x, sb.x), mad(c700.w, c710.y - sb.y, sb.y), mad(c700.w, c710.z - sb.z, sb.z));
        }
        // 0x102c-0x1130: here sb is the extinction of the first set.
        Cbv a9a0 = cA_9a0;
        ea = float3(fmax_c(sb.x, sa.x), fmax_c(sb.y, sa.y), fmax_c(sb.z, sa.z));   // 0x1044-0x104c
        float rz3 = rcp_c(ea.z);                                // 0x1054
        float dyy = ea.y - sa.y;                                // 0x1058
        float dxx = ea.x - sa.x;                                // 0x105c
        float dzz = ea.z - sa.z;                                // 0x1060
        float ry3 = rcp_c(ea.y);                                // 0x1064
        float fz = sat(lmul(sa.z, rz3));                        // 0x1068
        float4 c190 = cbv_row(a9a0, 0x190u);
        float2 c180 = cbv_row(b2c0, 0x180u).xy;
        float fy3 = sat(lmul(sa.y, ry3));                       // 0x1094
        float tx = sat(mad(k.p0.x, c190.x, c190.z));            // 0x10a0
        float ty = sat(mad(k.p0.y, c190.y, c190.w));            // 0x10a8
        float sk = lmul(asfloat(0x40bf4000u), c180.x);          // 0x10c4
        Texture2D<float4> t920 = ResourceDescriptorHeap[sA_920];
        float sz = t920.SampleLevel(samp_a, float2(tx, ty), 0.0f).z;    // 0x10d0
        float rx3 = rcp_c(ea.x);                                // 0x10dc
        float wt = sat(1.0f - c180.y);                          // 0x10e0
        float fx3 = sat(lmul(sa.x, rx3));                       // 0x10f0
        sz = lmul(sk, sz);                                        // 0x10fc
        sb = float3(mad(fx3, sz, sa.x), mad(fy3, sz, sa.y), mad(fz, sz, sa.z));    // 0x1104-0x1114
        sck = 1.0f;                                               // 0x111c
        eb = float3(mad(wt, dxx, sb.x), mad(wt, dyy, sb.y), mad(wt, dzz, sb.z));   // 0x1120-0x1130
    }
    k.sa = sa; k.ea = ea; k.sb = sb; k.eb = eb; k.sck = sck;
    float4 row750 = cbv_row(a980, 0x750u);
    float3 c750 = row750.xyz;
    k.g750 = c750.x;

    // 0x1138-0x1248: the current's offset, per lane.
    float4 a344 = float4(raw_f(a1e0, 0x344u), asfloat(raw_pair(a1e0, 0x348u)), raw_f(a1e0, 0x350u));
    float4 cab8 = float4(cbv_row(a980, 0xab0u).zw, cbv_row(a980, 0xac0u).xy);
    k.s48 = cab8.x; k.s49 = cab8.y;
    float iw = rcp_c(a344.z - a344.x);                          // 0x1164, 0x1174
    float wy = lmul(k.p0.y - a344.y, iw);                       // 0x1170, 0x1178
    float wx = lmul(k.p0.x - a344.x, iw);                       // 0x116c, 0x117c
    float cx = lmul(asfloat(0x3dcccccdu), cab8.w);              // 0x1180
    float sy0 = sat(wy);                                        // 0x118c
    float sx0 = sat(wx);                                        // 0x1194
    float cy = lmul(asfloat(0x3dcccccdu), cab8.z);              // 0x11ac
    float wk = 0.5f;                                            // 0x11b8
    if (wy == sy0 && wx == sx0) {                                 // 0x11a0-0x11c0
        Texture2D<float4> t700 = ResourceDescriptorHeap[sA_700];
        float ex2 = mad(wx, 2.0f, -1.0f);                       // 0x11e8
        float3 w3 = t700.SampleLevel(samp_b, float2(wx, wy), 0.0f).xyz;   // 0x11f4
        float ey2 = mad(wy, 2.0f, -1.0f);                       // 0x1200
        float oy2 = -1.0f - cx;                                 // 0x1208
        float e = fmax_c(abs(ex2), abs(ey2));                   // 0x120c
        float ox2 = -1.0f - cy;                                 // 0x1214
        e = 1.0f - e;                                             // 0x1218
        e = sat(lmul(5.0f, e));                                   // 0x121c
        ox2 = mad(2.0f, w3.x, ox2);                               // 0x122c
        oy2 = mad(2.0f, w3.y, oy2);                               // 0x1230
        float oz2 = -0.5f + w3.z;                               // 0x1234
        cy = mad(ox2, e, cy);                                     // 0x1238
        cx = mad(oy2, e, cx);                                     // 0x123c
        wk = mad(oz2, e, 0.5f);                                   // 0x1240
    }

    // 0x124c-0x1668: the phases, the hash of the cell for the caustics' offsets.
    float s29 = raw_f(a1e0, 0x608u);
    float s28 = cbv_f(a980, 0x72cu);
    float4 c760 = cbv_row(a980, 0x760u);
    float s34 = cbv_f(a980, 0xa08u);
    k.c760y = c760.y; k.c760z = c760.z; k.c760w = c760.w;
    float g1 = c750.y, g2 = c750.z;
    float h51 = lmul(0.5f, k.g750);                             // 0x1284
    float q49 = mad(g1, g1, 1.0f);                              // 0x1288
    float h35 = lmul(0.5f, g1);                                 // 0x1290
    float h52 = lmul(0.5f, g2);                                 // 0x1294
    float q50 = mad(g2, g2, 1.0f);                              // 0x1298
    float q53 = mad(h51, h51, 1.0f);                            // 0x12a0
    q49 = mad(-cs, g1, q49);                                      // 0x12a8
    float q53b = mad(h35, h35, 1.0f);                           // 0x12b0
    float q53c = mad(h52, h52, 1.0f);                           // 0x12b8
    q50 = mad(-cs, g2, q50);                                      // 0x12c0
    q53 = mad(-cs, h51, q53);                                     // 0x12c8
    q49 = log2(q49);                                              // 0x12d0
    q53b = mad(-cs, h35, q53b);                                   // 0x12e0
    q53c = mad(-cs, h52, q53c);                                   // 0x12e8
    float o51 = mad(-h51, h51, 1.0f);                           // 0x12f0
    q53 = log2(q53);                                              // 0x12f8
    float q48 = mad(k.g750, k.g750, 1.0f);                      // 0x12fc
    float o35 = mad(-h35, h35, 1.0f);                           // 0x1304
    float o52 = mad(-h52, h52, 1.0f);                           // 0x130c
    q53b = log2(q53b);                                            // 0x131c
    q49 = lmul(1.5f, q49);                                        // 0x1320
    q48 = mad(-cs, k.g750, q48);                                  // 0x1328
    q53 = lmul(1.5f, q53);                                        // 0x1340
    q53c = log2(q53c);                                            // 0x1348
    q53b = lmul(1.5f, q53b);                                      // 0x1354
    float ux4 = mad(asfloat(0x3dcbb7e4u), s29, k.p0.x);         // 0x1360
    float uy4 = mad(asfloat(0x3dcbb7e4u), s29, k.p0.y);         // 0x136c
    q53 = exp2(q53);                                              // 0x1378
    ux4 = lmul(asfloat(0x3c5a740eu), ux4);                        // 0x137c
    uy4 = lmul(asfloat(0x3c5a740eu), uy4);                        // 0x1384
    q49 = exp2(q49);                                              // 0x138c
    q53c = lmul(1.5f, q53c);                                      // 0x1390
    Texture2D<float4> t4a0 = ResourceDescriptorHeap[sA_4a0];
    float swy = t4a0.SampleLevel(samp_e, float2(ux4, uy4), 0.0f).y;   // 0x1398
    q53 = rcp_c(q53);                                             // 0x13a4
    float q53d = lmul(0.25f, k.g750);                           // 0x13a8
    cy = lmul(c760.y, cy);                                        // 0x13b0
    cx = lmul(c760.y, cx);                                        // 0x13b4
    q53b = exp2(q53b);                                            // 0x13b8
    q53c = exp2(q53c);                                            // 0x13bc
    float p51 = lmul(o51, q53);                                 // 0x13c0
    float q54 = lmul(0.25f, g1);                                // 0x13c4
    float o44 = mad(-g1, g1, 1.0f);                             // 0x13cc
    q49 = rcp_c(q49);                                             // 0x13d4
    q50 = log2(q50);                                              // 0x13d8
    q53b = rcp_c(q53b);                                           // 0x13dc
    float p44 = lmul(o44, q49);                                 // 0x13e0
    float q30 = mad(q54, q54, 1.0f);                            // 0x13e4
    q53c = rcp_c(q53c);                                           // 0x13ec
    q50 = lmul(1.5f, q50);                                        // 0x13f0
    q30 = mad(-cs, q54, q30);                                     // 0x13f8
    float o54 = mad(-q54, q54, 1.0f);                           // 0x1400
    q48 = log2(q48);                                              // 0x1408
    float p35 = lmul(o35, q53b);                                // 0x140c
    float q35 = lmul(0.25f, g2);                                // 0x1410
    float o45 = mad(-g2, g2, 1.0f);                             // 0x1418
    q50 = exp2(q50);                                              // 0x1420
    float p52 = lmul(o52, q53c);                                // 0x1424
    float q49b = mad(q53d, q53d, 1.0f);                         // 0x1428
    float q50b = mad(q35, q35, 1.0f);                           // 0x1430
    q30 = log2(q30);                                              // 0x1438
    q48 = lmul(1.5f, q48);                                        // 0x143c
    q49b = mad(-cs, q53d, q49b);                                  // 0x1444
    q50b = mad(-cs, q35, q50b);                                   // 0x144c
    q50 = rcp_c(q50);                                             // 0x1454
    q49b = log2(q49b);                                            // 0x1458
    q30 = lmul(1.5f, q30);                                        // 0x145c
    float o50 = mad(-q53d, q53d, 1.0f);                         // 0x1464
    q48 = exp2(q48);                                              // 0x146c
    float p45 = lmul(o45, q50);                                 // 0x1470
    p44 = lmul(asfloat(0x3da2f983u), p44);                        // 0x1474
    q30 = exp2(q30);                                              // 0x147c
    q49b = lmul(1.5f, q49b);                                      // 0x1480
    p45 = lmul(asfloat(0x3da2f983u), p45);                        // 0x1488
    float o40 = mad(-k.g750, k.g750, 1.0f);                     // 0x1490
    p44 = mad(asfloat(0x3d22f983u), p35, p44);                    // 0x1498
    q48 = rcp_c(q48);                                             // 0x14a0
    p45 = mad(asfloat(0x3d22f983u), p52, p45);                    // 0x14a4
    q50b = log2(q50b);                                            // 0x14ac
    q49b = exp2(q49b);                                            // 0x14b0
    float p48 = lmul(o40, q48);                                 // 0x14b4
    float o35b = mad(-q35, q35, 1.0f);                          // 0x14b8
    q30 = rcp_c(q30);                                             // 0x14c0
    q50b = lmul(1.5f, q50b);                                      // 0x14c4
    p48 = lmul(asfloat(0x3da2f983u), p48);                        // 0x14cc
    q49b = rcp_c(q49b);                                           // 0x14d4
    p48 = mad(asfloat(0x3d22f983u), p51, p48);                    // 0x14d8
    q50b = exp2(q50b);                                            // 0x14e0
    float p29 = lmul(o54, q30);                                 // 0x14e4
    float p49 = lmul(o50, q49b);                                // 0x14e8
    p44 = mad(asfloat(0x3ca2f983u), p29, p44);                    // 0x14ec
    q50b = rcp_c(q50b);                                           // 0x14f4
    p48 = mad(asfloat(0x3ca2f983u), p49, p48);                    // 0x14f8
    float p30 = lmul(o35b, q50b);                               // 0x1500
    p45 = mad(asfloat(0x3ca2f983u), p30, p45);                    // 0x1504
    k.ph_a = p48; k.ph_b = p44; k.ph_c = p45;
    float wv5 = mad(swy, 2.0f, -1.0f);                          // 0x1510
    wv5 = mad(s29, 0.15915494f, wv5);                             // 0x1518
    uint a0 = uint(wv5);                                          // 0x1520
    k.s46 = fract_c(wv5);                                         // 0x1524

    const uint M = 0xc083c5u, C = 0x3c6ef35fu;
    uint h0 = C + (a0 & 0xffffffu) * M;                           // 0x152c
    uint h1 = C + ((a0 + 1u) & 0xffffffu) * M;                    // 0x1538
    uint h2 = C + (h0 & 0xffffffu) * M;
    uint h3 = C + (h1 & 0xffffffu) * M;
    h0 = h0 + (h2 & 0xffffffu) * M;
    h1 = h1 + (h3 & 0xffffffu) * M;
    h2 = h2 + (h0 & 0xffffffu) * M;
    h3 = h3 + (h1 & 0xffffffu) * M;
    uint x29 = h0 ^ (h0 >> 12u);                                  // 0x159c
    uint x31 = h2 ^ (h2 >> 12u);
    uint x30 = h1 ^ (h1 >> 12u);
    uint x35 = h3 ^ (h3 >> 12u);
    x29 = mad_u24(M, x31, x29);                                   // 0x15b0
    x30 = mad_u24(M, x35, x30);                                   // 0x15bc
    x31 = mad_u24(M, x29, x31);                                   // 0x15c8
    x35 = mad_u24(M, x30, x35);                                   // 0x15e0
    uint y29 = (x29 & 0xffffffu) ^ (x29 >> 12u);                  // 0x1610
    uint y31 = (x31 & 0xffffffu) ^ (x31 >> 12u);                  // 0x1614
    uint y52 = (x30 & 0xffffffu) ^ (x30 >> 12u);                  // 0x1618
    uint y35 = (x35 & 0xffffffu) ^ (x35 >> 12u);                  // 0x1628
    k.ds_supply = x30 & 0xffffffu;                                // 0x15f8
    float k58 = lmul(asfloat(0x3e0e9a52u), s28);                // 0x161c
    float v71 = asfloat(0xc2480000u) + s34;                     // 0x1638
    float j67 = lmul(asfloat(0x33800000u), float(y29));         // 0x1648
    float j68 = lmul(asfloat(0x33800000u), float(y31));         // 0x1650
    float j69 = lmul(asfloat(0x33800000u), float(y52));         // 0x1658
    float j70 = lmul(asfloat(0x33800000u), float(y35));         // 0x1664

    // 0x166c-0x1c00: the shadow of the detail map along the sun, for points above A+0x980 [0xa08] - 50.
    k.ds_in = d37 > v71;
    k.ds_t7 = 0.0f; k.ds_p7 = 0.0f; k.ds_ramp = 0.0f;
    if (k.ds_in) {
        Cbv b2e0 = cB_2e0;
        float3 direction = asfloat(raw_block(b0, 0x110u).xyz);
        float dx_ = 0.0f - direction.x;                   // 0x169c
        float dy_ = 0.0f - direction.y;                   // 0x16a4
        float dz_ = 0.0f - direction.z;                   // 0x16ac
        float2 shadowParams = cbv_row(b2e0, 0xa0u).zw;
        if (asuint(shadowParams.x) != 0u) {                           // 0x16b4
            float sac = shadowParams.y;
            uint iy = (uint(int(lmul(b48, k.v))) << 7u) & 0x3f80u;            // 0x16ec-0x1714
            uint ix = uint(int(lmul(b44, k.u))) & 0x7fu;
            uint iz = (raw_u(a1e0, 0x5f0u) << 14u) & 0xc000u;     // 0x16d8-0x16f8
            Buffer<float4> t2e0 = ResourceDescriptorHeap[sA_2e0];
            uint wq = asuint(t2e0.Load(int(ix | iz | iy)).x);   // 0x172c
            float4 cd0 = float4(cbv_row(b2e0, 0xd0u).xyz, 0.0f);
            float4 ce0 = float4(cbv_row(b2e0, 0xe0u).xyz, 0.0f);
            float qa = float(wq & 0xffu) + 0.5f;                // 0x1740, 0x174c
            float qb = float((wq >> 8u) & 0xffu) + 0.5f;        // 0x1744, 0x1748
            qa = mad(asfloat(0x3c000000u), qa, -1.0f);            // 0x175c
            qb = mad(asfloat(0x3c000000u), qb, -1.0f);            // 0x1750
            float ang, rr;
            if (abs(qa) > abs(qb)) {                              // 0x1768
                ang = lmul(asfloat(0x3f490fdbu), lmul(qb, rcp_c(qa)));          // 0x1770-0x1778
                rr = qa;
            } else {
                ang = mad(lmul(qa, rcp_c(qb)), asfloat(0xbf490fdbu), asfloat(0x3fc90fdbu));   // 0x1788-0x179c
                rr = qb;
            }
            float tr = lmul(0.15915494f, ang);                  // 0x17b0
            rr = lmul(sac, rr);                                   // 0x17b4
            tr = trunc(tr);                                       // 0x17b8
            tr = mad(ang, 0.15915494f, -tr);                      // 0x17bc
            float rs = lmul(rr, sin_c(tr));                     // 0x17c4, 0x17cc
            float rc = lmul(rr, cos_c(tr));                     // 0x17c8, 0x17d0
            float q = mad(-rs, rs, 1.0f);                       // 0x17d4
            float ox = lmul(cd0.x, rc);                         // 0x17e0
            q = mad(-rc, rc, q);                                  // 0x17e4
            float oy = lmul(cd0.y, rc);                         // 0x17ec
            float oz = lmul(cd0.z, rc);                         // 0x17f0
            ox = mad(ce0.x, rs, ox);                              // 0x17f4
            q = sqrt(q);                                          // 0x17f8
            oy = mad(ce0.y, rs, oy);                              // 0x17fc
            oz = mad(ce0.z, rs, oz);                              // 0x1800
            dx_ = mad(q, dx_, ox);                                // 0x1804
            dy_ = mad(q, dy_, oy);                                // 0x1808
            dz_ = mad(q, dz_, oz);                                // 0x180c
        }
        float rz_ = rcp_c(abs(dz_));                            // 0x1824
        dx_ = lmul(asfloat(0x3d800000u), dx_);                    // 0x1834
        dy_ = lmul(asfloat(0x3d800000u), dy_);                    // 0x183c
        dz_ = lmul(asfloat(0x3d800000u), dz_);                    // 0x185c
        rz_ = lmul(asfloat(0x437a0000u), rz_);                    // 0x1864
        dx_ = lmul(dx_, rz_);                                     // 0x186c
        dy_ = lmul(dy_, rz_);                                     // 0x1870
        dz_ = lmul(dz_, rz_);                                     // 0x1874
        float4 axes = asfloat(raw_block(a1e0, 0x6e0u));
        float4 e6e0 = float4(axes.xyz, 0.0f);
        float4 e6ec = float4(axes.w, asfloat(raw_pair(a1e0, 0x6f0u)), 0.0f);
        Texture2D<float4> t8c0 = ResourceDescriptorHeap[sA_8c0];
        const float K1 = asfloat(0x3fa0902eu), K2 = asfloat(0x3f8f5c29u), K3 = asfloat(0x3fb3d4aeu), K4 = asfloat(0x3fc96915u);
        const float K5 = asfloat(0x3fe1946au), K6 = asfloat(0x3ffca639u), K7 = asfloat(0x400d7bceu);
        float sx = lmul(e6e0.x, dx_);                           // 0x1890
        float sy = lmul(e6e0.y, dy_);                           // 0x1894
        float bu = mad(e6e0.x, k.p0.x, e6ec.x);                 // 0x1898
        float bv = mad(e6e0.y, k.p0.y, e6ec.y);                 // 0x18a0
        float bh = mad(e6e0.z, k.p0.z, e6ec.z);                 // 0x18a8
        float s1x = lmul(K1, sx), s1y = lmul(K1, sy);           // 0x18b0, 0x18b8
        float h0_ = t8c0.SampleLevel(samp_d, float2(mad(sx, k.dither, bu), mad(sy, k.dither, bv)), 0.0f).x;   // 0x18e8
        bu = mad(e6e0.x, dx_, bu);                                // 0x18d0
        bv = mad(e6e0.y, dy_, bv);                                // 0x18d4
        float s2x = lmul(K2, sx), s2y = lmul(K2, sy);           // 0x18d8, 0x18e0
        float s3x = lmul(K3, sx), s3y = lmul(K3, sy);           // 0x18f4, 0x18fc
        float h1_ = t8c0.SampleLevel(samp_d, float2(mad(s2x, k.dither, bu), mad(s2y, k.dither, bv)), 0.0f).x;  // 0x1934
        bv = mad(K2, sy, bv);                                     // 0x1914
        bu = mad(K2, sx, bu);                                     // 0x191c
        float s4x = lmul(K4, sx), s4y = lmul(K4, sy);           // 0x1924, 0x192c
        float h2_ = t8c0.SampleLevel(samp_d, float2(mad(s1x, k.dither, bu), mad(s1y, k.dither, bv)), 0.0f).x;  // 0x1960
        bv = mad(K1, sy, bv);                                     // 0x1950
        bu = mad(K1, sx, bu);                                     // 0x1958
        float h3_ = t8c0.SampleLevel(samp_d, float2(mad(s3x, k.dither, bu), mad(s3y, k.dither, bv)), 0.0f).x;  // 0x199c
        bv = mad(K1, s2y, bv);                                    // 0x197c
        bu = mad(K1, s2x, bu);                                    // 0x1984
        float s5x = lmul(K5, sx), s5y = lmul(K5, sy);           // 0x198c, 0x1994
        float h4_ = t8c0.SampleLevel(samp_d, float2(mad(s4x, k.dither, bu), mad(s4y, k.dither, bv)), 0.0f).x;  // 0x19d8
        bu = mad(K1, s1x, bu);                                    // 0x19b8
        bv = mad(K1, s1y, bv);                                    // 0x19c0
        float s6x = lmul(K6, sx), s6y = lmul(K6, sy);           // 0x19c8, 0x19d0
        float h5_ = t8c0.SampleLevel(samp_d, float2(mad(s5x, k.dither, bu), mad(s5y, k.dither, bv)), 0.0f).x;  // 0x1a14
        bv = mad(K1, s3y, bv);                                    // 0x19f4
        bu = mad(K1, s3x, bu);                                    // 0x19fc
        float s7x = lmul(K7, sx), s7y = lmul(K7, sy);           // 0x1a04, 0x1a0c
        float h6_ = t8c0.SampleLevel(samp_d, float2(mad(s6x, k.dither, bu), mad(s6y, k.dither, bv)), 0.0f).x;  // 0x1a40
        bu = mad(K1, s4x, bu);                                    // 0x1a30
        bv = mad(K1, s4y, bv);                                    // 0x1a38
        float h7_ = t8c0.SampleLevel(samp_d, float2(mad(s7x, k.dither, bu), mad(s7y, k.dither, bv)), 0.0f).x;  // 0x1a54
        float sz_ = lmul(e6e0.z, dz_);                          // 0x1a60
        float r0 = mad(sz_, k.dither, bh);                      // 0x1a64
        bh = mad(e6e0.z, dz_, bh);                                // 0x1a6c
        float s2z = lmul(K2, sz_), s1z = lmul(K1, sz_), s3z = lmul(K3, sz_), s4z = lmul(K4, sz_);   // 0x1a70-0x1a88
        float r1 = mad(s2z, k.dither, bh);                      // 0x1a90
        bh = mad(K2, sz_, bh);                                    // 0x1a98
        float t0 = h0_ > r0 ? 0.0f : 1.0f;                      // 0x1aa4, 0x1ab8
        float r2 = mad(s1z, k.dither, bh);                      // 0x1aa8
        bh = mad(K1, sz_, bh);                                    // 0x1ab0
        float t1 = h1_ > r1 ? 0.0f : 1.0f;                      // 0x1ac4, 0x1ac8
        float r3 = mad(s3z, k.dither, bh);                      // 0x1ad8
        bh = mad(K1, s2z, bh);                                    // 0x1ae0
        float pp = lmul(t1, t0);                                // 0x1ae8
        float t2 = h2_ > r2 ? 0.0f : 1.0f;                      // 0x1ad4, 0x1aec
        float s5z = lmul(K5, sz_);                              // 0x1afc
        pp = lmul(t2, pp);                                        // 0x1b04
        float r4 = mad(s4z, k.dither, bh);                      // 0x1b08
        float t3 = h3_ > r3 ? 0.0f : 1.0f;                      // 0x1af8, 0x1b10
        bh = mad(K1, s1z, bh);                                    // 0x1b18
        pp = lmul(t3, pp);                                        // 0x1b28
        float r5 = mad(s5z, k.dither, bh);                      // 0x1b2c
        float s6z = lmul(K6, sz_);                              // 0x1b34
        bh = mad(K1, s3z, bh);                                    // 0x1b3c
        float t4 = h4_ > r4 ? 0.0f : 1.0f;                      // 0x1b24, 0x1b44
        float s7z = lmul(K7, sz_);                              // 0x1b4c
        pp = lmul(t4, pp);                                        // 0x1b5c
        float r6 = mad(s6z, k.dither, bh);                      // 0x1b60
        bh = mad(K1, s4z, bh);                                    // 0x1b68
        float t5 = h5_ > r5 ? 0.0f : 1.0f;                      // 0x1b58, 0x1b70
        float r7 = mad(s7z, k.dither, bh);                      // 0x1b80
        pp = lmul(t5, pp);                                        // 0x1b84
        float t6 = h6_ > r6 ? 0.0f : 1.0f;                      // 0x1b7c, 0x1b88
        float t7 = h7_ > r7 ? 0.0f : 1.0f;                      // 0x1b94, 0x1ba4
        pp = lmul(t6, pp);                                        // 0x1ba0
        float rd = rcp_c(s34 - v71);                            // 0x1b98, 0x1bbc
        rd = isinf(rd) ? abs(rd) : rd;                            // 0x1bcc-0x1be8
        k.ds_ramp = sat(lmul(rd, d37 - v71));                     // 0x1b9c, 0x1bf4
        k.ds_t7 = t7; k.ds_p7 = pp;
    }

    // 0x1c0c-0x1c98: the map of A+0x9e0 [0xe4] bit 0.
    Cbv a9e0 = cA_9e0;
    uint s24 = cbv_u(a9e0, 0xe4u);
    float lim = 1.0f;                                           // 0x1c14
    if ((s24 & 1u) == 1u) {
        uint sh = 1u & ~(s24 >> 2u);                              // 0x1c4c, 0x1c50
        uint mx = uint(lmul(b44, k.u)) >> sh;                     // 0x1c64-0x1c74
        uint my = uint(lmul(b48, k.v)) >> sh;
        Texture2D<float4> t8a0 = ResourceDescriptorHeap[sA_8a0];
        float b = lmul(asfloat(0x3b808081u), ubyte(asuint(t8a0.Load(int3(mx, my, 0)).x), 0u));   // 0x1c7c-0x1c90
        lim = lmul(b, b);                                         // 0x1c98
    }
    k.lim = lim;

    // 0x1c9c-0x1f64: the sun, the offsets, the flags.
    Cbv b280 = cB_280;
    k.s86 = mad(swy, asfloat(0x3f19999au), asfloat(0xbe99999au));   // 0x1cbc
    k.wave_k = sat(lmul(c760.x, wk));                             // 0x1ce4
    float sg = lmul(sb0.y, sunk);                               // 0x1d10
    k.ph_da = k58 - p48;                                          // 0x1cec
    k.ph_db = k58 - p44;                                          // 0x1cf8
    k.ph_dc = k58 - p45;                                          // 0x1d00
    float sr = lmul(sb0.x, sunk);                               // 0x1d04
    float sbb = lmul(sb0.z, sunk);                              // 0x1d14
    sg = lmul(a220_54, sg);                                       // 0x1d3c
    float pl2 = lmul(k.posy, k.posy);                           // 0x1d40
    sr = lmul(a220_54, sr);                                       // 0x1d28
    sbb = lmul(a220_54, sbb);                                     // 0x1d40
    j67 = mad(-k.s46, cy, j67);                                   // 0x1d70
    pl2 = mad(k.posx, k.posx, pl2);                               // 0x1d24
    k.bitf = bit2 != 0u ? 1.0f : 0.0f;                            // 0x1d6c, 0x1d88
    pl2 = mad(k.posz, k.posz, pl2);                               // 0x1d24
    k.pl2 = pl2;
    float sunr = lmul(sr, sunc.x);                              // 0x1d5c
    float sung = lmul(sg, sunc.y);                              // 0x1d60
    float sunb = lmul(sbb, sunc.z);                             // 0x1e20
    j68 = mad(-k.s46, cx, j68);                                   // 0x1d80
    k.bitn = 1.0f - k.bitf;                                       // 0x1da8
    k.sun_r = lmul(s55, sunr);                                    // 0x1d78
    k.sun_g = lmul(s55, sung);                                    // 0x1d7c
    k.sun_b = lmul(s55, sunb);                                    // 0x1e30
    float4 c4 = float4(cbv_row(b2c0, 0xc0u).yzw, cbv_f(b2c0, 0xd0u));
    float s3c = cbv_f(b280, 0x3cu);
    k.amb = cbv_f(b2c0, 0x8cu);
    uint2 cascade = asuint(cbv_row(b280, 0x1c0u).yz);
    uint s26 = cascade.x, s27 = cascade.y;
    float2 sunParams = cbv_row(b280, 0x80u).zw;
    uint s24b = asuint(sunParams.x);
    float s25b = sunParams.y;
    float s29b = cbv_f(b280, 0x158u);
    k.a20 = cbv_row(b280, 0x20u);
    k.a230 = cbv_row(b280, 0x230u);
    k.b170 = cbv_row(b2c0, 0x170u).xyz;
    float2 c1d0 = cbv_row(a980, 0x1d0u).xy;
    k.s59 = row750.w;
    k.s60 = cbv_f(a980, 0x778u);
    k.s73 = cbv_f(a980, 0x794u);
    k.fog_a = c4.y; k.fog_b = c4.z;
    k.s72 = c4.w;
    k.fog = asuint(c4.x) != 0u;                                   // 0x1cd0
    k.f3c = asuint(s3c) != 0u;                                    // 0x1df8
    int casc = int(s25b);                                         // 0x1dfc
    k.s75 = 0.5f - s29b;                                          // 0x1e04 (first lane 0x1e14: made from scalars)
    // Only these three combinations are read by the cascade loop.
    bool fc8 = (s27 & 2u) == 0u;                                  // 0x1e80-0x1eb0
    k.depthClip = fc8 && s26 != 0u;                               // 0x1eb4, 0x2494
    k.fadeOn = fc8 ? s24b != 0u : true;                           // 0x1ecc, 0x2494
    k.threeCascades = !fc8 ? casc == 3 : 3.0f == s3c;             // 0x2720-0x2764
    float s46m = -1.0f + k.s46;                                 // 0x1e24
    j69 = mad(-s46m, cy, j69);                                    // 0x1e34
    j70 = mad(-s46m, cx, j70);                                    // 0x1e3c
    k.fy = uint(lmul(c1d0.y, k.v));                               // 0x1e44, 0x1e6c
    k.f778 = k.s60 > 0.0f;                                        // 0x1ee8
    k.fx = uint(lmul(c1d0.x, k.u));                               // 0x1e58, 0x1e70
    k.below = k.p0.z >= k.surf;                                   // 0x1f14
    k.j67 = j67; k.j68 = j68; k.j69 = j69; k.j70 = j70;
    return k;
}

// v_cubeid/cubema/cubesc/cubetc on (x, y, z), with the face index shifted by `sh`.
float3 cube_face(float x, float y, float z, uint sh)
{
    float ax = abs(x), ay = abs(y), az = abs(z);
    bool zm = (az >= ax) && (az >= ay);
    bool ym = ay >= ax;
    float ma = (zm ? z : (ym ? y : x)) * 2.0f;
    float sc = zm ? (z < 0.0f ? -x : x) : (ym ? x : (x < 0.0f ? z : -z));
    float tc = zm ? -y : (ym ? (y < 0.0f ? -z : z) : -y);
    float id = zm ? (z < 0.0f ? 5.0f : 4.0f) : (ym ? (y < 0.0f ? 3.0f : 2.0f) : (x < 0.0f ? 1.0f : 0.0f));
    float r = 1.0f / abs(ma);
    float u = mad(r, sc, 0.5f);
    float v = mad(r, tc, 0.5f);
    return float3(u, v, float(uint(id) >> sh));
}

// ---- the lane's state through the march ----
static Setup K;
static float tt;              // the sample's distance
static float dep;             // depth below B+0x2c0 [0xd8]
static float3 rp;             // the sample's position (camera added back, 0x2ff4-0x2ffc)
static float phk;
static float3 accI;           // the lights' in-scatter, without phase
static float3 accP;           // the lights' in-scatter, with the phase
static float3 ek;             // (0x2a0c-0x2a20): -log2(e) * extinction

// Normalize one rectangle edge at a time. Keep the translated component
// order and the legacy first product in the length and adjacent-edge dot.
float3 rectangle_edge(float x, float y, float z)
{
    float len2 = lmul(x, x);
    len2 = mad(y, y, len2);
    len2 = mad(z, z, len2);
    float inv = rsqrt(len2);
    return float3(lmul(inv, x), lmul(inv, y), lmul(inv, z));
}

float rectangle_dot(float3 a, float3 b)
{
    float d = lmul(a.x, b.x);
    d = mad(a.y, b.y, d);
    return mad(a.z, b.z, d);
}

// One light of the cluster (0x3118-0x4968).
void light_one(uint L, bool filterLights)
{
    Raw a200 = rA_200;
    uint base = L << 9u;                                          // 0x3128
    uint b16 = base | 16u;                                        // 0x312c
    uint4 header = raw_block(a200, b16);
    uint r10 = header.x, r18 = header.z;
    // Disabled lights leave intensity at zero, before any plane or shadow.
    if ((r18 & 0x20000u) != 0u) return;
    float3 pos = asfloat(raw_block(a200, base).xyz);
    float lpx = pos.x, lpy = pos.y, lpz = pos.z;
    float dy = lpy - rp.y;                                      // 0x3158
    float dx = lpx - rp.x;                                      // 0x315c
    float dz = lpz - rp.z;                                      // 0x3160

    // 0x3218-0x3420: the light's strength.
    float inten;
    {
        float en = 1.0f;
        if (filterLights) {
            bool b22 = ((r18 >> 22u) & 1u) == 1u;
            bool n23 = (r18 & 0x800000u) == 0u;
            en = (n23 && b22) ? 0.0f : 1.0f;                      // 0x3290
        }
        float e94 = lmul(en, K.bitf);                           // 0x32a4
        e94 = ((r18 >> 20u) & 1u) == 1u ? e94 : en;                 // 0x32cc
        float e90 = lmul(e94, K.bitn);                          // 0x32dc
        e90 = ((r18 >> 21u) & 1u) == 1u ? e90 : e94;                // 0x32f0
        if ((r18 & 0x1000000u) != 0u) {
            uint w3c = raw_u(a200, base + 60u);                   // 0x331c
            float occ = 1.0f;
            if (w3c > 0xffffffu) {
                uint n = w3c >> 24u;
                uint kk = 0u;
                do {                                              // 0x3340-0x3398: n planes, at most 255
                    uint off = base + ((((kk << 5u) | 16u) + 0x90u));
                    kk++;
                    float4 pl = asfloat(raw_block(a200, off));
                    float o = lmul(-dy, pl.y);
                    o = mad(-dx, pl.x, o);
                    o = mad(-dz, pl.z, o);
                    o = sat(o + pl.w);
                    o = lmul(o, o);
                    occ = lmul(o, occ);
                } while (kk < n);
            }
            float om = 1.0f - occ;
            occ = ((r18 >> 27u) & 1u) == 1u ? om : occ;
            e90 = lmul(occ, e90);
        }
        inten = mad(h_lo((r10 >> 17u) & 0x7fe0u), e90, 0.0f);
    }

    if (!(inten < 0.0f || inten > 0.0f)) return;                  // v_cmpx_lg: the light has no strength

    // The light's own shadow.
    uint si = (r10 >> 9u) & 0x1ffu;
    float shd = 1.0f;
    uint w60 = raw_u(a200, base + 0x60u);
    if (si != 0x1ffu) {
        Raw a0 = rA_0;
        Raw a180 = rA_180;
        uint sb = si * 0x88u;
        uint2 shadowHeader = raw_pair(a0, sb);
        uint w0 = shadowHeader.x, hw = shadowHeader.y;
        float3 dc = float3(raw_f(a180, 0xdcu), asfloat(raw_pair(a180, 0xe0u)));
        float4 row10 = asfloat(uint4(raw_pair(a0, sb + 16u), raw_pair(a0, sb + 24u)));
        float m10 = row10.x, m14 = row10.y, m18 = row10.z, m1c = row10.w;
        float4 row20 = asfloat(uint4(raw_pair(a0, sb + 32u), raw_pair(a0, sb + 40u)));
        float m20 = row20.x, m24 = row20.y, m28 = row20.z, m2c = row20.w;
        float4 row30 = asfloat(uint4(raw_pair(a0, sb + 48u), raw_pair(a0, sb + 56u)));
        float m30 = row30.x, m34 = row30.y, m38 = row30.z, m3c = row30.w;
        float k5c = raw_f(a0, sb + 0x5cu), k64 = raw_f(a0, sb + 0x64u);
        float py = m38 + rp.y;
        float px = m34 + rp.x;
        float pz = m3c + rp.z;
        py = dc.y + py;
        px = dc.x + px;
        pz = dc.z + pz;
        if ((w0 & 3u) == 3u) {
            // A projected map.
            float w = lmul(m2c, py);
            float pp = lmul(py, py);
            float v = lmul(m20, py);
            w = mad(m28, px, w);
            float u = lmul(m14, py);
            pp = mad(px, px, pp);
            w = mad(m30, pz, w);
            u = mad(m10, px, u);
            v = mad(m1c, px, v);
            pp = mad(pz, pz, pp);
            float rw = rcp_c(w);
            u = mad(m18, pz, u);
            v = mad(m24, pz, v);
            float pl = sqrt(pp);
            u = lmul(u, rw);
            v = lmul(v, rw);
            u = mad(u, -0.5f, 0.5f);
            v = mad(v, 0.5f, 0.5f);
            float dref = mad(k5c, pl, -k64);
            Texture2D<float4> st = ResourceDescriptorHeap[NonUniformResourceIndex(heap_index(hw))];
            shd = st.SampleCmpLevelZero(samp_f, float2(u, v), dref);
        } else {
            // A cube of faces in a 2D array.
            float a = lmul(m14, py);
            float b = lmul(m20, py);
            float c = lmul(m2c, py);
            a = mad(m10, px, a);
            b = mad(m1c, px, b);
            c = mad(m28, px, c);
            a = mad(m18, pz, a);
            b = mad(m24, pz, b);
            c = mad(m30, pz, c);
            float l2 = lmul(a, a);
            l2 = mad(b, b, l2);
            l2 = mad(c, c, l2);
            float rl = rsqrt(l2);
            float pl = sqrt(l2);
            float z = lmul(-c, rl);
            float y = lmul(-b, rl);
            float x = lmul(-a, rl);
            float dref = mad(k5c, pl, -k64);
            float3 f = cube_face(x, y, z, (w0 >> 6u) & 1u);
            Texture2DArray<float4> st = ResourceDescriptorHeap[NonUniformResourceIndex(heap_index(hw))];
            shd = st.SampleCmpLevelZero(samp_f, f, dref);
        }
        float s = shd + -1.0f;
        s = lmul(asfloat(0x3b808081u), s);
        shd = mad(s, ubyte(w60, 3u), 1.0f);
    }
    float s2 = shd + -1.0f;
    s2 = lmul(asfloat(0x3b808081u), s2);
    shd = mad(s2, ubyte(w60, 3u), 1.0f);
    float str = lmul(shd, inten);
    if (!(str < 0.0f || str > 0.0f)) return;

    // Defer the basis and direction until the light survives both tests.
    // Neither the plane loop nor the shadow sample needs the basis.
    uint type = r18 >> 30u;
    uint r14 = header.y, r1c = header.w;
    uint4 basis = raw_block(a200, base + 32u);
    uint r20 = basis.x, r24 = basis.y, r28 = basis.z, r2c = basis.w;
    float qb = mad(h_hi(r14), h_hi(r14), 0.0f);                 // 0x3148
    float qa = mad(h_hi(r20), h_hi(r20), 0.0f);                 // 0x3150
    qb = mad(h_lo(r14), h_lo(r14), qb);
    qa = mad(h_lo(r20), h_lo(r20), qa);
    float d2 = lmul(dy, dy);                                    // 0x3174
    qb = mad(h_lo(r18), h_lo(r18), qb);
    qa = mad(h_lo(r24), h_lo(r24), qa);
    d2 = mad(dx, dx, d2);
    float hs_lo = h_lo(r2c);                                      // 0x319c
    float hs_hi = h_hi(r2c);                                      // 0x319c
    qb = rsqrt(qb);
    d2 = mad(dz, dz, d2);                                         // 0x31a8
    qa = rsqrt(qa);
    // A = normalised (lo r20, hi r20, lo r24), B = normalised (lo r14, hi r14, lo r18), C = A x B (0x31b0-0x3210).
    float Ax = mad(qa, h_lo(r20), 0.0f);
    float Ay = mad(qa, h_hi(r20), 0.0f);
    float By = mad(qb, h_hi(r14), 0.0f);
    float Az = mad(qa, h_lo(r24), 0.0f);
    float Bx = mad(qb, h_lo(r14), 0.0f);
    float Bz = mad(qb, h_lo(r18), 0.0f);
    float rd = rsqrt(d2);                                       // 0x31c0
    float t96 = lmul(Ax, By);
    float t85 = lmul(Ay, Bz);
    float dl = sqrt(d2);                                        // 0x31ec
    float t89 = lmul(Az, Bx);
    float Cx = mad(Az, By, -t85);
    float Cz = mad(Ay, Bx, -t96);
    float Lz = lmul(rd, dz);
    float Ly = lmul(rd, dy);
    float Lx = lmul(rd, dx);
    float Cy = mad(Ax, Bz, -t89);

    // What every type reads.
    float dB = lmul(dy, By);
    dB = mad(dx, Bx, dB);
    dB = mad(dz, Bz, dB);
    uint4 params30 = raw_block(a200, base + 0x30u);
    uint4 params40 = raw_block(a200, base + 0x40u);
    uint2 params58 = raw_pair(a200, base + 0x58u);
    uint w30 = params30.x, w3c = params30.w;
    uint w4c = params40.w, w40 = params40.x;
    float w58 = asfloat(params58.x), w38 = asfloat(params30.z);
    uint w7c = raw_u(a200, base + 0x7cu);
    uint gobo = w30 & 0xffffffu;
    float h3c = h_lo(w3c);
    float hh = mad(h_lo(r2c), h_lo(r2c), 0.0f);
    uint proj = w4c & 0xffffffu;
    float3 gc = 1.0f;
    float d2c = d2;
    float3 pc = 1.0f;
    float att;
    float3 Ln;
    if (type == 1u) {
        // A spot.
        Raw a80 = rA_80;
        uint w44 = params40.y, w5c = params58.y;
        float b107 = ubyte(w40, 3u);
        float y93 = mad(By, dB, -dy);
        float n99 = mad(-dB, 1.0f, -h_hi(w5c));
        float t106 = lmul(By, Ly);
        float x92 = mad(Bx, dB, -dx);
        float k100 = lmul(asfloat(0x3b808081u), b107);
        y93 = lmul(y93, y93);
        float c102 = fmax_c(0.0f, n99);
        float z91 = mad(Bz, dB, -dz);
        float a108 = mad(h_lo(w44), 1.0f, -h_hi(w44));
        float p101 = mad(k100, By, lpy);
        float p103 = mad(k100, Bx, lpx);
        y93 = mad(x92, x92, y93);
        float p105 = mad(k100, Bz, lpz);
        float c92 = mad(Bx, -Lx, -t106);
        float p99 = p101 - rp.y;
        float f101 = mad(h_hi(w7c), d2, 0.0f);
        float a80w = raw_f(a80, L << 3u);
        float p100 = p103 - rp.x;
        float q103 = lmul(p99, p99);
        c102 = sat(mad(c102, h_lo(w5c), 0.0f));
        y93 = mad(z91, z91, y93);
        f101 = sat(mad(-f101, f101, 1.0f));
        c92 = sat(mad(-Bz, Lz, c92));
        p105 = p105 - rp.z;
        float c91 = lmul(c102, c102);
        q103 = mad(p100, p100, q103);
        f101 = lmul(f101, f101);
        y93 = sqrt(y93);
        c102 = mad(c102, -2.0f, 3.0f);
        c91 = lmul(c91, a108);
        q103 = mad(p105, p105, q103);
        float r104 = sat(mad(d2, h3c, w38));
        bool front = a80w >= -dB;
        c91 = mad(c91, c102, h_hi(w44));
        float q102 = q103 + hh;
        c92 = sat(mad(c92, h_lo(r1c), h_hi(r1c)));
        float m97 = mad(asfloat(0xbb808081u), b107, -dB);
        float on = front ? 1.0f : 0.0f;
        c91 = sat(lmul(c91, y93));
        float rq = rcp_c(q102);
        float e108 = mad(-c92, c92, 3.0f);
        float e102 = mad(c92, -c92, c92);
        float s98 = lmul(on, str);
        e108 = mad(-c92, c92, e108);
        s98 = lmul(f101, s98);
        float e101 = lmul(c92, c92);
        float a90 = lmul(hh, rq);
        s98 = lmul(s98, r104);
        e101 = lmul(e101, e101);
        float e104 = mad(c91, -2.0f, 3.0f);
        c91 = lmul(c91, c91);
        a90 = lmul(w58, a90);
        float s92 = lmul(s98, c92);
        e102 = mad(e101, e108, e102);
        float rn = rsqrt(q103);
        c91 = mad(-c91, e104, 1.0f);
        s92 = lmul(s92, e102);
        float s104 = lmul(s92, c91);
        Ln.z = lmul(p105, rn);
        Ln.y = lmul(p99, rn);
        Ln.x = lmul(p100, rn);
        att = lmul(a90, s104);
        if (gobo != 0u) {
            uint w70 = raw_u(a200, base + 0x70u);
            float b106 = mad(Bx, Lx, t106);
            float g98 = lmul(Ay, Ly);
            float g89 = lmul(Cy, Ly);
            float hv = mad(h_hi(w70), 0.5f, 0.0f);
            float hu = mad(h_lo(w70), 0.5f, 0.0f);
            b106 = mad(Bz, Lz, b106);
            g98 = mad(Ax, Lx, g98);
            g89 = mad(Cx, Lx, g89);
            g98 = mad(Az, Lz, g98);
            g89 = mad(Cz, Lz, g89);
            float g88 = mad(h_hi(r28), b106, 0.0f);
            g89 = mad(h_lo(r28), g89, 0.0f);
            g98 = mad(g98, h_lo(r28), 0.0f);
            g88 = rcp_c(g88);
            g98 = lmul(g98, g88);
            g88 = lmul(g89, g88);
            float gv = mad(-hv, g98, 0.5f);
            float gu = mad(hu, g88, 0.5f);
            Texture2D<float4> gt = ResourceDescriptorHeap[NonUniformResourceIndex(heap_index(gobo))];
            gc = gt.SampleLevel(samp_d, float2(gu, gv), 0.0f).xyz;
        }
        if (proj != 0u) {
            uint w74 = raw_u(a200, base + 0x74u), w78 = raw_u(a200, base + 0x78u);
            float g78x = h_lo(w78), g78y = h_hi(w78);
            uint w50u = raw_u(a200, base + 0x50u);
            float lod = float((r10 >> 18u) & 15u);
            float p88 = lmul(p99, Cy);
            float p89 = lmul(Ay, p99);
            float p98 = 1.0f + m97;
            p88 = mad(-p100, Cx, -p88);
            p89 = mad(-p100, Ax, -p89);
            float p97 = sat(mad(h_lo(w50u), m97, 0.0f));
            p98 = rcp_c(p98);
            p88 = mad(-p105, Cz, p88);
            p89 = mad(-p105, Az, p89);
            float pl = lmul(p97, lod);
            p88 = mad(p88, h_lo(w74), 0.0f);
            p89 = mad(p89, h_hi(w74), 0.0f);
            float pu = mad(p88, p98, g78x);
            float pv = mad(-p89, p98, g78y);
            Texture2D<float4> pt = ResourceDescriptorHeap[NonUniformResourceIndex(heap_index(proj))];
            pc = pt.SampleLevel(samp_c, float2(pu, pv), pl).xyz;
        }
    } else if (type == 2u) {
        // A line.
        float hl = lmul(0.5f, hs_hi);
        float Dy = mad(hs_hi, By, 0.0f);
        float Dz = mad(hs_hi, Bz, 0.0f);
        float Sy = mad(By, -hl, lpy);
        float Sx = mad(Bx, -hl, lpx);
        float Sz = mad(Bz, -hl, lpz);
        float Dx = mad(hs_hi, Bx, 0.0f);
        float qy = rp.y - Sy;
        float qx = rp.x - Sx;
        float qz = rp.z - Sz;
        qy = lmul(qy, Dy);
        qy = mad(qx, Dx, qy);
        float dd = lmul(Dy, Dy);
        qy = mad(qz, Dz, qy);
        dd = mad(Dx, Dx, dd);
        dd = mad(Dz, Dz, dd);
        dd = rcp_c(dd);
        float s = sat(lmul(qy, dd));
        Sy = mad(s, Dy, Sy);
        Sx = mad(s, Dx, Sx);
        Sz = mad(s, Dz, Sz);
        float ty = Sy - rp.y;
        float tx = Sx - rp.x;
        float tz = Sz - rp.z;
        float uy = lpy - Sy;
        float ux = lpx - Sx;
        float c2 = lmul(ty, ty);
        float uz = lpz - Sz;
        c2 = mad(tx, tx, c2);
        c2 = mad(tz, tz, c2);
        d2c = c2;
        float f100 = mad(c2, h_hi(w7c), 0.0f);
        float r99 = rcp_c(c2);
        float f101 = sat(mad(h3c, c2, w38));
        f100 = sat(mad(-f100, f100, 1.0f));
        float rq = rsqrt(c2);
        f100 = lmul(f100, f100);
        float a90 = lmul(hh, r99);
        float s98 = lmul(f100, str);
        a90 = lmul(w58, a90);
        Ln.y = lmul(ty, rq);
        Ln.x = lmul(tx, rq);
        Ln.z = lmul(tz, rq);
        s98 = lmul(s98, f101);
        att = lmul(a90, s98);
        float k = lmul(asfloat(0x3b808081u), ubyte(w30, 3u));
        ty = mad(k, uy, ty);
        tx = mad(k, ux, tx);
        tz = mad(k, uz, tz);
        float gz = lmul(By, ty);
        float gx = lmul(Cy, ty);
        float gy = lmul(Ay, ty);
        gz = mad(Bx, tx, gz);
        gx = mad(Cx, tx, gx);
        gy = mad(Ax, tx, gy);
        gz = mad(Bz, tz, gz);
        gx = mad(Cz, tz, gx);
        gy = mad(-Az, tz, -gy);
        if (gobo != 0u) {
            TextureCube<float4> gt = ResourceDescriptorHeap[NonUniformResourceIndex(heap_index(gobo))];
            gc = gt.SampleLevel(samp_b, float3(gx, gy, gz), 0.0f).xyz;
        }
        if (proj != 0u) {
            TextureCube<float4> pt = ResourceDescriptorHeap[NonUniformResourceIndex(heap_index(proj))];
            pc = pt.SampleLevel(samp_e, float3(gx, gy, gz), mad(40.0f, h_lo(r2c), 0.0f)).xyz;
        }
    } else if (type == 0u) {
        // A point.
        float f91 = mad(h_hi(w7c), d2, 0.0f);
        float f92 = sat(mad(d2, h3c, w38));
        float bl = lmul(By, Ly);
        f91 = sat(mad(-f91, f91, 1.0f));
        bl = mad(Bx, Lx, bl);
        f91 = lmul(f91, f91);
        bl = mad(Bz, Lz, bl);
        f91 = lmul(f91, str);
        f91 = lmul(f91, f92);
        float r92 = rcp_c(d2);
        float a90 = lmul(r92, hh);
        float ay = lmul(Ay, Ly);
        a90 = lmul(w58, a90);
        ay = mad(Ax, Lx, ay);
        att = lmul(a90, f91);
        float cl = lmul(Cy, Ly);
        ay = mad(-Az, Lz, -ay);
        cl = mad(Cx, Lx, cl);
        cl = mad(Cz, Lz, cl);
        if (gobo != 0u) {
            TextureCube<float4> gt = ResourceDescriptorHeap[NonUniformResourceIndex(heap_index(gobo))];
            gc = gt.SampleLevel(samp_b, float3(cl, ay, bl), 0.0f).xyz;
        }
        if (proj != 0u) {
            TextureCube<float4> pt = ResourceDescriptorHeap[NonUniformResourceIndex(heap_index(proj))];
            pc = pt.SampleLevel(samp_e, float3(cl, ay, bl), mad(40.0f, h_lo(r2c), 0.0f)).xyz;
        }
        Ln = float3(Lx, Ly, Lz);
    } else {
        // A rectangle, for samples in front of it (dB < -0).
        att = 0.0f;
        if (dB < -0.0f) {
            // Finish each edge projection before forming the four corner
            // directions. Preserve the y, x, z order of every length and dot.
            float a90 = lmul(Ay, dy);
            float c100 = lmul(dy, Cy);
            float n99 = mad(-dx, Ax, -a90);
            c100 = mad(-dx, Cx, -c100);
            n99 = mad(-dz, Az, n99);
            c100 = mad(-dz, Cz, c100);
            bool sa_ = 0.0f <= n99;
            bool sc_ = 0.0f <= c100;
            float q112 = mad(-c100, Cy, -dy);
            float q114 = mad(-c100, Cx, -dx);
            float q115 = mad(-c100, Cz, -dz);
            float sl = sa_ ? hs_lo : -hs_lo;
            q112 = mad(-sl, Ay, q112);
            q114 = mad(-sl, Ax, q114);
            q115 = mad(-sl, Az, q115);
            float l116 = lmul(q112, q112);
            l116 = mad(q114, q114, l116);
            l116 = mad(q115, q115, l116);
            l116 = rsqrt(l116);
            q112 = lmul(l116, q112);
            q114 = lmul(l116, q114);
            q112 = lmul(Ay, q112);
            q115 = lmul(l116, q115);
            q112 = mad(Ax, q114, q112);
            q112 = mad(Az, q115, q112);
            float c103 = sa_ ? -q112 : q112;
            c103 = sat(mad(c103, h_lo(r1c), h_hi(r1c)));
            float q118 = mad(-n99, Ay, -dy);
            float sh_ = sc_ ? hs_hi : -hs_hi;
            float q122 = mad(-n99, Ax, -dx);
            q118 = mad(-sh_, Cy, q118);
            float q124 = mad(-n99, Az, -dz);
            q122 = mad(-sh_, Cx, q122);
            float l125 = lmul(q118, q118);
            q124 = mad(-sh_, Cz, q124);
            l125 = mad(q122, q122, l125);
            l125 = mad(q124, q124, l125);
            float r116 = rsqrt(l125);
            float m112 = lmul(r116, q118);
            float m106 = lmul(r116, q122);
            float m116 = lmul(r116, q124);
            m112 = lmul(m112, Cy);
            m112 = mad(Cx, m106, m112);
            m112 = mad(Cz, m116, m112);
            m112 = sc_ ? -m112 : m112;
            float p106 = mad(hs_lo, -Ax, dx);
            float p107 = mad(hs_lo, -Ay, dy);
            float p108 = mad(hs_lo, -Az, dz);
            p107 = mad(-Cy, hs_hi, p107);
            p106 = mad(-Cx, hs_hi, p106);
            p108 = mad(-Cz, hs_hi, p108);
            float l121 = lmul(p107, p107);
            l121 = mad(p106, p106, l121);
            l121 = mad(p108, p108, l121);
            float r114 = rsqrt(l121);
            float n105 = lmul(r114, p106);
            float n108 = lmul(r114, p108);
            float n107 = lmul(r114, p107);
            float p109 = mad(Ax, hs_lo, dx);
            float p110 = mad(Ay, hs_lo, dy);
            float p111 = mad(Az, hs_lo, dz);
            p110 = mad(Cy, hs_hi, p110);
            p109 = mad(Cx, hs_hi, p109);
            p111 = mad(Cz, hs_hi, p111);
            float l123 = lmul(p110, p110);
            l123 = mad(p109, p109, l123);
            l123 = mad(p111, p111, l123);
            float r115 = rsqrt(l123);
            float n111 = lmul(r115, p111);
            float n109 = lmul(r115, p109);
            float n110 = lmul(r115, p110);
            float e103 = mad(Cy, hs_hi, 0.0f);
            float e90 = mad(Cx, hs_hi, 0.0f);
            float e105 = mad(Cz, hs_hi, 0.0f);
            e103 = mad(Ay, hs_lo, -e103);
            e90 = mad(Ax, hs_lo, -e90);
            e105 = mad(Az, hs_lo, -e105);
            float p117 = e103 + dy;
            float p113 = e90 + dx;
            float l126 = lmul(p117, p117);
            float p120 = e105 + dz;
            l126 = mad(p113, p113, l126);
            float p93 = dy - e103;
            l126 = mad(p120, p120, l126);
            float p90 = dx - e90;
            float l119 = lmul(p93, p93);
            float p91 = dz - e105;
            l119 = mad(p90, p90, l119);
            l119 = mad(p91, p91, l119);
            float r92 = rsqrt(l126);
            float r115b = rsqrt(l119);
            float n118 = lmul(r92, p120);
            float n117 = lmul(r92, p117);
            float n92 = lmul(r92, p113);
            float3 edge0 = rectangle_edge(
                mad(n92, n108, -lmul(n118, n105)),
                mad(n118, n107, -lmul(n117, n108)),
                mad(n117, n105, -lmul(n92, n107)));
            float3 edge1 = rectangle_edge(
                mad(n109, n118, -lmul(n111, n92)),
                mad(n111, n117, -lmul(n110, n118)),
                mad(n110, n92, -lmul(n109, n117)));
            float d93 = rectangle_dot(edge0, edge1);
            float n91 = lmul(r115b, p91);
            float n90 = lmul(r115b, p90);
            float n93 = lmul(r115b, p93);
            float3 edge2 = rectangle_edge(
                mad(n90, n111, -lmul(n91, n109)),
                mad(n91, n110, -lmul(n93, n111)),
                mad(n93, n109, -lmul(n90, n110)));
            float y110 = rectangle_dot(edge1, edge2);
            float3 edge3 = rectangle_edge(
                mad(n91, n105, -lmul(n90, n108)),
                mad(n93, n108, -lmul(n91, n107)),
                mad(n90, n107, -lmul(n93, n105)));
            float y111 = rectangle_dot(edge2, edge3);
            float y91 = rectangle_dot(edge3, edge0);

            float f101 = mad(h_hi(w7c), d2, 0.0f);
            f101 = sat(mad(-f101, f101, 1.0f));
            float t102m = -2.0f * c103;                         // v_mac_f32: unfused
            float t102 = t102m + 3.0f;
            float u101 = f101 * c103;                           // v_mul_f32
            float rr104 = sat(mad(d2, h3c, w38));
            float pa = mad(asfloat(0xbb8edf71u), abs(d93), asfloat(0x3c9f7a3du));
            float sa = 1.0f - abs(d93);
            pa = mad(pa, abs(d93), asfloat(0xbd38da84u));
            pa = mad(pa, abs(d93), asfloat(0x3db42b3cu));
            float q92 = sqrt(sa);
            float pb = mad(asfloat(0xbb8edf71u), abs(y110), asfloat(0x3c9f7a3du));
            pa = mad(pa, abs(d93), asfloat(0xbe5bae85u));
            float s98 = lmul(rr104, str);
            pb = mad(pb, abs(y110), asfloat(0xbd38da84u));
            pa = mad(pa, abs(d93), asfloat(0x3fc90fdbu));
            bool n93_ = -0.0f > d93;
            float pc_ = mad(asfloat(0xbb8edf71u), abs(y111), asfloat(0x3c9f7a3du));
            pb = mad(pb, abs(y110), asfloat(0x3db42b3cu));
            float pd = mad(asfloat(0xbb8edf71u), abs(y91), asfloat(0x3c9f7a3du));
            float aa = lmul(pa, q92);
            float ab = mad(-pa, q92, asfloat(0x40490fdbu));
            pc_ = mad(pc_, abs(y111), asfloat(0xbd38da84u));
            float sb = 1.0f - abs(y110);
            pb = mad(pb, abs(y110), asfloat(0xbe5bae85u));
            float sc = 1.0f - abs(y111);
            pd = mad(pd, abs(y91), asfloat(0xbd38da84u));
            pc_ = mad(pc_, abs(y111), asfloat(0x3db42b3cu));
            sb = sqrt(sb);
            pb = mad(pb, abs(y110), asfloat(0x3fc90fdbu));
            float sd = 1.0f - abs(y91);
            pd = mad(pd, abs(y91), asfloat(0x3db42b3cu));
            pc_ = mad(pc_, abs(y111), asfloat(0xbe5bae85u));
            sc = sqrt(sc);
            float ang0 = n93_ ? aa : ab;
            bool n110_ = -0.0f > y110;
            pd = mad(pd, abs(y91), asfloat(0xbe5bae85u));
            float pc2 = mad(pc_, abs(y111), asfloat(0x3fc90fdbu));
            float ba = lmul(pb, sb);
            float bb = mad(-pb, sb, asfloat(0x40490fdbu));
            sd = sqrt(sd);
            m112 = sat(mad(m112, h_lo(r28), h_hi(r28)));
            pd = mad(pd, abs(y91), asfloat(0x3fc90fdbu));
            float ca = lmul(pc2, sc);
            float ang1 = n110_ ? ba : bb;
            ang0 = asfloat(0xc0c90fdbu) + ang0;
            float cb = mad(-pc2, sc, asfloat(0x40490fdbu));
            bool n111_ = -0.0f > y111;
            float t115 = mad(m112, -2.0f, 3.0f);
            u101 = u101 * m112;                                   // v_mul_f32
            float sum = ang0 + ang1;
            float t92 = lmul(s98, t102);
            float ang2 = n111_ ? ca : cb;
            float da = lmul(pd, sd);
            float db = mad(-pd, sd, asfloat(0x40490fdbu));
            bool n91_ = -0.0f > y91;
            float u98 = u101 * u101;                            // v_mul_f32
            sum = sum + ang2;
            t92 = lmul(t92, t115);
            float ang3 = n91_ ? da : db;
            sum = sum + ang3;
            float t91 = lmul(t92, u98);
            sum = fmax_c(0.0f, sum);
            t91 = lmul(w58, t91);
            att = lmul(t91, sum);                                 // the rectangle's solid angle, scaled
            uint w50u = raw_u(a200, base + 0x50u);
            if (gobo != 0u) {
                uint w70 = raw_u(a200, base + 0x70u);
                float g91 = 1.0f - dB;
                float g92 = mad(c100, h_hi(w50u), 0.0f);
                float g93 = mad(n99, h_lo(w50u), 0.0f);
                g91 = rcp_c(g91) * 0.5f;                          // v_rcp_f32 div:2
                g92 = mad(g92, h_lo(w70), 0.0f);
                g93 = mad(g93, h_hi(w70), 0.0f);
                g92 = mad(g92, g91, 0.5f);
                g91 = mad(-g93, g91, 0.5f);
                Texture2D<float4> gt = ResourceDescriptorHeap[NonUniformResourceIndex(heap_index(gobo))];
                gc = gt.SampleLevel(samp_b, float2(g92, g91), 0.0f).xyz;
            }
            if (proj != 0u) {
                float lod = float((r10 >> 18u) & 15u);
                uint w74 = raw_u(a200, base + 0x74u), w78 = raw_u(a200, base + 0x78u);
                float g78x = h_lo(w78), g78y = h_hi(w78);
                float g91 = 1.0f - dB;
                float g93 = lmul(-0.5f, dB);
                float g92 = mad(h_hi(w50u), 1.0f, h_lo(w50u));
                float g97 = mad(c100, h_lo(w74), 0.0f);
                g91 = rcp_c(g91);
                float g98 = mad(n99, h_hi(w74), 0.0f);
                g92 = sat(lmul(g93, g92));
                float pu = mad(g97, g91, g78x);
                float pv = mad(-g98, g91, g78y);
                float pl = lmul(g92, lod);
                Texture2D<float4> pt = ResourceDescriptorHeap[NonUniformResourceIndex(heap_index(proj))];
                pc = pt.SampleLevel(samp_c, float2(pu, pv), pl).xyz;
            }
        }
        Ln = float3(Lx, Ly, Lz);
    }
    // 0x4670-0x4968: colour, the gobo's and the projection's weights, the transmittance to the light.
    Raw a240 = rA_240;
    uint w34 = params30.y;
    uint w54u = raw_u(a200, base + 0x54u);
    uint w64 = raw_u(a200, base + 0x64u);
    float pxm = -1.0f + pc.x;
    float pym = -1.0f + pc.y;
    float pzm = -1.0f + pc.z;
    float kp = lmul(asfloat(0x3b808081u), float((w54u >> 9u) & 0xffu));
    float3 pw = float3(mad(kp, pxm, 1.0f), mad(kp, pym, 1.0f), mad(kp, pzm, 1.0f));
    uint ci = (r10 & 0x1ffu) << 4u;                  // 0x46d4, 0x46d8
    float4 c4 = asfloat(raw_block(a240, ci));
    float3 col = float3(lmul(c4.x, c4.w), lmul(c4.y, c4.w), lmul(c4.z, c4.w));   // 0x46e8-0x46f8
    if (gobo != 0u) {
        uint tint = w40 & 0xffffffu;                              // 0x4710
        if (tint != 0u) {
            float o = 1.0f - gc.y;                              // 0x4720
            float tz = sat(mad(asfloat(0x3b808081u), float((tint >> 16u) & 0xffu), o));
            float tx = sat(mad(asfloat(0x3b808081u), float(tint & 0xffu), o));
            float ty = sat(mad(asfloat(0x3b808081u), float((tint >> 8u) & 0xffu), o));
            gc = float3(lmul(tx, gc.x), lmul(ty, gc.x), lmul(tz, gc.x));      // 0x475c-0x4764
        }
        float gt = sat(mad(h_lo(w34), d2c, asfloat(w64)));      // 0x4770
        float ogx = 1.0f - gc.x;
        float ogy = 1.0f - gc.y;
        float ogz = 1.0f - gc.z;
        gc = float3(mad(gt, ogx, gc.x), mad(gt, ogy, gc.y), mad(gt, ogz, gc.z));
        col = float3(lmul(gc.x, col.x), lmul(gc.y, col.y), lmul(gc.z, col.z));
    }
    bool b18 = ((r18 >> 18u) & 1u) == 1u;       // 0x47bc-0x47c8
    bool wet = 0.0f < dep;                                        // 0x2f9c
    float pl = dl;
    if (wet) {
        float q = max(asfloat(0x38d1b717u), Lz);             // 0x47d0
        q = rcp_c(q);
        q = lmul(q, dep);
        q = max(asfloat(0x3dcccccdu), q);
        pl = fmin_c(q, pl);                                       // 0x47e8
    }
    float trx = 1.0f, try_ = 1.0f, trz = 1.0f;
    if (wet || b18) {
        float a = lmul(ek.x, pl);
        float b = lmul(ek.y, pl);
        float c = lmul(ek.z, pl);
        trx = exp2(a);
        try_ = exp2(b);
        trz = exp2(c);
    }
    if (wet != b18) {
        float sg = b18 ? -1.0f : 1.0f;                          // 0x4830
        float c = lmul(sg, Lz);
        c = fmax_c(0.0f, c);
        if (b18) {
            float c2 = lmul(c, c);
            c = lmul(c2, c);
        } else {
            c = 1.0f - c;
            float c2 = lmul(c, c);
            c2 = lmul(c2, c2);
            c = lmul(c2, c);
            c = mad(c, asfloat(0xbf7ae148u), asfloat(0x3f7ae148u));          // 0x4870
        }
        trx = lmul(c, trx);
        try_ = lmul(c, try_);
        trz = lmul(c, trz);
    }
    float cv = lmul(-K.view.y, Ln.y);                           // 0x4894
    float tcx = lmul(trx, col.x);
    float tcy = lmul(try_, col.y);
    float tcz = lmul(trz, col.z);
    cv = mad(-K.view.x, Ln.x, cv);
    float kg = float((w34 >> 25u) & 0xffu);                     // 0x48a8, 0x48b4
    float tpx = lmul(tcx, pw.x);
    float tpy = lmul(tcy, pw.y);
    float tpz = lmul(tcz, pw.z);
    float cs = mad(-Ln.z, -K.view.z, -cv);                      // 0x48c4
    float k100 = lmul(asfloat(0x3c010204u), kg);
    float fx = proj != 0u ? tpx : tcx;                          // 0x48d4-0x48e4
    float fy = proj != 0u ? tpy : tcy;
    float fz = proj != 0u ? tpz : tcz;
    if (0.0f < att) {                                             // 0x48f8
        float g = mad(phk, -k100, phk);
        float m2 = lmul(-2.0f, cs);
        float hy = lmul(fy, att);
        float hz = lmul(fz, att);
        float q = mad(g, g, 1.0f);
        q = mad(m2, g, q);
        float og = mad(-g, g, 1.0f);
        q = log2(q);
        float hx = lmul(fx, att);
        q = lmul(1.5f, q);
        q = exp2(q);
        q = rcp_c(q);
        og = lmul(og, q);
        float ia = lmul(asfloat(0x3da2f983u), att);             // 0x4944
        og = lmul(asfloat(0x3da2f983u), og);
        accI.x = mad(ia, fx, accI.x);                             // 0x4954
        accI.y = mad(ia, fy, accI.y);
        accI.z = mad(ia, fz, accI.z);
        accP.x = mad(hx, og, accP.x);                             // 0x4960
        accP.y = mad(hy, og, accP.y);
        accP.z = mad(hz, og, accP.z);
    }
}

// The froxel volumes' slice of a distance (0x714-0x73c, 0x4df0-0x4e34, 0x5224-0x526c, 0x56c0-0x5708).
int slice_of(float t)
{
    Raw a180 = rA_180;
    float2 sliceParams = asfloat(raw_pair(a180, 0x250u));
    float d240 = raw_f(a180, 0x240u), d250 = sliceParams.x, d254 = sliceParams.y;
    float r = rcp_c(d240);
    float k = lmul(asfloat(0x42880000u), d250);
    float x = sat(lmul(t, r));
    x = mad(x, d254, 1.0f);
    x = log2(x);
    x = lmul(k, x);
    return int(x);
}

// The chosen lane's stores of the averages into slices lo..top of B+0x1e0 and B+0x200 (0x7a0-0x80c,
// 0x4e80-0x4ed4, 0x52b0-0x530c, 0x5750-0x57ac): the loop stops at z == top, z >= top.
void store_slices(int lo, int top, float3 sumS, float3 sumT, float count, uint fx, uint fy)
{
    if (lo > top) return;
    float r = rcp_c(count);
    float3 aS = float3(lmul(sumS.x, r), lmul(sumS.y, r), lmul(sumS.z, r));
    float3 aT = float3(lmul(sumT.x, r), lmul(sumT.y, r), lmul(sumT.z, r));
    RWTexture3D<float4> v1e0 = ResourceDescriptorHeap[sB_1e0];
    RWTexture3D<float4> v200 = ResourceDescriptorHeap[sB_200];
    int z = lo;
    for (;;) {
        v1e0[uint3(fx, fy, uint(z))] = float4(aS, 0.0f);
        v200[uint3(fx, fy, uint(z))] = float4(aT, 0.0f);
        if (z >= top) break;
        z++;
    }
}

// One copy of the program (0x194-0x587c for the first, 0x5888-0xaef0 the second): every thread of the
// group calls it, `inc` says whether the thread is one of the copy's lanes.
void run_copy(bool inc, uint lx, uint ly)
{
    // Pack the same unsigned keys as the LDS atomics (0x3c0, 0x414).
    // All copy lanes elect the endpoints. Only marching lanes count.
    uint key = (ly << 8u) | lx;
    bool go = inc && K.go;
    uint nearKey = inc ? (f16_bits(K.z21) << 16u) | key : 0xffffffffu;
    uint farKey = inc ? (f16_bits(K.dist) << 16u) | key : 0u;
    uint waveNear = WaveActiveMin(nearKey);
    uint waveFar = WaveActiveMax(farKey);
    uint waveCount = WaveActiveCountBits(go);
    if (WaveIsFirstLane()) {
        meet_put(0u, waveNear);
        meet_put(1u, waveFar);
        meet_put(2u, waveCount);
    }
    GroupMemoryBarrierWithGroupSync();
    uint kmin = min(waveNear, meet_get(peer, 0u));
    uint kmax = max(waveFar, meet_get(peer, 1u));
    uint marching = waveCount + meet_get(peer, 2u);
    meet_set ^= 1u;
    bool chosen = go && key == (kmax & 0xffffu);
    bool first = go && key == (kmin & 0xffffu);

    // 0x564-0x80c: over the copy's lanes the sums of 0 and of 1 and the count; the least lane writes them
    // into the slices from 0 to its near distance's.
    {
        // The sum of 0 is 0 and the sum of 1 the count, exactly (64 lanes at most): one meeting, the count.
        float cnt = float(marching);                      // 0x5b8-0x67c (f64 sum of 1.0)
        float s0 = 0.0f;                                       // 0x564-0x5ac
        float s1 = cnt;                                        // 0x690-0x6dc
        if (first) store_slices(0, min(slice_of(K.z21) + 1, 67), s0, s1, cnt, K.fx, K.fy);
    }

    // 0x1bb0-0x1c00: the detail shadow's tests, averaged over the quad (quad_perm [3,2,1,0], then [2,3,0,1],
    // fetching the lanes outside the branch too: their own value, here the hash word of a marching lane, 0 for others).
    float ds = 1.0f;
    {
        uint own = (go && K.ds_in) ? asuint(lmul(K.ds_t7, K.ds_p7)) : (go ? K.ds_supply : 0u);
        uint d1 = QuadReadAcrossDiagonal(own);
        float a = mad(K.ds_t7, K.ds_p7, asfloat(d1));           // 0x1bb8
        uint after = (go && K.ds_in) ? asuint(a) : own;
        uint d2 = QuadReadAcrossY(after);
        float q = a + asfloat(d2);                              // 0x1bc8
        q = lmul(0.25f, q);                                       // 0x1be0
        q = sat(mad(q, q, 1.0f));                                 // 0x1bec
        float qm = -1.0f + q;                                   // 0x1bfc
        if (go && K.ds_in) ds = mad(K.ds_ramp, qm, 1.0f);        // 0x1c00
    }

    Cbv b2a0 = cB_2a0;
    Cbv b280 = cB_280;
    Raw a180 = rA_180;
    Raw a1e0 = rA_1e0;
    float3 cam = cbv_row(b2a0, 0xc0u).xyz;
    bool filterLights = (raw_u(a1e0, 0x70cu) & 0x200000u) != 0u;

    // Cell XY, the cluster limit and the depth scale are invariant over
    // the six march steps. Keep the original corrected integer division
    // and the ordered median/reciprocal, including the signed-zero guards.
    Buffer<float4> tc0 = ResourceDescriptorHeap[sA_c0];
    float maxd = 0.0f, gridInv = 0.0f;
    uint gridBase = 0u, gridSlices = 0u;
    if (go) {
        uint3 dims = raw_block(a1e0, 0x510u).xyz;
        uint qx = udiv_c(K.gridPixel.x, dims.z);
        uint qy = udiv_c(K.gridPixel.y, dims.z);
        gridSlices = dims.y;
        gridBase = dims.y * qy + (dims.y * qx) * dims.x;
        maxd = h_lo(asuint(tc0.Load(1024).x) & 0xffffu);
        Texture2D<float4> gridDepth = ResourceDescriptorHeap[sA_5a0];
        float zf = gridDepth.Load(int3(qx, qy, 0)).y;
        gridInv = rcp_c(med3(zf, K.gridNear, maxd));
    }

    float3 T = 1.0f;
    float3 S = 0.0f;
    float3 F = 0.0f;
    float D = K.z21;
    bool alive = go;
    bool exited = false;                                          // the console's -1 mark
    float a0x = 0.0f, e1x = 0.0f;                               // of the lane's last pass

    for (uint i = 0u; i < 6u; i++) {                              // 0x1f68-0x4ef0; the counter > 5 ends it (0x4eec)
        float a0 = 0.0f, a1 = 0.0f, e0 = 0.0f, seg = 0.0f;
        if (alive) {
            float x0 = lmul(asfloat(0x3fd55556u), float(int(i)));
            float x1 = lmul(asfloat(0x3fd55556u), float(int(i + 1u)));
            x0 = exp2(x0);
            x1 = exp2(x1);
            e0 = -1.0f + x0;                                      // 0x1fc4
            float e1 = -1.0f + x1;                              // 0x1fc8
            a0 = lmul(asfloat(0x3e7851ebu), e0);                  // 0x1fcc (first lane 0x1fe0: the same in every lane)
            a1 = lmul(asfloat(0x3e7851ebu), e1);                  // 0x1fd4
            seg = fmin_c(K.dlim, a1);                             // 0x1fdc
            seg = i == 5u ? K.dlim : seg;                         // 0x1fe4
            seg = mad(asfloat(0xbe7851ebu), e0, seg);             // 0x1ff0
            tt = mad(seg, K.dither, a0);                          // 0x1ff8
            a0x = a0;
            e1x = e1;
            if (tt > K.dlim) { alive = false; exited = true; }    // 0x2000
            if (alive && T.x == 0.0f && T.y == 0.0f && T.z == 0.0f) { alive = false; exited = true; }   // 0x201c-0x2038
        }
        if (!group_any(alive)) break;                             // 0x2010, 0x2048: both to 0x4ef8

        // 0x2054-0x2c40: the medium at the sample, the sun, the ambient.
        float3 sc = 0.0f, ext = 0.0f;
        float3 lighting = 0.0f;
        float wd = 0.0f;
        bool inr = false;
        uint lo = 0u, hi = 0u, c13 = 0u;
        accI = 0.0f; accP = 0.0f;
        if (alive) {
            float pz = mad(tt, K.n.z, K.p0.z);                  // 0x2054
            float px = mad(tt, K.n.x, K.p0.x);                  // 0x205c
            float py = mad(tt, K.n.y, K.p0.y);                  // 0x2064
            rp = float3(px, py, pz);
            float v93 = K.surf - pz;                            // 0x2074
            dep = fmax_c(0.0f, v93);                              // 0x2078
            float fog = 1.0f;
            if (K.fog) {
                fog = lmul(K.fog_a, dep);                         // 0x20a0
                fog = min(1.0f, fog);
                fog = mad(fog, K.fog_b, 1.0f);
            }
            float ox = px - K.b170.x;                           // 0x20b0
            float oy = py - K.b170.y;                           // 0x20b4
            float k65 = lmul(K.s72, fog);                       // 0x20fc
            float dm = sat(1.0f - dep);                         // 0x20e0
            float qx = lmul(K.b170.z, ox);                      // 0x20d0
            float qy = lmul(K.b170.z, oy);                      // 0x20d4
            sc = float3(lmul(k65, K.sa.x), lmul(k65, K.sa.y), lmul(k65, K.sa.z));   // 0x2118-0x2120
            float m88 = mad(qx, 2.0f, -1.0f);
            float m96 = mad(qy, 2.0f, -1.0f);
            ext.x = lmul(k65, K.ea.x);                            // 0x212c
            dm = lmul(dm, K.mskv);                                // 0x2100
            float e97 = 1.0f - abs(m88);
            float e98 = 1.0f - abs(m96);
            ext.y = lmul(k65, K.ea.y);                            // 0x2130
            ext.z = lmul(k65, K.ea.z);                            // 0x2134
            e97 = sat(fmin_c(e97, e98) * 4.0f);                   // 0x2124
            float v96 = 0.0f, v98 = 0.0f;
            if (0.0f < e97) {
                Texture2D<float4> t140 = ResourceDescriptorHeap[sB_140];
                float k98 = lmul(asfloat(0x404c0000u), e97);    // 0x2168
                float2 mm = t140.SampleLevel(samp_d, float2(qx, qy), 0.0f).xy;   // 0x2174
                v96 = lmul(mm.x, e97);
                v98 = lmul(k98, mm.y);
            }
            float r94 = rcp_c(v98);                             // 0x2194
            float d95 = dep - v98;                              // 0x2198
            float ey_ = K.eb.y - ext.y;                         // 0x219c
            float ez_ = K.eb.z - ext.z;                         // 0x21a0
            r94 = lmul(d95, r94);                                 // 0x21b8
            float by = K.sb.y - sc.y;                           // 0x21bc
            r94 = sat(lmul(1.5f, r94));                           // 0x21c4
            v96 = mad(-r94, v96, v96);                            // 0x21d0
            float bx = K.sb.x - sc.x;                           // 0x21d8
            dm = v96 + dm;                                        // 0x21dc
            float bz = K.sb.z - sc.z;                           // 0x21e0
            float bl = sat(lmul(dm, K.sck));                    // 0x21e4
            sc.z = mad(bl, bz, sc.z);
            sc.x = mad(bl, bx, sc.x);
            sc.y = mad(bl, by, sc.y);
            float ex_ = K.eb.x - ext.x;                         // 0x21f8
            ext.y = mad(bl, ey_, ext.y);
            ext.z = mad(bl, ez_, ext.z);
            float mx3 = fmax_c(fmax_c(sc.x, sc.y), sc.z);       // 0x2204
            ext.x = mad(bl, ex_, ext.x);
            float h = sat(lmul(K.s48, mx3));                    // 0x2210
            h = lmul(h, h);
            float phx = mad(h, K.ph_da, K.ph_a);
            float phy = mad(h, K.ph_db, K.ph_b);
            float phz = mad(h, K.ph_dc, K.ph_c);
            phk = mad(K.g750, -h, K.g750);                        // 0x2234

            // 0x223c-0x281c: the sun's shadow.
            float sh = 0.0f;
            if (K.f3c) {
                float tx = trunc(lmul(asfloat(0x3d000000u), px));
                float ty = trunc(lmul(asfloat(0x3d000000u), py));
                float4 cd0 = cbv_row(b2a0, 0xd0u);
                uint cdc = asuint(cd0.w);
                float lox = float(int(cdc << 16u) >> 16);       // 0x2294
                float loy = float(int(cdc) >> 16);              // 0x22a4
                float sx = px - cd0.x;                          // 0x229c
                float sy = py - cd0.y;                          // 0x22ac
                sx = mad(asfloat(0xc2000000u), tx, sx);
                tx = tx - lox;
                sy = mad(asfloat(0xc2000000u), ty, sy);
                sx = mad(asfloat(0x42000000u), tx, sx);
                ty = ty - loy;
                float sz = pz - cd0.z;                          // 0x22dc
                float4 m210 = cbv_row(b280, 0x210u);
                float4 m220 = cbv_row(b280, 0x220u);
                float cu = lmul(m210.x, sx);
                sy = mad(asfloat(0x42000000u), ty, sy);
                float cv = lmul(m220.x, sx);
                float cw = lmul(K.a230.x, sx);
                cu = mad(m210.y, sy, cu);
                cv = mad(m220.y, sy, cv);
                cw = mad(K.a230.y, sy, cw);
                cu = mad(m210.z, sz, cu);
                cv = mad(m220.z, sz, cv);
                cw = mad(K.a230.z, sz, cw);
                cu = m210.w + cu;                                 // 0x2330
                cv = m220.w + cv;
                cw = K.a230.w + cw;
                float ux = mad(cu, 2.0f, -1.0f);
                float uy = mad(cv, 2.0f, -1.0f);
                float3 cs3 = 0.0f;
                float cf = 1.0f;
                if (abs(ux) <= 1.0f && abs(uy) <= 1.0f) {
                    Texture2D<float4> t680 = ResourceDescriptorHeap[sA_680];
                    cs3 = t680.SampleLevel(samp_b, float2(cu, cv), 1.0f).xyz;    // 0x23a8
                    cf = fmax_c(abs(ux), abs(uy));
                    cf = cf + asfloat(0xbf666666u);
                    cf = sat(lmul(10.0f, cf));
                }
                float cl = mad(cs3.y, cw, -cs3.x);              // 0x23e0
                cl = fmax_c(0.0f, cl);
                cl = fmin_c(cs3.z, cl);
                cl = lmul(asfloat(0xbfb8aa3bu), cl);
                cl = exp2(cl);
                float2 fadeParams = asfloat(raw_block(a180, 0x240u).yz);
                float a244 = fadeParams.x, a248 = fadeParams.y;
                cl = sat(cl + a248);                              // 0x243c
                float d108 = a244 - cl;
                float4 m00 = float4(cbv_row(b280, 0x0u).xyz, 0.0f);
                float4 m10 = float4(cbv_row(b280, 0x10u).xyz, 0.0f);
                float qx3 = lmul(m00.x, sx);
                float qy3 = lmul(m00.y, sx);
                float qz3 = lmul(m00.z, sx);
                qx3 = mad(m10.x, sy, qx3);
                qy3 = mad(m10.y, sy, qy3);
                qz3 = mad(m10.z, sy, qz3);
                qx3 = mad(K.a20.x, sz, qx3);
                qy3 = mad(K.a20.y, sz, qy3);
                cl = mad(d108, cf, cl);                           // 0x248c
                qz3 = mad(K.a20.z, sz, qz3);
                float cx[4], cy[4], cz[4], cr[4];
                [unroll] for (uint c = 0u; c < 4u; c++) {
                    uint o = c << 4u;
                    float3 scl = cbv_row(b280, 0x90u + o).xyz;
                    float3 off = cbv_row(b280, 0xd0u + o).xyz;
                    cx[c] = mad(scl.x, qx3, off.x);
                    cy[c] = mad(scl.y, qy3, off.y);
                    cz[c] = mad(scl.z, qz3, off.z);
                    cr[c] = fmax_c(abs(cx[c]), abs(cy[c]));
                    if (K.depthClip) {
                        float e = -0.5f + cz[c];
                        e = abs(e) + asfloat(0xbecccccdu);
                        e = fmax_c(0.0f, e);
                        e = lmul(asfloat(0x40a00001u), e);
                        cr[c] = fmax_c(e, cr[c]);
                    }
                }
                uint bits = 8u;                                   // 0x24f0
                if (K.s75 > cr[0]) bits = raw_u(a1e0, 0x52cu) == 0x3f800000u ? 9u : 8u;
                bits = K.s75 > cr[1] ? (bits | 2u) : bits;
                bits = K.s75 > cr[2] ? (bits | 4u) : bits;
                int ci = int(firstbitlow(bits));                  // 0x2690
                bool c1 = ci == 1, c2 = ci == 2, c3 = ci == 3;
                float yy = c1 ? cy[1] : cy[0];
                float xx = c1 ? cx[1] : cx[0];
                float fc = float(ci);
                float zz = c1 ? cz[1] : cz[0];
                yy = c2 ? cy[2] : yy;
                xx = c2 ? cx[2] : xx;
                float fc5 = 0.5f + fc;
                zz = c2 ? cz[2] : zz;
                yy = c3 ? cy[3] : yy;
                xx = c3 ? cx[3] : xx;
                zz = c3 ? cz[3] : zz;
                yy = fc5 + yy;
                xx = 0.5f + xx;
                float vv = lmul(0.25f, yy);
                float fade = 0.0f;
                if (K.fadeOn) {
                    float m = fmin_c(fmin_c(cr[0], cr[1]), cr[2]);   // 0x2724 v_min3
                    m = min(1.0f, m);
                    float m3 = fmin_c(m, cr[3]);
                    m = K.threeCascades ? m : m3;
                    m = sat(mad(m, asfloat(0x41855556u), asfloat(0xc0e00000u)));
                    fade = lmul(m, m);
                }
                float shv = 1.0f;
                if (1.0f > fade) {
                    float f01 = lmul(asfloat(0x3dcccccdu), fc);
                    float w93 = dep;
                    float f005 = lmul(asfloat(0x3d4ccccdu), fc);
                    float bias = w93 < f01 ? f005 : 0.0f;
                    float bw = cbv_f(b280, (((uint(ci) + 9u) * 16u) + 8u) & 0xfffffffcu);   // 0x27d4 idxen, offset 8
                    zz = mad(-bias, bw, zz);
                    Texture2D<float4> ta0 = ResourceDescriptorHeap[sB_a0];
                    shv = ta0.SampleCmpLevelZero(samp_f, float2(xx, vv), zz);        // 0x27f8
                }
                float om = K.lim - shv;                         // 0x2810
                shv = mad(om, fade, shv);                         // 0x2814
                float c93 = lmul(cl, ds);                       // 0x2818
                sh = lmul(c93, shv);                              // 0x281c
            }

            // 0x2820-0x2a08: the caustics.
            float plen0 = sqrt(K.pl2);                          // 0x2820
            float sz4 = max(asfloat(0x38d1b717u), K.sun_dir.z);
            float3 cau = 1.0f;
            float v84c = sat(lmul(K.s49, mx3));                 // 0x2834
            float dt = plen0 + tt;                              // 0x2844
            sz4 = rcp_c(sz4);
            float fd = dt + asfloat(0xc1c80000u);
            fd = sat(lmul(asfloat(0x3d23d70au), fd));
            float plen = lmul(dep, sz4);                        // 0x2860
            fd = fmax_c(fd, v84c);                                // 0x2864
            if (1.0f > fd) {
                float ox2 = lmul(K.sun_dir.x, plen);
                float oy2 = lmul(K.sun_dir.y, plen);
                float kk = lmul(K.c760z, plen);
                if (K.f778) {
                    float q = lmul(K.s60, plen);
                    q = max(asfloat(0x38d1b717u), q);
                    q = rcp_c(q);
                    kk = q + kk;
                }
                float km = -1.0f + kk;
                float c106 = lmul(K.wave_k, km);
                float c107 = mad(K.wave_k, km, 1.0f);
                if (0.0f < c107) {
                    float lv = lmul(K.s73, dt);                 // 0x28e0
                    float l2 = mad(asfloat(0x43fa0000u), v84c, 1.0f);
                    float cy2 = py + K.s86;
                    float cx2 = px + K.s86;
                    int li = int(lv);
                    l2 = lmul(l2, plen);
                    cy2 = cy2 + oy2;
                    cx2 = cx2 + ox2;
                    li = li + 1;
                    l2 = mad(l2, K.c760w, 1.0f);
                    float u104 = mad(K.c760y, cy2, K.j68);
                    float u105 = mad(K.c760y, cx2, K.j67);
                    float flv = float(li);
                    l2 = log2(l2);
                    float u102 = mad(K.c760y, cx2, K.j69);
                    float u101 = mad(K.c760y, cy2, K.j70);
                    flv = log2(flv);
                    flv = fmax_c(flv, l2);
                    Texture2D<float4> t8e0 = ResourceDescriptorHeap[sA_8e0];
                    float3 ca = t8e0.SampleLevel(samp_e, float2(u102, u101), flv).xyz;   // 0x2968
                    float3 cb = t8e0.SampleLevel(samp_e, float2(u105, u104), flv).xyz;   // 0x2974
                    float w104 = sat(mad(K.wave_k, c106, 1.0f));
                    float dxa = ca.x - cb.x;
                    float dya = ca.y - cb.y;
                    float dza = ca.z - cb.z;
                    float qx2 = mad(dxa, K.s46, cb.x);
                    float qy2 = mad(dya, K.s46, cb.y);
                    float qz2 = mad(dza, K.s46, cb.z);
                    float n82 = mad(-K.s59, qx2, 1.0f);
                    float m75 = lmul(K.s59, qx2);
                    float n69 = mad(-K.s59, qy2, 1.0f);
                    float m78 = lmul(K.s59, qy2);
                    float n70 = mad(-K.s59, qz2, 1.0f);
                    float m79 = lmul(K.s59, qz2);
                    m75 = mad(n82, w104, m75);
                    n82 = mad(-n82, w104, n82);
                    m78 = mad(n69, w104, m78);
                    n69 = mad(-n69, w104, n69);
                    m79 = mad(n70, w104, m79);
                    n70 = mad(-n70, w104, n70);
                    m75 = mad(n82, fd, m75);
                    m78 = mad(n69, fd, m78);
                    m79 = mad(n70, fd, m79);
                    cau = float3(m75, m78, m79);
                }
            }

            // 0x2a0c-0x2aa4: the sun's in-scatter.
            ek = float3(lmul(asfloat(0xbfb8aa3bu), ext.x), lmul(asfloat(0xbfb8aa3bu), ext.y), lmul(asfloat(0xbfb8aa3bu), ext.z));
            wd = tt + K.d37;                                      // 0x2a1c
            float pr = lmul(K.sun_r, phx);
            float a104 = lmul(ek.x, plen);
            float a105 = lmul(ek.y, plen);
            float a100 = lmul(ek.z, plen);
            float f106 = sat(lmul(asfloat(0x3b800000u), wd));   // 0x2a40
            float pg = lmul(K.sun_g, phy);
            pr = lmul(pr, sh);
            float x107 = exp2(a100);
            pg = lmul(pg, sh);
            float pb = lmul(K.sun_b, phz);
            pr = lmul(pr, cau.x);
            float x104 = exp2(a104);
            pg = lmul(pg, cau.y);
            pb = lmul(pb, sh);
            float s99 = sat((f106 + -0.5f) * 2.0f);             // 0x2a5c clamp mul:2
            float x105 = exp2(a105);
            float pb2 = lmul(pb, cau.z);
            float s102 = mad(s99, -2.0f, 3.0f);
            s99 = lmul(s99, s99);
            float3 sun;
            sun.x = lmul(pr, x104);
            sun.z = lmul(pb2, x107);
            float sm = lmul(s99, s102);                         // 0x2a90
            sun.y = lmul(pg, x105);

            // 0x2aa8-0x2c40: the ambient.
            float ar = 0.0f, ag = 0.0f, ab = 0.0f;
            if (1.0f > sm) {
                Raw a120 = rA_120;
                float om = 1.0f - sm;
                float2 aPair = asfloat(raw_pair(a180, 0x400u));
                float a400 = aPair.x, a404 = aPair.y;
                float a120_0 = raw_f(a120, 0x0u);
                float w = mad(a404, wd, 1.0f);
                w = log2(w);
                w = lmul(a400, w);
                w = fmax_c(0.0f, w);
                Texture3D<float4> t800 = ResourceDescriptorHeap[sA_800];
                float3 s3 = t800.SampleLevel(samp_b, float3(K.u, K.v, w), 0.0f).xyz;  // 0x2b10
                float r = lmul(asfloat(0x3f62dfcfu), s3.x);
                float g = lmul(asfloat(0x3f62dfcfu), s3.y);
                float b = lmul(asfloat(0x3f62dfcfu), s3.z);
                r = fmax_c(0.0f, r);
                g = fmax_c(0.0f, g);
                b = fmax_c(0.0f, b);
                r = lmul(r, om);
                g = lmul(g, om);
                b = lmul(b, om);
                ar = lmul(a120_0, r);
                ag = lmul(a120_0, g);
                ab = lmul(a120_0, b);
            }
            if (K.below && 0.0f < sm) {
                Raw a120 = rA_120;
                float e = lmul(asfloat(0xbfb8aa3bu), dep);
                float ws = lmul(asfloat(0x3f62dfcfu), sm);
                float eb = lmul(e, ext.z);
                float eg = lmul(e, ext.y);
                float er = lmul(e, ext.x);
                eb = exp2(eb);
                er = exp2(er);
                float4 a7cc = float4(raw_f(a180, 0x7ccu), asfloat(raw_pair(a180, 0x7d0u)), 0.0f);
                float a120_8 = raw_f(a120, 0x8u);
                eg = exp2(eg);
                float tu = mad(a7cc.z, K.posx, a7cc.x);         // 0x2be8
                float tv = mad(a7cc.z, K.posy, a7cc.y);         // 0x2bf0
                Texture2DArray<float4> t4e0 = ResourceDescriptorHeap[sA_4e0];
                float3 s3 = t4e0.SampleLevel(samp_b, float3(tu, tv, 0.0f), 0.0f).xyz;   // 0x2c0c
                float sb_ = lmul(ws, s3.z);
                float sg = lmul(ws, s3.y);
                float sr = lmul(ws, s3.x);
                sg = lmul(a120_8, sg);
                sr = lmul(a120_8, sr);
                sb_ = lmul(a120_8, sb_);
                ag = mad(sg, eg, ag);
                ar = mad(sr, er, ar);
                ab = mad(sb_, eb, ab);
            }

            // 0x2c44-0x2e50: the cluster of the sample, for samples within the clusters' range.
            float ib = lmul(asfloat(0x3ea2f983u), ab);
            float ir = lmul(asfloat(0x3ea2f983u), ar);
            float ig = lmul(asfloat(0x3ea2f983u), ag);
            float3 amb = float3(lmul(K.amb, ir), lmul(K.amb, ig), lmul(K.amb, ib));   // 0x2c78-0x2ca8
            // Carry one RGB sum across the light loop, keeping (ambient + sun) + accP.
            lighting = amb + sun;
            inr = wd <= maxd;                                     // 0x2cb8
            if (inr) {
                float f = rcp_c(maxd);
                f = sat(lmul(wd, f));
                f = lmul(asfloat(0x44800000u), f);
                uint kf = min(uint(f), 0x3ffu);
                float2 lh = tc0.Load(int(kf)).xy;   // 0x2e78
                lo = asuint(lh.x);
                hi = asuint(lh.y);
                float zr = lmul(float(gridSlices), sat(lmul(wd, gridInv)));
                uint zi = min(uint(zr), gridSlices - 1u);
                uint cidx = gridBase + zi;
                c13 = cidx * 13u;                                 // 0x2e48, 0x2e50
            }
        }

        // 0x2e80-0x2f2c: the least first light and the greatest last light of the samples in range.
        uint2 mm = group_min_max(inr, lo, hi);
        uint mn = mm.x, mx = mm.y;
        uint minw = mn >> 5u, maxw = mx >> 5u;                    // 0x2f38, 0x2f40
        uint w0 = 0u;
        bool lw = false;
        if (inr) {
            Buffer<float4> t2c0 = ResourceDescriptorHeap[sA_2c0];
            w0 = asuint(t2c0.Load(int(min(c13, MAX_ELEMENT))).x);     // 0x2f68
            lw = minw <= maxw && w0 != 0u;                        // 0x2f4c-0x2f7c
        }
        if (lw) rp = rp + cam;                                    // 0x2ff4-0x2ffc: the camera added back
        // The console walks the bits of the OR over the wave of the lanes' words (0x304c-0x309c) and a lane
        // takes those in its own word, lowest first; here each lane walks its own word's bits of the same
        // mask, lowest first: the same lights in the same order. The skip over the wave (0x2f80) is then
        // the lane's own test: nothing else between it and its target passes data between lanes.
        if (lw) {
            uint s74 = (1u - mn) + mx;                            // 0x2fcc, 0x2fd0
            uint w = minw;
            for (;;) {                                            // the words, 0x3008-0x4984
                uint my = 0u;
                if ((w0 & (1u << (w & 31u))) != 0u) {
                    Buffer<float4> t2c0 = ResourceDescriptorHeap[sA_2c0];
                    my = asuint(t2c0.Load(int(min(w + c13 + 1u, MAX_ELEMENT))).x);   // 0x3040
                }
                uint s79 = w << 5u;
                int lo5 = clamp(int(mn - s79), 0, 31);            // 0x30b0 v_med3_i32
                int n = min(int(s74), 32 - lo5);
                uint mask = n != 32 ? (((1u << (uint(n) & 31u)) - 1u) << (uint(lo5) & 31u)) : 0xffffffffu;   // 0x30c0-0x30cc
                uint bits = mask & my;
                while (bits != 0u) {                              // the bits, 0x30f0-0x497c
                    uint b = firstbitlow(bits);
                    bits &= bits - 1u;                            // clear the lowest set bit
                    light_one(b + s79, filterLights);
                }
                if (w == maxw) break;                             // 0x4980
                w++;
            }
        }

        // 0x4a14-0x4afc: the step.
        float3 Sn = 0.0f, Tn = 0.0f, Fn = 0.0f;
        float Dn = 0.0f;
        if (alive) {
            float k84 = lmul(asfloat(0xbfb8aa3bu), seg);
            float lx_ = lighting.x;
            float ly_ = lighting.y;
            float lz_ = lighting.z;
            float tw = tt - D;                                  // 0x4a28
            float x94 = lmul(k84, ext.x);
            float x95 = lmul(k84, ext.y);
            float x84 = lmul(k84, ext.z);
            lx_ = lx_ + accP.x;
            ly_ = ly_ + accP.y;
            x94 = exp2(x94);
            lz_ = lz_ + accP.z;
            float m91 = max(asfloat(0x358637bdu), ext.x);
            float m88 = max(asfloat(0x358637bdu), ext.y);
            float m89 = max(asfloat(0x358637bdu), ext.z);
            x84 = exp2(x84);
            ly_ = lmul(sc.y, ly_);
            lz_ = lmul(sc.z, lz_);
            lx_ = lmul(sc.x, lx_);
            x95 = exp2(x95);
            float o92 = 1.0f - x94;
            Fn.x = i == 0u ? accI.x : F.x;                        // 0x4a80
            float r93 = rcp_c(m91);
            lx_ = lmul(lx_, o92);
            float o97 = 1.0f - x84;
            Tn.x = lmul(x94, T.x);
            Fn.y = i == 0u ? accI.y : F.y;                        // 0x4a98
            float o96 = 1.0f - x95;
            float r88 = rcp_c(m88);
            lz_ = lmul(lz_, o97);
            ly_ = lmul(ly_, o96);
            float r89 = rcp_c(m89);
            lx_ = lmul(lx_, r93);
            float t2 = lmul(Tn.x, Tn.x);
            Fn.z = i == 0u ? accI.z : F.z;                        // 0x4abc
            ly_ = lmul(ly_, r88);
            Tn.z = lmul(x84, T.z);
            lz_ = lmul(lz_, r89);
            Sn.x = mad(lx_, T.x, S.x);
            float t4 = lmul(t2, t2);
            Sn.y = mad(ly_, T.y, S.y);
            Tn.y = lmul(x95, T.y);
            Sn.z = mad(lz_, T.z, S.z);
            Dn = mad(t4, tw, D);                                  // 0x4af0
        }

        // 0x4af8-0x4dc4: the sums over the samples that took the step; 0x4dc8-0x4ed4: the chosen lane's slices.
        Sums sa = group_sums(alive && chosen, alive, Sn, Tn);
        if (alive && chosen) store_slices(slice_of(a0), min(slice_of(a1) + 1, 67), sa.s, sa.t, sa.n, K.fx, K.fy);
        if (alive) { S = Sn; T = Tn; F = Fn; D = Dn; }
    }

    // 0x4f0c-0x530c: the samples that left the march: their sums, and the chosen lane's slices from its last pass.
    // No skip over the wave (0x4f14): with no lane that left, the block stores nothing.
    {
        Sums se = group_sums(exited && chosen, exited, S, T);
        if (exited && chosen) store_slices(slice_of(a0x), min(slice_of(lmul(asfloat(0x3e7851ebu), e1x)) + 1, 67), se.s, se.t, se.n, K.fx, K.fy);
    }

    // 0x5344-0x57ac: what lies past the march, over all the copy's lanes, and the chosen lane's slices from its
    // far distance to the one B+0x180 holds for its 8 x 8 tile.
    Raw a120 = rA_120;
    float2 exposure = asfloat(raw_pair(a120, 0u));
    float a120_0 = exposure.x, a120_4 = exposure.y;
    if (go) {
        Texture2D<float4> t120 = ResourceDescriptorHeap[min(tbl_b(0x120u), NULL_SLOT)];
        float3 far = t120.SampleLevel(samp_c, float2(K.u, K.v), 0.0f).xyz;    // 0x5368
        S.x = mad(a120_0, far.x, S.x);
        S.y = mad(a120_0, far.y, S.y);
        S.z = mad(a120_0, far.z, S.z);
    }
    {
        Sums sg = group_sums(chosen, go, S, T);
        if (chosen) {
            Texture2D<float4> t180 = ResourceDescriptorHeap[min(tbl_b(0x180u), NULL_SLOT)];
            float tile = t180.Load(int3(K.px >> 3u, K.py >> 3u, 0)).x;     // 0x5690
            store_slices(slice_of(K.dist), min(slice_of(tile) + 1, 67), sg.s, sg.t, sg.n, K.fx, K.fy);
        }
    }

    // 0x57c8-0x5874: the outputs.
    if (inc) {
        RWTexture2D<float4> o260 = ResourceDescriptorHeap[sB_260];
        RWTexture2D<float4> o240 = ResourceDescriptorHeap[sB_240];
        RWTexture2D<float4> o1c0 = ResourceDescriptorHeap[sB_1c0];
        RWTexture2D<float4> o220 = ResourceDescriptorHeap[min(tbl_b(0x220u), NULL_SLOT)];
        bool none = K.noDepth;
        o260[uint2(K.px, K.py)] = float4(lmul(a120_4, S.x), lmul(a120_4, S.y), lmul(a120_4, S.z), 0.0f);   // 0x585c
        o240[uint2(K.px, K.py)] = float4(none ? 0.0f : T.x, none ? 0.0f : T.y, none ? 0.0f : T.z, 1.0f);   // 0x5864
        o1c0[uint2(K.px, K.py)] = float4(D, 0.0f, 0.0f, 0.0f);    // 0x586c
        o220[uint2(K.px, K.py)] = float4(lmul(a120_4, F.x), lmul(a120_4, F.y), lmul(a120_4, F.z), 0.0f);   // 0x5874
    }
}

// State::table_lists places a contiguous dword per 32-byte descriptor
// in the same scratch chunk. B offsets here include the tile-list slot
// at 0x40. Keep the raw/placed view decoding and all slot clamps.
void tiled_views(uint aBase, uint bBase)
{
    uint2 a0 = table_lists.Load2(aBase);
    rA_0 = raw(a0.x);
    rA_20 = raw(a0.y);
    rA_80 = raw(table_lists.Load(aBase + (0x80u >> 3)));
    rA_120 = raw(table_lists.Load(aBase + (0x120u >> 3)));
    rA_180 = raw(table_lists.Load(aBase + (0x180u >> 3)));
    uint4 a1e0 = table_lists.Load4(aBase + (0x1e0u >> 3));
    rA_1e0 = raw(a1e0.x);
    rA_200 = raw(a1e0.y);
    rA_220 = raw(a1e0.z);
    rA_240 = raw(a1e0.w);
    uint4 a980 = table_lists.Load4(aBase + (0x980u >> 3));
    cA_980 = cbv(a980.x);
    cA_9a0 = cbv(a980.y);
    cA_9c0 = cbv(a980.z);
    cA_9e0 = cbv(a980.w);

    sA_c0 = min(table_lists.Load(aBase + (0xc0u >> 3)), NULL_SLOT);
    uint2 a2c0 = min(table_lists.Load2(aBase + (0x2c0u >> 3)), NULL_SLOT);
    sA_2c0 = a2c0.x;
    sA_2e0 = a2c0.y;
    sA_3e0 = min(table_lists.Load(aBase + (0x3e0u >> 3)), NULL_SLOT);
    sA_440 = min(table_lists.Load(aBase + (0x440u >> 3)), NULL_SLOT);
    sA_4a0 = min(table_lists.Load(aBase + (0x4a0u >> 3)), NULL_SLOT);
    sA_4e0 = min(table_lists.Load(aBase + (0x4e0u >> 3)), NULL_SLOT);
    sA_5a0 = min(table_lists.Load(aBase + (0x5a0u >> 3)), NULL_SLOT);
    uint2 a660 = min(table_lists.Load2(aBase + (0x660u >> 3)), NULL_SLOT);
    sA_660 = a660.x;
    sA_680 = a660.y;
    sA_700 = min(table_lists.Load(aBase + (0x700u >> 3)), NULL_SLOT);
    sA_780 = min(table_lists.Load(aBase + (0x780u >> 3)), NULL_SLOT);
    sA_800 = min(table_lists.Load(aBase + (0x800u >> 3)), NULL_SLOT);
    uint4 a880 = min(table_lists.Load4(aBase + (0x880u >> 3)), NULL_SLOT);
    sA_880 = a880.x;
    sA_8a0 = a880.y;
    sA_8c0 = a880.z;
    sA_8e0 = a880.w;
    uint2 a900 = min(table_lists.Load2(aBase + (0x900u >> 3)), NULL_SLOT);
    sA_900 = a900.x;
    sA_920 = a900.y;

    rB_0 = raw(table_lists.Load(bBase));
    uint4 b60 = table_lists.Load4(bBase + (0x60u >> 3));
    rB_40 = raw(b60.x);
    sB_60 = min(b60.y, NULL_SLOT);
    sB_80 = min(b60.z, NULL_SLOT);
    sB_a0 = min(b60.w, NULL_SLOT);
}

[WaveSize(32)]
[numthreads(64, 1, 1)]
void main(uint3 gid : SV_GroupID, uint idx : SV_GroupIndex)
{
    uint lx = idx & 7u, ly = idx >> 3u; // SV_GroupIndex is 0..63.
    tables = ud[1].xyz;
    uint bBase = (tables.y >> 5u) << 2u;
    uint2 outputs = min(table_lists.Load2(bBase + (0x260u >> 3)), NULL_SLOT);
    sB_240 = outputs.x;
    sB_260 = outputs.y;
    uint3 depthSlots = min(table_lists.Load3(bBase + (0xe0u >> 3)), NULL_SLOT);
    sB_100 = depthSlots.z;
    uint2 shadowSlots = min(table_lists.Load2(bBase + (0x160u >> 3)), NULL_SLOT);
    sB_160 = shadowSlots.y;
    uint4 targets = min(table_lists.Load4(bBase + (0x1c0u >> 3)), NULL_SLOT);
    sB_1c0 = targets.y;
    uint4 frameSlots = table_lists.Load4(bBase + (0x2a0u >> 3));
    cB_2c0 = cbv(frameSlots.z);
    Cbv frame = cB_2c0;

    // 0x30-0x8c. The list grows backwards. Its entries are pixel origins,
    // with x in the low 16 bits. Dword 8 is the base of a split dispatch.
    Buffer<float4> tiles = ResourceDescriptorHeap[min(table_lists.Load(bBase + (0x40u >> 3)), NULL_SLOT)];
    uint slot = cbv_u(frame, 0xbcu) - 1u - (gid.x + ud[2].x);
    uint origin = WaveReadLaneFirst(asuint(tiles.Load(int(min(slot, MAX_ELEMENT))).x));
    // The local coordinates replace the bottom three bits of each half.
    uint2 p = uint2((origin & 0xfff8u) | lx, ((origin >> 16u) & 0xfff8u) | ly);

    float4 dimensions = cbv_row(frame, 0x10u);
    bool live = p.x < uint(dimensions.x) && p.y < uint(dimensions.y);
    float2 uv;
    float fx0 = float(p.x) + 0.5f;
    float fy0 = float(p.y) + 0.5f;
    uv.x = fx0 * dimensions.z;
    uv.y = fy0 * dimensions.w;
    Texture2D<float4> t160 = ResourceDescriptorHeap[sB_160];
    Texture2D<float4> t100 = ResourceDescriptorHeap[sB_100];
    float4 g160 = t160.GatherRed(samp_a, uv);
    float4 g100 = t100.GatherRed(samp_a, uv);
    // Maxima only feed > and != 0, so the signed-zero tie is immaterial.
    float m18 = max(max(max(g160.x, g160.y), g160.z), g160.w);
    float m19 = max(max(max(g100.x, g100.y), g100.z), g100.w);
    // Every participating lane has this same side. Nonparticipants only
    // contribute identities to the group and quad operations in run_copy.
    bool front = tables.z == 0u;
    bool selected = live && ((m18 > m19) == front);
    float4 g = front ? g160 : g100;
    bool dry = all(g == 0.0f);
    if (selected && dry) {
        RWTexture2D<float4> scatter = ResourceDescriptorHeap[sB_260];
        RWTexture2D<float4> transmittance = ResourceDescriptorHeap[sB_240];
        scatter[p] = 0.0f;
        transmittance[p] = float4(1.0f, 1.0f, 1.0f, 0.0f);
        // 0x1e4-0x1f4. Only the tiled pass also clears the depth target.
        RWTexture2D<float4> depth = ResourceDescriptorHeap[sB_1c0];
        depth[p] = 0.0f;
    }
    bool wet = selected && !dry;
    // Exactly one of the two waves contains group thread zero. No
    // dependency on lane numbering or a shared atomic allocator.
    wave_id = WaveActiveAnyTrue(idx == 0u) ? 0u : 1u;
    peer = wave_id ^ 1u;
    meet_set = 0u;
    if (!group_any(wet)) return;

    sB_c0 = depthSlots.x;
    sB_e0 = depthSlots.y;
    sB_140 = shadowSlots.x;
    sB_1a0 = targets.x;
    sB_1e0 = targets.z;
    sB_200 = targets.w;
    cB_280 = cbv(frameSlots.x);
    cB_2a0 = cbv(frameSlots.y);
    cB_2e0 = cbv(frameSlots.w);
    tiled_views((tables.x >> 5u) << 2u, bBase);
    K = setup(p, uv, g160, g, m18, front);
    run_copy(wet, lx, ly);
}
