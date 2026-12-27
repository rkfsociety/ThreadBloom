struct VertexIn {
    @location(0) center: vec2<f32>,
    @location(1) tint: vec4<f32>,
    @location(2) shape: vec4<f32>,
    @location(3) position: vec3<f32>,
    @location(4) normal: vec3<f32>,
    @location(5) material: vec2<f32>,
};
struct VertexOut {
    @location(3) @interpolate(flat) pattern: f32,
    @location(4) @interpolate(flat) fill: f32,
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) tint: vec4<f32>,
    @location(2) material: vec2<f32>,
};
fn rotate(p: vec3<f32>) -> vec3<f32> {
    let a = -0.61;
    let b = 0.06;
    let q = vec3(p.x, p.y*cos(a)-p.z*sin(a), p.y*sin(a)+p.z*cos(a));
    return vec3(q.x*cos(b)+q.z*sin(b), q.y, -q.x*sin(b)+q.z*cos(b));
}
@vertex fn vertex(v: VertexIn) -> VertexOut {
    let p = rotate(v.position);
    var out: VertexOut;
    out.clip = vec4(v.center + p.xy * v.shape.yz, 0.5 + p.z*0.20, 1.);
    out.normal = rotate(v.normal);
    out.tint = v.tint;
    out.pattern = v.shape.x;
    out.fill = v.shape.w;
    out.material = v.material;
    return out;
}
@fragment fn fragment(v: VertexOut) -> @location(0) vec4<f32> {
    let n = normalize(v.normal);
    let key = max(dot(n, normalize(vec3(-0.45, 0.75, -0.85))), 0.);
    let rim = pow(1. - abs(n.z), 3.);
    let spec = pow(max(dot(n, normalize(vec3(-0.25, 0.35, -1.))), 0.), 24.);
    let light = 0.39 + 0.61 * key;
    var color = v.tint.rgb;
    if v.material.x > 1.5 {
        color *= 0.22;
    } else if v.material.x < 0.5 {
        // Fine concentric grain on the wooden flanges.
        let grain = sin(v.material.y * 115. + n.x * 2.);
        color = mix(color, vec3(0.82, 0.52, 0.27), 0.16) * (0.95 + 0.05 * grain);
        color += vec3(0.12, 0.085, 0.045) * spec;
        if v.material.y > 0.8 { color += vec3(0.09, 0.065, 0.035); }
    } else {
        // The tint pattern carries the winding phase in its fractional part.
        let strand = v.material.y * 155. + n.x * 3. + fract(v.pattern) * 6.2831853;
        let height = (v.material.y + 0.61) / 1.22;
        let coverage = 1. - smoothstep(v.fill, v.fill + 0.018, height);
        let bare = color * 0.48 + vec3(0.025);
        let yarn = color * (1.05 + 0.19 * cos(strand))
            + vec3(0.24, 0.20, 0.15) * spec + color * rim * 0.12;
        color = mix(bare, yarn, coverage);
        let pattern = floor(v.pattern);
        let band = v.material.y * 5. + pattern * 0.5;
        if abs(band - round(band)) < 0.16 && band > -0.5 && band < pattern + 0.5 {
            color = mix(color, vec3(0.055), 0.58);
        }
    }
    return vec4(color * light * v.tint.a, 1.);
}
