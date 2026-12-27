@group(0) @binding(0) var board: texture_2d<f32>;
struct Instance {
    @location(0) center: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) shape: vec4<f32>,
};
struct Vertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) side: f32,
};
@vertex fn vertex(v: Instance, @builtin(vertex_index) index: u32) -> Vertex {
    var corners = array<vec2<f32>, 6>(vec2(-1.,-1.),vec2(1.,-1.),vec2(1.,1.),
        vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.));
    let p = corners[index];
    var out: Vertex;
    out.clip = vec4(v.center + p*v.shape.yz, 0., 1.);
    out.uv = vec2((p.x+1.)*0.5, (1.-p.y)*0.5);
    out.side = v.shape.w;
    return out;
}
@fragment fn fragment(v: Vertex) -> @location(0) vec4<f32> {
    let side = i32(v.side);
    let grid = clamp(v.uv, vec2(0.), vec2(0.999999)) * v.side;
    let footprint = max(fwidth(grid.x), fwidth(grid.y))*2.;
    let x = min(i32(grid.x), side-1);
    let control = textureLoad(board, vec2(x,128), 0);
    let cell = vec2(grid.x, grid.y + control.r);
    let y = i32(floor(cell.y));
    if y >= side { discard; }
    let texel = textureLoad(board, vec2(x,y), 0);
    if texel.a < 0.5 { discard; }
    var p = fract(cell)*2.-1.;
    if i32(round(control.g*255.)) == y+1 {
        p /= max(control.b, 0.001);
        if max(abs(p.x),abs(p.y)) > 1. { discard; }
    }
    let q = vec2(p.x+0.13*p.y, max(abs(p.y)-0.25,0.)*1.22);
    let light = sqrt(max(0.,1.-dot(q,q)));
    let relief = 1.-smoothstep(0.38,1.15,footprint);
    var twist = 0.;
    if footprint < 0.65 {
        twist = (1.-smoothstep(0.10,0.65,footprint)) *
            (0.065*sin(p.x*22.+p.y*9.) + 0.035*sin(p.x*39.-p.y*12.));
    }
    let light2 = light * light;
    let shaded = texel.rgb*(0.72+0.34*light+twist-0.07*p.y)
        + vec3(0.075,0.065,0.05)*light2*light2;
    return vec4(mix(texel.rgb*0.98,shaded,0.12+0.88*relief),1.);
}
