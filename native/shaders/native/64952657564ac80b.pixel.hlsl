// BINDS: 54cdbeb7fb4d735a
// BINDS: ef9a96d2905aed7a (QUAD_MASK=1)
// Deferred clustered lighting for coated materials, form 0. The body is in
// 612df2975f0911b8.lighting.hlsli. Build with ps_6_6, -E main, -HV 2021 and
// -O3; -D QUAD_MASK=1 for the packed quad root layout.
// Build: dxc -T ps_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -Fo 64952657564ac80b.pixel.dxil shaders/native/64952657564ac80b.pixel.hlsl
// Build: dxc -T ps_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -D QUAD_MASK=1 -Fo 64952657564ac80b.quad-mask-pixel.dxil shaders/native/64952657564ac80b.pixel.hlsl
#define COAT 1
#ifndef QUAD_MASK
#define QUAD_MASK 0
#endif

cbuffer CB0 : register(b0, space0) { uint4 root[5]; };
cbuffer CB129 : register(b129, space1) { float4 camera[4096]; };
cbuffer CB128 : register(b128, space1) { float4 frame[4096]; };
cbuffer CB130 : register(b130, space1) { float4 transmission[4096]; };
SamplerState sampler0 : register(s0, space0);
SamplerState sampler1 : register(s1, space0);
SamplerState sampler2 : register(s2, space0);
SamplerState sampler3 : register(s3, space0);
SamplerState sampler4 : register(s4, space0);
ByteAddressBuffer view : register(t129, space1);
ByteAddressBuffer scene : register(t128, space1);
ByteAddressBuffer descriptors : register(t252, space1);
ByteAddressBuffer sunData : register(t131, space1);
ByteAddressBuffer rimData : register(t130, space1);
Texture2D<float4> normalTexture : register(t32, space2);
Texture2D<float4> layerTexture : register(t29, space2);
Texture2D<float4> stencilTexture : register(t20, space2);
Texture2D<float4> albedoTexture : register(t26, space2);
Texture2D<uint4> waterTiles : register(t22, space2);
Texture2D<float4> depthTexture : register(t28, space2);
Texture2D<float4> coatTexture : register(t35, space2);
Texture2D<float4> materialTexture : register(t24, space2);
ByteAddressBuffer materialIDs : register(t5, space2);
ByteAddressBuffer materials : register(t4, space2);
Texture2D<float4> waterFront : register(t37, space2);
Texture2D<float4> waterBack : register(t25, space2);
Texture2D<float4> absorbInner : register(t27, space2);
Texture2D<float4> absorbOuter : register(t23, space2);
Texture2D<float4> scatterInner : register(t34, space2);
Texture2D<float4> scatterOuter : register(t21, space2);
Texture2D<float4> palette : register(t18, space2);
Texture2D<float4> occluderMask : register(t36, space2);
Texture2D<float4> contactTexels : register(t38, space2);
Texture2D<float4> contactDepth : register(t13, space2);
Texture2D<float4> contactWarp : register(t17, space2);
Texture2D<float4> contactLayer : register(t14, space2);
ByteAddressBuffer sunScale : register(t8, space2);
Texture1D<float4> sunFade : register(t33, space2);
Texture3D<uint4> clusterWords : register(t12, space2);
ByteAddressBuffer lights : register(t0, space2);
ByteAddressBuffer shadowTiles : register(t3, space2);
Texture2D<uint4> shadowCells : register(t10, space2);
Texture2D<uint4> shadowMasks : register(t11, space2);
ByteAddressBuffer lightClip : register(t1, space2);
Texture2D<float4> areaTable : register(t9, space2);
ByteAddressBuffer lightColors : register(t2, space2);
ByteAddressBuffer exposureData : register(t6, space2);
Texture2D<float4> splitSum : register(t19, space2);
Texture2D<float4> indirectDiffuse : register(t30, space2);
Texture2D<float4> tracedA : register(t16, space2);
Texture2D<float4> tracedB : register(t15, space2);
ByteAddressBuffer occlusionData : register(t7, space2);
Texture2D<float4> bentNormals : register(t31, space2);

#define SUN_SCALE_OFFSET(o) (((o) >> 12u) & 12u)
#define SUN_OFFSET(o) (((o) >> 4u) & 12u)
#define EXPOSURE_OFFSET(o) (((o) >> 16u) & 12u)
#define OCCLUSION_OFFSET(o) (((o) >> 14u) & 12u)

struct Surface;
Surface fetchSurface(int3 at);
void transmissionRects(uint descriptorBase, uint bundle, out float4 outer, out float4 inner);
float3 storedLight(int3 at, float exposure);

#include "612df2975f0911b8.lighting.hlsli"

Surface fetchSurface(int3 at)
{
    Surface s;
    float4 normal = normalTexture.Load(at);
    float4 albedo = albedoTexture.Load(at);
    float4 layer = layerTexture.Load(at);
    float4 coat = coatTexture.Load(at);
    s.material = materialTexture.Load(at);
    s.normal = decodeNormal(normal.yzw);
    s.gloss = normal.x;
    s.albedo = albedo.xyz;
    s.extra = albedo.w;
    s.layer = layer.y;
    s.stencil = asuint(stencilTexture.Load(at).y);
    s.materialID = (byteOf(layer.w) << 8u) | byteOf(layer.z);
    s.depth = depthTexture.Load(at).x;
    s.coatNormal = decodeNormal(coat.yzw);
    s.coatRoughness = coat.x;
    return s;
}

void transmissionRects(uint descriptorBase, uint bundle, out float4 outer, out float4 inner)
{
    outer = transmission[0u + bundle];
    inner = transmission[1u + bundle];
}

float3 storedLight(int3 at, float exposure)
{
    return 0.0f;
}
