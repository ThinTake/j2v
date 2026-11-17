// Image radial blur, tilt-shift, and vignette shader
// Samples iChannel0 with variable kernel blur based on focal distance
uniform float blurRadius;
uniform float vignetteStrength;

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    vec2 p = uv - 0.5;
    float dist = length(p);

    // Dynamic blur radius increasing away from the center
    float rad = (blurRadius > 0.0 ? blurRadius : 0.015) * smoothstep(0.15, 0.6, dist);

    // Multi-tap Poisson/circular blur kernel
    vec4 col = texture(iChannel0, uv) * 0.25;
    col += texture(iChannel0, uv + vec2(rad, 0.0)) * 0.125;
    col += texture(iChannel0, uv - vec2(rad, 0.0)) * 0.125;
    col += texture(iChannel0, uv + vec2(0.0, rad)) * 0.125;
    col += texture(iChannel0, uv - vec2(0.0, rad)) * 0.125;
    col += texture(iChannel0, uv + vec2(rad * 0.707, rad * 0.707)) * 0.0625;
    col += texture(iChannel0, uv - vec2(rad * 0.707, rad * 0.707)) * 0.0625;
    col += texture(iChannel0, uv + vec2(-rad * 0.707, rad * 0.707)) * 0.0625;
    col += texture(iChannel0, uv + vec2(rad * 0.707, -rad * 0.707)) * 0.0625;

    // Vignette
    float vig = smoothstep(0.75, 0.25, dist);
    float v_str = vignetteStrength > 0.0 ? vignetteStrength : 0.7;
    col.rgb *= mix(1.0, vig, v_str);

    fragColor = col;
}
