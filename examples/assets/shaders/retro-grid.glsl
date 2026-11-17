// Retro neon wave grid (Shadertoy format)
uniform float speed;
uniform vec3 neonColor;

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    float spd = speed > 0.0 ? speed : 1.0;
    float t = iTime * spd;

    // Perspective grid rays
    vec3 col = vec3(0.04, 0.02, 0.1);
    float d = length(uv);
    float wave = sin(uv.y * 10.0 + t * 2.0) * 0.1;
    float grid = abs(sin(uv.x * 20.0 + wave)) * abs(cos(uv.y * 20.0));
    grid = smoothstep(0.8, 0.95, grid);

    vec3 tint = length(neonColor) > 0.0 ? neonColor : vec3(0.0, 0.9, 0.8);
    col += tint * grid * 1.5;

    // Glowing horizon line
    float horizon = smoothstep(0.02, 0.0, abs(uv.y - wave * 0.5));
    col += vec3(1.0, 0.2, 0.6) * horizon * 2.0;

    // Ambient radial glow
    col += vec3(0.1, 0.0, 0.2) * (1.0 - d);

    fragColor = vec4(col, 1.0);
}
