// These WaveSize(32) sites read the first active lane in the same basic
// block as their ballot of true. A predicate ballot or a change of active
// lanes between the two would NOT be equivalent. Leave those reads alone.
// Build with -D VCRR_PC_SHADOW_FIRST=1 for VCRR_PC_RENDER_SWAP only.
// Keep the ballot at the original instruction for byte-identical stock
// builds. DXC retains even an unused ballot, so omit it in the variant.
uint4 shadow_first_mask()
{
#ifdef VCRR_PC_SHADOW_FIRST
    return 0u;
#else
    return WaveActiveBallot(true);
#endif
}

uint shadow_first(uint value, uint4 active)
{
#ifdef VCRR_PC_SHADOW_FIRST
    return WaveReadLaneFirst(value);
#else
    return WaveReadLaneAt(value, firstbitlow(active.x));
#endif
}
