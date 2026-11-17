// Image ripple and chromatic aberration shader
// Distorts an input texture channel with sinusoidal waves and color fringing
uniform float amplitude;
uniform float speed;

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    vec2 p = uv - 0.5;
    float dist = length(p);

    float amp = amplitude > 0.0 ? amplitude : 0.025;
    float spd = speed > 0.0 ? speed : 3.0;

    // Sinusoidal ripple wave traveling outwards
    float wave = sin(dist * 24.0 - iTime * spd) * amp;
    vec2 distorted_uv = uv + normalize(p + 0.0001) * wave;

    // Subtle chromatic aberration
    float shift = 0.006;
    float r = texture(iChannel0, distorted_uv + vec2(shift, 0.0)).r;
    float g = texture(iChannel0, distorted_uv).g;
    float b = texture(iChannel0, distorted_uv - vec2(shift, 0.0)).b;
    float a = texture(iChannel0, distorted_uv).a;

    fragColor = vec4(r, g, b, a);
}
