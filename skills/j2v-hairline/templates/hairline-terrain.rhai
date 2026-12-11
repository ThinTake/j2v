// Hairline terrain generator (load-time Rhai, pure fns).
// One <svg> layer per solid via fragment() (see hairline-terrain.json):
// building one giant string in a single {{ }} blows the load-time ops budget
// (string += copies are charged per byte), per-pillar fragments stay cheap.
// Camera is the fixed Hairline 2:1 view: Cam(45, 0.5, S), centre (200, 166).

fn iso(x, y, z, s, ox, oy) {
    let c = 0.7071067811865476; // cos/sin(45deg)
    let X = (x - y) * c;
    let Y = (x + y) * c;
    [ox + s * X, oy + s * (Y * 0.5 - z * 0.8660254037844386)]
}

fn rrect(u0, v0, u1, v1, r) {
    let rr = to_float(r);
    let r2 = if rr > (u1 - u0) / 2.0 { (u1 - u0) / 2.0 } else { rr };
    let r3 = if r2 > (v1 - v0) / 2.0 { (v1 - v0) / 2.0 } else { r2 };
    let corners = [[u1 - r3, v1 - r3, 0.0], [u0 + r3, v1 - r3, 90.0],
                   [u0 + r3, v0 + r3, 180.0], [u1 - r3, v0 + r3, 270.0]];
    let out = [];
    for cn in corners {
        for k in 0..4 {
            let a = (cn[2] + 30.0 * to_float(k)) * 3.141592653589793 / 180.0;
            out.push([cn[0] + r3 * cos(a), cn[1] + r3 * sin(a), cos(a), sin(a)]);
        }
    }
    out
}

fn rings(x0, y0, x1, y1, r, b) {
    let ib = if (r - b) < 0.3 { 0.3 } else { r - b };
    [rrect(x0, y0, x1, y1, r), rrect(x0 + b, y0 + b, x1 - b, y1 - b, ib)]
}

fn chain_idx(n, a, b, through) {
    let fwd = [];
    let i = a;
    loop {
        fwd.push(i);
        if i == b { break; }
        i = (i + 1) % n;
    }
    for v in fwd { if v == through { return fwd; } }
    let bwd = [];
    i = a;
    loop {
        bwd.push(i);
        if i == b { break; }
        i = (i - 1 + n) % n;
    }
    bwd
}

fn front_run(ring) {
    let n = ring.len();
    let start = -1;
    for i in 0..n {
        let prev = ring[(i - 1 + n) % n];
        if ring[i][2] + ring[i][3] >= 0.0 && prev[2] + prev[3] < 0.0 { start = i; break; }
    }
    if start < 0 { return []; }
    let out = [];
    for k in 0..n {
        let q = ring[(start + k) % n];
        if q[2] + q[3] < 0.0 { break; }
        out.push(q);
    }
    out
}

fn path_str(pts, close) {
    let d = "M";
    for (p, idx) in pts {
        if idx > 0 { d += "L"; }
        d += `${round(p[0], 2)} ${round(p[1], 2)}`;
    }
    if close { d += "Z"; }
    d
}

fn prism(ring, inner, z0, z1, s, ox, oy) {
    // iso() inlined: per-point fn calls are what blow the ops budget
    let cc = 0.7071067811865476;
    let top = [];
    let bot = [];
    for q in ring {
        let X = (q[0] - q[1]) * cc;
        let Y = (q[0] + q[1]) * cc;
        top.push([ox + s * X, oy + s * (Y * 0.5 - z1 * 0.8660254037844386)]);
        bot.push([ox + s * X, oy + s * (Y * 0.5 - z0 * 0.8660254037844386)]);
    }
    let n = top.len();
    let left = 0; let right = 0; let up = 0; let down = 0;
    for i in 0..n {
        if top[i][0] < top[left][0] { left = i; }
        if top[i][0] > top[right][0] { right = i; }
        if top[i][1] < top[up][1] { up = i; }
        if bot[i][1] > bot[down][1] { down = i; }
    }
    let tc = chain_idx(n, left, right, up);
    let bc = chain_idx(n, right, left, down);
    let pts = [];
    for i in tc { pts.push(top[i]); }
    for i in bc { pts.push(bot[i]); }
    let sil = path_str(pts, true);
    let crease = "";
    if inner.len() > 0 {
        let run = front_run(inner);
        if run.len() > 1 {
            let cpts = [];
            for q in run {
                let X = (q[0] - q[1]) * cc;
                let Y = (q[0] + q[1]) * cc;
                cpts.push([ox + s * X, oy + s * (Y * 0.5 - z1 * 0.8660254037844386)]);
            }
            crease = path_str(cpts, false);
        }
    }
    #{ sil: sil, crease: crease }
}

fn dune_h(u, v) {
    4.0 + 25.0 * exp(-(((u - 0.22) * (u - 0.22)) + ((v - 0.74) * (v - 0.74))) / 0.07)
        + 12.0 * exp(-(((u - 0.8) * (u - 0.8)) + ((v - 0.26) * (v - 0.26))) / 0.035)
}

// One solid as a full <svg> layer (transparent ground: layers below show).
// Fragment vars arrive as bare identifiers, hence flat params.
fn pillar_svg(x0, y0, x1, y1, r, b, z0, z1, s, ox, oy, sw, plate, lo_c, stroke_c) {
    let rr = rings(x0, y0, x1, y1, r, b);
    let pr = prism(rr[0], rr[1], z0, z1, s, ox, oy);
    let svg = `<svg viewBox='0 0 400 320' xmlns='http://www.w3.org/2000/svg'><path d='${pr.sil}' fill='${plate}' stroke='${stroke_c}' stroke-width='${sw}' stroke-linejoin='round' stroke-linecap='round'/>`;
    if pr.crease != "" {
        svg += `<path d='${pr.crease}' fill='none' stroke='${lo_c}' stroke-width='${sw}' stroke-linecap='round'/>`;
    }
    svg + "</svg>"
}

fn dots_svg(cx, cy, h, s, ox, oy, hi_c, sil_c) {
    let svg = "<svg viewBox='0 0 400 320' xmlns='http://www.w3.org/2000/svg'>";
    for k in 0..9 {
        let dx = cx + to_float(k % 3 - 1) * 2.5;
        let dy = cy + to_float(k / 3 - 1) * 2.5;
        let q = iso(dx, dy, h, s, ox, oy);
        let fill = if k == 4 { hi_c } else { sil_c };
        svg += `<circle cx='${round(q[0], 2)}' cy='${round(q[1], 2)}' r='0.9' fill='${fill}'/>`;
    }
    svg + "</svg>"
}

fn render_terrain(p) {
    let cols = to_int(get(p, "cols", 7));
    let rows = to_int(get(p, "rows", 7));
    let cell = to_float(get(p, "cell", 14.0));
    let foot = to_float(get(p, "foot", 11.0));
    let s = to_float(get(p, "scale", 1.58));
    let sw = to_float(get(p, "stroke", 1.5));
    let heights = get(p, "heights", []);
    let plate = to_string(get(p, "plate", "#ffffff"));
    let hi_c = to_string(get(p, "hi", "#232327"));
    let sil_c = to_string(get(p, "sil", "#9a9aa2"));
    let lo_c = to_string(get(p, "lo", "#d3d3da"));
    let extx = to_float(cols) * cell;
    let exty = to_float(rows) * cell;

    let fit_pts = [[-6.0, -6.0, -5.0], [extx + 6.0, exty + 6.0, -5.0],
                   [extx + 6.0, -6.0, -5.0], [-6.0, exty + 6.0, -5.0], [0.0, 0.0, 44.0]];
    let mnx = 1e9; let mxx = -1e9; let mny = 1e9; let mxy = -1e9;
    for fp in fit_pts {
        let q = iso(fp[0], fp[1], fp[2], s, 0.0, 0.0);
        if q[0] < mnx { mnx = q[0]; }
        if q[0] > mxx { mxx = q[0]; }
        if q[1] < mny { mny = q[1]; }
        if q[1] > mxy { mxy = q[1]; }
    }
    let ox = 200.0 - (mnx + mxx) / 2.0;
    let oy = 166.0 - (mny + mxy) / 2.0;

    let hs = [];
    let peak_h = -1.0; let peak_i = 0; let peak_j = 0;
    for i in 0..cols {
        for j in 0..rows {
            let h = if heights.len() > 0 {
                to_float(heights[i * rows + j])
            } else {
                dune_h(to_float(i) / to_float(cols - 1), to_float(j) / to_float(rows - 1))
            };
            hs.push(h);
            if h > peak_h { peak_h = h; peak_i = i; peak_j = j; }
        }
    }

    let base = #{ x0: -6.0, y0: -6.0, x1: extx + 6.0, y1: exty + 6.0, r: 9.0, b: 2.2,
                  z0: -5.0, z1: 0.0, s: s, ox: ox, oy: oy, sw: sw,
                  plate: plate, lo_c: lo_c, stroke_c: sil_c };
    let out = [fragment("solid", base)];

    // painter order: diagonal by diagonal from the far corner
    for sum in 0..(cols + rows - 1) {
        for i in 0..cols {
            let j = sum - i;
            if j < 0 || j >= rows { continue; }
            let x0 = to_float(i) * cell + (cell - foot) / 2.0;
            let y0 = to_float(j) * cell + (cell - foot) / 2.0;
            let vars = #{ x0: x0, y0: y0, x1: x0 + foot, y1: y0 + foot, r: 2.6, b: 0.9,
                          z0: 0.0, z1: hs[i * rows + j], s: s, ox: ox, oy: oy, sw: sw,
                          plate: plate, lo_c: lo_c,
                          stroke_c: if i == peak_i && j == peak_j { hi_c } else { sil_c } };
            out.push(fragment("solid", vars));
        }
    }

    let dh = if peak_h < 0.6 { 0.6 } else { peak_h };
    out.push(fragment("dots", #{ cx: (to_float(peak_i) + 0.5) * cell,
                                  cy: (to_float(peak_j) + 0.5) * cell,
                                  h: dh, s: s, ox: ox, oy: oy, hi_c: hi_c, sil_c: sil_c }));
    out
}
