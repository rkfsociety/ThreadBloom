struct VertexIn {
    @location(0) center: vec2<f32>,
    @location(1) tint: vec4<f32>,
    @location(2) shape: vec4<f32>,
    @location(3) position: vec3<f32>,
    @location(4) normal: vec3<f32>,
    @location(5) material: vec2<f32>,
};
struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) tint: vec4<f32>,
    @location(2) material: vec2<f32>,
};
fn rotate(p: vec3<f32>) -> vec3<f32> {
    let a = 0.40;
    let b = 0.20;
    let q = vec3(p.x, p.y*cos(a)-p.z*sin(a), p.y*sin(a)+p.z*cos(a));
    return vec3(q.x*cos(b)+q.z*sin(b), q.y, -q.x*sin(b)+q.z*cos(b));
}
@vertex fn vertex(v: VertexIn) -> VertexOut {
    let p = rotate(v.position);
    var out: VertexOut;
    out.clip = vec4(v.center + p.xy * v.shape.yz, 0.5 + p.z*0.20, 1.);
    out.normal = rotate(v.normal);
    out.tint = v.tint;
    out.material = v.material;
    return out;
}
@fragment fn fragment(v: VertexOut) -> @location(0) vec4<f32> {
    let n = normalize(v.normal);
    let light = 0.48 + 0.52 * max(dot(n, normalize(vec3(-0.4, 0.7, -0.8))), 0.);
    var color = v.tint.rgb;
    if v.material.x < 0.5 {
        color = vec3(0.65, 0.40, 0.23) * (0.95 + 0.05*sin(v.material.y*90.));
    } else {
        color *= 0.88 + 0.12*cos(v.material.y*180.);
    }
    return vec4(color * light, 1.);
}
