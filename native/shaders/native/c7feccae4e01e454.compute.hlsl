// VCRR_PC_C7FECCAE. The class-zero march in the pack is already gather_classified.
// In this class every broadcast is of a root/constant value, a group-indexed tile,
// a read-only buffer at a group-uniform address, or a function of those values.
// In particular detailRow comes from M[31].z, never a per-ray step. Let the
// driver keep those values uniform without forcing a lane read at each use.
// Keep this override local to class zero. Other classes also have light lists.
// Build: dxc -T cs_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -I shaders/replace -Fo c7feccae4e01e454.compute.dxil shaders/native/c7feccae4e01e454.compute.hlsl
#define GATHER_CLASS 0
#define WaveReadLaneFirst(value) (value)
#include "gather_classified.hlsli"
#undef WaveReadLaneFirst
