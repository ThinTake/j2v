// Companion template helpers for pulse-card. Pure fn()s only — no props capture.

fn soft_border(accent) {
    if accent == "#F97316" {
        "rgba(249,115,22,0.58)"
    } else if accent == "#34D399" {
        "rgba(52,211,153,0.55)"
    } else {
        "rgba(96,165,250,0.58)"
    }
}

fn glow_color(accent) {
    if accent == "#F97316" {
        "rgba(249,115,22,0.30)"
    } else if accent == "#34D399" {
        "rgba(52,211,153,0.26)"
    } else {
        "rgba(96,165,250,0.30)"
    }
}

// Builds a bounded fragment() loop for the bar stage.
fn render_bars(count, accent, phase) {
    let out = [];
    let n = to_int(count);
    if n < 1 { n = 1; }
    if n > 24 { n = 24; }
    for i in 0..n {
        let fi = to_float(i);
        let amp = 0.36 + 0.54 * (0.5 + 0.5 * sin(fi * 0.9));
        out.push(fragment("bar", #{
            idx: i,
            accent: accent,
            phase: phase + fi * 0.42,
            amp: amp
        }));
    }
    out
}
