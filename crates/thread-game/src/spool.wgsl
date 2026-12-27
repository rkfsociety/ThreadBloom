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
    let light = 0.47 + 0.53 * max(dot(n, normalize(vec3(-0.4, 0.7, -0.8))), 0.);
    var color = v.tint.rgb;
    if v.material.x>1.5 {color *= 0.28;} else if v.material.x < 0.5 {
        let bevel = 0.95 + 0.05*sin(v.material.y*90.);
        color = mix(color, vec3(1.), 0.11)*bevel;
        if v.material.y > 0.8 { color += vec3(0.085); }
        if v.material.y > 0.67 && v.material.y < 0.84 && n.y > 0.3 {color *= 0.38;}
    } else {
        let strand = v.material.y*96. + n.x*2.5;
        let glint = pow(max(dot(n,normalize(vec3(-0.25,0.2,-1.))),0.),14.);
        // The thread advances up the bobbin without moving any vertices.
        let height = (v.material.y + 0.61) / 1.22;
        let coverage = 1. - smoothstep(v.fill, v.fill + 0.018, height);
        let bare = color*0.68 + vec3(0.035*glint);
        let yarn = color*(1.06 + 0.24*cos(strand)) + vec3(0.19*glint);
        color = mix(bare, yarn, coverage);
        // Matching bands on the bobbin and its stitches encode palette order.
        let band = v.material.y * 5. + v.pattern * 0.5;
        if abs(band - round(band)) < 0.16 && band > -0.5 && band < v.pattern + 0.5 {
            color = mix(color, vec3(0.055), 0.58);
        }
    }
    return vec4(color * light * v.tint.a, 1.);
}
