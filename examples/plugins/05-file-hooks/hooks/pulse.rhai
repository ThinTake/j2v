// Shared pulse hook: scales the node with a sine heartbeat.
// Loaded via `"onFrame": "file:hooks/pulse.rhai"` — the whole file is the
// hook body, evaluated once per active frame with the node frame scope
// (t, dt, progress, props, state, audio, ...). Helper functions may live
// in the same file; they are (re)defined per evaluation. Per-node tuning
// still flows through `props` (each node keeps its own `state`).
fn heartbeat(t, rate) {
    0.5 + 0.5 * sin(t * rate)
}

let offset = get(props, "phase_offset", 0.0);
state.phase = if state.contains("phase") { state.phase + dt * 2.0 } else { offset };
let pulse = 0.82 + 0.34 * heartbeat(t + offset, 5.2) * (0.35 + 0.65 * ease_out_cubic(progress));
#{
    style: #{
        transform: `scale(${round(pulse * (1.0 + 0.05 * sin(state.phase)), 4)})`,
        opacity: `${clamp(0.35 + 0.65 * progress, 0.0, 1.0)}`
    }
}
