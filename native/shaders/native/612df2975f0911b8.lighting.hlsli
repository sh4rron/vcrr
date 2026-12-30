// Clustered lighting shared by 612df2975f0911b8 (a specular lobe and a fuzz
// lobe) and 64952657564ac80b (COAT, two specular lobes). The including file
// names its bindings and defines fetchSurface(), transmissionRects() and
// storedLight(). QUAD_MASK selects the packed quad root layout.
//
// Where the time of form 0 goes that this one does not spend:
//  - A light record is read in aligned blocks, not in up to seventeen
//    overlapping reads. Records lie below 2^30 bytes (a 16-bit word index),
//    so form 0's address clamps never act.
//  - Range, cone and form factor come before the clip planes, shadow tiles,
//    cookies, shadow maps and lobes. They multiply everything the light adds,
//    so a light they zero ends there and the sums stay the same.
//  - A cube direction goes to the sampler as it is. Form 0 selects a face and
//    its coordinates, then undoes that before sampling, at five sites.
//  - The contact occlusion exists once. Form 0 has a copy in both arms.
//  - Material and view words are read once. The emulated unsigned divisions
//    are a shift and one integer division.
//
// Every sample has an explicit LOD, so no control flow affects derivatives.

static const float FLT_TINY = asfloat(0x00800000u);
static const float INV_PI = asfloat(0x3ea2f983u);
static const float INV_255 = asfloat(0x3b808081u);
static const float3 LUMA = float3(asfloat(0x3e59999au), asfloat(0x3f372474u), asfloat(0x3d93a92au));

TextureCube<float4> cubeView(uint slot) { TextureCube<float4> t = ResourceDescriptorHeap[min(slot, 606782u)]; return t; }
Texture2D<float4> flatView(uint slot) { Texture2D<float4> t = ResourceDescriptorHeap[min(slot, 606782u)]; return t; }
ByteAddressBuffer rawView(uint slot) { ByteAddressBuffer b = ResourceDescriptorHeap[slot]; return b; }

float dot3(float3 a, float3 b) { return mad(a.z, b.z, mad(a.x, b.x, a.y * b.y)); }
float3 lerp3(float3 a, float3 b, float t) { return mad(t, b - a, a); }
float luma(float3 c) { return mad(LUMA.z, c.z, mad(LUMA.x, c.x, LUMA.y * c.y)); }
float square(float x) { return x * x; }
float fifth(float x) { float x2 = x * x; return (x2 * x2) * x; }
float hermite(float x) { return (x * x) * mad(-2.0f, x, 3.0f); }
float curve(float x) { return (x * x) * mad(-x, x, 2.0f); }
float lowHalf(uint x) { return f16tof32(x); }
float highHalf(uint x) { return f16tof32(x >> 16u); }
uint byteOf(float x) { return uint(255.0f * x); }
float3 unitOf(float3 v) { return v * rsqrt(max(dot3(v, v), FLT_TINY)); }

// A heap buffer named by a word of the descriptor table.
struct HeapBuffer
{
    uint slot;
    uint base;
};

HeapBuffer heapBuffer(uint word)
{
    bool inBundle = int(word) < 0;
    HeapBuffer h;
    h.slot = min(inBundle ? 606783u : (word & 0x0fffffffu), 999999u);
    h.base = inBundle ? (word << 4u) : 0u;
    return h;
}

float3 decodeNormal(float3 texel)
{
    uint lo = (byteOf(texel.y) << 8u) | byteOf(texel.x);
    uint hi = (byteOf(texel.z) << 16u) | lo;
    float x = mad(asfloat(0x3a000801u), float(lo & 4095u), -1.0f);
    float y = mad(asfloat(0x3a000801u), float((hi >> 12u) & 4095u), -1.0f);
    float z = (1.0f - abs(x)) - abs(y);
    float fold = saturate(-z);
    return unitOf(float3(x + (x >= 0.0f ? -fold : fold), y + (y >= 0.0f ? -fold : fold), z));
}

// Reflectance under water.
float3 wetReflectance(float3 f0)
{
    float a = asfloat(0x40151eb8u);
    float b = asfloat(0xbea8f5c4u);
    float3 root = sqrt(f0);
    float3 r = saturate(mad(a, root, b) / mad(b, root, a));
    return r * r;
}

float ditherNoise(float2 at, uint frameIndex)
{
    float f = asfloat(0x40b2d2d8u) * float(frameIndex & 63u);
    float n = mad(asfloat(0x3d897143u), f + at.x, asfloat(0x3bbf4590u) * (f + at.y));
    return frac(asfloat(0x4253ee82u) * frac(n));
}

// acos(-x) by the console's polynomial.
float edgeAngle(float x)
{
    float a = abs(x);
    float p = mad(asfloat(0xbb8edf71u), a, asfloat(0x3c9f7a3du));
    p = mad(p, a, asfloat(0xbd38da84u));
    p = mad(p, a, asfloat(0x3db42b3cu));
    p = mad(p, a, asfloat(0xbe5bae85u));
    p = mad(p, a, asfloat(0x3fc90fdbu)) * sqrt(1.0f - a);
    return x < 0.0f ? p : asfloat(0x40490fdbu) - p;
}

struct Surface
{
    float4 material;    // xyz: palette coordinates, w: a flag in bit 7
    float3 normal;
    float gloss;
    float3 albedo;
    float extra;        // fuzz, or kind and strength of the coat
    float layer;
    uint stencil;
    uint materialID;
    float depth;
#if COAT
    float3 coatNormal;
    float coatRoughness;
#endif
};

struct Light
{
    float3 toLight;     // from the surface to the light's origin
    float3 axisX;
    float3 axisY;
    float3 axisZ;
    float radius;       // or the half extent along axisY
    float extent;       // the length, or the half extent along axisX
    float along;        // dot(axisZ, toLight)
};

// What a specular lobe sees of a light.
struct Lobe
{
    float3 dir;
    float inverse;      // 1 / distance
    float3 anchor;      // sphere and capsule: centre of the sphere it sees
    float3 nearer;      // the same point as a direction, spread by roughness
    float3 hit;         // spot and rectangle: where the ray meets the plane
};

float3 cubeDirection(Light l, float3 v)
{
    return float3(dot3(l.axisX, v), -dot3(l.axisY, v), dot3(l.axisZ, v));
}

// Point of a sphere around `centre` closest to a ray.
float3 onSphere(float3 centre, float3 ray, float radius, float bias)
{
    float3 offset = mad(dot3(centre, ray), ray, -centre);
    return mad(offset, saturate(rsqrt(dot3(offset, offset) + bias) * radius), centre);
}

float3 onCapsule(Light l, float3 core, float3 axis, float3 ray)
{
    float a = dot3(axis, ray);
    float b = mad(a, dot3(ray, core), -dot3(axis, core));
    float t = saturate(b == 0.0f ? 0.0f : b * (1.0f / mad(-a, a, l.extent * l.extent)));
    return mad(axis, t, core);
}

// Where a ray bent below the light's plane meets that plane.
float3 onPlane(Light l, float3 toLight, float along, float3 ray, float bend)
{
    float3 d = mad(l.axisZ, -(asfloat(0x3a83126fu) + bend), ray);
    float t = along == 0.0f ? 0.0f : along * (1.0f / dot3(l.axisZ, d));
    return mad(d, t, -toLight);
}

float3 onRectangle(Light l, float3 hit)
{
    float y = min(max(dot3(l.axisY, hit), -l.radius), l.radius);
    float x = min(max(dot3(l.axisX, hit), -l.extent), l.extent);
    return mad(l.axisX, x, mad(l.axisY, y, l.toLight));
}

Lobe finishLobe(float3 at, float inverse)
{
    Lobe s;
    s.dir = at * inverse;
    s.inverse = inverse;
    s.anchor = 0.0f;
    s.nearer = 0.0f;
    s.hit = 0.0f;
    return s;
}

Lobe sphereLobe(Light l, float3 L, float3 ray)
{
    float3 at = onSphere(l.toLight, ray, l.radius, 0.0f);
    Lobe s = finishLobe(at, rsqrt(max(dot3(at, at), FLT_TINY)));
    s.anchor = l.toLight;
    s.nearer = L;
    return s;
}

Lobe capsuleLobe(Light l, float3 core, float3 axis, float3 nearest, float3 ray, float alpha)
{
    float bias = asfloat(0x38d1b717u);
    ray = lerp3(ray, nearest, alpha * alpha);
    float3 centre = onCapsule(l, core, axis, ray);
    float3 at = onSphere(centre, ray, l.radius, bias);
    Lobe s = finishLobe(at, rsqrt(dot3(at, at) + bias));
    s.anchor = centre;
    s.nearer = centre * s.inverse;
    return s;
}

Lobe spotLobe(Light l, float3 toLight, float along, float3 ray)
{
    float3 hit = onPlane(l, toLight, along, ray, saturate(dot3(ray, l.axisZ)));
    float3 at = mad(hit, saturate(l.radius * rsqrt(dot3(hit, hit))), toLight);
    Lobe s = finishLobe(at, rsqrt(asfloat(0x358637bdu) + dot3(at, at)));
    s.hit = hit;
    return s;
}

Lobe rectangleLobe(Light l, float3 ray)
{
    float3 hit = onPlane(l, l.toLight, l.along, ray, saturate(dot3(ray, l.axisZ)));
    float3 at = onRectangle(l, hit);
    Lobe s = finishLobe(at, rsqrt(asfloat(0x358637bdu) + dot3(at, at)));
    s.hit = hit;
    return s;
}

// Shadow cube direction for a lobe, from the surface of the light.
float3 lobeCubeDirection(Light l, Lobe s, float roughness)
{
    float3 dir = lerp3(s.dir, s.nearer, roughness);
    float b = dot3(dir, s.anchor);
    float t = b - sqrt(mad(b, b, l.radius * l.radius - dot3(s.anchor, s.anchor)));
    return cubeDirection(l, mad(-t, dir, l.toLight));
}

// Visibility from an 8x8 tile: a constant, or a full or a half width mask.
float shadowTile(uint tile, uint2 pixel, uint offsets, HeapBuffer globals)
{
    uint2 at = shadowTiles.Load2((tile << 3u) + ((offsets >> 22u) & 12u)) + pixel;
    // Division by eight towards zero.
    int2 cell = int2(at + (uint2(int2(at) >> 31u) >> 29u)) >> 3u;
    uint word = shadowCells.Load(int3(cell, 0)).x;
    uint paired = rawView(globals.slot).Load(globals.base + 136u) & 1u;
    if (word <= 255u)
        return float(word) * (1.0f / (paired != 0u ? 15.0f : 255.0f));
    uint index = word - 256u;
    uint width = rawView(globals.slot).Load(globals.base + 80u);
    uint row = index / width;
    uint x = ((index - row * width) << (3u - paired)) + ((pixel.x >> paired) & (7u >> paired));
    uint mask = shadowMasks.Load(int3(x, (row << 3u) | (pixel.y & 7u), 0)).x;
    if (paired == 0u)
        return INV_255 * float(mask);
    return asfloat(0x3d888889u) * float((mask >> ((pixel.x & 1u) << 2u)) & 15u);
}

float clipPlanes(float3 toLight, uint record, uint count)
{
    float kept = 1.0f;
    count = min(count, 128u);
    [loop] for (uint i = 0u; i < count; ++i)
    {
        float4 plane = lights.Load<float4>(record + 160u + (i << 5u));
        kept *= square(saturate(plane.w - dot3(toLight, plane.xyz)));
    }
    return kept;
}

float specularShape(float a, float NoV, float NoL, float NoH, float VoH, float visV, float size)
{
    float a2 = a * a;
    float na = NoH * a;
    float d = a / mad(na, na, mad(-NoH, NoH, 1.0f));
    float g = mad(sqrt(mad(NoL * NoL, mad(-a, a, 1.0f), a2)), NoV, NoL * visV);
    float w = (asfloat(0x3a83126fu) + VoH) * a2;
    float spread = w / mad(0.25f * size, mad(3.0f, a, size), w);
    return (((0.5f / g) * NoL) * (INV_PI * (d * d))) * spread;
}

float specularOcclusion(float3 texel, float3 n, float3 r, float roughness, float strength, HeapBuffer globals)
{
    float3 bent = mad(texel, 2.0f, -1.0f);
    float length2 = dot3(bent, bent);
    float open = saturate(sqrt(length2));
    if (!(open < 1.0f))
        return 1.0f;
    bent = length2 == 0.0f ? 0.0f : bent * rsqrt(length2);
    float cone = max(asfloat(0x3dcccccdu), roughness);
    float3 k = rawView(globals.slot).Load<float3>(globals.base + 68u);
    float3 axis = unitOf(mad(n - bent, open, bent));
    float gap = abs(cone - open);
    float c = dot3(axis, r) / max(asfloat(0x38d1b717u), open);
    float width = mad(asfloat(0x40490fdbu), cone + open, asfloat(0xc0490fdbu) * gap);
    float angle = mad(mad(c * c, asfloat(0xbf32b8b7u), asfloat(0xbf5f66e8u)), c,
                      mad(gap, asfloat(0xc0490fdbu), asfloat(0x3fc90fdbu)));
    float overlap = saturate(1.0f - (angle == 0.0f ? 0.0f : angle * (1.0f / width)));
    float slope = 1.0f / (k.z - k.y);
    slope = isinf(slope) ? abs(slope) : slope;
    float shaped = saturate(slope * (overlap - k.y));
    return mad(max(0.0f, mad(-k.x, roughness, strength)), shaped - 1.0f, 1.0f);
}

// 11:11:10 floats, the last two bits clear.
uint packIrradiance(float3 c)
{
    uint3 h = f32tof16(min(65504.0f, c));
    return ((h.x << 17u) & 0xffc00000u) | ((h.y << 7u) & 0x003ff000u) | ((h.z >> 3u) & 0x00000ffcu);
}

void main(float4 position : SV_Position, out float4 o0 : SV_Target0, out uint o1 : SV_Target1)
{
    o0 = 0.0f;
    o1 = 0u;
    uint2 pixel = uint2(position.xy);
#if QUAD_MASK
    uint bundle = root[4].x;
    if (((root[3u + bundle].w >> ((pixel.x & 1u) | ((pixel.y & 1u) << 1u))) & 1u) == 0u)
        discard;
    uint offsets = root[4u + bundle].y;
#else
    uint bundle = root[3].w;
    uint offsets = root[4u + bundle].x;
#endif
    uint descriptorBase = (root[2u + bundle].x >> 5u) << 2u;
    uint viewOffset = offsets & 12u;
    uint sceneOffset = (offsets & 3u) << 2u;
    uint materialOffset = (offsets >> 20u) & 12u;
    HeapBuffer globals = heapBuffer(descriptors.Load(descriptorBase + 712u));
    float2 corner = float2(pixel);
    float2 centre = 0.5f + corner;

    // -------------------------------------------------------------- position
    float4 view16 = view.Load<float4>(viewOffset + 16u);
    float4 view32 = view.Load<float4>(viewOffset + 32u);
    float3 view48 = view.Load<float3>(viewOffset + 48u);
    float4 viewSize = view.Load<float4>(viewOffset + 68u);
    float2 uv = viewSize.zw * centre;
    float nx = mad(centre.x + centre.x, viewSize.z, -1.0f);
    float ny = mad(-(centre.y + centre.y), viewSize.w, 1.0f);
    float3 ray = float3(mad(view16.x, nx, mad(view16.y, ny, view16.z)),
                        mad(view16.w, nx, mad(view32.x, ny, view32.y)),
                        mad(view32.z, nx, mad(view32.w, ny, view48.x)));
    float depthSlope = view48.z - view48.y;
    float depthScale = view48.z * view48.y;
    bool noDepth = depthScale == 0.0f;

    Surface s = fetchSurface(int3(pixel, 0));
    float linearDepth = noDepth ? 0.0f : depthScale * (1.0f / mad(depthSlope, abs(s.depth), view48.y));
    float3 P = linearDepth * ray;
    float3 eye = camera[12u + bundle].xyz;
    float3 world = P - eye;
    float3 N = s.normal;
    float3 F0 = float3(curve(s.albedo.x), curve(s.albedo.y), curve(s.albedo.z));
    bool character = (s.stencil & 3u) == 1u;
    uint kind = s.stencil & 7u;

    // -------------------------------------------------------------- material
    bool hasMaterial = s.materialID != 65535u;
    bool masked = (scene.Load(sceneOffset + 1804u) & 0x00200000u) != 0u;
    uint materialAt = 0u;
    uint materialWord = 0u;
    float lightMask = 0.0f;
    if (hasMaterial || masked)
    {
        uint word = materialIDs.Load((s.materialID * 48u + 12u) + ((offsets >> 18u) & 12u));
        materialAt = ((word >> 16u) << 5u) + materialOffset;
        if (hasMaterial)
            materialWord = materials.Load(materialAt + 4u);
        if (masked)
        {
            if (kind == 2u)
                lightMask = float((byteOf(s.material.w) >> 7u) & 1u);
            else if (character || kind == 0u)
                lightMask = INV_255 * float(materials.Load(materialAt + 24u) & 255u);
        }
    }
    float globalFade = rawView(globals.slot).Load<float>(globals.base + 492u);
    float desaturate = (materialWord & 4u) != 0u ? globalFade : 0.0f;

    // -------------------------------------------------------------- water
    float submerged = 0.0f;
    uint2 tiles = scene.Load2(sceneOffset + 900u);
    uint waterRows = waterTiles.Load(int3(min(tiles.x - 1u, pixel.x), min(tiles.y - 1u, pixel.y >> 4u), 0)).x;
    if ((waterRows & (1u << (pixel.y & 15u))) != 0u)
    {
        float level = frame[147u + bundle].x;
        if (!(level < -1.0f || level > -1.0f))
            level = frame[116u + bundle].w;
        float front = waterFront.Load(int3(pixel, 0)).x;
        float back = waterBack.Load(int3(pixel, 0)).x;
        float height = -1000.0f;
        if (back > 0.0f || front > 0.0f)
        {
            if (back > front)
                height = scene.Load<float>(sceneOffset + 880u);
            else
                height = mad(noDepth ? 0.0f : depthScale * (1.0f / mad(depthSlope, front, view48.y)), ray.z, -eye.z);
        }
        level = (height > -1000.0f || height < -1000.0f) ? height : level;
        submerged = max((eye.z - P.z) + level, asfloat(0x38d1b717u));
    }

    // -------------------------------------------------------------- medium
    float3 extinction;
    {
        float4 a = frame[115u + bundle];
        float3 b = frame[116u + bundle].xyz;
        uint mode = asuint(a.w);
        float3 absorb = a.xyz;
        float3 scatter = b;
        if ((mode & 8u) != 0u)
        {
            float4 outer, inner;
            transmissionRects(descriptorBase, bundle, outer, inner);
            float2 innerScale = 1.0f / inner.zw;
            float2 inInner = world.xy - inner.xy;
            float2 innerUV = inInner * innerScale;
            float2 outerUV = (world.xy - outer.xy) * (1.0f / outer.zw);
            innerUV.y = 1.0f - innerUV.y;
            outerUV.y = 1.0f - outerUV.y;
            float2 edge = saturate(abs(mad(inner.zw, -0.5f, inInner)) * (innerScale + innerScale));
            float t = hermite(saturate(asfloat(0x40a00001u) * (asfloat(0xbf4ccccdu) + max(edge.x, edge.y))));
            float4 a1 = absorbInner.SampleLevel(sampler0, innerUV, 0.0f);
            float4 a0 = absorbOuter.SampleLevel(sampler0, outerUV, 0.0f);
            float4 b1 = scatterInner.SampleLevel(sampler0, innerUV, 0.0f);
            float4 b0 = scatterOuter.SampleLevel(sampler0, outerUV, 0.0f);
            a1 = mad(t, a0 - a1, a1);
            b1 = mad(t, b0 - b1, b1);
            absorb = a1.xyz * a1.w;
            scatter = b1.xyz * b1.w;
        }
        if ((mode & 40u) == 40u)
        {
            absorb *= a.xyz;
            scatter *= b;
        }
        if ((mode & 16u) != 0u)
        {
            float4 c = frame[112u + bundle];
            absorb = lerp3(absorb, c.xyz, c.w);
            scatter = lerp3(scatter, frame[113u + bundle].xyz, c.w);
        }
        extinction = max(absorb, scatter);
    }

    // -------------------------------------------------------------- surface terms
    float3 diffuseColor;
    {
        float slice = max(0.0f, 15.0f * s.material.z);
        float below = floor(slice);
        float u = mad(s.material.x, 0.05859375f, 0.001953125f);
        float v = mad(s.material.y, 0.9375f, 0.03125f);
        float3 c0 = palette.SampleLevel(sampler1, float2(mad(0.0625f, below, u), v), 0.0f).xyz;
        float3 c1 = palette.SampleLevel(sampler1, float2(mad(0.0625f, 1.0f + below, u), v), 0.0f).xyz;
        diffuseColor = INV_PI * lerp3(c0, c1, slice - below);
    }

    float3 V = rsqrt(dot3(ray, ray)) * ray;    // away from the eye
    float VoN = dot3(V, N);
    float3 R = mad(N, -(VoN + VoN), V);
    float NoV = max(asfloat(0x38d1b717u), abs(VoN));
    float NoV2 = NoV * NoV;
    float F90 = saturate(mad(16.5f, F0.z, mad(16.5f, F0.x, 16.5f * F0.y)));

    float3 roughnessRange = scene.Load<float3>(sceneOffset + 1588u);
    float roughness = saturate((1.0f - s.gloss) + roughnessRange.x);
    roughness = mad(roughnessRange.z, roughnessRange.y - roughness, roughness);

#if COAT
    uint coatKind = uint(mad(s.extra, asfloat(0x3ffeffffu), INV_255));
    float coat = saturate(asfloat(0x40008102u) * mad(asfloat(0xbf008081u), float(coatKind), s.extra)) * (1.0f - s.layer);
    bool hasCoat = coat > 0.0f;
    float coatRoughness = s.coatRoughness;
    float coatF0 = coatKind != 0u ? asfloat(0x3da3d70au) : asfloat(0x3d23d70au);
    float3 Nc = s.coatNormal;
    float VoNc = dot3(V, Nc);
    float3 Rc = mad(Nc, -(VoNc + VoNc), V);
    float NoVc = min(max(-VoNc, asfloat(0x38d1b717u)), 1.0f);
    float NoVc2 = NoVc * NoVc;
    // The lobe that gets the traced reflection and the shadow lookups.
    bool pickCoat = false;
    if (hasCoat)
    {
        pickCoat = ditherNoise(corner, scene.Load(sceneOffset + 1520u) + 18u) < saturate(coat + coat);
        roughness = mad(max(roughness, coatRoughness) - roughness, coat, roughness);
        // The base seen from inside the coat.
        float c = sqrt(coatF0);
        float q = (1.0f + c) * (1.0f / (1.0f - c));
        float3 root = sqrt(F0);
        float3 f = saturate(mad(1.0f + q, root, 1.0f - q) / mad(1.0f - q, root, 1.0f + q));
        F0 = mad(mad(f, f, -F0), coat, F0);
    }
    float coatAlpha = max(asfloat(0x3a83126fu), coatRoughness * coatRoughness);
    float coatVisV = sqrt(mad(NoVc2, mad(-coatAlpha, coatAlpha, 1.0f), coatAlpha * coatAlpha));
    float coatLodScale = saturate(asfloat(0x3f8b2164u) * (asfloat(0xbda3d70au) + coatRoughness));
#else
    // Fuzz: share left to the diffuse term, asymmetry, strength.
    float fuzzBody = 1.0f;
    float fuzzG = 0.0f;
    float fuzzStrength = 0.0f;
    if (s.extra > 0.0f)
    {
        float amount = saturate((1.0f - s.layer) * s.extra);
        float part = asfloat(0x3e4ccccdu) * amount;
        float twice = saturate(amount + amount);
        float e = exp2((1.0f / max(asfloat(0x38d1b717u), part)) * mad(twice * twice, asfloat(0x3dbb208eu), asfloat(0xbdc4f9d9u)));
        fuzzG = asfloat(0x3f666666u) * saturate((amount - 0.5f) * 2.0f);
        fuzzStrength = part > 0.0f ? (0.25f * e) * mad(e, e, 3.0f) : 0.0f;
        fuzzBody = fuzzStrength > 0.0f ? mad(asfloat(0xbf19999au), twice, 1.0f) : 1.0f;
    }
    bool hasFuzz = fuzzStrength > 0.0f;
#endif
    float alpha = max(asfloat(0x3a83126fu), roughness * roughness);
    float visV = sqrt(mad(NoV2, mad(-alpha, alpha, 1.0f), alpha * alpha));
    float lodScale = saturate(asfloat(0x3f8b2164u) * (asfloat(0xbda3d70au) + roughness));

    if (submerged > 0.0f)
    {
#if COAT
        F0 = mad(wetReflectance(F0) - F0, 1.0f - coat, F0);
        coatF0 = wetReflectance(coatF0.xxx).x;
#else
        F0 = wetReflectance(F0);
#endif
    }

    // -------------------------------------------------------------- contact occlusion
    float occluder = max((s.stencil & 8u) != 0u ? 1.0f : 0.0f, occluderMask.Load(int3(pixel, 0)).x);
    float contactSun = 0.0f;
    float contactSky = 0.0f;
    float2 contactScale = rawView(globals.slot).Load<float2>(globals.base + 472u);
    if (!(contactScale.x <= 0.0f && contactScale.y <= 0.0f))
    {
        // Texels in gather order: (0,1), (1,1), (1,0), (0,0).
        uint4 texels = asuint(contactTexels.GatherRed(sampler0, viewSize.zw * (1.0f + corner)));
        if (((texels.x | texels.y | texels.z | texels.w) & 0xffc0u) != 0u)
        {
            uint2 last = uint2(viewSize.xy - 1.0f);
            uint2 even = pixel & 0xfffffffeu;
            uint2 p0 = min(last, even);
            uint2 p1 = min(last, even + 2u);
            float4 z = float4(contactDepth.Load(int3(p0.x, p1.y, 0)).x, contactDepth.Load(int3(p1, 0)).x,
                              contactDepth.Load(int3(p1.x, p0.y, 0)).x, contactDepth.Load(int3(p0, 0)).x);
            float2 f = 0.5f * float2(pixel & 1u);
            float2 g = 1.0f - f;
            float tolerance = 0.125f * max(asfloat(0x3727c5acu), linearDepth);
            bool4 same = abs(mad(depthScale, 1.0f / mad(depthSlope, z, view48.y), -linearDepth)) < tolerance;
            float4 weight = select(same, float4(g.x * f.y, f.x * f.y, f.x * g.y, g.x * g.y), 0.0f);
            float total = (weight.x + weight.y) + (weight.z + weight.w);
            float inverse = total > 0.0f ? 1.0f / total : 0.0f;
            float gap = saturate((asfloat(0x3c820821u) * dot(float4(texels & 63u), weight)) * inverse);
            float sun = saturate((asfloat(0x3d042108u) * dot(float4((texels >> 6u) & 31u), weight)) * inverse);
            float sky = saturate((asfloat(0x3d042108u) * dot(float4((texels >> 11u) & 31u), weight)) * inverse);
            float solid = 1.0f - gap;
            float2 shape = rawView(globals.slot).Load<float2>(globals.base + 484u);
            float narrow = asfloat(0x3e4ccccdu) + gap;
            float focus = mad(1.0f / (narrow * narrow), asfloat(0x3d23d70au), asfloat(0xbcea4a8cu)) - solid;
            contactSun = (contactScale.x * sun) * mad(shape.y, focus, solid);
            contactSky = contactScale.y * (solid * sky);
            if (contactSky > 0.0f || contactSun > 0.0f)
            {
                // Two drifting layers on one of three planes, by dither.
                float bent = exp2(mad(-shape.x, gap, -0.5f)) * world.z;
                float3 side = saturate((abs(N) - 0.5f) * 2.0f);
                float sideXY = side.x + side.y;
                float pick = (sideXY + side.z) * ditherNoise(corner, scene.Load(sceneOffset + 1520u));
                float4 layer = frame[118u + bundle];
                float x = layer.y * (pick < side.x ? world.y : world.x);
                float y = layer.y * ((pick < side.x || pick < sideXY) ? bent : world.y);
                float drift = asfloat(0x3cc391d1u) * scene.Load<float>(sceneOffset + 1544u);
                float2 warp = contactWarp.SampleLevel(sampler2, asfloat(0x3d99999au) * float2(x, y + drift), 0.0f).yz;
                float lod = max(0.0f, log2(mad(frame[172u + bundle].w * gap, layer.w, 1.0f)));
                float l0 = contactLayer.SampleLevel(sampler2, float2(((x + 0.5f) - drift) - warp.x, (y + 0.5f) - warp.y), lod).z;
                float l1 = contactLayer.SampleLevel(sampler2, float2((x + drift) + warp.x, y + warp.y), lod).z;
                float cover = frame[117u + bundle].w * ((l0 + l1) * 0.5f);
                contactSun *= cover;
                contactSky *= cover;
            }
        }
    }

    // -------------------------------------------------------------- light sums
    float3 sumMedium = 0.0f;
    float3 sumDiffuse = 0.0f;
    float3 sumSpecular = 0.0f;
    if (contactSun > 0.0f)
    {
        float scale = sunScale.Load<float>(84u + SUN_SCALE_OFFSET(offsets));
        uint sunOffset = SUN_OFFSET(offsets);
        float3 down = sunData.Load<float3>(sunOffset + 272u);
        float3 color = sunData.Load<float3>(sunOffset + 300u);
        float3 fade = sunFade.SampleLevel(sampler0, exp2(0.25f * log2(asfloat(0x3903126fu) * world.z)), 0.0f).xyz;
        float facing = saturate(mad(down.z, N.z, mad(-down.x, N.x, -down.y * N.y)));
        float side = 1.0f - abs(down.z);
        float side2 = side * side;
        float mirror = mad(asfloat(0x3f7ae148u) * side, side2 * side2, asfloat(0x3ca3d70au));
        sumDiffuse = ((scale * color) * fade) * (mirror * ((INV_PI * contactSun) * facing));
    }

    uint2 cluster = pixel >> 3u;
    uint range = clusterWords.Load(int4(cluster, 0, 0)).x;
    if (range != 0xffffffffu)
    {
        uint firstWord = WaveActiveMin(range & 65535u);
        uint lastWord = WaveActiveMax(range >> 16u);
        // Form 0's watchdog gives the wave up after 128 words.
        if (firstWord <= lastWord && lastWord - firstWord >= 128u)
        {
            discard;
            return;
        }
        uint lightOffset = (offsets >> 28u) & 12u;
        [loop] for (uint word = firstWord; word <= lastWord; ++word)
        {
            uint mine = clusterWords.Load(int4(cluster, word + 1u, 0)).x;
            [loop] for (uint bits = WaveActiveBitOr(mine); bits != 0u; bits &= bits - 1u)
            {
                uint bit = firstbitlow(bits);
                if (((mine >> bit) & 1u) == 0u)
                    continue;
                uint index = (word << 5u) + bit;
                uint record = (index << 9u) + lightOffset;
                uint4 r0 = lights.Load4(record);
                uint4 r16 = lights.Load4(record + 16u);
                uint4 r32 = lights.Load4(record + 32u);
                uint4 r48 = lights.Load4(record + 48u);
                uint flags = r16.z;

                // The surfaces this light is for.
                bool general = (flags & (1u << 17u)) == 0u;
                if (!(general || character) || ((flags & (1u << 26u)) != 0u && (character || !general)))
                    continue;

                uint type = flags >> 30u;
                Light l;
                l.toLight = asfloat(r0.xyz) - P;
                l.axisZ = unitOf(float3(lowHalf(r16.y), highHalf(r16.y), lowHalf(r16.z)));
                l.radius = lowHalf(r32.w);
                l.extent = highHalf(r32.w);
                float distance2 = dot3(l.toLight, l.toLight);
                float reach2 = distance2;
                float3 axis = 0.0f;
                float3 core = 0.0f;
                float3 nearest = 0.0f;
                if (type == 2u)
                {
                    // A capsule's nearest point stands in for its centre.
                    axis = l.extent * l.axisZ;
                    core = mad(axis, -0.5f, l.toLight);
                    float b = -dot3(axis, core);
                    nearest = mad(axis, saturate(b == 0.0f ? 0.0f : b * (1.0f / dot3(axis, axis))), core);
                    reach2 = dot3(nearest, nearest);
                }
                float ratio = lowHalf(r0.w) * reach2;
                float window = saturate(mad(-ratio, ratio, 1.0f));
                float attenuation = (window * window) * saturate(mad(lowHalf(r48.w), reach2, asfloat(r48.z)));
                if (!(attenuation > 0.0f))
                    continue;

                // ---------------------------------------------- shape of the light
                uint4 r64 = lights.Load4(record + 64u);
                uint4 r80 = lights.Load4(record + 80u);
                l.axisY = unitOf(float3(lowHalf(r32.x), highHalf(r32.x), lowHalf(r32.y)));
                l.axisX = cross(l.axisZ, l.axisY);
                l.along = dot3(l.axisZ, l.toLight);
                float3 L = l.toLight * rsqrt(max(distance2, FLT_TINY));
                float3 Ld = L;                  // direction of the diffuse term
                float3 shifted = l.toLight;     // spot: from the lens
                float lift = 0.0f;
                float2 across = 0.0f;           // rectangle: surface in its plane
                float falloff;
                float diffuse = 1.0f;
                float behind = 1.0f;
                if (type == 1u)
                {
                    float lens = INV_255 * float(r64.x >> 24u);
                    float ahead = -l.along;
                    shifted = mad(l.axisZ, lens, l.toLight);
                    lift = ahead - lens;
                    float shifted2 = dot3(shifted, shifted);
                    float radius2 = l.radius * l.radius;
                    falloff = radius2 == 0.0f ? 0.0f : radius2 * (1.0f / (radius2 + shifted2));
                    float clip = lightClip.Load<float>((index << 3u) + ((offsets >> 26u) & 12u));
                    float cone = saturate(mad(saturate(-dot3(l.axisZ, L)), lowHalf(r16.w), highHalf(r16.w)));
                    float cone2 = cone * cone;
                    float shape = cone * mad(cone2 * cone2, mad(-2.0f, cone2, 3.0f), cone - cone2);
                    float far = saturate(max(0.0f, ahead - highHalf(r80.w)) * lowHalf(r80.w));
                    float widen = mad(lowHalf(r64.y) - highHalf(r64.y), hermite(far), highHalf(r64.y));
                    float3 aside = mad(l.axisZ, l.along, -l.toLight);
                    float rim = 1.0f - hermite(saturate(widen * sqrt(dot3(aside, aside))));
                    attenuation *= ahead <= clip ? shape * rim : 0.0f;
                    Ld = shifted * rsqrt(max(shifted2, FLT_TINY));
                }
                else if (type == 3u)
                {
                    if (!(l.along < 0.0f))
                        continue;
                    across = -float2(dot3(l.axisX, l.toLight), dot3(l.axisY, l.toLight));
                    // Barn doors.
                    float3 a = mad(l.axisY, across.y >= 0.0f ? -l.radius : l.radius, mad(l.axisX, -across.x, -l.toLight));
                    float3 b = mad(l.axisX, across.x >= 0.0f ? -l.extent : l.extent, mad(l.axisY, -across.y, -l.toLight));
                    float ca = dot3(l.axisY, unitOf(a));
                    float cb = dot3(l.axisX, unitOf(b));
                    float doorA = saturate(mad(across.y >= 0.0f ? -ca : ca, lowHalf(r16.w), highHalf(r16.w)));
                    float doorB = saturate(mad(across.x >= 0.0f ? -cb : cb, lowHalf(r32.z), highHalf(r32.z)));
                    attenuation *= hermite(doorA) * hermite(doorB);
                    if (!(attenuation > 0.0f))
                        continue;
                    // Solid angle of the four corners.
                    float3 y = l.axisY * l.radius;
                    float3 x = l.axisX * l.extent;
                    float3 n0 = unitOf((l.toLight - y) - x);
                    float3 n1 = unitOf((y - x) + l.toLight);
                    float3 n2 = unitOf(x + (y + l.toLight));
                    float3 n3 = unitOf(l.toLight - (y - x));
                    float3 e01 = unitOf(cross(n0, n1));
                    float3 e12 = unitOf(cross(n1, n2));
                    float3 e23 = unitOf(cross(n2, n3));
                    float3 e30 = unitOf(cross(n3, n0));
                    falloff = max(0.0f, (((asfloat(0xc0c90fdbu) + edgeAngle(dot3(e01, e12))) + edgeAngle(dot3(e12, e23)))
                                         + edgeAngle(dot3(e23, e30))) + edgeAngle(dot3(e30, e01)));
                    float4 corners = float4(dot3(N, n0), dot3(N, n1), dot3(N, n2), dot3(N, n3));
                    float4 lit = saturate(corners);
                    diffuse = asfloat(0x3d22f983u) * mad(4.0f, saturate(dot3(N, L)), ((lit.x + lit.y) + lit.z) + lit.w);
#if !COAT
                    float4 dark = saturate(-corners);
                    behind = asfloat(0x3da2f983u) * (((dark.x + dark.y) + dark.z) + dark.w);
#endif
                }
                else
                {
                    float radius2 = l.radius * l.radius;
                    falloff = radius2 == 0.0f ? 0.0f : radius2 * (1.0f / reach2);
                    if (type == 2u)
                        Ld = nearest * rsqrt(max(reach2, FLT_TINY));
                }
                float strength = asfloat(r80.z) * falloff;
                if (!(strength * attenuation > 0.0f))
                    continue;

                // ---------------------------------------------- visibility
                float visible = 1.0f;
                if (masked)
                {
                    visible = (flags & (1u << 22u)) != 0u ? lightMask : 1.0f;
                    visible = (flags & (1u << 23u)) != 0u ? 1.0f - lightMask : visible;
                }
                visible = (flags & (1u << 20u)) != 0u ? visible * occluder : visible;
                visible = (flags & (1u << 21u)) != 0u ? visible * (1.0f - occluder) : visible;
                if ((flags & (1u << 24u)) != 0u)
                {
                    float kept = clipPlanes(l.toLight, record, r48.w >> 24u);
                    visible *= (flags & (1u << 27u)) != 0u ? 1.0f - kept : kept;
                }
                if (!(visible > 0.0f))
                    continue;
                float2 r96 = lights.Load<float2>(record + 96u);
                uint tile = r80.y & 511u;
                if (tile != 511u)
                    visible *= mad(INV_255 * (shadowTile(tile, pixel, offsets, globals) - 1.0f), float(asuint(r96.x) >> 24u), 1.0f);
                attenuation *= visible;
                strength *= attenuation;
                if (!(strength > 0.0f))
                    continue;

                // ---------------------------------------------- lobes
                float a = alpha;
                float av = visV;
                float ar = roughness;
                float lobeLod = lodScale;
                float soften = INV_255 * float(r64.w >> 24u);
#if COAT
                float ac = coatAlpha;
                float acv = coatVisV;
                float acr = coatRoughness;
                float coatLod = coatLodScale;
#endif
                if (soften > 0.0f)
                {
                    ar = mad(soften, 1.0f - roughness, roughness);
                    a = max(asfloat(0x3a83126fu), ar * ar);
                    av = sqrt(mad(NoV2, mad(-a, a, 1.0f), a * a));
                    lobeLod = saturate(asfloat(0x3f8b2164u) * (asfloat(0xbda3d70au) + ar));
#if COAT
                    acr = mad(soften, 1.0f - coatRoughness, coatRoughness);
                    ac = max(asfloat(0x3a83126fu), acr * acr);
                    acv = sqrt(mad(NoVc2, mad(-ac, ac, 1.0f), ac * ac));
                    coatLod = saturate(asfloat(0x3f8b2164u) * (asfloat(0xbda3d70au) + acr));
#endif
                }
                if (type != 3u)
                {
                    float cosine = dot3(N, type == 2u ? Ld : L);
                    float root = sqrt(abs(cosine));
                    float size = sqrt(saturate(mad(rsqrt(falloff), asfloat(0x3c257eb5u), asfloat(0xbc257eb5u))));
                    float2 area = areaTable.SampleLevel(sampler0, float2(mad(cosine < 0.0f ? -root : root, 0.5f, 0.5f), size), 0.0f).xy;
                    diffuse = area.x;
                    behind = area.y;
                }
                diffuse *= strength;
                behind *= strength;

                Lobe lobe;
#if COAT
                Lobe coatLobe = (Lobe)0;
#else
                float3 fuzzDir = L;
                float fuzzBend = saturate(mad(dot3(l.axisZ, V), asfloat(0x3f8ccccdu), asfloat(0x3e4ccccdu)));
#endif
                if (type == 1u)
                {
                    float along = dot3(l.axisZ, shifted);
                    lobe = spotLobe(l, shifted, along, R);
#if COAT
                    if (hasCoat)
                        coatLobe = spotLobe(l, shifted, along, Rc);
#else
                    if (hasFuzz)
                    {
                        float3 hit = onPlane(l, shifted, lift, V, fuzzBend);
                        float3 at = mad(hit, saturate(l.radius * rsqrt(dot3(hit, hit))), shifted);
                        float at2 = dot3(at, at);
                        fuzzDir = at2 > asfloat(0x38d1b717u) ? at * rsqrt(max(at2, FLT_TINY)) : L;
                    }
#endif
                }
                else if (type == 3u)
                {
                    lobe = rectangleLobe(l, R);
                    attenuation *= saturate(-dot3(l.axisZ, lobe.dir));
#if COAT
                    if (hasCoat)
                        coatLobe = rectangleLobe(l, Rc);
#else
                    if (hasFuzz)
                        fuzzDir = unitOf(onRectangle(l, onPlane(l, l.toLight, l.along, V, fuzzBend)));
#endif
                }
                else if (type == 2u)
                {
                    lobe = capsuleLobe(l, core, axis, Ld, R, a);
#if COAT
                    if (hasCoat)
                        coatLobe = capsuleLobe(l, core, axis, Ld, Rc, ac);
#else
                    if (hasFuzz)
                        fuzzDir = unitOf(onSphere(onCapsule(l, core, axis, -V), -V, l.radius, 0.0f));
#endif
                }
                else
                {
                    lobe = sphereLobe(l, L, R);
#if COAT
                    if (hasCoat)
                        coatLobe = sphereLobe(l, L, Rc);
#else
                    if (hasFuzz)
                        fuzzDir = unitOf(onSphere(l.toLight, -V, l.radius, 0.0f));
#endif
                }

                // ---------------------------------------------- cookie and shadow map
                uint cookieSlot = r48.x & 0x00ffffffu;
                uint shadowSlot = r64.w & 0x00ffffffu;
                float3 cookie = 1.0f;
                float3 shadowDiffuse = 1.0f;
                float3 shadowSpecular = 1.0f;
                if ((cookieSlot | shadowSlot) != 0u)
                {
                    float mips = float((r16.x >> 18u) & 15u);
                    float mapLod = lobeLod;
#if COAT
                    mapLod = pickCoat ? coatLod : lobeLod;
#endif
                    if (type == 1u)
                    {
                        uint sharpen = scene.Load(sceneOffset + 2044u);
                        float root = sqrt(mapLod);
                        mapLod = mad(saturate(mad(l.radius, highHalf(sharpen), lowHalf(sharpen))), mapLod - root, root);
                    }
                    mapLod *= mips;
                    if ((type & 1u) != 0u)
                    {
                        uint3 r112 = lights.Load3(record + 112u);
                        float2 cookieAt;
                        float2 mapAt;
                        float mapWide;
                        if (type == 1u)
                        {
                            float toPlane = lowHalf(r32.z) * (1.0f / (highHalf(r32.z) * dot3(l.axisZ, L)));
                            cookieAt = float2(dot3(l.axisX, L), dot3(l.axisY, L)) * toPlane;
                            mapAt = -float2(dot3(l.axisX, shifted), dot3(l.axisY, shifted)) * (1.0f / (1.0f + lift));
                            mapWide = lift * lowHalf(r80.x);
                        }
                        else
                        {
                            mapAt = across * (1.0f / (1.0f - l.along));
                            cookieAt = float2(highHalf(r80.x), lowHalf(r80.x)) * mapAt;
                            mapWide = (-0.5f * l.along) * (highHalf(r80.x) + lowHalf(r80.x));
                        }
                        if (cookieSlot != 0u)
                        {
                            cookieAt = float2(mad(0.5f * lowHalf(r112.x), cookieAt.x, 0.5f), mad(-0.5f * highHalf(r112.x), cookieAt.y, 0.5f));
                            if (type == 1u)
                                cookie = flatView(cookieSlot).SampleLevel(sampler3, cookieAt, 0.0f).xyz;
                            else
                                cookie = flatView(cookieSlot).SampleLevel(sampler0, cookieAt, 0.0f).xyz;
                        }
                        if (shadowSlot != 0u)
                        {
                            float3 hit = lobe.hit;
#if COAT
                            hit = pickCoat ? coatLobe.hit : hit;
#endif
                            float2 mapScale = float2(lowHalf(r112.y), -highHalf(r112.y));
                            float2 mapOffset = float2(lowHalf(r112.z), highHalf(r112.z));
                            float2 lobeAt = float2(dot3(l.axisX, hit), dot3(l.axisY, hit));
                            shadowDiffuse = flatView(shadowSlot).SampleLevel(sampler1, mad(mapScale, mapAt, mapOffset), mips * saturate(mapWide)).xyz;
                            shadowSpecular = flatView(shadowSlot).SampleLevel(sampler1, mad(mapScale, lobeAt, mapOffset), mapLod).xyz;
                        }
                    }
                    else
                    {
                        float3 middle = L;
                        if (type == 2u)
                            middle = lerp3(nearest, l.toLight, INV_255 * float(r48.x >> 24u));
                        float3 direction = cubeDirection(l, middle);
                        if (cookieSlot != 0u)
                            cookie = cubeView(cookieSlot).SampleLevel(sampler0, direction, 0.0f).xyz;
                        if (shadowSlot != 0u)
                        {
                            Lobe seen = lobe;
                            float seenRoughness = ar;
#if COAT
                            if (pickCoat)
                            {
                                seen = coatLobe;
                                seenRoughness = acr;
                            }
#endif
                            shadowDiffuse = cubeView(shadowSlot).SampleLevel(sampler2, direction, 40.0f * l.radius).xyz;
                            shadowSpecular = cubeView(shadowSlot).SampleLevel(sampler2, lobeCubeDirection(l, seen, seenRoughness), mapLod).xyz;
                        }
                    }
                }

                // ---------------------------------------------- colour
                float4 color = lightColors.Load<float4>(((r16.x & 511u) << 4u) + ((offsets >> 24u) & 12u));
                float3 tint = color.xyz * color.w;
                float mediumScale = f16tof32((r64.z << 5u) & 32736u);
                if (cookieSlot != 0u)
                {
                    uint add = r64.x & 0x00ffffffu;
                    if (add != 0u)
                        cookie = saturate(mad(INV_255, float3(add & 255u, (add >> 8u) & 255u, add >> 16u), 1.0f - cookie.y)) * cookie.x;
                    cookie = lerp3(cookie, float3(1.0f, 1.0f, 1.0f), saturate(mad(lowHalf(r48.y), reach2, r96.y)));
                    mediumScale *= asfloat(0x3eaaaaabu) * ((cookie.x + cookie.y) + cookie.z);
                    tint *= cookie;
                }
                if ((flags & (1u << 18u)) != 0u)
                {
                    float down = max(-L.z, 0.0f);
                    tint *= ((down * down) * down) * exp2((asfloat(0xbfb8aa3bu) * extinction) * sqrt(distance2));
                }
                float shadowAmount = INV_255 * float((r80.y >> 9u) & 255u);
                float3 tintDiffuse = tint * mad(shadowAmount, shadowDiffuse - 1.0f, 1.0f);
#if COAT
                // The map was read for one lobe. It counts less for the other
                // the further apart the two roughnesses are.
                float apart = shadowSlot != 0u ? saturate(10.0f * (asfloat(0xbdcccccdu) + abs(acr - ar))) : 0.0f;
                float3 missing = 1.0f - shadowSpecular;
                float3 tintCoat = tint * mad(pickCoat ? 0.0f : apart, missing, shadowSpecular);
                float3 tintSpecular = tint * mad(pickCoat ? apart : 0.0f, missing, shadowSpecular);
                tintCoat = lerp3(tintCoat, luma(tintCoat).xxx, desaturate);
#else
                float3 tintSpecular = tint * shadowSpecular;
#endif
                tintSpecular = lerp3(tintSpecular, luma(tintSpecular).xxx, desaturate);

                // ---------------------------------------------- reflection
                float NoLd = saturate(dot3(N, Ld));
                float LoHd = saturate(dot3(Ld, unitOf(Ld - V)));
                float fv = fifth(1.0f - NoV);
                float fl = fifth(1.0f - NoLd);
                float retro = (LoHd * LoHd) * (a + a);
                float level = mad(a, 0.5f, -1.0f);
#if !COAT
                level = fuzzStrength == 0.0f ? level : -0.5f;
#endif
                float body = mad(fl, level, 1.0f) * mad(level, fv, 1.0f);
                float lambert = mad(asfloat(0xbddc2d7du), a, INV_PI) * mad(mad((retro - 1.0f) * fv, fl, fl + fv), retro, body);

                float3 H = unitOf(lobe.dir - V);
                float NoL = saturate(dot3(N, lobe.dir));
                float NoH = saturate(dot3(N, H));
                float VoH = saturate(dot3(lobe.dir, H));
                float size = highHalf(r64.z) * lobe.inverse;
                float gloss = specularShape(a, NoV, NoL, NoH, VoH, av, size);
                // Fitted share of light that leaves after several bounces.
                float fitA = mad(mad(a, asfloat(0x3f3bc212u), asfloat(0xc02784cbu)), a, asfloat(0x403168f1u));
                fitA = mad(fitA, a, asfloat(0xbe4fa051u));
                float fitL = mad(mad(NoL, asfloat(0x4090924fu), asfloat(0xc15b4140u)), NoL, asfloat(0x417e370du));
                fitL = mad(mad(fitL, NoL, asfloat(0xc111d1a2u)), NoL, asfloat(0x404615a0u));
                float again = 1.0f / mad(((asfloat(0xbfbacd9fu) * a) * fitA) * NoL, fitL, 1.0f) - 1.0f;

                float3 F = mad(fifth(1.0f - VoH), F90 - F0, F0);
                float3 through = 1.0f - F;
                float3 specular = ((F * tintSpecular) * gloss) * mad(again, F0, 1.0f);
                float medium = (color.w * diffuse) * mediumScale;
#if COAT
                if (hasCoat)
                {
                    float3 Hc = unitOf(coatLobe.dir - V);
                    float VoHc = saturate(dot3(coatLobe.dir, Hc));
                    float Fc = mad(fifth(1.0f - VoHc), 1.0f - coatF0, coatF0) * coat;
                    float glossCoat = specularShape(ac, NoVc, saturate(dot3(Nc, coatLobe.dir)), saturate(dot3(Nc, Hc)), VoHc, acv, size);
                    float under = 1.0f - Fc;
                    through *= under;
                    specular = mad((glossCoat * Fc) * mad(again, coatF0, 1.0f), tintCoat, specular * under);
                }
                sumMedium = mad(diffuseColor * through, medium, sumMedium);
                sumDiffuse = mad((lambert * diffuse) * through, tintDiffuse, sumDiffuse);
#else
                float fuzz = 0.0f;
                if (hasFuzz)
                {
                    float phase = 1.0f / exp2(1.5f * log2(mad(fuzzG + fuzzG, -dot3(V, fuzzDir), mad(fuzzG, fuzzG, 1.0f))));
                    fuzz = ((INV_PI * fuzzStrength) * mad(asfloat(0xbf6ba0d0u), fuzzG, 1.0f)) * body;
                    fuzz *= mad(mad(-fuzzG, fuzzG, 1.0f), phase, 2.0f);
                    fuzz *= float((r48.w >> 16u) & 255u) * (INV_255 * behind);
                }
                sumMedium = mad((fuzzBody * diffuseColor) * through, medium, sumMedium);
                sumDiffuse = mad(mad(through, (lambert * fuzzBody) * diffuse, fuzz), tintDiffuse, sumDiffuse);
#endif
                sumSpecular = mad(specular, (lobe.inverse * lobe.inverse) * attenuation, sumSpecular);
            }
        }
    }

    // -------------------------------------------------------------- surroundings
    float2 exposure = exposureData.Load<float2>(EXPOSURE_OFFSET(offsets));
    float3 split = splitSum.SampleLevel(sampler1, float2(NoV, roughness), 0.0f).xyz;
    float3 irradiance = indirectDiffuse.SampleLevel(sampler0, uv, 0.0f).xyz;
    float3 mirrored = mad(split.x, F90 - F0, split.y * F0);
    float3 boost = mad(1.0f / split.y - 1.0f, F0, 1.0f);
    float3 surroundDiffuse = exposure.x * (((1.0f - mirrored) * split.z) * irradiance);
    float3 traced;
#if COAT
    if (pickCoat)
        traced = tracedB.SampleLevel(sampler4, uv, 0.0f).xyz;
    else
#endif
        traced = tracedA.SampleLevel(sampler4, uv, 0.0f).xyz;
    traced *= exposure.x;
    float3 surroundSpecular = (boost * mirrored) * lerp3(traced, luma(traced).xxx, desaturate);
#if COAT
    if (hasCoat)
    {
        float2 coatSplit = splitSum.SampleLevel(sampler1, float2(NoVc, coatRoughness), 0.0f).xy;
        float coatMirror = mad(coatSplit.x, 1.0f - coatF0, coatSplit.y * coatF0) * coat;
        if (pickCoat)
            traced = tracedA.SampleLevel(sampler4, uv, 0.0f).xyz;
        else
            traced = tracedB.SampleLevel(sampler4, uv, 0.0f).xyz;
        traced *= exposure.x;
        traced = lerp3(traced, luma(traced).xxx, desaturate);
        float under = 1.0f - coatMirror;
        surroundSpecular = mad(mad(1.0f / coatSplit.y - 1.0f, coatF0, 1.0f) * coatMirror, traced, surroundSpecular * under);
        surroundDiffuse *= under;
    }
#endif

    if (character || (materialWord & 2u) != 0u)
    {
        uint rimOffset = (offsets >> 2u) & 12u;
        float4 a = rimData.Load<float4>(rimOffset + 144u);
        float3 b = rimData.Load<float3>(rimOffset + 164u);
        float gain = rimData.Load<float>(rimOffset + 24u);
        float3 color = rimData.Load<float3>(rimOffset);
        float edge = a.w == 0.0f ? 1.0f : exp2(a.w * log2(saturate(1.0f - NoV)));
        float distant = saturate(linearDepth == 0.0f ? 0.0f : linearDepth * (1.0f / a.x));
        float rim = (saturate(b.z + N.z) * mad(a.z - a.y, distant, a.y)) * mad(b.y - b.x, edge, b.x);
        float3 more = color * (gain * rim);
        surroundSpecular = mad(more, surroundSpecular, surroundSpecular);
        surroundDiffuse = mad(more, surroundDiffuse, surroundDiffuse);
    }

    float3 totalSpecular = surroundSpecular + sumSpecular;
    float3 totalDiffuse = mad(surroundDiffuse, contactSky, surroundDiffuse + sumDiffuse);
    float occlusionStrength = occlusionData.Load<float>(552u + OCCLUSION_OFFSET(offsets));
    if (!(occlusionStrength <= 0.0f || kind == 6u))
    {
        uint2 size = rawView(globals.slot).Load2(globals.base + 528u);
        float3 texel = bentNormals.Load(int3(uint2(float2(size) * uv), 0)).xyz;
        totalSpecular *= specularOcclusion(texel, N, R, roughness, occlusionStrength, globals);
    }
    totalSpecular += sumMedium + storedLight(int3(pixel, 0), exposure.x);

    if (hasMaterial)
    {
        float amount = (1.0f - globalFade) * (INV_255 * float(materialWord >> 24u));
        if (amount != 0.0f)
        {
            float phase = materials.Load<float>(materialAt + 20u);
            float3 glow = rawView(globals.slot).Load<float3>(globals.base + ((14u + ((materialWord >> 2u) & 14u)) << 4u));
            float4 wave = rawView(globals.slot).Load<float4>(globals.base + 176u);
            float3 fade = rawView(globals.slot).Load<float3>(globals.base + 208u);
            float distant = mad(fade.x, linearDepth, fade.y);
            float turn = asfloat(0x3e22f983u) * mad(wave.x, scene.Load<float>(sceneOffset + 1544u), phase + world.x);
            turn -= trunc(turn);
            float swing = abs(sin((turn - round(turn)) * asfloat(0x40c90fdbu)));
            float pulse = swing * (1.0f / max(asfloat(0x3c23d70au), mad(swing, 1.0f - fade.z, fade.z)));
            float base = max(asfloat(0x3e4ccccdu), luma(totalDiffuse));
            totalSpecular = mad(wave.w * (((glow * amount) * pulse) * saturate(hermite(distant))), base, totalSpecular);
        }
    }

    float share = rawView(globals.slot).Load<float>(globals.base + 64u);
    totalSpecular *= exposure.y;
    totalDiffuse = exposure.y * lerp3(totalDiffuse, luma(totalDiffuse).xxx, desaturate);
    o0 = float4(mad(totalDiffuse, s.material.xyz, totalSpecular), luma(mad(share, totalDiffuse, totalSpecular)));
    o1 = packIrradiance(totalDiffuse);
}
