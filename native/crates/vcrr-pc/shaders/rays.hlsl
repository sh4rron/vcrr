// What a ray-tracing structure is built of, in forms a PC's builder takes, and what its hits are looked up in (src/render/rays.rs).
//
//   dxc -T cs_6_6 -E triangles -Fo rays_triangles.dxil rays.hlsl
//   dxc -T cs_6_6 -E corners -Fo rays_corners.dxil rays.hlsl
//   dxc -T cs_6_6 -E positions -Fo rays_positions.dxil rays.hlsl
//   dxc -T cs_6_6 -E instances -Fo rays_instances.dxil rays.hlsl
// For each entry also build its independently selectable variant, e.g.
//   dxc -T cs_6_6 -D RAYS_VECTOR -E triangles -Fo rays_triangles_vector.dxil rays.hlsl
//
// `triangles`: packed triangles become the numbers of their corners, 16 bits each, three a triangle. A packed buffer begins with three words
// (how many blocks, in bits 0 to 16; how many triangles are described; one more), then come four words a block, a word a triangle, and the
// corners' numbers, 16 bits each. A triangle's word has its corners' places within a block (7 bits each) and above them the block's number;
// a block says from which of the numbers on its places count (bit 14 of its first word above the lower half of its second). A triangle that
// is not described, or has a corner past the last one, becomes three times corner 0: nothing a ray can hit.
//
// `corners`: positions in 8 bytes become three floats. The 32 bytes in front of the first say where counting begins (three floats), in which
// order the axes are, and how far a step is (three floats); a position is three numbers of steps, of 24, 24 and 16 bits. One that is no number
// or lies far out of any world is no number afterwards, which has the builder leave its triangles out, as the console's does.
//
// `positions`: a structure of the console's has its triangles in it, and a program that hit one reads its corners there. A PC's keeps them to
// itself, so they are kept beside it, in the pool all such programs share: how many geometries (one word), the first triangle of each and
// behind them how many there are in all, then 36 bytes a triangle.
//
// `instances`: for a structure of structures, where in the pool each instance's are: found by the address of its structure, in the list of
// places with an entry for every 256 bytes of the structures' memory. All ones: nowhere. The builder gets a copy of the descriptions in which
// an instance of a structure nobody built has none: it is left out, where with the address the card may never come back.
#define ROOT "RootConstants(num32BitConstants = 24, b0), SRV(t0), SRV(t1), UAV(u0), UAV(u1)"

ByteAddressBuffer from : register(t0);
ByteAddressBuffer others : register(t1);
RWByteAddressBuffer to : register(u0);
RWByteAddressBuffer beside : register(u1);

cbuffer Unpacking : register(b0) {
    // Triangles, or corners.
    uint count;
    // Where the source begins, and where what may be read ends (bytes).
    uint at, end;
    // Triangles: numbers of corners lie below this. Corners: bytes from one to the next.
    uint most;
    // Triangles: the first corner and the last change places.
    uint turned;
};

// (`a` on four bytes. An address given to the card directly has no end of its own.)
uint word(uint a) { return a < end && end - a >= 4 ? from.Load(a) : 0; }
#ifndef RAYS_VECTOR
uint half_word(uint a) { return (word(a & ~3u) >> (8 * (a & 2))) & 0xffff; }
#else
// Only called after validating the header. Redirect missing halves to that known readable
// word before masking them to zero. Root SRVs don't provide hardware bounds checks.
uint half_word(uint a) {
    uint aligned = a & ~3u;
    bool valid = aligned < (end & ~3u);
    uint w = from.Load(valid ? aligned : at);
    return valid ? (w >> ((a & 2) << 3)) & 0xffff : 0;
}
#endif

struct Packed {
    uint blocks, described, words, numbers;
};

#ifdef RAYS_VECTOR
uint3 triangle_at(Packed p, uint t) {
    uint block = t >> 21;
    if (block >= p.blocks) return 0;
    // The whole block table precedes the already checked list of triangle words.
    uint2 record = from.Load2(at + 12 + 16 * block);
    uint first = ((record.x & 0x4000) << 2) | (record.y & 0xffff);
#else
uint3 triangle_at(Packed p, uint n) {
    if (n >= count || n >= p.described) return 0;
    uint t = word(p.words + 4 * n);
    uint block = t >> 21;
    if (block >= p.blocks) return 0;
    uint first = ((word(at + 12 + 16 * block) >> 14 & 1) << 16) + (word(at + 16 + 16 * block) & 0xffff);
#endif
    uint3 places = first + uint3(t & 0x7f, (t >> 7) & 0x7f, (t >> 14) & 0x7f);
    if (turned != 0) places = places.zyx;
    uint3 c = uint3(half_word(p.numbers + 2 * places.x), half_word(p.numbers + 2 * places.y), half_word(p.numbers + 2 * places.z));
    return any(c >= most) ? 0 : c;
}

// Two triangles a thread: six numbers are three whole words, so no two threads write the same one.
[RootSignature(ROOT)]
[numthreads(64, 1, 1)]
void triangles(uint3 id : SV_DispatchThreadID) {
    if (2 * id.x >= count) return;
    Packed p;
#ifdef RAYS_VECTOR
    // The header is uniform. Broadcast from the first active lane even in a partial wave.
    uint2 header = 0;
    if (WaveIsFirstLane() && at + 8 <= end) header = from.Load2(at);
    header = WaveReadLaneFirst(header);
    p.blocks = header.x & 0x1ffff;
    p.described = header.y;
#else
    p.blocks = word(at) & 0x1ffff;
    p.described = word(at + 4);
#endif
    p.words = at + 12 + 16 * p.blocks;
    if (p.words >= end || p.described > (end - p.words) / 4) p.described = 0;
    p.numbers = p.words + 4 * p.described;
#ifdef RAYS_VECTOR
    uint n = 2 * id.x, limit = min(count, p.described);
    uint3 a = 0, b = 0;
    if (n < limit) {
        uint address = p.words + 4 * n;
        bool pair = n + 1 < limit;
        uint2 t;
        if (pair) t = from.Load2(address);
        else t = uint2(from.Load(address), 0);
        a = triangle_at(p, t.x);
        if (pair) b = triangle_at(p, t.y);
    }
#else
    uint3 a = triangle_at(p, 2 * id.x), b = triangle_at(p, 2 * id.x + 1);
#endif
    to.Store3(12 * id.x, uint3(a.x + (a.y << 16), a.z + (b.x << 16), b.y + (b.z << 16)));
}

[RootSignature(ROOT)]
[numthreads(64, 1, 1)]
void corners(uint3 id : SV_DispatchThreadID) {
    if (id.x >= count) return;
#ifdef RAYS_VECTOR
    uint4 origin = 0;
    uint3 step = 0;
    if (WaveIsFirstLane()) {
        if (at + 28 <= end) {
            origin = from.Load4(at);
            step = from.Load3(at + 16);
        } else {
            origin = uint4(word(at), word(at + 4), word(at + 8), word(at + 12));
            step = uint3(word(at + 16), word(at + 20), word(at + 24));
        }
    }
    origin = WaveReadLaneFirst(origin);
    float3 begin = asfloat(origin.xyz), far_a_step = asfloat(WaveReadLaneFirst(step));
    uint order = origin.w, v = at + 32 + most * id.x;
    uint2 packed;
    if (v < end && end - v >= 8) packed = from.Load2(v);
    else packed = uint2(word(v), word(v + 4));
    uint low = packed.x, high = packed.y;
#else
    float3 begin = asfloat(uint3(word(at), word(at + 4), word(at + 8)));
    float3 far_a_step = asfloat(uint3(word(at + 16), word(at + 20), word(at + 24)));
    uint order = word(at + 12), v = at + 32 + most * id.x;
    uint low = word(v), high = word(v + 4);
#endif
    float3 p = float3(low >> 8, ((high & 0xffff) << 8) + (low & 0xff), high >> 16) * far_a_step + begin;
    uint3 bits = asuint(order == 0 ? p.zyx : order == 1 ? p.yzx : p);
    // (1e10, as bits: a comparison of floats may be taken for one of numbers.)
    to.Store3(12 * id.x, any((bits & 0x7fffffff) > 0x501502f9) ? 0x7fc00000 : bits);
}

cbuffer Keeping : register(b0) {
    // How the geometry lies in its structure's space.
    float4 rows[3];
    // Its triangles, the number of its first one among all, which geometry it is, and of how many.
    uint here, first, geometry, geometries;
    // Its corners: the API's format, bytes from one to the next, where they begin in `from`, how many.
    uint format, stride, corners_at, corners_all;
    // Their numbers: bytes each (0: they count themselves), where they begin in `others`. Where in the pool all this goes. Triangles in all.
    uint number_bytes, numbers_at, place, all_triangles;
};

uint bits_at(uint a, uint n) { return (from.Load(a & ~3u) >> (8 * (a & 3))) & ((1u << n) - 1); }
#ifdef RAYS_VECTOR
// Three consecutive 16-bit values touch exactly two dwords, even when the first is the high half.
uint3 halves(uint2 w, uint a) {
    return (a & 2) ? uint3(w.x >> 16, w.y & 0xffff, w.y >> 16) : uint3(w.x & 0xffff, w.x >> 16, w.y & 0xffff);
}

float3 three(uint a, uint n) {
    if (n == 16) {
        // Match bits_at even for odd byte offsets. X and Z have the same shift in consecutive words.
        uint2 pair = from.Load2(a & ~3u);
        uint shift = 8 * (a & 3);
        uint middle = (a & 2) ? pair.y : pair.x;
        return float3((uint3(pair.x, middle, pair.y) >> uint3(shift, shift ^ 16, shift)) & 0xffff);
    }
    uint w;
    if ((a & 3) < 2) w = from.Load(a & ~3u) >> (8 * (a & 3));
    else {
        uint2 pair = from.Load2(a & ~3u);
        w = (pair.x >> (8 * (a & 3))) | (pair.y << (32 - 8 * (a & 3)));
    }
    return float3(uint3(w, w >> 8, w >> 16) & 255);
}
#else
float3 three(uint a, uint n) { return float3(bits_at(a, n), bits_at(a + n / 8, n), bits_at(a + n / 4, n)); }
#endif
float3 of_one(float3 v, uint n) { return v / float((1u << n) - 1); }
float3 of_both(float3 v, uint n) {
    float turn = float(1u << (n - 1));
    return max(select(v >= turn, v - 2 * turn, v) / (turn - 1), -1);
}
static const float3 FLAT = float3(1, 1, 0);

// As the API reads a corner of its formats: a missing third number is none.
float3 corner(uint n) {
    uint a = corners_at + stride * min(n, corners_all - 1);
    switch (format) {
        case 6: return asfloat(from.Load3(a));
        case 10: return f16tof32(uint3(three(a, 16)));
        case 11: return of_one(three(a, 16), 16);
        case 13: return of_both(three(a, 16), 16);
        case 34: return float3(f16tof32(uint2(bits_at(a, 16), bits_at(a + 2, 16))), 0);
        case 35: return of_one(float3(bits_at(a, 16), bits_at(a + 2, 16), 0), 16);
        case 37: return of_both(float3(bits_at(a, 16), bits_at(a + 2, 16), 0), 16);
        case 24: { uint w = from.Load(a); return float3(w & 0x3ff, (w >> 10) & 0x3ff, (w >> 20) & 0x3ff) / 1023.0; }
        case 28: return of_one(three(a, 8), 8);
        case 31: return of_both(three(a, 8), 8);
        case 49: return of_one(float3(bits_at(a, 8), bits_at(a + 1, 8), 0), 8);
        case 51: return of_both(float3(bits_at(a, 8), bits_at(a + 1, 8), 0), 8);
    }
    return 0;
}

#ifdef RAYS_VECTOR
uint3 triangle_numbers(uint n) {
    if (number_bytes == 0) return n + uint3(0, 1, 2);
    uint a = numbers_at + number_bytes * n;
    if (number_bytes == 4) return others.Load3(a);
    return halves(others.Load2(a & ~3u), a);
}

void store_position(uint address, float3 xyz) {
    float4 p = float4(xyz, 1);
    to.Store3(address, asuint(float3(dot(rows[0], p), dot(rows[1], p), dot(rows[2], p))));
}
#else
uint number(uint n) {
    if (number_bytes == 0) return n;
    uint a = numbers_at + number_bytes * n;
    return number_bytes == 4 ? others.Load(a) : (others.Load(a & ~3u) >> (8 * (a & 2))) & 0xffff;
}
#endif

[RootSignature(ROOT)]
[numthreads(64, 1, 1)]
void positions(uint3 id : SV_DispatchThreadID) {
    if (id.x == 0) {
        to.Store(place + 4 + 4 * geometry, first);
        if (geometry == 0) to.Store(place, geometries);
        if (geometry + 1 == geometries) to.Store(place + 4 + 4 * geometries, all_triangles);
    }
    if (id.x >= here) return;
    uint at = place + 4 * (geometries + 2) + 36 * (first + id.x);
#ifdef RAYS_VECTOR
    uint3 indices = triangle_numbers(3 * id.x);
    // Float3 includes every unpacked geometry. Issue the three independent loads together.
    // Load4 would read beyond the last tightly packed vertex. Keep exactly the same dot products.
    if (format == 6) {
        uint3 a = corners_at + stride * min(indices, corners_all - 1);
        float3 p = asfloat(from.Load3(a.x)), q = asfloat(from.Load3(a.y)), r = asfloat(from.Load3(a.z));
        store_position(at, p);
        store_position(at + 12, q);
        store_position(at + 24, r);
    } else {
        for (uint i = 0; i < 3; ++i) store_position(at + 12 * i, corner(indices[i]));
    }
#else
    for (uint c = 0; c < 3; ++c) {
        float4 p = float4(corner(number(3 * id.x + c)), 1);
        to.Store3(at + 12 * c, asuint(float3(dot(rows[0], p), dot(rows[1], p), dot(rows[2], p))));
    }
#endif
}

// What the list of places says of memory without a structure, and of one whose triangles are not kept.
static const uint NOBODY = 0xffffffff, UNKEPT = 0xfffffffe;

cbuffer Finding : register(b0) {
    // How many instances, where their descriptions begin in `from`, where in the pool the answers go (all ones: nobody asks).
    uint many, descriptions, answers;
    // Where the structures' memory begins, and how many entries `others` has.
    uint low, high, entries;
};

[RootSignature(ROOT)]
[numthreads(64, 1, 1)]
void instances(uint3 id : SV_DispatchThreadID) {
    if (id.x >= many) return;
    // (Three rows of a matrix, two words of numbers and flags, the address of its structure.)
#ifdef RAYS_VECTOR
    // Start the dependent lookup first. A root SRV has no length, so never speculate on a bad address.
    uint src = descriptions + 64 * id.x, dst = 64 * id.x;
    uint4 info = from.Load4(src + 48);
    uint2 a = info.zw;
    uint n = (a.x - low) >> 8;
    uint wrong = ((a.y - high) ^ uint(a.x < low)) | (a.x & 255);
    uint place = NOBODY;
    if (wrong == 0 && n < entries) place = others.Load(4 * n);

    uint4 x = from.Load4(src), y = from.Load4(src + 16), z = from.Load4(src + 32);
    beside.Store4(dst, x);
    beside.Store4(dst + 16, y);
    beside.Store4(dst + 32, z);
    uint4 largest = max(max(x & 0x7fffffffu, y & 0x7fffffffu), z & 0x7fffffffu);
    bool finite = all(largest < 0x7f800000u);
    info.zw = (finite && place != NOBODY) ? a : 0;
    beside.Store4(dst + 48, info);
#else
    uint4 d[4];
    bool finite = true;
    for (uint i = 0; i < 4; ++i) {
        d[i] = from.Load4(descriptions + 64 * id.x + 16 * i);
        if (i < 3) finite = finite && all((d[i] & 0x7f800000) != 0x7f800000);
    }
    uint2 a = d[3].zw;
    uint n = (a.x - low) / 256;
    bool ours = a.y - high == (a.x < low ? 1 : 0) && n < entries && (a.x & 255) == 0;
    uint place = ours ? others.Load(4 * n) : NOBODY;
    if (place == NOBODY || !finite) d[3].zw = 0;
    for (uint j = 0; j < 4; ++j) beside.Store4(64 * id.x + 16 * j, d[j]);
#endif
    if (answers != NOBODY) to.Store(answers + 4 * id.x, place == UNKEPT ? NOBODY : place);
}
