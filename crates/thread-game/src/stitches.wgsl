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
    if in.kind < 0.5 {
        let grid = fract((p+1.)*28.)-0.5;
        c *= 1.05 - 0.48*dot(grid,grid);
    } else if in.kind < 1.5 {
        // One pixel is one rounded loop of yarn.
        let cell = p;
        let q = vec2(cell.x+0.13*cell.y, max(abs(cell.y)-0.25,0.)*1.22);
        let d = dot(q,q);
        let light = sqrt(max(0.,1.-d));
        let twist = 0.045*sin(cell.x*22.+cell.y*9.) + 0.025*sin(cell.x*39.-cell.y*12.);
        c = c*(0.46+0.61*light+twist+0.1*cell.y)+vec3(0.12,0.10,0.075)*pow(light,4.);
        let band=p.x*3.4+in.pattern*0.5;
        if p.y < -0.78 && abs(band-round(band))<0.24 && band > -0.5 && band < in.pattern+0.5 {
            c *= 0.43;
        }
    } else if in.kind < 2.5 {
        return vec4(c, in.color.a*max(0.,1.-dot(p,p)));
    } else if in.kind < 3.5 {
        c *= 0.75 + 0.15 * cos((p.x + p.y) * 25.);
    } else if in.kind < 4.5 {
        c = c*(0.6+0.52*sqrt(max(0.,1.-p.y*p.y)))+vec3(0.13*max(0.,1.-abs(p.y-0.25)*2.));
    } else if in.kind > 8.5 {
        c += vec3(0.085*p.y);
        if p.y < -0.2 { c = vec3(0.025,0.085,0.105)+vec3(0.025*(1.+p.y)); }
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
            c *= 0.98-0.35*smoothstep(0.03,0.18,edge)-0.09*p.y;
        } else {
            c *= 1.+0.08*p.y-0.25*smoothstep(0.09,0.18,edge);
            if p.y>0.84 {c+=vec3(0.11);}
        }
    }
    return vec4(c, in.color.a);
}
