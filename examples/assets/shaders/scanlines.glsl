// Scanline and vignette overlay effect
// Creates dynamic CRT scanlines and subtle cyan vignette glow
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;

    // Scanline lines moving with time
    float scanline = sin(uv.y * 360.0 + iTime * 6.0) * 0.15;

    // Radial vignette mask
    vec2 p = uv - 0.5;
    float dist = length(p);
    float vignette = smoothstep(0.7, 0.2, dist);

    // Glowing cyan cyber tint with scanlines
    vec3 glow = vec3(0.0, 0.9, 1.0) * (0.08 + scanline);
    float alpha = (0.2 + scanline) * vignette;

    fragColor = vec4(glow, alpha);
}
