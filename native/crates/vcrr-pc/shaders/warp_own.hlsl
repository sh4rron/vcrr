// Frame Warp by programs of our own: a picture seen from another camera. A turn about the eye needs the picture alone (TURN); for an eye that moves
// too, what is near is carried to where it is seen from there (CLEAR, REACH, WHOSE), and what comes into view behind it is filled with what was seen
// there before (BEHIND) or with what lies beside it (MOVED). The player's own hands and weapon, nearer than 0.75 m, stay where they are.
// From VCRR's crates/vcrr-gpu/src/framewarp.hlsl, after upstream v0.6.3 (GPL-3.0-or-later). Compiled, once for each of the names:
// for n in TURN BEHIND CLEAR REACH WHOSE MOVED: dxc -T cs_6_0 -E main -D $n -Fo warp_own_<n in small letters>.dxil warp_own.hlsl
cbuffer Words : register(b0) {
    // They multiply rows from the left. The target is the camera now, the source the one the picture was drawn for.
    row_major float4x4 TargetToSource;
    row_major float4x4 SourceToTarget;
    row_major float4x4 TargetToPrevious;
    uint2 OutputSize;
    uint2 RenderSize;
    uint Flags;
    float ProjectionA;
    float ProjectionB;
    uint Padding;
};
#define INVERTED 1
#define HISTORY 2

SamplerState LinearClamp : register(s0);

float2 UV(float2 pixel, uint2 size) { return (pixel + 0.5) / float2(size); }
float2 NDC(float2 uv) { return uv * float2(2, -2) + float2(-1, 1); }
float2 FromNDC(float2 ndc) { return ndc * float2(0.5, -0.5) + 0.5; }
bool Inside(float2 uv) { return all(uv >= 0.0) && all(uv <= 1.0); }

float3 Project(float2 uv, float z, row_major float4x4 m) {
    float4 p = mul(float4(NDC(uv), z, 1.0), m);
    return float3(FromNDC(p.xy / max(p.w, 1e-6)), p.z / max(p.w, 1e-6));
}

float LinearDepth(float z) { return abs(ProjectionB) / max(abs(z - ProjectionA), 1e-7); }
bool Weapon(float z) { return LinearDepth(z) < 0.75; }
float NearOrder(float z) { return (Flags & INVERTED) != 0 ? z : 1.0 - z; }
float FromNearOrder(float z) { return NearOrder(z); }
uint SplatKey(float z) {
    // (Nought has two signs, and one of them would count as the largest number.)
    return (asuint(NearOrder(saturate(z))) & 0x7fffffff) + 1;
}

#ifdef TURN
Texture2D<float4> Source : register(t0);
Texture2D<float4> Previous : register(t1);
RWTexture2D<float4> Output : register(u0);

float3 MirrorBokeh(float2 raw) {
    float2 border = saturate(raw);
    float2 excess = abs(raw - border);
    float overshoot = max(excess.x, excess.y);
    float2 reflected = 1.0 - abs(frac(raw * 0.5) * 2.0 - 1.0);
    float2 uv = lerp(border, reflected, smoothstep(0.0, 0.03, overshoot));
    float2 radius = clamp(overshoot * 0.65 * OutputSize.y, 2.0, 64.0) / float2(OutputSize);
    float3 blurred = 0.0;
    [unroll] for (int y = -1; y <= 1; ++y) {
        [unroll] for (int x = -1; x <= 1; ++x) {
            float2 at = uv + float2(x, y) * radius;
            at = 1.0 - abs(frac(at * 0.5) * 2.0 - 1.0);
            float weight = (x == 0 ? 2.0 : 1.0) * (y == 0 ? 2.0 : 1.0) / 16.0;
            blurred += weight * Source.SampleLevel(LinearClamp, at, 0).rgb;
        }
    }
    return lerp(Source.SampleLevel(LinearClamp, border, 0).rgb, blurred, smoothstep(0.0, 0.03, overshoot));
}

float3 Rotation(float2 uv) {
    float farZ = (Flags & INVERTED) != 0 ? 0.0 : 1.0;
    float2 src = Project(uv, farZ, TargetToSource).xy;
    if (Inside(src)) return Source.SampleLevel(LinearClamp, src, 0).rgb;
    float2 prev = Project(uv, farZ, TargetToPrevious).xy;
    if ((Flags & HISTORY) != 0 && all(abs(NDC(prev)) < 0.996)) return Previous.SampleLevel(LinearClamp, prev, 0).rgb;
    return MirrorBokeh(src);
}

[numthreads(16, 16, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= OutputSize)) return;
    Output[id.xy] = float4(Rotation(UV(id.xy, OutputSize)), Source.Load(int3(id.xy, 0)).a);
}
#endif

#ifdef BEHIND
Texture2D<float4> Source : register(t0);
Texture2D<float> Depth : register(t1);
Texture2D<float4> Older : register(t2);
RWTexture2D<float4> Newer : register(u0);

[numthreads(16, 16, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    uint2 p = id.xy;
    uint2 halfSize = (RenderSize + 1) / 2;
    if (any(p >= halfSize)) return;
    float2 uv = UV(p, halfSize);
    float z = Depth.Load(int3(min(uint2(saturate(uv) * RenderSize), RenderSize - 1), 0));
    float meters = LinearDepth(z);
    float4 value = Weapon(z) ? 0.0 : float4(Source.SampleLevel(LinearClamp, uv, 0).rgb, min(meters, 65504.0));
    if ((Flags & HISTORY) != 0) {
        float3 prev = Project(uv, z, TargetToPrevious);
        if (Inside(prev.xy)) {
            float4 older = Older.Load(int3(min(uint2(prev.xy * halfSize), halfSize - 1), 0));
            // What was seen behind something nearer stays. (No depth: nothing is known there.)
            if (older.a >= 0.75 && (value.a == 0.0 || older.a > meters * 1.05)) value = older;
        }
    }
    Newer[p] = value;
}
#endif

#ifdef CLEAR
RWTexture2D<uint> Keys : register(u0);
RWTexture2D<uint> SplatSource : register(u1);

[numthreads(16, 16, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= RenderSize)) return;
    Keys[id.xy] = 0;
    SplatSource[id.xy] = 0;
}
#endif

#if defined(REACH) || defined(WHOSE)
Texture2D<float> Depth : register(t0);
RWTexture2D<uint> Keys : register(u0);
#ifdef WHOSE
RWTexture2D<uint> SplatSource : register(u1);
#endif

[numthreads(16, 16, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    uint2 src = id.xy;
    if (any(src >= RenderSize)) return;
    float z = Depth.Load(int3(src, 0));
    if (Weapon(z)) return;
    float3 dst = Project(UV(src, RenderSize), z, SourceToTarget);
    if (!Inside(dst.xy)) return;
    int2 base = int2(floor(dst.xy * RenderSize - 0.5));
    uint key = SplatKey(dst.z);
    [unroll] for (int y = 0; y < 2; ++y) {
        [unroll] for (int x = 0; x < 2; ++x) {
            int2 p = base + int2(x, y);
            if (all(p >= 0) && all(p < int2(RenderSize))) {
#ifdef REACH
                InterlockedMax(Keys[p], key);
#else
                // (Of several as near as each other always the same one.)
                if (Keys[p] == key) InterlockedMax(SplatSource[p], src.y * RenderSize.x + src.x + 1);
#endif
            }
        }
    }
}
#endif

#ifdef MOVED
Texture2D<float4> Source : register(t0);
Texture2D<float> Depth : register(t1);
Texture2D<float4> Behind : register(t2);
RWTexture2D<float4> Output : register(u0);
RWTexture2D<uint> Keys : register(u1);
RWTexture2D<uint> SplatSource : register(u2);

float DepthAt(float2 uv) {
    return Depth.Load(int3(min(uint2(saturate(uv) * RenderSize), RenderSize - 1), 0));
}

uint2 SplatPixel(uint index) {
    return uint2((index - 1) % RenderSize.x, (index - 1) / RenderSize.x);
}

float3 SplatColor(uint index) {
    return Source.SampleLevel(LinearClamp, UV(SplatPixel(index), RenderSize), 0).rgb;
}

float3 ResolveSplat(uint index, uint2 outputPixel) {
    uint2 src = SplatPixel(index);
    float2 srcUV = UV(src, RenderSize);
    float2 shift = Project(srcUV, Depth.Load(int3(src, 0)), SourceToTarget).xy - srcUV;
    float2 delta = shift * OutputSize;
    // (Less than half a pixel: as sharp as it was drawn.)
    if (dot(delta, delta) < 0.25) return Source.Load(int3(outputPixel, 0)).rgb;
    return Source.SampleLevel(LinearClamp, UV(outputPixel, OutputSize) - shift, 0).rgb;
}

float3 HoleColor(int2 p, float2 uv) {
    const int2 dirs[8] = {int2(1,0), int2(-1,0), int2(0,1), int2(0,-1), int2(1,1), int2(-1,1), int2(1,-1), int2(-1,-1)};
    uint nearest[8];
    float depth[8];
    float distance[8];
    float bg = 2.0;
    [unroll] for (int i = 0; i < 8; ++i) {
        nearest[i] = 0;
        depth[i] = 0.0;
        distance[i] = 0.0;
        int step = 1;
        [loop] for (int j = 0; j < 11; ++j) {
            int2 q = p + dirs[i] * step;
            if (any(q < 0) || any(q >= int2(RenderSize))) break;
            uint index = SplatSource[q];
            if (index != 0) {
                nearest[i] = index;
                depth[i] = asfloat(Keys[q] - 1);
                distance[i] = float(step);
                bg = min(bg, depth[i]);
                break;
            }
            step += max(1, step >> 1);
        }
    }
    float4 cached = 0.0;
    if (bg <= 1.0 && (Flags & HISTORY) != 0) {
        float3 prev = Project(uv, FromNearOrder(bg), TargetToPrevious);
        if (Inside(prev.xy)) {
            uint2 halfSize = (RenderSize + 1) / 2;
            cached = Behind.Load(int3(min(uint2(prev.xy * halfSize), halfSize - 1), 0));
            if (cached.a < max(0.75, 0.90 * LinearDepth(prev.z))) cached.a = 0.0;
        }
    }
    float3 color = Source.Load(int3(min(uint2(uv * OutputSize), OutputSize - 1), 0)).rgb;
    if (cached.a > 0.0) {
        color = cached.rgb;
    } else if (bg <= 1.0) {
        float4 sum = 0.0;
        [unroll] for (int k = 0; k < 8; ++k) {
            if (nearest[k] != 0 && abs(depth[k] - bg) < 0.05) {
                float weight = exp(-120.0 * abs(depth[k] - bg)) / (distance[k] + 1.0);
                sum += float4(SplatColor(nearest[k]) * weight, weight);
            }
        }
        if (sum.w > 0.0) color = sum.rgb / sum.w;
    }
    return color;
}

[numthreads(16, 16, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= OutputSize)) return;
    float2 uv = UV(id.xy, OutputSize);
    float4 here = Source.Load(int3(id.xy, 0));
    float3 color = here.rgb;
    if (!Weapon(DepthAt(uv))) {
        int2 p = min(int2(uv * RenderSize), int2(RenderSize) - 1);
        uint index = SplatSource[p];
        color = index != 0 ? ResolveSplat(index, id.xy) : HoleColor(p, uv);
    }
    Output[id.xy] = float4(color, here.a);
}
#endif
