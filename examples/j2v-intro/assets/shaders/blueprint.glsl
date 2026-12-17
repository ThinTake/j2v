uniform float speed;
uniform float intensity;
uniform vec4 colorA;
uniform vec4 colorB;

float hash21(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 res = iResolution.xy;
    vec2 uv = fragCoord / res;
    vec2 p = (fragCoord - 0.5 * res) / res.y;
    float t = iTime * speed;

    vec2 cell = fragCoord / 64.0;
    vec2 gf = abs(fract(cell + vec2(t * 0.04, 0.0)) - 0.5);
    float line = smoothstep(0.475, 0.5, max(gf.x, gf.y));
    float subCoord = max(abs(fract(fragCoord.x / 16.0) - 0.5), abs(fract(fragCoord.y / 16.0) - 0.5));
    float sub = smoothstep(0.48, 0.5, subCoord);

    float sweep = exp(-22.0 * abs(uv.x - fract(t * 0.16)));
    vec2 q1 = p - vec2(-0.62, 0.20);
    vec2 q2 = p - vec2(0.58, -0.22);
    float glowA = exp(-4.8 * dot(q1, q1));
    float glowB = exp(-6.0 * dot(q2, q2));

    vec3 col = vec3(0.016, 0.030, 0.070);
    col += colorA.rgb * glowA * 0.72;
    col += colorB.rgb * glowB * 0.42;
    col += vec3(0.13, 0.26, 0.58) * line * 0.20;
    col += vec3(0.10, 0.18, 0.36) * sub * 0.10;
    col += colorA.rgb * sweep * 0.18;

    float grain = hash21(floor(fragCoord * 0.5) + vec2(floor(t * 30.0)));
    col += (grain - 0.5) * 0.024;

    float vig = smoothstep(1.10, 0.20, length((uv - 0.5) * vec2(1.10, 1.0)));
    col *= 0.32 + 0.68 * vig;
    fragColor = vec4(col * intensity, 1.0);
}
