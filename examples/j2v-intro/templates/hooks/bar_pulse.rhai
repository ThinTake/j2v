// Per-bar stateful frame hook. Each bar node gets its own `state` map.
// Props arrive from the template fragment: index, phase, amp.

let idx = to_float(get(props, "index", 0));
let phase = get(props, "phase", 0.0);
let amp = get(props, "amp", 0.55);
let rate = 3.4 + idx * 0.22;

// Target pulse grows slightly as the scene enters, then springs toward it.
let envelope = 0.55 + 0.45 * ease_out_cubic(progress);
let target = 0.16 + amp * (0.5 + 0.5 * sin(t * rate + phase)) * envelope;

if !state.contains("s") {
    state.s = 0.24;
    state.v = 0.0;
}
let force = (target - state.s) * 110.0;
state.v = (state.v + force * dt) * 0.86;
state.s = clamp(state.s + state.v * dt, 0.12, 1.0);

let glow = 0.58 + 0.42 * state.s;
#{
    style: #{
        transform: `scaleY(${round(state.s, 4)})`,
        opacity: `${round(glow, 3)}`
    }
}
