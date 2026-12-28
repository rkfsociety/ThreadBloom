@group(0) @binding(0) var ui_font: texture_2d<f32>;
@group(0) @binding(1) var ui_sampler: sampler;
@group(0) @binding(2) var preview_atlas: texture_2d<f32>;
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
    } else if in.kind > 18.5 {
        let grain = cos(p.x*125.+p.y*9.);
        let bevel = smoothstep(0.975,1.,max(abs(p.x),abs(p.y)));
        return vec4(c*(0.95+0.07*grain*(1.-smoothstep(0.7,3.,fwidth(p.x*125.)))-0.25*bevel),1.);
    } else if in.kind > 17.5 {
        let i = u32(in.pattern + 0.5);
        let tile = vec2(f32(i % 4u), f32(i / 4u)) * 48.;
        let uv = (tile + vec2(0.5) + vec2((p.x+1.)*0.5,(1.-p.y)*0.5)*47.) / vec2(192.,144.);
        return vec4(textureSampleLevel(preview_atlas, ui_sampler, uv, 0.).rgb, 1.);
    } else if in.kind > 16.5 {
        // Moon and scattered stitched stars, used only in the lavender corners.
        let q = vec2(p.x*in.pattern,p.y);
        let moon = (1.-smoothstep(0.47,0.51,length(q+vec2(0.22,0.04)))) *
            smoothstep(0.39,0.43,length(q+vec2(0.02,-0.13)));
        let a = abs(q-vec2(0.45,0.37));
        let b = abs(q-vec2(0.61,-0.18));
        let stars = max(1.-smoothstep(0.12,0.16,a.x+a.y*1.6),
                        1.-smoothstep(0.06,0.09,b.x+b.y*1.6));
        return vec4(c, in.color.a*max(moon,stars));
    } else if in.kind > 15.5 {
        // Original embroidery-hoop emblem: layered brass, linen and silk petals.
        let r = length(p);
        let hoop = smoothstep(0.80,0.83,r)*(1.-smoothstep(0.94,0.97,r));
        let linen = 1.-smoothstep(0.80,0.83,r);
        let angle = atan2(p.y,p.x);
        let petal = 0.48 + 0.23*cos(6.*angle);
        let flower = (1.-smoothstep(petal-0.018,petal+0.018,r))*smoothstep(0.10,0.14,r);
        let fiber = 0.08*cos(68.*r+4.*angle);
        let rose = c*(0.66 + 0.30*(1.-r) + 0.15*cos(6.*angle) + fiber);
        let fabric = vec3(0.95,0.88,0.77) * (0.97+0.025*cos(p.x*145.)*cos(p.y*145.));
        let center = 1.-smoothstep(0.13,0.15,r);
        var col = mix(fabric,rose,flower);
        col = mix(col,vec3(0.73,0.43,0.13)*(0.86+0.12*cos(angle*15.)),center);
        col = mix(col,vec3(0.58,0.36,0.17)*(0.87+0.14*p.y+0.08*cos(r*170.)),hoop);
        return vec4(col,max(hoop,linen));
    } else if in.kind > 13.5 && in.kind < 14.5 {
        // Three tapering embroidery waves, instead of a filled decorative oval.
        let q = vec2(p.x*in.pattern,p.y);
        let wave = q.y - 0.19*sin(q.x*4.);
        let bands = 1.-smoothstep(0.025,0.055,abs(fract(wave*2.7+0.5)-0.5));
        let taper = (1.-smoothstep(0.72,1.,abs(q.x)))*(1.-smoothstep(0.44,0.75,abs(q.y)));
        return vec4(c, in.color.a*bands*taper);
    } else if in.kind > 11.5 {
        // A curved stitched sprig with three distinct pairs of leaf shapes.
        let q = vec2(p.x*in.pattern,p.y);
        let bend = q.x - 0.28*q.y*q.y;
        let stem = (1.-smoothstep(0.018,0.045,abs(bend)))*(1.-smoothstep(0.76,0.95,abs(q.y)));
        var leaves = 0.;
        var vein = 0.;
        for (var i = 0; i < 3; i += 1) {
            let fy = f32(i)*0.46-0.48;
            let scale = 1.-f32(i)*0.14;
            let v = vec2(abs(bend)-0.22*scale,q.y-fy);
            let d = length(vec2((v.x+v.y*0.55)/ (0.27*scale),v.y/(0.18*scale)));
            leaves = max(leaves,1.-smoothstep(0.92,1.05,d));
            vein = max(vein,(1.-smoothstep(0.015,0.035,abs(v.y+v.x*0.53)))*(1.-smoothstep(0.78,1.,d)));
        }
        let shade = 0.80+0.15*q.y+0.12*vein+0.035*cos(q.x*75.+q.y*25.);
        return vec4(c*shade,in.color.a*max(stem,leaves));
    } else if in.kind < 0.5 {
        let uv = p*125.;
        let detail = 1.-smoothstep(0.25,0.9,max(fwidth(uv.x),fwidth(uv.y)));
        let warp = cos(uv.x*6.2831853);
        let weft = cos(uv.y*6.2831853);
        c *= 0.96 + detail*(0.035*warp + 0.025*weft + 0.018*warp*weft);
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
        c *= 0.955 + 0.02*p.y + 0.02*(1.-dot(p,p)*0.5);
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
            let rim = smoothstep(0.74,0.98,max(abs(p.x),abs(p.y)));
            c *= 0.97 - rim*(0.17+0.09*p.y) - 0.06*p.y;
        } else {
            c *= 1.+0.025*p.y-0.07*smoothstep(0.09,0.18,edge);
            if p.y>0.84 {c+=vec3(0.025);}
        }
    }
    return vec4(c, in.color.a);
}
