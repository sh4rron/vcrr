// What DLSS wants to know of a picture to take the noise out of its rays, made of the engine's own targets (src/render/rr.rs).
// From VCRR's crates/vcrr-gpu/src/rr/convert.rs and rrdecode.rs, parts of them after upstream v0.6.3 and NEAT v0.2.0 (GPL-3.0-or-later).
//
//   dxc -T cs_6_0 -E main -Fo guides.dxil guides.hlsl
//
// EnvBRDFApprox2 is the one NVIDIA's guide for it gives (after Ray Tracing Gems, chapter 32).
#define VCRR_SKY_HIT 64.0
#define VCRR_ROUGH_CUTOFF 0.48
#define VCRR_FADE_START 0.36
// Between these the engine itself goes from tracing every pixel to tracing none (its High quality; see TRACED_REACH in rr.rs).
#define VCRR_TRACED_CUTOFF 0.75
#define VCRR_TRACED_START 0.5
#define VCRR_MIN_HIT 0.12
#define VCRR_DEPTH_EDGE 0.04
#define VCRR_DEPTH_EDGE_MIN 0.08
#define SKIP_HIT (1u << 6)
#define ROUGH_IN_NORMAL (1u << 7)
#define FIREFLY_BIAS_FIX (1u << 8)
#define TRACED_REACH (1u << 9)
#define RAW_RAYS (1u << 11)

// How rough a surface may be to have its distance whole (x), and at all (y). Set at the start of `main`.
static float2 vcrr_reach = float2(VCRR_FADE_START, VCRR_ROUGH_CUTOFF);

float vcrr_valid(float value, float fallback)
{
    return isfinite(value) && value >= 0.0 ? value : fallback;
}

float3 vcrr_valid3(float3 v)
{
    return float3(vcrr_valid(v.x, 0.0), vcrr_valid(v.y, 0.0), vcrr_valid(v.z, 0.0));
}

float vcrr_linear_depth(float d, bool inverted, float near_plane, float far_plane)
{
    float rz = inverted ? d : 1.0 - d;
    if (!(rz > 1e-6) || !isfinite(rz))
        return 0.0;
    return (near_plane * far_plane) / (near_plane + rz * (far_plane - near_plane));
}

// The hit distance at `id` of a `size` scene of roughness `rough` (see `crate::rrdecode`).
float vcrr_hit_distance(Texture2D<float> hit_tex, Texture2D<float> depth_tex, uint2 id, uint2 size, uint2 hit_size,
    float rough, bool has_hit, bool has_depth, bool inverted, float near_plane, float far_plane)
{
    float hit = VCRR_SKY_HIT;
    if (!has_hit || !(rough < vcrr_reach.y) || hit_size.x == 0u || hit_size.y == 0u)
        return hit;
    int2 hit_max = int2(int(hit_size.x) - 1, int(hit_size.y) - 1);
    int2 full_max = int2(int(size.x) - 1, int(size.y) - 1);
    float2 uv = (float2(id) + 0.5) / float2(size);
    int2 hc = clamp(int2(floor(uv * float2(hit_size))), int2(0, 0), hit_max);
    float zc = has_depth ? vcrr_linear_depth(depth_tex[id], inverted, near_plane, far_plane) : 0.0;
    float eps = zc > 0.0 ? max(zc * VCRR_DEPTH_EDGE, VCRR_DEPTH_EDGE_MIN) : 1e9;
    float inv_sum = 0.0;
    float w_sum = 0.0;
    [unroll] for (int dy = -2; dy <= 2; ++dy)
    {
        [unroll] for (int dx = -2; dx <= 2; ++dx)
        {
            int2 q = clamp(hc + int2(dx, dy), int2(0, 0), hit_max);
            float raw = hit_tex.Load(int3(q, 0));
            float d = abs(raw);
            if (!isfinite(raw) || d <= 0.001)
                continue;
            float w = (dx == 0 && dy == 0) ? 3.0 : 1.0 / (1.0 + 0.5 * float(dx * dx + dy * dy));
            if (has_depth && zc > 0.0 && (dx != 0 || dy != 0))
            {
                int2 dq = clamp(int2(((2u * uint2(q) + 1u) * size - 1u) / (2u * hit_size)), int2(0, 0), full_max);
                float zq = vcrr_linear_depth(depth_tex.Load(int3(dq, 0)), inverted, near_plane, far_plane);
                if (zq <= 0.0 || abs(zq - zc) > eps)
                    continue;
            }
            inv_sum += w / clamp(d, VCRR_MIN_HIT, VCRR_SKY_HIT);
            w_sum += w;
        }
    }
    if (inv_sum > 0.0)
        hit = lerp(VCRR_SKY_HIT, clamp(w_sum / inv_sum, VCRR_MIN_HIT, VCRR_SKY_HIT),
            saturate((vcrr_reach.y - rough) / (vcrr_reach.y - vcrr_reach.x)));
    return hit;
}

// `vcrr_hit_distance` of a scene with two texels to one of the snapshot each way (keep the two alike).
// The texels it reads around the pixels of an 8x8 group are 8x8 in all: each thread reads one for the group.
groupshared float2 vcrr_taps[64]; // the hit distance (0: does not count) and the linear depth there
groupshared uint vcrr_glossy; // whether a pixel of the group takes them

float2 vcrr_tap(Texture2D<float> hit_tex, Texture2D<float> depth_tex, int2 q, uint2 hit_size,
    bool has_depth, bool inverted, float near_plane, float far_plane)
{
    q = clamp(q, int2(0, 0), int2(int(hit_size.x) - 1, int(hit_size.y) - 1));
    float raw = hit_tex.Load(int3(q, 0));
    float d = abs(raw);
    float z = 0.0;
    [branch] if (has_depth)
        z = vcrr_linear_depth(depth_tex.Load(int3(2 * q, 0)), inverted, near_plane, far_plane);
    return float2(!isfinite(raw) || d <= 0.001 ? 0.0 : d, z);
}

// The hit distance of the pixel at `at` in its group, `zc` its linear depth.
float vcrr_hit_shared(uint2 at, float zc, float rough, bool has_depth)
{
    float hit = VCRR_SKY_HIT;
    if (!(rough < vcrr_reach.y))
        return hit;
    int2 hc = int2(at / 2u) + 2;
    bool edges = has_depth && zc > 0.0;
    float eps = zc > 0.0 ? max(zc * VCRR_DEPTH_EDGE, VCRR_DEPTH_EDGE_MIN) : 1e9;
    float inv_sum = 0.0;
    float w_sum = 0.0;
    [unroll] for (int dy = -2; dy <= 2; ++dy)
    {
        [unroll] for (int dx = -2; dx <= 2; ++dx)
        {
            float2 tap = vcrr_taps[(hc.y + dy) * 8 + hc.x + dx];
            bool centre = dx == 0 && dy == 0;
            float w = centre ? 3.0 : 1.0 / (1.0 + 0.5 * float(dx * dx + dy * dy));
            bool other = !centre && edges && (tap.y <= 0.0 || abs(tap.y - zc) > eps);
            w = tap.x == 0.0 || other ? 0.0 : w;
            inv_sum += w / clamp(tap.x, VCRR_MIN_HIT, VCRR_SKY_HIT);
            w_sum += w;
        }
    }
    if (inv_sum > 0.0)
        hit = lerp(VCRR_SKY_HIT, clamp(w_sum / inv_sum, VCRR_MIN_HIT, VCRR_SKY_HIT),
            saturate((vcrr_reach.y - rough) / (vcrr_reach.y - vcrr_reach.x)));
    return hit;
}

cbuffer Constants : register(b0) {
    uint width;
    uint height;
    float nov;
    uint camera;
    float3 right;
    float scale_x;
    float3 up;
    float scale_y;
    float3 back;
    // bit 0: how far mirrored light went is bound; 1: the mask is made; 2: depth; 3: depth inverted; 4: the engine's mask; 5: its mask of what is
    // seen through; 6: raw rays supply the distance; 7: t1 and t2 are identical; 8: protect rough reflections; 9: distances reach as far as
    // the engine traces; 10: half-size hit input; 11: the picture has raw rays
    uint flags;
    uint hit_width;
    uint hit_height;
    float near_plane;
    float far_plane;
};
Texture2D<float4> albedo_in : register(t0);
Texture2D<float4> normals_in : register(t1);
Texture2D<float4> rough_in : register(t2);
Texture2D<float4> specular_in : register(t3);
// The active region of the reflections' hit distance (src/render/rr_hit.rs), signed metres in red.
Texture2D<float> hit_in : register(t4);
Texture2D<float4> color_in : register(t5);
Texture2D<float> depth_in : register(t6);
Texture2D<float> reactive_in : register(t7);
Texture2D<float> transparency_in : register(t8);
RWTexture2D<float4> albedo_out : register(u0);
RWTexture2D<float4> specular_out : register(u1);
RWTexture2D<float4> normals_out : register(u2);
RWTexture2D<float> hit_out : register(u3);
RWTexture2D<unorm float> reactive_out : register(u4);

float3 oct24(float3 gba) {
    uint3 b = (uint3)round(saturate(gba) * 255.0);
    uint p = b.x | (b.y << 8) | (b.z << 16);
    float2 e = float2((float)(p & 0xfff), (float)((p >> 12) & 0xfff)) / 2047.5 - 1.0;
    float3 n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    float t = saturate(-n.z);
    n.x -= n.x >= 0.0 ? t : -t;
    n.y -= n.y >= 0.0 ? t : -t;
    return n;
}

float3 EnvBRDFApprox2(float3 SpecularColor, float alpha, float NoV) {
    NoV = saturate(abs(NoV));
    float4 X;
    X.x = 1.f;
    X.y = NoV;
    X.z = NoV * NoV;
    X.w = NoV * X.z;
    float4 Y;
    Y.x = 1.f;
    Y.y = alpha;
    Y.z = alpha * alpha;
    Y.w = alpha * Y.z;
    float2x2 M1 = float2x2(0.99044f, -1.28514f, 1.29678f, -0.755907f);
    float3x3 M2 = float3x3(1.f, 2.92338f, 59.4188f, 20.3225f, -27.0302f, 222.592f, 121.563f, 626.13f, 316.627f);
    float2x2 M3 = float2x2(0.0365463f, 3.32707f, 9.0632f, -9.04756f);
    float3x3 M4 = float3x3(1.f, 3.59685f, -1.36772f, 9.04401f, -16.3174f, 9.22949f, 5.56589f, 19.7886f, -20.2123f);
    float bias = dot(mul(M1, X.xy), Y.xy) * rcp(dot(mul(M2, X.xyw), Y.xyw));
    float scale = dot(mul(M3, X.xy), Y.xy) * rcp(dot(mul(M4, X.xzw), Y.xyw));
    bias *= saturate(SpecularColor.g * 50);
    return mad(SpecularColor, max(0, scale), max(0, bias));
}

// N.V at `pixel`, from the camera if there is one.
float view_angle(uint2 pixel, float3 n) {
    float n_dot_v = nov;
    if (camera != 0) {
        float2 ndc = float2(((float)pixel.x + 0.5) / width * 2.0 - 1.0, 1.0 - ((float)pixel.y + 0.5) / height * 2.0);
        float3 ray = normalize(ndc.x / scale_x * right + ndc.y / scale_y * up - back);
        n_dot_v = dot(n, -ray);
    }
    return n_dot_v;
}

void write_bias(uint2 pixel, float roughness) {
    float bias;
    if ((flags & 16u) != 0u) {
        bias = saturate(vcrr_valid(reactive_in[pixel], 0.0));
    } else {
        float3 c = color_in[pixel].rgb;
        float3 safe = all(isfinite(c)) ? max(c, 0.0) : float3(0.0, 0.0, 0.0);
        float luma = dot(safe, float3(0.2126, 0.7152, 0.0722));
        bias = saturate((luma - 4.0) / 12.0) * 0.85;
        // A bright single ray is weak evidence of a changing pixel. Fade
        // out that guess towards rough surfaces. Sky has no surface.
        if ((flags & FIREFLY_BIAS_FIX) != 0u && roughness <= 1.0) {
            // With raw rays a smooth surface is as noisy: a spark that forgets the
            // frames before it glimmers, on paint more than anywhere.
            bias *= (flags & RAW_RAYS) != 0u ? 0.0 : 1.0 - smoothstep(0.0, VCRR_ROUGH_CUTOFF, roughness);
        }
    }
    // Real particle, glass and reactive weights always take precedence.
    if ((flags & 32u) != 0u) {
        bias = max(bias, saturate(vcrr_valid(transparency_in[pixel], 0.0)));
    }
    reactive_out[pixel] = bias;
}

// Return linear roughness for the hit filter and bias mask. Sky returns 2.
float convert(uint3 id) {
    float4 normal_texel = normals_in[id.xy];
    float4 albedo_texel = albedo_in[id.xy];
    float3 albedo = albedo_texel.rgb;
    float3 specular = specular_in[id.xy].rgb;
    // Wave 12B (adapted from NEAT v0.2.0, clemthohere/NEAT-Xbox-compatibility-layer,
    // GPL-3.0-or-later, `0b50429`): an OCT24 normal lives in .gba, so a written texel can have
    // .rgb all zero (its normal's low bytes) and only .a set: the whole texel decides.
    if (!any(normal_texel) && !any(albedo) && !any(specular)) {
        // No surface (the sky, a cleared texel): neutral albedo, no specular or
        // normal guide, and the sky's steady hit distance unless raw rays supply it.
        albedo_out[id.xy] = float4(0.5, 0.5, 0.5, 1.0);
        specular_out[id.xy] = float4(0.0, 0.0, 0.0, 1.0);
        normals_out[id.xy] = float4(0.0, 0.0, 0.0, 0.0);
        if ((flags & SKIP_HIT) == 0u)
            hit_out[id.xy] = VCRR_SKY_HIT;
        return 2.0;
    }
    albedo = vcrr_valid3(albedo);
    specular = vcrr_valid3(specular);
    bool normal_ok = all(isfinite(normal_texel)) && !any(normal_texel < 0.0);
    float3 n = oct24(normal_texel.gba);
    float length_squared = dot(n, n);
    n = normal_ok && length_squared > 1e-12 ? n * rsqrt(length_squared) : float3(0.0, 0.0, 1.0);
    float rough_texel = normal_texel.r;
    [branch] if ((flags & ROUGH_IN_NORMAL) == 0u)
        rough_texel = rough_in[id.xy].r;
    float roughness = saturate(rough_texel);
    roughness = 1.0 - roughness;
    // A texel with a broken normal or roughness is guided as a rough one.
    roughness = normal_ok && isfinite(rough_texel) ? roughness : 1.0;
    // Decode the title's packed F0 before integrating the specular albedo.
    float3 x2 = saturate(specular) * saturate(specular);
    specular = x2 * (2.0 - x2);
    // Wave 12B (NEAT `0b50429`): the material id in the albedo target's alpha (low 5 bits) says
    // where the specular target holds no coloured F0: skin, hair and SSS cloth (19, 21, 22) keep
    // a grey F0 from its red; kind 6 stores a scaled reflectance, decoded as the game's lighting
    // does (0.0464609563 * max(0.5, saturate(21.5234489 * x))).
    uint mat_id = ((uint)round(saturate(albedo_texel.a) * 255.0)) & 31u;
    if (mat_id == 19u || mat_id == 21u || mat_id == 22u) {
        specular = specular.rrr;
    } else if (mat_id == 6u) {
        specular = (0.0464609563 * max(0.5, saturate(21.5234489 * specular.x))).xxx;
    }
    float n_dot_v = view_angle(id.xy, n);
    specular = EnvBRDFApprox2(specular, roughness * roughness, n_dot_v);
    // The BRDF fit overshoots unity on a smooth white mirror at normal
    // incidence. These are reflectances, unlike the HDR radiance in color_in.
    albedo_out[id.xy] = float4(saturate(albedo), 1.0);
    specular_out[id.xy] = float4(saturate(vcrr_valid3(specular)), 1.0);
    normals_out[id.xy] = float4(n, roughness);
    return roughness;
}

// `convert` with the group's reads of the hit distance in place of each pixel's own, where bit 10 of `flags` says that
// two texels each way lie over one of the snapshot.
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID, uint3 group : SV_GroupID, uint3 at : SV_GroupThreadID, uint index : SV_GroupIndex) {
    if ((flags & TRACED_REACH) != 0u)
        vcrr_reach = float2(VCRR_TRACED_START, VCRR_TRACED_CUTOFF);
    float rough = 2.0;
    if (id.x < width && id.y < height) {
        rough = convert(id);
        if ((flags & 2u) != 0u)
            write_bias(id.xy, rough);
    }
    // Uniform across the dispatch, including every lane of partial groups.
    [branch] if ((flags & SKIP_HIT) != 0u)
        return;
    bool has_depth = (flags & 4u) != 0u;
    bool inverted = (flags & 8u) != 0u;
    float hit;
    [branch] if ((flags & 1024u) != 0u) {
        if (index == 0u) {
            vcrr_glossy = 0u;
        }
        GroupMemoryBarrierWithGroupSync();
        if (rough < vcrr_reach.y) {
            InterlockedOr(vcrr_glossy, 1u);
        }
        GroupMemoryBarrierWithGroupSync();
        [branch] if (vcrr_glossy != 0u) {
            vcrr_taps[index] = vcrr_tap(hit_in, depth_in, int2(group.xy * 4u + at.xy) - 2, uint2(hit_width, hit_height),
                has_depth, inverted, near_plane, far_plane);
        }
        GroupMemoryBarrierWithGroupSync();
        float zc = 0.0;
        [branch] if (has_depth && rough < vcrr_reach.y) {
            zc = vcrr_linear_depth(depth_in[id.xy], inverted, near_plane, far_plane);
        }
        hit = vcrr_hit_shared(at.xy, zc, rough, has_depth);
    } else {
        hit = vcrr_hit_distance(hit_in, depth_in, id.xy, uint2(width, height), uint2(hit_width, hit_height),
            rough, (flags & 1u) != 0u, has_depth, inverted, near_plane, far_plane);
    }
    if (rough <= 1.0) {
        hit_out[id.xy] = hit;
    }
}
