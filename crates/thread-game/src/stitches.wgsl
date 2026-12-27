struct Instance {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) shape: vec4<f32>,
};
struct Vertex {
    @location(3) @interpolate(flat) pattern: f32,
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
    var offset = uv * input.shape.yz;
    if input.shape.x == 4. {
        let v = uv * vec2(input.shape.y, 0.004);
        offset = vec2((v.x*cos(angle)-v.y*sin(angle))/input.shape.z,
                      v.x*sin(angle)+v.y*cos(angle));
    }
    var out: Vertex;
    out.clip = vec4(input.position + offset, 0., 1.);
    out.uv = uv;
    out.color = input.color;
    out.kind = input.shape.x;
    out.pattern = input.shape.w;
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
        let band = q.x * 3.8 + in.pattern * 0.5;
        if abs(band - round(band)) < 0.16 && band > -0.5 && band < in.pattern + 0.5 {
            c = mix(c, vec3(0.055), 0.76);
        }
    } else if in.kind < 3.5 {
        c *= 0.75 + 0.15 * cos((p.x + p.y) * 25.);
    } else if in.kind < 4.5 {
        c *= 0.8 + 0.2 * (1. - abs(p.y));
    }
    return vec4(c, in.color.a);
}
