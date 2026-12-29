@group(0) @binding(0) var board: texture_2d<f32>;
@group(0) @binding(1) var linen_material: texture_2d<f32>;
@group(0) @binding(2) var linen_sampler: sampler;
struct Instance {
    @location(0) center: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) shape: vec4<f32>,
};
struct Vertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(2) @interpolate(flat) ground: vec4<f32>,
    @location(1) @interpolate(flat) side: f32,
};
@vertex fn vertex(v: Instance, @builtin(vertex_index) index: u32) -> Vertex {
    var corners = array<vec2<f32>, 6>(vec2(-1.,-1.),vec2(1.,-1.),vec2(1.,1.),
        vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.));
    let p = corners[index];
    var out: Vertex;
    out.clip = vec4(v.center + p*v.shape.yz, 0., 1.);
    out.uv = vec2((p.x+1.)*0.5, (1.-p.y)*0.5);
    out.ground = v.color;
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
    let linen = textureSample(linen_material, linen_sampler, v.clip.xy / 256.0).r;
    let ground = v.ground * (0.82 + 0.25 * linen);
    let control = textureLoad(board, vec2(x,128), 0);
    let cell = vec2(grid.x, grid.y + control.r);
    let y = i32(floor(cell.y));
    if y >= side { return ground; }
    let texel = textureLoad(board, vec2(x,y), 0);
    if texel.a < 0.5 { return ground; }
    var p = fract(cell)*2.-1.;
    if i32(round(control.g*255.)) == y+1 {
        p /= max(control.b, 0.001);
        if max(abs(p.x),abs(p.y)) > 1. { return ground; }
    }
    // Two short, rounded cotton bundles make a raised cross with clean gaps.
    let a = vec2((p.x+p.y)*0.7071,(p.x-p.y)*0.7071);
    let b = vec2(a.y,a.x);
    let da = length(vec2(a.y*2.55,max(abs(a.x)-0.64,0.)*1.78));
    let db = length(vec2(b.y*2.55,max(abs(b.x)-0.64,0.)*1.78));
    let ta = 1.-smoothstep(0.76,1.02,da);
    let tb = 1.-smoothstep(0.76,1.02,db);
    let relief = 1.-smoothstep(0.36,1.22,footprint);
    let contact = 1.-smoothstep(0.82,1.18,da);
    let top_a = sqrt(max(0.,1.-min(1.,a.y*a.y*6.2)));
    let top_b = sqrt(max(0.,1.-min(1.,b.y*b.y*6.2)));
    let lower = (0.72 + 0.37*top_b - 0.10*b.y)*(1.-0.28*contact);
    let highlight = exp(-pow((a.y+0.12)*3.2,2.));
    let upper = 0.73 + 0.34*top_a - 0.10*a.y + 0.10*highlight;
    let detail = 1.-smoothstep(0.10,0.58,footprint);
    let strand = select(b,a,ta>0.5);
    let fibers = detail*0.022*cos(strand.y*7.+strand.x*2.5);
    let braid = mix(lower*tb,upper,ta)+fibers*max(ta,tb);
    let sheen = mix(tb*0.45*max(0.,1.-abs(b.y+0.12)*3.2),
                    max(0.,1.-abs(a.y+0.12)*3.2),ta);
    let inset = 1.-0.10*smoothstep(0.063,0.115,rim);
    let gap = (1.-ta)*(1.-tb)*relief;
    let yarn = inset*texel.rgb*mix(0.98,braid,relief)+texel.rgb*0.12*sheen*relief;
    let occlusion = 1.-0.16*(1.-smoothstep(0.9,1.30,min(da,db)));
    return vec4(yarn + gap*ground.rgb*occlusion,1.);
}
