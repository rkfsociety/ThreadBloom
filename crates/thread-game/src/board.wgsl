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
    let edge = abs(v.uv*2.-1.)-vec2(0.89);
    let rim = length(max(edge,vec2(0.)))+min(max(edge.x,edge.y),0.);
    if rim>0.11 {discard;}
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
    // Two diagonally plied cotton bundles form a soft embroidered cross.
    // The local fibers have a matte diffuse response, not white bead highlights.
    let a = vec2((p.x+p.y)*0.7071,(p.x-p.y)*0.7071);
    let b = vec2(a.y,a.x);
    let da = length(vec2(a.y*1.98,max(abs(a.x)-0.79,0.)*1.68));
    let db = length(vec2(b.y*1.98,max(abs(b.x)-0.79,0.)*1.68));
    let ta = 1.-smoothstep(0.72,1.0,da);
    let tb = 1.-smoothstep(0.72,1.0,db);
    let relief = 1.-smoothstep(0.30,1.15,footprint);
    let lower = 0.36 + 0.81*max(0.,1.-db*db);
    let upper = 0.39 + 0.86*max(0.,1.-da*da) - 0.09*a.y;
    let detail = 1.-smoothstep(0.12,0.65,footprint);
    let fibers = detail*(0.065*cos(a.x*38.+a.y*10.) + 0.035*cos(a.x*67.-a.y*17.));
    let braid = mix(mix(0.31,lower,tb),upper+fibers,ta);
    let sheen = mix(tb*0.7*max(0.,1.-abs(b.y+0.13)*3.),
                    max(0.,1.-abs(a.y+0.14)*3.),ta);
    let inset = 1.-0.44*smoothstep(0.063,0.115,rim);
    return vec4(inset*texel.rgb*mix(1.,braid,relief)+vec3(0.16,0.13,0.10)*sheen*relief,1.);
}
