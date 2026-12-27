@group(0) @binding(0) var ui_font: texture_2d<f32>;
@group(0) @binding(1) var ui_sampler: sampler;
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
    if in.kind > 10.5 && in.kind < 11.5 {
        let glyph = u32(in.pattern + 0.5);
        let tile = vec2<f32>(f32(glyph % 16u) * 80., f32(glyph / 16u) * 96.);
        let uv = (tile + vec2((p.x+1.)*40., (1.-p.y)*48.)) / vec2(1280.,1056.);
        let alpha = textureSampleLevel(ui_font, ui_sampler, uv, 0.).r;
        return vec4(c, alpha);
    } else if in.kind > 14.5 && in.kind < 15.5 {
        // A pointed autumn leaf with a central vein.
        let q = vec2(p.x + p.y*0.25, p.y);
        let edge = abs(q.x) - (1.-abs(q.y))*0.72;
        if edge > 0. || abs(q.y) > 1. { discard; }
        let vein = 1.-smoothstep(0.018,0.06,abs(q.x));
        c *= 0.84 + 0.13*q.y + 0.10*vein;
        return vec4(c, in.color.a);
    } else if in.kind > 13.5 && in.kind < 14.5 {
        // Curved bands of water along the edges of the screen.
        let wave = p.y - 0.26*sin(p.x*3.1);
        let edge = (1.-smoothstep(0.70,0.98,abs(p.x))) *
            (1.-smoothstep(0.55,0.82,abs(wave)));
        let bands = 0.70 + 0.30*cos(wave*12.);
        return vec4(c, in.color.a*edge*bands);
    } else if in.kind > 12.5 && in.kind < 13.5 {
        let q = vec2(p.x + 0.30*p.y, p.y);
        let d = length(vec2(q.x*1.65, q.y));
        let edge = 1.-smoothstep(0.92,1.,d);
        let vein = 1.-smoothstep(0.02,0.07,abs(q.x));
        c *= 0.80 + 0.18*(1.-d) + 0.13*vein;
        return vec4(c, in.color.a*edge);
    } else if in.kind > 15.5 {
        // Embroidered flower logo with a raised center and petal ribs.
        let r = length(p);
        let a = atan2(p.y,p.x);
        let petals = 0.67+0.25*cos(5.*a);
        let edge = 1.-smoothstep(petals-0.012,petals+0.012,r);
        let rib = pow(max(0.,cos(5.*a)),8.)*smoothstep(0.16,0.55,r);
        let thread = 0.035*sin(r*110.+a*4.);
        c *= 0.76 + 0.20*(1.-r) + 0.13*rib + thread;
        if r < 0.16 { c = vec3(0.91,0.65,0.25)*(0.82+0.18*(1.-r/0.16)); }
        return vec4(c, edge);
    } else if in.kind > 11.5 {
        let r = length(p);
        let angle = atan2(p.y, p.x);
        let petal = 0.62 + 0.27*cos(5.*angle);
        let edge = 1.-smoothstep(petal-0.025,petal+0.025,r);
        let vein = 0.07*cos(5.*angle)*smoothstep(0.10,0.65,r);
        c *= 0.85 + 0.20*(1.-r) + vein;
        if r < 0.15 { c = vec3(0.95,0.72,0.32); }
        return vec4(c, edge);
    } else if in.kind < 0.5 {
        let grid = fract((p+1.)*28.)-0.5;
        c *= 1.00 - 0.07*dot(grid,grid);
    } else if in.kind < 1.5 {
        // One pixel is one rounded loop of yarn.
        let cell = p;
        let q = vec2(cell.x+0.13*cell.y, max(abs(cell.y)-0.25,0.)*1.22);
        let d = dot(q,q);
        let light = sqrt(max(0.,1.-d));
        // Fade fine fibers below pixel size to avoid shimmering on dense art.
        let detail = 1. - smoothstep(0.10, 0.65, fwidth(p.x) + fwidth(p.y));
        let twist = detail * (0.065*sin(cell.x*22.+cell.y*9.) + 0.035*sin(cell.x*39.-cell.y*12.));
        let shaded = c*(0.72+0.34*light+twist+0.07*cell.y)+vec3(0.075,0.065,0.05)*pow(light,4.);
        let footprint = max(fwidth(p.x),fwidth(p.y));
        let relief = 1.-smoothstep(0.38,1.15,footprint);
        c = mix(c*0.98,shaded,0.12+0.88*relief);
    } else if in.kind < 2.5 {
        return vec4(c, in.color.a*max(0.,1.-dot(p,p)));
    } else if in.kind < 3.5 {
        c *= 0.75 + 0.15 * cos((p.x + p.y) * 25.);
    } else if in.kind < 4.5 {
        c = c*(0.6+0.52*sqrt(max(0.,1.-p.y*p.y)))+vec3(0.13*max(0.,1.-abs(p.y-0.25)*2.));
    } else if in.kind > 9.5 {
        let d = length(p);
        if d > 1. { discard; }
        let ring = smoothstep(0.71, 0.85, d);
        let grain = 0.06 * cos(atan2(p.y, p.x) * 32.);
        c = mix(vec3(0.59,0.51,0.46), c*(0.9+grain+0.12*p.y), ring);
    } else if in.kind > 8.5 {
        // The small decorative motifs are drawn separately, at their own size.
        c *= 0.91 + 0.07*p.y + 0.035*(1.-dot(p,p)*0.5);
    } else if in.kind > 5.5 {
        let q = abs(p)-vec2(0.82,0.82);
        let edge=length(max(q,vec2(0.)))+min(max(q.x,q.y),0.);
        if in.kind>7.5 {
            if length(max(abs(p)-vec2(0.925),vec2(0.)))>0.075 {discard;}
        } else if edge>0.18 {discard;}
        if in.kind>7.5 {
            c *= 0.98+0.025*sin(145.*p.x+sin(7.*p.y))+0.10*p.y;
            if max(abs(p.x),abs(p.y))>0.98 {c *= 0.62;}
        } else if in.kind>6.5 {
            c *= 0.99-0.09*smoothstep(0.03,0.18,edge)-0.025*p.y;
        } else {
            c *= 1.+0.025*p.y-0.07*smoothstep(0.09,0.18,edge);
            if p.y>0.84 {c+=vec3(0.025);}
        }
    }
    return vec4(c, in.color.a);
}
