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
    let a = -0.37;
    let b = 0.06;
    let q = vec3(p.x, p.y*cos(a)-p.z*sin(a), p.y*sin(a)+p.z*cos(a));
    return vec3(q.x*cos(b)+q.z*sin(b), q.y, -q.x*sin(b)+q.z*cos(b));
}
@vertex fn vertex(v: VertexIn) -> VertexOut {
    let spin = fract(v.shape.x) * 6.2831853;
    let cs = cos(spin);
    let sn = sin(spin);
    var position = v.position;
    if (v.material.x > 0.5 && v.material.x < 1.5) || (v.material.x > 2.5 && v.material.x < 3.5) {
        let radius = select(0., sqrt(0.09 + (0.4096 - 0.09) * clamp(v.shape.w,0.,1.)) / 0.64, v.shape.w > 0.00001);
        position.x *= radius;
        position.z *= radius;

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
    let key = max(dot(n, vec3(-0.38,0.62,-0.69)), 0.);
    let fill = max(dot(n, vec3(0.75,0.20,-0.63)), 0.);
    let light = 0.28 + 0.91*key + 0.12*fill;
    let radius = length(v.local.xz);
    var color = v.tint.rgb;
    if v.material.x > 1.5 && v.material.x < 2.5 {
        color = vec3(0.22,0.13,0.07);
    } else if v.material.x > 3.5 {
        let phase = radius*44.+v.local.x*9.;
        let grain = cos(phase)*(1.-smoothstep(0.8,3.8,fwidth(phase)));
        let occlusion = 1.-0.55*smoothstep(0.24,0.61,abs(v.local.y));
        color = vec3(0.95,0.55,0.26)*(0.90+0.10*grain)*occlusion;
    } else if v.material.x < 0.5 {
        // The spool flanges identify the stitch color even when empty.
        let spec = max(0.,dot(n,normalize(vec3(-0.26,0.62,-0.83))));
        let cube = spec*spec*spec;
        let gloss = (cube*cube)*(cube*cube);
        let bevel = smoothstep(0.65,0.735,radius);
        color = v.tint.rgb*(1.12-0.29*bevel)+vec3(0.34,0.26,0.21)*gloss;
        color += vec3(0.13,0.09,0.06)*smoothstep(0.68,0.73,radius)*key;
    } else {
        // Helical wraps and fine ply follow the rotating mesh. Filter fibers
        // below a pixel, preserving the broad yarn ridges at rack scale.
        let phase = select(v.material.y*37.+v.local.x*3.,radius*65.,v.material.x > 2.5);
        let visibility = 1.-smoothstep(0.75,3.5,fwidth(phase));
        let ridge = 0.5+0.5*cos(phase);
        let ply_phase = phase*2.7+v.local.z*35.;
        let ply = cos(ply_phase)*(1.-smoothstep(0.6,3.0,fwidth(ply_phase)));
        let yarn = 0.96 + visibility*(0.52*(ridge-0.50)) + 0.055*ply;
        let edge_shadow = smoothstep(0.45,0.60,abs(v.material.y));
        color *= yarn * (0.98 + 0.10*key - 0.23*edge_shadow);
    }
    return vec4(color * light, v.tint.a);
}

