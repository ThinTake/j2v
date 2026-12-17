uniform float speed;
uniform float intensity;
uniform vec4 colorA;
uniform vec4 colorB;
uniform vec4 colorC;

float hash21(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 res = iResolution.xy;
    vec2 uv = fragCoord / res;
    vec2 p = (fragCoord - 0.5 * res) / res.y;
    float t = iTime * speed;

    float ribbonA = smoothstep(0.72, 0.04, abs(p.y + 0.27 * sin(p.x * 2.3 + t * 0.55) + 0.10 * sin(p.x * 5.2 - t * 0.85)));
    float ribbonB = smoothstep(0.52, 0.0, abs(p.y - 0.22 * sin(p.x * 1.8 - t * 0.42) + 0.16));
    float waveA = 0.55 + 0.45 * sin(p.x * 3.1 + t * 0.7);
    float waveB = 0.55 + 0.45 * cos(p.x * 2.6 - t * 0.6);

    vec2 q1 = p - vec2(-0.56, 0.16);
    vec2 q2 = p - vec2(0.58, -0.10);
    float glowA = exp(-4.2 * dot(q1, q1));
    float glowB = exp(-5.2 * dot(q2, q2));

    vec3 col = colorC.rgb * (0.72 + 0.45 * (1.0 - uv.y));
    col += colorA.rgb * (glowA * 0.85 + ribbonA * 0.24 * waveA);
    col += colorB.rgb * (glowB * 0.62 + ribbonB * 0.22 * waveB);

    vec2 gp = fract(fragCoord / 38.0) - 0.5;
    float dots = smoothstep(0.055, 0.0, length(gp));
    col += vec3(0.45, 0.62, 0.95) * dots * 0.11;

    float grain = hash21(floor(fragCoord * 0.5) + vec2(floor(t * 24.0)));
    col += (grain - 0.5) * 0.028;

    float vig = smoothstep(1.12, 0.22, length((uv - 0.5) * vec2(1.12, 1.0)));
    col *= 0.30 + 0.70 * vig;
    fragColor = vec4(col * intensity, 1.0);
}
