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
    @location(5) local: vec3<f32>,
};
fn rotate(p: vec3<f32>) -> vec3<f32> {
    let a = -0.61;
    let b = 0.06;
    let q = vec3(p.x, p.y*cos(a)-p.z*sin(a), p.y*sin(a)+p.z*cos(a));
    return vec3(q.x*cos(b)+q.z*sin(b), q.y, -q.x*sin(b)+q.z*cos(b));
}
@vertex fn vertex(v: VertexIn) -> VertexOut {
    let spin = fract(v.shape.x) * 6.2831853;
    let cs = cos(spin);
    let sn = sin(spin);
    var position = v.position;
    if v.material.x > 0.5 && v.material.x < 1.5 {
        let radius = (0.30 + 0.34 * sqrt(clamp(v.shape.w,0.,1.))) / 0.64;
        position.x *= radius;
        position.z *= radius;
        position.y = -0.60 + (position.y + 0.60) * clamp(v.shape.w,0.,1.);
    }
    let local = vec3(position.x*cs-position.z*sn, position.y, position.x*sn+position.z*cs);
    let normal = vec3(v.normal.x*cs-v.normal.z*sn, v.normal.y, v.normal.x*sn+v.normal.z*cs);
    let p = rotate(local);
    var out: VertexOut;
    out.clip = vec4(v.center + p.xy * v.shape.yz, 0.5 + p.z*0.20, 1.);
    out.normal = rotate(normal);
    out.tint = v.tint;
    out.pattern = v.shape.x;
    out.fill = v.shape.w;
    out.material = v.material;
    out.local = v.position;
    return out;
}
@fragment fn fragment(v: VertexOut) -> @location(0) vec4<f32> {
    let n = normalize(v.normal);
    let key = max(dot(n, normalize(vec3(-0.45, 0.75, -0.85))), 0.);
    let rim = pow(1. - abs(n.z), 3.);
    let spec = pow(max(dot(n, normalize(vec3(-0.25, 0.35, -1.))), 0.), 24.);
    let light = 0.68 + 0.32 * key;
    var color = mix(v.tint.rgb, vec3(0.95,0.89,0.83), 0.08);
    if v.material.x > 1.5 {
        color = vec3(0.35,0.27,0.21);
    } else if v.material.x < 0.5 {
        let radius = length(v.local.xz);
        let grain = sin(radius * 115. + sin(v.local.x * 19.) * 1.4);
        color = vec3(0.90, 0.79, 0.66) * (0.98 + 0.025 * grain);
        color += vec3(0.07, 0.055, 0.04) * spec;
    } else {
        // Soft cotton helix and cross-twist, filtered at small pixel sizes.
        let angle = atan2(v.local.z, v.local.x);
        let strand = v.material.y * 115. - angle * 2.;
        let detail = 1. - smoothstep(0.8, 3.2, fwidth(strand));
        let twist = cos(angle * 17. + v.material.y * 180.) * detail;
        let fiber = (0.88 + 0.15 * cos(strand) * detail + 0.04 * twist);
        let height = (v.material.y + 0.60) / 1.20;
        let ridge = exp(-pow((height-0.98)*30.,2.));
        color = color * fiber * 1.08
            + vec3(0.04,0.035,0.03)*ridge*detail
            + color * rim * 0.08;
    }
    return vec4(color * light, v.tint.a);
}
