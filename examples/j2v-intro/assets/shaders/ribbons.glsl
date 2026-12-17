// 04-audio-aurora.glsl — Harmonic Sine-Wave Audio Aurora
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    vec2 p = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    float t = iTime * 1.15;

    vec3 col = vec3(0.035, 0.051, 0.086); // #090D16
    vec3 saffron = vec3(0.976, 0.451, 0.086);
    vec3 cyan    = vec3(0.220, 0.741, 0.973);
    vec3 indigo  = vec3(0.32, 0.38, 0.92);

    for (int i = 0; i < 6; i++) {
        float fi = float(i);
        float freq = 2.0 + fi * 0.85;
        float phase = t * (0.65 + fi * 0.16) + fi * 1.25;
        float amp = 0.07 + 0.035 * sin(t * 0.5 + fi);
        float waveY = sin(p.x * freq + phase) * amp
                    + cos(p.x * freq * 0.5 - phase * 0.7) * amp * 0.6
                    + (fi - 2.5) * 0.11;

        float dist = abs(p.y - waveY);
        float ribbon = 0.0045 / (dist + 0.0045);
        float halo = exp(-dist * 10.0) * 0.14;

        vec3 bandCol = mix(saffron, cyan, fi / 5.0);
        if (i == 2 || i == 4) bandCol = mix(bandCol, indigo, 0.45);
        col += bandCol * (ribbon * 0.12 + halo);
    }

    // Soft darken center-left for crisp code legibility
    float mask = smoothstep(0.0, 0.9, length(p - vec2(-0.25, 0.0)));
    col = mix(col * 0.55, col, mask);

    fragColor = vec4(col, 1.0);
}
