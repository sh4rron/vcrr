// Project to a face and then reconstruct the cube direction. At an edge,
// z wins ties, then y, then x. Keep the two rounded face offsets before
// the FMads. Passing the original direction would change filtering at seams.
float3 lightCubeDirection(float x, float y, float z)
{
    bool useZ = abs(z) >= abs(x) && abs(z) >= abs(y);
    bool useY = abs(y) >= abs(x);
    float major = select(useZ, z, select(useY, y, x));
    float scale = 1.0f / abs(major * 2.0f);
    float u = select(useZ, select(z < 0.0f, -x, x), select(useY, x, select(x < 0.0f, z, -z)));
    float v = select(useZ, -y, select(useY, select(y < 0.0f, -z, z), -y));
    u = mad(u * scale + 1.5f, 2.0f, -3.0f);
    v = mad(v * scale + 1.5f, 2.0f, -3.0f);

    float side = select(major < 0.0f, -1.0f, 1.0f);
    float rx = select(useZ, select(z < 0.0f, -u, u), select(useY, u, side));
    float ry = select(useZ, -v, select(useY, side, -v));
    float rz = select(useZ, side, select(useY, select(y < 0.0f, -v, v), select(x < 0.0f, u, -u)));
    return float3(rx, ry, rz);
}
