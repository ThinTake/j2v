// Generative dynamic plasma orb
// Renders an animated chromatic fluid orb inside local bounds
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / min(iResolution.x, iResolution.y);
    float d = length(uv);
    float angle = atan(uv.y, uv.x);

    // Dynamic undulating ripples
    float rings = sin(d * 20.0 - iTime * 3.5 + sin(angle * 3.0 + iTime));
    vec3 col = 0.5 + 0.5 * cos(iTime + uv.xyx + vec3(0.0, 2.0, 4.0));
    col *= smoothstep(0.48, 0.40, d) * (0.6 + 0.4 * rings);

    float alpha = smoothstep(0.49, 0.45, d);
    fragColor = vec4(col, alpha);
}
