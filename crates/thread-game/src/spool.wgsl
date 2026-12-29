@group(0) @binding(0) var maple: texture_2d<f32>;
struct VertexIn {
    @location(0) center: vec2<f32>,
    @location(1) tint: vec4<f32>,
    @location(2) shape: vec4<f32>,
    @location(3) position: vec3<f32>,
    @location(4) normal: vec3<f32>,
    @location(5) material: vec2<f32>,
    @location(6) rotation: vec2<f32>,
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
    let cs = v.rotation.x;
    let sn = v.rotation.y;
    var position = v.position;
    var basis = v.normal;
    let yarn = v.material.x == 1.;
    if yarn {
        // Full segments use the radial direction stored in the mesh.
        // Only the final fractional segment needs a new direction.
        let t = min(v.position.x, clamp(v.shape.w, 0., 1.));
        let edge = v.position.y;
        var radial = v.normal;
        if v.position.x > v.shape.w {
            let angle = -1.57079633 - t * 125.663706;
            radial = vec3(cos(angle), 0., sin(angle));
        }
        let r = 0.621 - 0.028 * abs(edge);
        position = radial * r + vec3(0., (t - 0.5)*1.13 + edge*0.029, 0.);
        basis = radial + vec3(0., edge*0.86, 0.);
    }
    let local = vec3(position.x*cs-position.z*sn, position.y, position.x*sn+position.z*cs);
    let normal = vec3(basis.x*cs-basis.z*sn, basis.y, basis.x*sn+basis.z*cs);
    let p = rotate(local);
    var out: VertexOut;
    out.clip = vec4(v.center + p.xy * v.shape.yz, 0.5 + p.z*0.20, 1.);
    out.normal = rotate(normal);
    out.tint = v.tint;
    out.pattern = v.shape.x;
    out.fill = v.shape.w;
    out.material = v.material;
    out.local = position;
    if yarn {
        out.local.x = min(v.position.x, v.shape.w);
    }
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
        color = vec3(0.20,0.12,0.07);
    } else if v.material.x > 3.5 {
        let uv = vec2(0.5 + 0.49*v.local.x/0.50, 0.5-v.local.y/1.2);
        let coord = vec2<i32>(clamp(uv*vec2(64.,96.), vec2(0.), vec2(63.,95.)));
        let grain = textureLoad(maple, coord, 0).r;
        let contact = 1.-0.30*smoothstep(0.43,0.60,abs(v.local.y));
        let streak = 0.035*cos(v.local.y*18.+v.local.x*4.);
        color = vec3(0.93,0.56,0.28)*(0.25+1.06*grain+streak)*contact;
    } else if v.material.x < 0.5 {
        // The spool flanges identify the stitch color even when empty.
        let spec = max(0.,dot(n,normalize(vec3(-0.26,0.62,-0.83))));
        let cube = spec*spec*spec;
        let gloss = (cube*cube)*(cube*cube)*0.55;
        let bevel = smoothstep(0.65,0.735,radius);
        let coord = vec2<i32>(clamp(
            vec2(0.5+0.49*v.local.x/0.75,0.5-v.local.y/1.7)*vec2(64.,96.),
            vec2(0.),vec2(63.,95.)
        ));
        let grain = textureLoad(maple, coord, 0).r;
        color = v.tint.rgb*(1.08-0.24*bevel)*(0.94+0.16*grain)
            +vec3(0.10,0.07,0.04)*gloss;
        color += vec3(0.10,0.07,0.045)*smoothstep(0.68,0.73,radius)*key;
    } else {
        let wrap = v.local.x * 125.663706;
        let twist = wrap + v.material.y*4.8;
        let detail = 1.-smoothstep(0.35,1.65,fwidth(twist));
        let ply = cos(twist)*detail;
        let micro = cos(wrap*1.65-v.material.y*2.7+0.8)*detail;
        let cross_section = sqrt(max(0.,1.-v.material.y*v.material.y));
        let shade = 0.88 + 0.25*cross_section + 0.075*ply + 0.025*micro;
        let tip = 1.-smoothstep(0.012,0.050,abs(v.fill-v.local.x));
        color = color*(shade+0.10*tip) + vec3(0.14,0.085,0.035)*tip*key*0.16;
    }
    return vec4(color * light, v.tint.a);
}

