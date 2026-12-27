struct Instance {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) shape: vec4<f32>,
};
struct Vertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) kind: f32,
};
@vertex fn vertex(input: Instance, @builtin(vertex_index) index: u32) -> Vertex {
    var corners = array<vec2<f32>, 6>(
        vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.),
        vec2(-1., -1.), vec2(1., 1.), vec2(-1., 1.)
    );
    let uv = corners[index];
    let angle = input.shape.w;
    let rotated = vec2(uv.x * cos(angle) - uv.y * sin(angle),
                       uv.x * sin(angle) + uv.y * cos(angle));
    var out: Vertex;
    out.clip = vec4(input.position + rotated * input.shape.yz, 0., 1.);
    out.uv = uv;
    out.color = input.color;
    out.kind = input.shape.x;
    return out;
}
@fragment fn fragment(in: Vertex) -> @location(0) vec4<f32> {
    let p = in.uv;
    var c = in.color.rgb;
    if in.kind < 0.5 {
        let weave = 0.025 * sin(p.x * 450.) * sin(p.y * 450.);
        c += vec3(weave);
    } else if in.kind < 1.5 {
        // Rounded embroidered strands with a fine twisted highlight.
        let q = vec2((p.x + p.y) * 0.7071, (p.y - p.x) * 0.7071);
        let d = length(vec2(max(abs(q.x) - 0.72, 0.), q.y));
        if d > 0.36 { discard; }
        let light = 0.65 + 0.35 * sqrt(max(0., 1. - d / 0.36));
        c *= light + 0.10 * sin(q.x * 42. + q.y * 16.);
    } else if in.kind < 2.5 {
        // Shaded spool with elliptical rims and wound thread.
        let edge = abs(p.x);
        let top = length(vec2(p.x, (p.y - 0.73) * 3.8));
        let bottom = length(vec2(p.x, (p.y + 0.73) * 3.8));
        if (edge > 0.72 || abs(p.y) > 0.73) && min(top, bottom) > 0.97 { discard; }
        if top < 0.97 || bottom < 0.97 {
            c = vec3(0.66, 0.40, 0.24) * (0.75 + 0.25 * (1. - edge));
            if top < 0.22 { c *= 0.4; }
        } else {
            c *= (0.55 + 0.45 * sqrt(max(0., 1. - p.x*p.x))) *
                 (0.90 + 0.10 * cos(p.y * 90.));
        }
    } else if in.kind < 3.5 {
        c *= 0.75 + 0.15 * cos((p.x + p.y) * 25.);
    } else if in.kind < 4.5 {
        c *= 0.8 + 0.2 * (1. - abs(p.y));
    }
    return vec4(c, in.color.a);
}
