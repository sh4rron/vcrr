//! The motion of what the reflections show, for Ray Reconstruction: the reprojection of each
//! pixel's virtual reflection point (behind the mirror, at the ray's hit distance) to the
//! upscaling before, with the rigid motion of the reflected object ([`super::object_motion`])
//! mirrored at the reflecting surface. Rough surfaces (roughness 0.45 to 0.65) blend to the
//! surface's own motion.

use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::{Camera, KeptTexture, Pass};
use crate::barriers::{record_textures7, srv_to_uav_around};
use crate::host::HostList;

const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R32G32_FLOAT;
const NORMAL_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT;

pub(crate) const SOURCE: &str = r#"
#ifdef MIRROR
#define RS "RootConstants(num32BitConstants=59, b0), DescriptorTable(SRV(t0, numDescriptors=6), UAV(u0), UAV(u3)), UAV(u1), UAV(u2)"
#elif defined(CURVED)
#define RS "RootConstants(num32BitConstants=59, b0), DescriptorTable(SRV(t0, numDescriptors=5), UAV(u0)), UAV(u1), UAV(u2)"
#else
#define RS "RootConstants(num32BitConstants=44, b0), DescriptorTable(SRV(t0, numDescriptors=5), UAV(u0)), UAV(u1), UAV(u2)"
#endif
// isfinite by its bits (exponent all ones: infinite or NaN), for vectors too: some compilers
// have no isfinite in shader model 5.
#define finite(x) ((asuint(x) & 0x7f800000u) != 0x7f800000u)
cbuffer Constants : register(b0) {
    uint2 size;
    float2 motion_scale;
    float2 jitter;
    float depth_bias;
    float depth_scale;
    float2 projection_scale;
#if !defined(MIRROR) && !defined(CURVED)
    // With MIRROR or CURVED a fixed value of the source (`source`): a root signature holds 64
    // words at most, and theirs are full.
    float2 rough_range;
#endif
    row_major float4x4 clip_to_previous;
    row_major float3x4 world_to_view;
    float3 eye_step;
    // The texels of the hit words; 0: none, no reflected object's motion is read.
    uint hit_texels;
#if defined(MIRROR) || defined(CURVED)
    // This upscaling's clip space from the one before's (the inverse of clip_to_previous); bit 0:
    // previous_z_in holds the upscaling before's distances (MIRROR), bit 1: the inverse is known.
    row_major float4x4 previous_to_clip;
    uint mirror_known;
#endif
};
Texture2D<float> depth_in : register(t0);
Texture2D<float2> motion_in : register(t1);
Texture2D<float> hit_distance_in : register(t2);
Texture2D<float4> normal_in : register(t3);
RWTexture2D<float2> motion_out : register(u0);
static const float2 ndc_to_uv = float2(0.5, -0.5);

// `moved`: where the virtual point was at the upscaling before, from where it is, in view axes.
float2 virtual_motion(uint2 texel, float hardware_depth, float distance, float2 primary, float3 moved) {
    float2 ndc = ((float2(texel) + 0.5) / size - 0.5) / ndc_to_uv + jitter;
    // The inverse projection maps this clip point to a direction with world w = 0.
    float4 clip = float4(ndc, -depth_bias, 1.0);
    if (distance != 65504.0 && distance != asfloat(0x7f7fffff)) {
        if (!finite(distance) || distance <= 0.0 || distance >= 65504.0
                || !finite(hardware_depth) || hardware_depth < 0.0 || hardware_depth > 1.0) {
            return primary;
        }
        float primary_z = depth_scale / (hardware_depth + depth_bias);
        if (!finite(primary_z) || primary_z <= 0.0) {
            return primary;
        }
        float ray_length = length(float3(ndc / projection_scale, 1.0));
        float virtual_z = primary_z + distance / ray_length;
        clip = float4(ndc * virtual_z, depth_scale - depth_bias * virtual_z, virtual_z)
            + float4(moved.xy * projection_scale, moved.z * depth_bias, -moved.z);
    }
    float4 previous = mul(clip, clip_to_previous);
    if (!all(finite(previous)) || previous.w <= 1e-6) {
        return primary;
    }
    float2 delta = previous.xy / previous.w - ndc;
    float2 motion = delta * ndc_to_uv / motion_scale;
    return all(finite(motion)) ? motion : primary;
}

Texture2D<float> scene_depth_in : register(t4);
// Three words a texel of the reflection trace's hits (read only).
RWStructuredBuffer<uint> hit_words : register(u1);
// `object_motion.rs`: the count, then each instance's transform now and at the upscaling before.
RWStructuredBuffer<uint> instance_pairs : register(u2);
// Dwords at byte addresses (multiples of 4), as `object_motion.rs` keeps them: some compilers have
// no Load on RWByteAddressBuffer. The same root UAVs take either.
#define LD(b, a) b[(a) >> 2]
#define LD3(b, a) uint3(b[(a) >> 2], b[((a) >> 2) + 1], b[((a) >> 2) + 2])
#define LD4(b, a) uint4(b[(a) >> 2], b[((a) >> 2) + 1], b[((a) >> 2) + 2], b[((a) >> 2) + 3])

// The step of the mirror image of the point the texel's reflection ray hit, back to the upscaling
// before, in view axes: the hit instance's own motion, mirrored at the reflecting surface (as path
// tracers tag a mirrored hit's motion). Zero where
// the instance rests, behind glass, and where there is no hit.
float3 reflected_object_motion(uint2 texel, float hardware_depth, float distance, float3 world_normal) {
    if (hit_texels == 0 || !(distance > 0.0) || distance >= 65504.0
            || scene_depth_in.Load(int3(texel, 0)) != hardware_depth) {
        return 0.0;
    }
    // (Each read lies inside its buffer whatever the compiler does with the tests around it: the
    // pairs hold 32768 instances.)
    uint3 hit = LD3(hit_words, 12 * min(texel.y * size.x + texel.x, max(hit_texels, 1) - 1));
    uint instance = hit.y >> 17;
    if ((hit.z & 0xa0000000) != 0x80000000 || instance >= LD(instance_pairs, 0)) {
        return 0.0;
    }
    float z = depth_scale / (hardware_depth + depth_bias);
    float3x3 to_view = (float3x3)world_to_view;
    float3 normal = mul(world_normal, to_view);
    float squared = dot(normal, normal);
    if (!finite(z) || z <= 0.0 || !(squared > 0.5)) {
        return 0.0;
    }
    normal /= sqrt(squared);
    float2 ndc = ((float2(texel) + 0.5) / size - 0.5) / ndc_to_uv + jitter;
    float3 surface = float3(ndc * z / projection_scale, -z);
    float3 ray = normalize(surface);
    if (dot(ray, normal) >= 0.0) {
        return 0.0;
    }
    // The hit, from the eye in world axes: the space of the top level's instances.
    float3 at = mul(to_view, surface + reflect(ray, normal) * distance);
    uint pair = 16 + 96 * instance;
    float4 now[3], before[3];
    for (uint r = 0; r < 3; ++r) {
        now[r] = asfloat(LD4(instance_pairs, pair + 16 * r));
        before[r] = asfloat(LD4(instance_pairs, pair + 48 + 16 * r));
    }
    float3 offset = at - float3(now[0].w, now[1].w, now[2].w);
    float3 c0 = cross(now[1].xyz, now[2].xyz);
    float volume = dot(now[0].xyz, c0);
    if (!(abs(volume) > 1e-12)) {
        return 0.0;
    }
    float3 local = (c0 * offset.x + cross(now[2].xyz, now[0].xyz) * offset.y + cross(now[0].xyz, now[1].xyz) * offset.z) / volume;
    float3 was = float3(dot(before[0].xyz, local) + before[0].w, dot(before[1].xyz, local) + before[1].w,
        dot(before[2].xyz, local) + before[2].w);
    float3 shift = was - at + eye_step;
    float reach = length(shift);
    if (!(reach > 1e-4 * (1.0 + length(at))) || reach > 4.0) {
        return 0.0;
    }
    float3 seen = mul(shift, to_view);
    return seen - 2.0 * normal * dot(normal, seen);
}

#ifdef MIRROR
// The upscaling before's view distance of each pixel's reflecting surface (0: none), and this one's.
Texture2D<float> previous_z_in : register(t5);
RWTexture2D<float> z_out : register(u3);

// The reflecting surface's own step back to the upscaling before, in view axes: where its motion
// vectors and the upscaling before's distance there put it, less where it is. Zero where it
// rests (its vectors within a pixel of the camera's alone and its distance within 3 % of the
// camera's prediction), where that is not known, and past 8 m.
float3 surface_own_motion(uint2 texel, float hardware_depth, float2 primary) {
    float z = depth_scale / (hardware_depth + depth_bias);
    if ((mirror_known & 1u) == 0u || !finite(z) || z <= 0.0 || z >= 65504.0) {
        return 0.0;
    }
    float2 ndc = ((float2(texel) + 0.5) / size - 0.5) / ndc_to_uv + jitter;
    float4 still = mul(float4(ndc * z, depth_scale - depth_bias * z, z), clip_to_previous);
    if (!all(finite(still)) || still.w <= 1e-4) {
        return 0.0;
    }
    float2 ndc_was = ndc + primary * motion_scale / ndc_to_uv;
    float2 at = float2(texel) + 0.5 + primary * motion_scale * float2(size);
    if (any(at < 0.0) || any(at >= float2(size))) {
        return 0.0;
    }
    float z_was = previous_z_in.Load(int3(int2(floor(at)), 0));
    if (!finite(z_was) || !(z_was > 0.0)) {
        return 0.0;
    }
    float2 apart = (still.xy / still.w - ndc_was) * ndc_to_uv * float2(size);
    if (dot(apart, apart) <= 1.0 && abs(z_was - still.w) <= 0.03 * still.w) {
        return 0.0;
    }
    float4 was = mul(float4(ndc_was * z_was, depth_scale - depth_bias * z_was, z_was), previous_to_clip);
    if (!all(finite(was)) || was.w <= 1e-4) {
        return 0.0;
    }
    float3 back = float3(was.xy / projection_scale, -was.w) - float3(ndc * z / projection_scale, -z);
    return all(finite(back)) && dot(back, back) <= 64.0 ? back : 0.0;
}
#endif

groupshared uint tile_has_specular;
groupshared float sm_d[144];
groupshared float sm_z[144];
groupshared float3 sm_n[144];

// The mean distance of the 5x5 neighbours on the same surface (depth within 2 %, normals within
// 25 degrees), as denoising guide bakers smooth a specular hit distance:
// one sampled ray per pixel gives each pixel its own distance, and the vectors made from them
// differ from pixel to pixel. A pixel without a distance takes the neighbours' mean. The far value
// wins where most neighbours have it.
float neighbourhood_distance(uint2 texel, uint2 local, float hardware_depth, float3 n, float distance) {
    float z = depth_scale / (hardware_depth + depth_bias);
    float nn = dot(n, n);
    if (!finite(z) || z <= 0.0 || nn < 0.5) {
        return distance;
    }
    float3 view_n = mul(n, (float3x3)world_to_view);
    float2 ndc = ((float2(texel) + 0.5) / size - 0.5) / ndc_to_uv + jitter;
    float3 view_ray = normalize(float3(ndc * z / projection_scale, -z));
    float n_dot_v = abs(dot(view_n, view_ray)) * rsqrt(max(dot(view_n, view_n), 1e-6));
    float depth_tol = (0.02 / max(n_dot_v, 0.15)) * z;
    float sum = 0.0;
    uint count = 0;
    uint far = 0;
    for (int dy = -2; dy <= 2; ++dy) {
        for (int dx = -2; dx <= 2; ++dx) {
            uint lx = uint(int(local.x) + dx);
            uint ly = uint(int(local.y) + dy);
            float d = sm_d[ly * 12u + lx];
            if (!(d > 0.05)) {
                continue;
            }
            float zq = sm_z[ly * 12u + lx];
            float3 nq = sm_n[ly * 12u + lx];
            if (!finite(zq) || abs(zq - z) > depth_tol || dot(n, nq) < 0.9 * sqrt(nn * dot(nq, nq))) {
                continue;
            }
            if (d >= 65504.0) {
                ++far;
            } else {
                sum += d;
                ++count;
            }
        }
    }
    if (far > count) {
        return 65504.0;
    }
    return count > 0 ? sum / count : distance;
}

#ifdef CURVED
// Curved mirrors (VCRR_RR_CURVED_MIRRORS): below this (1/m, a radius of 20 m) a curvature is taken
// as none: the depth's own precision, two pixels apart, reads about that much on a plane.
static const float CURVE_FLAT = 0.05;

// The view-space point of the pixel `texel` + `offset` (its halo cell `local` + `offset`), where
// it is on the pixel's surface: its distance within `depth_tol` of `z`, its normal within 25
// degrees of `n` (world axes).
bool halo_point(uint2 local, int2 texel, int2 offset, float z, float depth_tol, float3 n, out float3 p) {
    p = float3(0.0, 0.0, 0.0);
    int2 q = int2(local) + offset;
    bool inside = all(q >= 0) && all(q < 12);
    bool on = false;
    if (inside) {
        uint i = uint(q.y) * 12u + uint(q.x);
        float zq = sm_z[i];
        float3 nq = sm_n[i];
        float nqq = dot(nq, nq);
        if (finite(zq) && zq > 0.0 && abs(zq - z) <= depth_tol && nqq > 0.5 && dot(n, nq) >= 0.9 * sqrt(dot(n, n) * nqq)) {
            float2 ndc = ((float2(texel + offset) + 0.5) / size - 0.5) / ndc_to_uv + jitter;
            p = float3(ndc * zq / projection_scale, -zq);
            on = true;
        }
    }
    return on;
}

// The surface's normal curvature at c (1/m: above 0 where it bulges toward the eye; cn its normal
// toward the eye) along the line through a and b (on sides sa and sb of c: 1 or -1): the circle
// through c and both, its tilt at c free, so that a tilted normal (the normal maps' detail)
// cancels; exact on a sphere. Also the tangent direction measured (`along`, toward the side of
// 1). False where the pair spans too little.
bool circle(float3 c, float3 cn, float3 a, float3 b, float sa, float sb, out float k, out float3 along) {
    float3 da = a - c;
    float3 db = b - c;
    float ha = dot(cn, da);
    float hb = dot(cn, db);
    float3 la = da - ha * cn;
    float3 lb = db - hb * cn;
    float ta = sa * length(la);
    float tb = sb * length(lb);
    float span = dot(da, da) * tb - dot(db, db) * ta;
    along = sa * la + sb * lb;
    bool spans = abs(span) > 0.01 * max(dot(da, da), dot(db, db)) * max(abs(ta), abs(tb));
    k = spans ? -2.0 * (ha * tb - hb * ta) / span : 0.0;
    return spans;
}

// The surface's normal curvature at the pixel along the screen direction d (circle): from its
// depth two pixels to each side, else one, else one and two to one side (a silhouette, the
// screen's edge), where they are on its surface; not from its normals, which carry the normal
// maps' detail (a rippled puddle is flat to it). False where it could not be measured.
bool directional(uint2 local, int2 texel, float3 c, float3 cn, float z, float depth_tol, float3 n, int2 d,
                 out float k, out float3 along) {
    k = 0.0;
    along = float3(0.0, 0.0, 0.0);
    float3 p2p;
    float3 p2m;
    bool b2p = halo_point(local, texel, 2 * d, z, depth_tol, n, p2p);
    bool b2m = halo_point(local, texel, -2 * d, z, depth_tol, n, p2m);
    float3 a = p2p;
    float3 b = p2m;
    float2 sides = float2(1.0, -1.0);
    bool paired = b2p && b2m;
    if (!paired) {
        float3 p1p;
        float3 p1m;
        bool b1p = halo_point(local, texel, d, z, depth_tol, n, p1p);
        bool b1m = halo_point(local, texel, -d, z, depth_tol, n, p1m);
        paired = true;
        if (b1p && b1m) {
            a = p1p;
            b = p1m;
        } else if (b2p && b1p) {
            a = p1p;
            b = p2p;
            sides = float2(1.0, 1.0);
        } else if (b2m && b1m) {
            a = p1m;
            b = p2m;
            sides = float2(-1.0, -1.0);
        } else {
            paired = false;
        }
    }
    bool measured = false;
    if (paired) {
        measured = circle(c, cn, a, b, sides.x, sides.y, k, along);
    }
    return measured;
}

// The surface around a pixel: a quadric, its height off the tangent plane
// -(L u^2 + 2 M u v + N v^2) / 2 at u t1 + v t2 (lmn: L, M, N), each principal curvature brought
// CURVE_FLAT nearer 0; and its normal curvatures across and down (`across`), each for the other
// where one is missing, 0 where both are. View axes.
struct Shape {
    float3 t1;
    float3 t2;
    float3 lmn;
    float2 across;
};

// The surface around the pixel (c, cn toward the eye), from its normal curvatures across, down
// and along both diagonals (directional): least squares where three or more span the three
// terms, else L and N alone (two directions), else a sphere's (their mean).
Shape shape_at(uint2 local, int2 texel, float3 c, float3 cn, float z, float depth_tol, float3 n) {
    Shape s;
    s.t1 = float3(0.0, 0.0, 0.0);
    bool based = false;
    float3x3 ata = (float3x3)0;
    float3 atk = float3(0.0, 0.0, 0.0);
    float rows = 0.0;
    float sum = 0.0;
    float2 across = float2(0.0, 0.0);
    bool2 got = bool2(false, false);
    [loop] for (int i = 0; i < 4; ++i) {
        int2 d = i == 0 ? int2(1, 0) : (i == 1 ? int2(0, 1) : (i == 2 ? int2(1, 1) : int2(1, -1)));
        float k;
        float3 along;
        bool measured = directional(local, texel, c, cn, z, depth_tol, n, d, k, along);
        if (i == 0) {
            across.x = k;
            got.x = measured;
        } else if (i == 1) {
            across.y = k;
            got.y = measured;
        }
        if (measured) {
            float3 t = along - dot(along, cn) * cn;
            if (!based) {
                s.t1 = t * rsqrt(max(dot(t, t), 1e-30));
                based = true;
            }
            float3 t2 = cross(cn, s.t1);
            float u = dot(t, s.t1);
            float v = dot(t, t2);
            float3 a = float3(u * u, 2.0 * u * v, v * v) / max(u * u + v * v, 1e-30);
            ata += float3x3(a * a.x, a * a.y, a * a.z);
            atk += a * k;
            rows += 1.0;
            sum += k;
        }
    }
    if (!got.x) {
        across.x = got.y ? across.y : 0.0;
    }
    if (!got.y) {
        across.y = across.x;
    }
    s.across = across;
    if (!based) {
        float3 t = abs(cn.x) < 0.9 ? float3(1.0, 0.0, 0.0) : float3(0.0, 1.0, 0.0);
        t -= dot(t, cn) * cn;
        s.t1 = t * rsqrt(max(dot(t, t), 1e-30));
    }
    s.t2 = cross(cn, s.t1);
    float mean = rows > 0.0 ? sum / rows : 0.0;
    float3 lmn = float3(mean, 0.0, mean);
    float whole = determinant(ata);
    float two = ata[0][0] * ata[2][2] - ata[0][2] * ata[0][2];
    if (rows >= 3.0 && whole > 1e-4) {
        lmn = float3(determinant(float3x3(atk, ata[1], ata[2])), determinant(float3x3(ata[0], atk, ata[2])),
                     determinant(float3x3(ata[0], ata[1], atk))) / whole;
    } else if (rows >= 2.0 && two > 0.04) {
        lmn = float3(ata[2][2] * atk.x - ata[0][2] * atk.z, 0.0, ata[0][0] * atk.z - ata[0][2] * atk.x) / two;
    }
    // Each principal curvature CURVE_FLAT nearer 0, about the same axes.
    float middle = 0.5 * (lmn.x + lmn.z);
    float half_gap = 0.5 * (lmn.x - lmn.z);
    float radius = sqrt(half_gap * half_gap + lmn.y * lmn.y);
    float2 w = float2(middle + radius, middle - radius);
    w = sign(w) * max(abs(w) - CURVE_FLAT, 0.0);
    float2 turn = radius > 1e-8 ? float2(half_gap, lmn.y) / max(radius, 1e-8) : float2(1.0, 0.0);
    float m = 0.5 * (w.x + w.y);
    float h = 0.5 * (w.x - w.y);
    s.lmn = float3(m + h * turn.x, h * turn.y, m - h * turn.x);
    return s;
}

// How far behind the surface the mirror image of a point `hit` metres in front of it stands, on
// a surface of curvature k (thin mirror: 1/hit - 1/image = -2k): `hit` on a plane, nearer on a
// bulge, farther in a hollow, at most twice `hit` (nearer the focus a hollow mirror turns the
// image).
float image_distance(float hit, float k) {
    k = sign(k) * max(abs(k) - CURVE_FLAT, 0.0);
    return hit / max(1.0 + 2.0 * k * hit, 0.5);
}

// From the upscaling before's eye through its screen point `at` (render pixels, as this
// upscaling's pixel centres are, jitter alike): the eye and the ray's direction (not unit), in
// this upscaling's view axes; through this upscaling's clip space from the one before's
// (previous_to_clip), two points of the ray at view distances 1 and 2. False where not finite.
bool previous_ray(float2 at, out float3 eye, out float3 dir) {
    float2 ndc = (at / size - 0.5) / ndc_to_uv + jitter;
    float4 c1 = mul(float4(ndc, depth_scale - depth_bias, 1.0), previous_to_clip);
    float4 c2 = mul(float4(ndc * 2.0, depth_scale - depth_bias * 2.0, 2.0), previous_to_clip);
    // (a clip point's view point: x and y over the projection's scale, z its w)
    float3 q1 = float3(c1.xy / projection_scale, -c1.w);
    float3 q2 = float3(c2.xy / projection_scale, -c2.w);
    dir = q2 - q1;
    eye = q1 - dir;
    return all(finite(eye)) && all(finite(dir)) && dot(dir, dir) > 1e-12;
}

// The solve's residual at the point `at` (render pixels) of the upscaling before's screen: from
// its eye (`o`, from the pixel's surface point where the surface was then), along its ray through
// `at` to the surface's quadric (about that point, its normal there n), reflected there: what of
// `target` (from that point) is off the reflected ray (`e`). False where the ray misses the
// quadric's plane or meets it behind the eye.
bool residual(float2 at, float3 o, float3 n, Shape s, float3 target, out float3 e) {
    float3 eye;
    float3 d;
    bool known = previous_ray(at, eye, d);
    d = known ? normalize(d) : float3(0.0, 0.0, -1.0);
    float dn = dot(d, n);
    float on = dot(o, n);
    bool meets = abs(dn) > 1e-6;
    float t = meets ? -on / dn : 0.0;
    [unroll] for (int i = 0; i < 3; ++i) {
        float3 y = o + t * d;
        float2 uv = float2(dot(y, s.t1), dot(y, s.t2));
        float h = -0.5 * (s.lmn.x * uv.x * uv.x + 2.0 * s.lmn.y * uv.x * uv.y + s.lmn.z * uv.y * uv.y);
        t = meets ? (h - on) / dn : 0.0;
    }
    float3 y = o + t * d;
    float2 uv = float2(dot(y, s.t1), dot(y, s.t2));
    float2 g = float2(s.lmn.x * uv.x + s.lmn.y * uv.y, s.lmn.y * uv.x + s.lmn.z * uv.y);
    float3 r = reflect(d, normalize(n + g.x * s.t1 + g.y * s.t2));
    float3 w = target - y;
    e = w - dot(w, r) * r;
    return known && meets && t > 0.0;
}

// The reflection's motion at a curved surface (the pixel `texel`, its halo cell `local`; `hit` its
// smoothed hit distance; `thing` the reflected thing's own step back, `own` the surface's, both in
// view axes; `plain` the flat mirror's motion): the mirror image's motion by the thin mirror
// equation, at the curvature across the screen for x and down it for y; from there, Gauss-Newton
// steps to the upscaling before's screen point whose ray, reflected off the surface's quadric
// where it was, passes through where the reflected thing was. Settled (its last step under half a
// pixel): that point; else the thin mirror's. A flat surface keeps `plain`.
float2 curved_motion(uint2 local, uint2 texel, float hardware_depth, float3 n, float hit, float3 thing, float3 own,
                     float2 surface_mv, float2 plain) {
    float z = depth_scale / (hardware_depth + depth_bias);
    float nn = dot(n, n);
    if (!finite(z) || z <= 0.0 || nn < 0.5) {
        return plain;
    }
    float3 cn = mul(n, (float3x3)world_to_view);
    cn *= rsqrt(max(dot(cn, cn), 1e-12));
    float2 ndc = ((float2(texel) + 0.5) / size - 0.5) / ndc_to_uv + jitter;
    float3 c = float3(ndc * z / projection_scale, -z);
    float3 ray = normalize(c);
    // (the normal toward the eye, which is at the origin)
    cn = dot(cn, ray) > 0.0 ? -cn : cn;
    float depth_tol = (0.02 / max(abs(dot(cn, ray)), 0.15)) * z;
    Shape shape = shape_at(local, int2(texel), c, cn, z, depth_tol, n);
    if (!any(abs(shape.across) > CURVE_FLAT) && !any(shape.lmn != 0.0)) {
        return plain;
    }
    // The thin mirror's image, across and down; `moved` as virtual_motion takes it: the thing's
    // step mirrored across the surface, and the surface's own step twice along its normal.
    float3 moved = thing - 2.0 * cn * dot(cn, thing) + 2.0 * cn * dot(cn, own);
    float2 mx = virtual_motion(texel, hardware_depth, image_distance(hit, shape.across.x), surface_mv, moved);
    float2 my = virtual_motion(texel, hardware_depth, image_distance(hit, shape.across.y), surface_mv, moved);
    float2 guess = float2(mx.x, my.y);
    if ((mirror_known & 2u) == 0u || !any(shape.lmn != 0.0)) {
        return guess;
    }
    float2 centre = float2(texel) + 0.5;
    float3 eye;
    float3 d0;
    if (!previous_ray(centre, eye, d0)) {
        return guess;
    }
    // Seen from the surface where it was: the eye of the upscaling before, and the reflected
    // thing where it was.
    float3 o = eye - own - c;
    float3 target = reflect(ray, cn) * hit + (thing - own);
    float2 at = centre + guess * motion_scale * float2(size);
    float2 step = float2(0.0, 0.0);
    bool steady = true;
    [loop] for (int i = 0; i < 3 && steady; ++i) {
        // The residual there, and half a pixel across and down.
        float3 e = float3(0.0, 0.0, 0.0);
        float3 ex = float3(0.0, 0.0, 0.0);
        float3 ey = float3(0.0, 0.0, 0.0);
        bool meets = true;
        [loop] for (int j = 0; j < 3; ++j) {
            float3 r;
            bool m = residual(at + float2(j == 1 ? 0.5 : 0.0, j == 2 ? 0.5 : 0.0), o, cn, shape, target, r);
            meets = m && meets;
            if (j == 0) {
                e = r;
            } else if (j == 1) {
                ex = r;
            } else {
                ey = r;
            }
        }
        float3 jx = 2.0 * (ex - e);
        float3 jy = 2.0 * (ey - e);
        float xx = dot(jx, jx);
        float xy = dot(jx, jy);
        float yy = dot(jy, jy);
        float det = xx * yy - xy * xy;
        float2 g = float2(dot(jx, e), dot(jy, e));
        steady = meets && det > 1e-6 * (xx + yy) * (xx + yy);
        step = steady ? -float2(yy * g.x - xy * g.y, xx * g.y - xy * g.x) / det : float2(0.0, 0.0);
        steady = steady && dot(step, step) <= 64.0 * 64.0;
        at += steady ? step : float2(0.0, 0.0);
    }
    bool solved = steady && dot(step, step) <= 0.25;
    float2 mv = (at - centre) / float2(size) / motion_scale;
    return solved && all(finite(mv)) ? mv : guess;
}
#endif

[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 gid : SV_GroupID, uint3 gtid : SV_GroupThreadID, uint3 id : SV_DispatchThreadID) {
    uint flat = gtid.y * 8u + gtid.x;
    if (flat == 0u) {
        tile_has_specular = 0u;
    }
    GroupMemoryBarrierWithGroupSync();

    bool in_bounds = all(id.xy < size);
    float2 surface_mv = 0.0;
    float depth = 0.0;
    float4 normal = 0.0;
    float surface = 1.0;
    if (in_bounds) {
        float2 primary = motion_in.Load(int3(id.xy, 0));
        primary = all(finite(primary)) ? primary : 0.0;
        depth = depth_in.Load(int3(id.xy, 0));
        float scene_depth = scene_depth_in.Load(int3(id.xy, 0));
        bool is_glass = scene_depth != depth;
#ifdef MIRROR
        float z_now = depth_scale / (depth + depth_bias);
        z_out[id.xy] = !is_glass && finite(z_now) && z_now > 0.0 && z_now < 65504.0 ? z_now : 0.0;
#endif
        // On glass, `primary` is the room behind the pane; reproject the pane itself as the surface fallback.
        surface_mv = is_glass ? virtual_motion(id.xy, depth, 1e-4, primary, 0.0) : primary;
        normal = normal_in.Load(int3(id.xy, 0));
        // Roughness from rough_range.x to rough_range.y moves from the virtual-point motion to the
        // surface motion.
        surface = rough_range.y > rough_range.x
            ? saturate((normal.w - rough_range.x) / (rough_range.y - rough_range.x)) : (normal.w >= rough_range.x ? 1.0 : 0.0);
        if (surface < 1.0) {
            tile_has_specular = 1u;
        }
    }
    GroupMemoryBarrierWithGroupSync();

    // Matte and sky 8x8 tiles skip the 12x12 hit-distance/depth/normal halo load completely.
    if (tile_has_specular == 0u) {
        if (in_bounds) {
            motion_out[id.xy] = surface_mv;
        }
        return;
    }

    int2 tile_base = int2(gid.xy) * 8 - 2;
    for (uint idx = flat; idx < 144u; idx += 64u) {
        uint ty = idx / 12u;
        uint tx = idx - ty * 12u;
        int2 at = tile_base + int2(tx, ty);
        if (at.x >= 0 && at.y >= 0 && at.x < int(size.x) && at.y < int(size.y)) {
            float d = hit_distance_in.Load(int3(at, 0));
            sm_d[ty * 12u + tx] = d;
            bool keep = d > 0.05;
#ifdef CURVED
            // (a curved mirror's curvature reads the depth two pixels to each side, hit or not)
            keep = true;
#endif
            if (keep) {
                sm_z[ty * 12u + tx] = depth_scale / (depth_in.Load(int3(at, 0)) + depth_bias);
                sm_n[ty * 12u + tx] = normal_in.Load(int3(at, 0)).xyz;
            } else {
                sm_z[ty * 12u + tx] = 0.0;
                sm_n[ty * 12u + tx] = 0.0;
            }
        } else {
            sm_d[ty * 12u + tx] = 0.0;
            sm_z[ty * 12u + tx] = 0.0;
            sm_n[ty * 12u + tx] = 0.0;
        }
    }
    GroupMemoryBarrierWithGroupSync();

    if (!in_bounds) {
        return;
    }
    if (!(surface < 1.0)) {
        motion_out[id.xy] = surface_mv;
        return;
    }
    float distance = sm_d[(gtid.y + 2u) * 12u + (gtid.x + 2u)];
    distance = neighbourhood_distance(id.xy, gtid.xy + uint2(2, 2), depth, normal.xyz, distance);
    float3 moved = reflected_object_motion(id.xy, depth, distance, normal.xyz);
    // (the reflected thing's own step, unmirrored, and the surface's: for the curved mirror's solve)
    float3 own_step = float3(0.0, 0.0, 0.0);
#ifdef MIRROR
    // A flat mirror that moves by itself moves its image twice its step along its normal; one
    // that slides along itself keeps it still (glass panes are left as they were).
    if (scene_depth_in.Load(int3(id.xy, 0)) == depth) {
        float2 primary_here = motion_in.Load(int3(id.xy, 0));
        float3 own = surface_own_motion(id.xy, depth, all(finite(primary_here)) ? primary_here : 0.0);
        float3 vn = mul(normal.xyz, (float3x3)world_to_view);
        float nn = dot(vn, vn);
        if (any(own != 0.0) && nn > 0.5) {
            vn *= rsqrt(nn);
            moved += 2.0 * vn * dot(vn, own);
            own_step = own;
        }
    }
#endif
    float2 mirror_mv = virtual_motion(id.xy, depth, distance, surface_mv, moved);
#ifdef CURVED
    // A curved mirror (a car's body): its image of a point stands nearer behind a bulge and
    // farther in a hollow, and moves as the surface bends (curved_motion). Glass panes stay flat;
    // the sky stays at the camera's turn.
    if (scene_depth_in.Load(int3(id.xy, 0)) == depth && finite(distance) && distance > 0.0 && distance < 65504.0) {
        float3 reflected = reflected_object_motion(id.xy, depth, distance, normal.xyz);
        float3 vn = mul(normal.xyz, (float3x3)world_to_view);
        vn *= rsqrt(max(dot(vn, vn), 1e-12));
        // (reflected_object_motion's step is mirrored across the surface: mirrored back)
        float3 thing = reflected - 2.0 * vn * dot(vn, reflected);
        mirror_mv = curved_motion(gtid.xy + uint2(2, 2), id.xy, depth, normal.xyz, distance, thing, own_step, surface_mv, mirror_mv);
    }
#endif
    motion_out[id.xy] = lerp(mirror_mv, surface_mv, surface);
}
"#;

const WORDS: usize = 28;
/// The perceptual roughness over which the virtual point's motion blends into the surface's:
/// glossy paint and semi-gloss floors keep the reflection's motion, matte surfaces their own.
const ROUGH_RANGE: [f32; 2] = [0.45, 0.65];
/// [`WORDS`], then the world-to-view rows, the eye's step and the hit words' texels.
const OBJECT_WORDS: usize = 44;
/// With [`mirror_on`] or [`curved_on`]: [`OBJECT_WORDS`], then the inverse of the reprojection,
/// and bit 0 whether the upscaling before's distances are known (the mirror's own motion), bit 1
/// whether the inverse is.
const MIRROR_WORDS: usize = 61;
/// Where [`ROUGH_RANGE`] sits in the words. The mirror variants leave it out of what they are
/// sent ([`MIRROR_SENT`]) and have it in their source instead: 61 words, the table and the two
/// buffers would be 66 of a root signature's 64, and the pass could not be made.
const ROUGH_AT: usize = 10;
/// The words the mirror variants are sent: [`MIRROR_WORDS`] less [`ROUGH_RANGE`]'s two.
const MIRROR_SENT: usize = MIRROR_WORDS - 2;

/// `VCRR_RR_MIRROR_MOTION=1` (off by default): a reflecting surface that moves by itself (a car
/// ahead driving away, a door swinging) moves its reflection too ([`SOURCE`]'s `MIRROR`). Each
/// upscaling keeps its surfaces' view distances for the next, in two textures used in turn.
pub(crate) fn mirror_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        matches!(
            std::env::var("VCRR_RR_MIRROR_MOTION").as_deref().map(str::trim).map(str::to_ascii_lowercase).as_deref(),
            Ok("1" | "on" | "true")
        )
    })
}

/// `VCRR_RR_CURVED_MIRRORS=1` (off by default): a curved reflecting surface (a car's body) moves
/// its reflection as it bends ([`SOURCE`]'s `CURVED`): the surface's curvature across and down the
/// screen from its depth two pixels to each side, and the mirror image by the thin mirror
/// equation at each; from there, Gauss-Newton steps on the surface's quadric (its curvatures
/// across, down and along both diagonals) toward the last frame's screen point whose ray,
/// reflected off it, passes through where the reflected thing was. Where three steps do not
/// settle to half a pixel, the thin mirror's.
pub(crate) fn curved_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        matches!(
            std::env::var("VCRR_RR_CURVED_MIRRORS").as_deref().map(str::trim).map(str::to_ascii_lowercase).as_deref(),
            Ok("1" | "on" | "true")
        )
    })
}

/// The pass's source with the defines of the switches on ([`mirror_on`], [`curved_on`]).
fn source(mirror: bool, curved: bool) -> String {
    let mut s = String::new();
    if mirror {
        s.push_str("#define MIRROR 1\n");
    }
    if curved {
        s.push_str("#define CURVED 1\n");
    }
    if mirror || curved {
        let [low, high] = ROUGH_RANGE.map(f32::to_bits);
        s.push_str(&format!("#define rough_range asfloat(uint2({low:#010x}u, {high:#010x}u))\n"));
    }
    s + SOURCE
}

/// The words the pass is sent: all of [`OBJECT_WORDS`], or with the mirror variants the
/// [`MIRROR_WORDS`] less [`ROUGH_RANGE`] ([`MIRROR_SENT`]).
fn sent_words(words: &[u32; MIRROR_WORDS], mirror_or_curved: bool) -> Vec<u32> {
    if mirror_or_curved {
        let sent: Vec<u32> = words[..ROUGH_AT].iter().chain(&words[ROUGH_AT + 2..]).copied().collect();
        debug_assert_eq!(sent.len(), MIRROR_SENT);
        sent
    } else {
        words[..OBJECT_WORDS].to_vec()
    }
}

/// The surfaces' view distances: the two textures, the one written last, and the upscaling it
/// was written at.
struct Distances {
    size: [u32; 2],
    textures: [ID3D12Resource; 2],
    last: usize,
    written_at: u64,
}
// SAFETY: D3D12 resources are free-threaded; reached under the cell's lock.
unsafe impl Send for Distances {}

static DISTANCES: Mutex<Option<Distances>> = Mutex::new(None);

/// The distances to read and to write at upscaling `seq`, and whether the ones read are the
/// upscaling before's (`prior`: its camera is that upscaling's and nothing was reset).
fn distances(device: &ID3D12Device, render: [u32; 2], seq: u64, prior: bool) -> Result<(ID3D12Resource, ID3D12Resource, bool), String> {
    let mut kept = DISTANCES.lock().unwrap_or_else(|e| e.into_inner());
    if kept.as_ref().is_none_or(|d| d.size != render) {
        *kept = None;
        let make = || super::texture(device, render, DXGI_FORMAT_R32_FLOAT).map_err(|e| format!("mirror distances {}x{}: {e}", render[0], render[1]));
        let textures = [make()?, make()?];
        tracing::info!(size = ?render, "Ray Reconstruction guides: mirror distance textures made");
        *kept = Some(Distances { size: render, textures, last: 0, written_at: 0 });
    }
    let Some(d) = kept.as_mut() else { return Err("no mirror distances".into()) };
    let known = prior && d.written_at != 0 && d.written_at + 1 == seq;
    let read = d.textures[d.last].clone();
    d.last ^= 1;
    d.written_at = seq;
    Ok((read, d.textures[d.last].clone(), known))
}

pub(super) fn constants(render: [u32; 2], current: &Camera, previous: &Camera, motion_scale: [f32; 2]) -> Result<[u32; WORDS], String> {
    let matrix = current.clip_to_previous(previous);
    if render.contains(&0)
        || motion_scale.iter().any(|v| !v.is_finite() || *v == 0.0)
        || current.scale.iter().any(|v| !v.is_finite() || *v <= 0.0)
        || current.jitter.iter().any(|v| !v.is_finite())
        || !current.projection[2][2].is_finite()
        || !current.projection[3][2].is_finite()
        || current.projection[3][2] == 0.0
        || matrix.iter().flatten().any(|v| !v.is_finite())
    {
        return Err("the reflections' motion needs a camera and motion scales".into());
    }
    let mut constants = [0; WORDS];
    constants[..2].copy_from_slice(&render);
    constants[2..4].copy_from_slice(&motion_scale.map(f32::to_bits));
    constants[4..6].copy_from_slice(&current.jitter.map(f32::to_bits));
    constants[6] = current.projection[2][2].to_bits();
    constants[7] = current.projection[3][2].to_bits();
    constants[8..10].copy_from_slice(&current.scale.map(f32::to_bits));
    constants[10..12].copy_from_slice(&ROUGH_RANGE.map(f32::to_bits));
    for (out, value) in constants[12..].iter_mut().zip(matrix.into_iter().flatten()) {
        *out = value.to_bits();
    }
    Ok(constants)
}

static TARGET: Mutex<Option<KeptTexture>> = Mutex::new(None);

pub(crate) fn release() {
    *TARGET.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *DISTANCES.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn pass(device: &ID3D12Device) -> Result<&'static Pass, String> {
    static PASS: OnceLock<Result<Pass, String>> = OnceLock::new();
    PASS.get_or_init(|| {
        let made = Pass::new(device, &source(mirror_on(), curved_on()), "main", None);
        if let Err(why) = &made {
            tracing::warn!("Ray Reconstruction guides: the reflection motion pass was not made: {why}");
        }
        made
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// Records the render-sized motion texture from the upscaling's depth and motion, the hit
/// distance and the conversion's normals with roughness (all in shader-resource state); the
/// texture, in shader-resource state. `reflector`: the depth of the reflecting surface where it
/// is not the upscaling's (the glass guides' `R32_FLOAT`, glass in front of the room).
#[allow(clippy::too_many_arguments)]
pub(crate) fn record(
    list: &HostList,
    render: [u32; 2],
    depth: &ID3D12Resource,
    reflector: Option<&ID3D12Resource>,
    motion: &ID3D12Resource,
    hit_distance: &ID3D12Resource,
    normal_roughness: &ID3D12Resource,
    current: &Camera,
    previous: &Camera,
    motion_scale: [f32; 2],
    object: &super::object_motion::Pairs,
    seq: u64,
    prior: bool,
) -> Result<ID3D12Resource, String> {
    let mut words = [0; MIRROR_WORDS];
    words[..WORDS].copy_from_slice(&constants(render, current, previous, motion_scale)?);
    for (out, value) in words[WORDS..].iter_mut().zip(current.world_to_view[..3].iter().flatten()) {
        *out = value.to_bits();
    }
    words[40..43].copy_from_slice(&object.eye_step.map(f32::to_bits));
    words[43] = object.texels;
    let device = &crate::host::host().ok_or("no host device")?.device;
    let pass = pass(device)?;
    // SAFETY: live textures.
    let [depth_desc, motion_desc, hit_desc, normal_desc] = [depth, motion, hit_distance, normal_roughness].map(|t| unsafe { t.GetDesc() });
    if [depth_desc, motion_desc, hit_desc].iter().any(|d| {
        d.Width < u64::from(render[0])
            || d.Height < render[1]
            || d.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D
            || d.DepthOrArraySize != 1
            || d.SampleDesc.Count != 1
    }) {
        return Err("the reflections' motion needs render-sized inputs".into());
    }
    let depth_format = super::depth_view_format(depth_desc.Format).ok_or("the reflections' motion needs a readable depth")?;
    if !matches!(motion_desc.Format, DXGI_FORMAT_R16G16_FLOAT | DXGI_FORMAT_R32G32_FLOAT)
        || !matches!(hit_desc.Format, DXGI_FORMAT_R16_FLOAT | DXGI_FORMAT_R32_FLOAT)
    {
        return Err(format!("unexpected motion ({}) or hit distance ({}) format", motion_desc.Format.0, hit_desc.Format.0));
    }
    if normal_desc.Format != NORMAL_FORMAT || normal_desc.Width != u64::from(render[0]) || normal_desc.Height != render[1] {
        return Err("the reflections' motion needs render-sized normals with roughness".into());
    }
    let mirror = mirror_on();
    let curved = curved_on();
    let back = if mirror || curved {
        let matrix = current.clip_to_previous(previous);
        let back = super::invert(&matrix).filter(|m| m.iter().flatten().all(|v| v.is_finite()));
        for (out, value) in words[OBJECT_WORDS..OBJECT_WORDS + 16].iter_mut().zip(back.unwrap_or(super::IDENTITY).into_iter().flatten()) {
            *out = value.to_bits();
        }
        back
    } else {
        None
    };
    let mirror_distances = if mirror {
        let (read, write, known) = distances(device, render, seq, prior)?;
        words[OBJECT_WORDS + 16] |= u32::from(known && back.is_some());
        Some((read, write))
    } else {
        None
    };
    words[OBJECT_WORDS + 16] |= u32::from(curved && back.is_some()) << 1;
    let output = super::kept_texture(&TARGET, render, FORMAT, "reflection motion")?;
    let heap = super::view_heap(list, device, if mirror { 8 } else { 6 })?;
    // SAFETY: views of live resources into a heap of our own, written before the list runs.
    let table = unsafe {
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let start = heap.GetCPUDescriptorHandleForHeapStart().ptr;
        let at = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: start + i * step };
        let srv = super::texture_srv;
        // t0 the reflecting surface's depth, t4 the upscaling's: one texture without the glass guides.
        match reflector {
            Some(reflector) => device.CreateShaderResourceView(reflector, Some(&srv(super::glass::REFLECTOR_FORMAT)), at(0)),
            None => device.CreateShaderResourceView(depth, Some(&srv(depth_format)), at(0)),
        }
        device.CreateShaderResourceView(motion, Some(&srv(motion_desc.Format)), at(1));
        device.CreateShaderResourceView(hit_distance, Some(&srv(hit_desc.Format)), at(2));
        device.CreateShaderResourceView(normal_roughness, Some(&srv(NORMAL_FORMAT)), at(3));
        device.CreateShaderResourceView(depth, Some(&srv(depth_format)), at(4));
        match &mirror_distances {
            // t5 the upscaling before's distances, then u0 and u3 (this one's) in the table.
            Some((read, write)) => {
                device.CreateShaderResourceView(read, Some(&srv(DXGI_FORMAT_R32_FLOAT)), at(5));
                device.CreateUnorderedAccessView(&output, None, None, at(6));
                device.CreateUnorderedAccessView(write, None, None, at(7));
            }
            None => device.CreateUnorderedAccessView(&output, None, None, at(5)),
        }
        heap.GetGPUDescriptorHandleForHeapStart()
    };
    list.keep(&output);
    let [to_uav, to_srv] = srv_to_uav_around(&output);
    let written = mirror_distances.as_ref().map(|(read, write)| {
        list.keep(read);
        list.keep(write);
        srv_to_uav_around(write)
    });
    list.note_gpu_work();
    match &written {
        Some([write_uav, _]) => record_textures7(&list.list7, &[to_uav, *write_uav]),
        None => record_textures7(&list.list7, &[to_uav]),
    }
    let sent = sent_words(&words, mirror || curved);
    // SAFETY: an open list; the heap and textures are kept by it; the object motion's buffers
    // live as long as the process; our root signature and pipeline too.
    unsafe {
        list.list.SetDescriptorHeaps(&[Some(heap.clone())]);
        list.list.SetComputeRootSignature(&pass.root);
        list.list.SetPipelineState(&pass.pso);
        list.list.SetComputeRoot32BitConstants(0, sent.len() as u32, sent.as_ptr().cast(), 0);
        list.list.SetComputeRootDescriptorTable(1, table);
        list.list.SetComputeRootUnorderedAccessView(2, object.words);
        list.list.SetComputeRootUnorderedAccessView(3, object.pairs);
        list.list.Dispatch(render[0].div_ceil(8), render[1].div_ceil(8), 1);
    }
    match written {
        Some([_, write_srv]) => record_textures7(&list.list7, &[to_srv, write_srv]),
        None => record_textures7(&list.list7, &[to_srv]),
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{IDENTITY, invert};

    #[cfg(windows)]
    #[test]
    fn the_pass_compiles() {
        let code = super::super::super::raw::compile_cs(SOURCE, "main").expect("the reflection motion pass compiles");
        assert!(!code.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn the_mirror_pass_compiles() {
        let code = super::super::super::raw::compile_cs(&source(true, false), "main")
            .expect("the reflection motion pass with the mirror's own motion compiles");
        assert!(!code.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn the_curved_pass_compiles() {
        for mirror in [false, true] {
            let code = super::super::super::raw::compile_cs(&source(mirror, true), "main")
                .unwrap_or_else(|e| panic!("the reflection motion pass for curved mirrors compiles (mirror {mirror}): {e}"));
            assert!(!code.is_empty());
        }
    }

    /// The 32-bit words a root signature string takes: its constants, one a table, two a root
    /// view.
    fn root_words(rs: &str) -> usize {
        let (mut depth, mut part, mut parts) = (0, String::new(), Vec::new());
        for c in rs.chars() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                ',' if depth == 0 => {
                    parts.push(std::mem::take(&mut part));
                    continue;
                }
                _ => {}
            }
            part.push(c);
        }
        parts.push(part);
        parts
            .iter()
            .map(|p| p.trim())
            .map(|p| {
                if let Some(rest) = p.strip_prefix("RootConstants(num32BitConstants=") {
                    rest.split(',').next().unwrap().trim().parse().unwrap()
                } else if p.starts_with("DescriptorTable(") {
                    1
                } else if ["CBV(", "SRV(", "UAV("].iter().any(|k| p.starts_with(k)) {
                    2
                } else {
                    0
                }
            })
            .sum()
    }

    /// Each variant's root signature holds at most 64 words (more and the pass cannot be made:
    /// the mirror variants once asked 66), and its constants are the words it is sent.
    #[test]
    fn every_root_signature_fits_and_matches_its_words() {
        let signatures: Vec<&str> = SOURCE
            .lines()
            .filter_map(|l| l.trim().strip_prefix("#define RS \""))
            .map(|l| l.trim_end_matches('"'))
            .collect();
        assert_eq!(signatures.len(), 3, "MIRROR, CURVED and the plain pass");
        for rs in &signatures {
            assert!(root_words(rs) <= 64, "{} words: {rs}", root_words(rs));
        }
        let constants = |rs: &str| root_words(rs.split("), ").next().unwrap());
        assert_eq!(constants(signatures[0]), MIRROR_SENT);
        assert_eq!(constants(signatures[1]), MIRROR_SENT);
        assert_eq!(constants(signatures[2]), OBJECT_WORDS);
    }

    /// The mirror variants are sent every word but the roughness range, which their source holds
    /// with the same bits; the plain pass all of its own, the range included.
    #[test]
    fn the_mirror_variants_send_the_words_less_the_roughness_range() {
        let words: [u32; MIRROR_WORDS] = std::array::from_fn(|i| i as u32 + 100);
        let plain = sent_words(&words, false);
        assert_eq!(plain, words[..OBJECT_WORDS]);
        let mirror = sent_words(&words, true);
        assert_eq!(mirror.len(), MIRROR_SENT);
        assert_eq!(mirror[..ROUGH_AT], words[..ROUGH_AT]);
        assert_eq!(mirror[ROUGH_AT..], words[ROUGH_AT + 2..]);
        let [low, high] = ROUGH_RANGE.map(f32::to_bits);
        for (mirror, curved) in [(true, false), (false, true), (true, true)] {
            assert!(source(mirror, curved).contains(&format!("asfloat(uint2({low:#010x}u, {high:#010x}u))")));
        }
        assert!(!source(false, false).contains("#define rough_range"));
    }

    #[test]
    fn the_constants_want_a_camera_and_scales() {
        let projection = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 0.0, -1.0], [0.0, 0.0, 1.0, 0.0]];
        let camera = Camera {
            world_to_view: IDENTITY,
            view_to_world: IDENTITY,
            position: [0.0; 3],
            scale: [1.0; 2],
            jitter: [0.0; 2],
            projection,
            inverse_projection: invert(&projection).unwrap(),
        };
        assert!(constants([3, 1], &camera, &camera, [1.0 / 3.0, -1.0]).is_ok());
        assert!(constants([3, 1], &camera, &camera, [0.0, 1.0]).is_err());
    }
}
