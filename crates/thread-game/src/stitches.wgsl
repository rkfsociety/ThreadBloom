@group(0) @binding(0) var ui_font: texture_2d<f32>;
@group(0) @binding(1) var ui_sampler: sampler;
@group(0) @binding(2) var art_atlas: texture_2d<f32>;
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
fn ellipse(p: vec2<f32>, radii: vec2<f32>) -> f32 {
    let d = length(p/radii);
    return 1.-smoothstep(0.91,1.04,d);
}
fn blossom(p: vec2<f32>, scale: f32) -> vec2<f32> {
    let q = p/scale;
    let r = length(q);
    let angle = atan2(q.y,q.x);
    let boundary = 0.73+0.18*cos(angle*5.);
    let mask = 1.-smoothstep(boundary-0.035,boundary+0.035,r);
    let rib = 0.07*cos(r*68.+angle*3.);
    return vec2(mask,0.77+0.24*(1.-r)+rib+0.10*cos(angle*5.));
}
@fragment fn fragment(in: Vertex) -> @location(0) vec4<f32> {
    let p = in.uv;
    var c = in.color.rgb;
    // Two 720x1600 plates followed by an alpha mask strip for embossed type.
    let st = vec2(0.5+0.5*p.x,0.5-0.5*p.y);
    let extent = vec2(1792.,1600.);
    if in.kind > 26.5 {
        let i = u32(in.pattern+0.5);
        var origin = vec2(1440.+176.*f32(i%2u),240.*f32(i/2u));
        var size = vec2(176.,240.);
        if i>=10u {
            origin = vec2(1440.,1200.+200.*f32(i-10u));
            size = vec2(352.,200.);
        }
        let uv = (origin+clamp(st*size,vec2(4.,8.),size-vec2(4.,8.)))/extent;
        let mask = textureSampleLevel(art_atlas,ui_sampler,uv,0.).a;
        let shade = textureSampleLevel(art_atlas,ui_sampler,uv-vec2(2.,6.)/extent,0.).a;
        let bevel = textureSampleLevel(art_atlas,ui_sampler,uv+vec2(1.,3.)/extent,0.).a;
        let gold = vec3(1.,0.74,0.40)*(1.+0.16*p.y+0.22*(1.-shade)-0.32*(1.-bevel));
        let ink = select(gold,vec3(0.105,0.025,0.006),in.kind>27.5);
        return vec4(mix(vec3(0.09,0.012,0.003),ink,mask),max(mask,0.84*shade));
    }
    if in.kind > 25.5 {
        let center = vec2(0.,-0.75);
        let fade = 1.-smoothstep(0.115,0.17,abs(p.y-center.y));
        var q = center+(p-center)/mix(1.,c.r,fade);
        let uv = vec2(1080.+359.5*q.x,800.-799.5*q.y);
        let base = textureSampleLevel(art_atlas,ui_sampler,uv/extent,0.).bgr;
        // RGB beneath the glyph masks contains the uninterrupted final-level cord.
        if c.g<0.5 && abs(p.x)<0.48 && p.y>0.22 && p.y<0.65 {
            let cord = textureSampleLevel(art_atlas,ui_sampler,(uv+vec2(536.,0.))/extent,0.).bgr;
            let fade_x = 1.-smoothstep(0.35,0.48,abs(p.x));
            let fade_y = 1.-smoothstep(0.16,0.21,abs(p.y-0.435));
            return vec4(mix(base,cord,fade_x*fade_y),1.);
        }
        return vec4(base,1.);
    }
    if in.kind > 24.5 {
        let r = length(p);
        if r>1. { discard; }
        return vec4(mix(vec3(0.14,0.026,0.005),c,smoothstep(0.78,0.88,r))*(0.85+0.25*p.y),1.);
    }
    if in.kind > 23.5 {
        // Fit the wooden opening to the square board without scaling the controls.
        let w = c.r+0.02;
        let x = abs(p.x);
        let u = select(0.832*x/w,0.832+0.168*(x-w)/(1.-w),x>w);
        let px = mix(p.x,sign(p.x)*u,smoothstep(0.05,0.09,p.y)*(1.-smoothstep(0.83,0.86,p.y)));
        var sample_x=px;
        if p.y<0.054 && p.y> -0.123 {
            // Centre the small tray on its actual slot count.
            let inside = c.g;
            let tx = min(x/inside,1.)*0.89 + max(0.,x-inside);
            sample_x = sign(p.x)*select(tx,0.982+0.016*sin((tx-0.982)*62.5),tx>0.982);
        }
        let uv = vec2(360.+sample_x*359.5,1600.*st.y);
        return vec4(textureSampleLevel(art_atlas,ui_sampler,uv/extent,0.).bgr,1.);
    }
    if in.kind > 10.5 && in.kind < 11.5 {
        let glyph = u32(in.pattern + 0.5);
        let tile = vec2<f32>(f32(glyph % 16u) * 80., f32(glyph / 16u) * 96.);
        let uv = (tile + vec2((p.x+1.)*40., (1.-p.y)*48.)) / vec2(1280.,1056.);
        let alpha = textureSampleLevel(ui_font, ui_sampler, uv, 0.).r;
        return vec4(c, alpha);
    } else if in.kind > 22.5 {
        // Beveled cube: lit top and recessed side faces.
        let q = abs(p) - vec2(0.82);
        let edge = length(max(q, vec2(0.))) + min(max(q.x, q.y), 0.);
        let shade = select(0.70, 1.13, p.y > 0.);
        let rim = smoothstep(0.68, 0.95, max(abs(p.x), abs(p.y)));
        return vec4(c * mix(1., shade, rim), in.color.a * (1.-smoothstep(0.13,0.18,edge)));
    } else if in.kind > 21.5 {
        let q = vec2(p.x+0.05,p.y);
        let tick = select(abs(q.y+0.15+q.x),abs(q.y+0.12-q.x*0.9),q.x > -0.02);
        let mask = (1.-smoothstep(0.065,0.13,tick))*(1.-smoothstep(0.64,0.82,length(q)));
        return vec4(c,mask);
    } else if in.kind > 20.5 {
        let arch = abs(length(vec2(p.x,p.y-0.22))-0.42);
        let bow = (1.-smoothstep(0.08,0.14,arch))*smoothstep(-0.08,0.07,p.y);
        let body = 1.-smoothstep(0.45,0.55,max(abs(p.x),abs(p.y+0.30)));
        let hole = ellipse(p+vec2(0.,0.24),vec2(0.09,0.15));
        return vec4(c,max(bow,body)*(1.-hole));
    } else if in.kind > 19.5 {
        // A single, hand-stitched horizontal vine beneath the Home actions.
        let bend = p.y-0.23*sin(p.x*3.0);
        let stem = (1.-smoothstep(0.025,0.065,abs(bend)))*(1.-smoothstep(0.84,0.98,abs(p.x)));
        var foliage = 0.;
        var sheen = 0.;
        for (var i = 0; i < 5; i += 1) {
            let x = -0.68+f32(i)*0.34;
            let sign = select(-1.,1.,i%2==0);
            let q = vec2(p.x-x,p.y-0.23*sin(x*3.)-sign*0.25);
            let l = ellipse(vec2(q.x+q.y*0.34*sign,q.y),vec2(0.23,0.22));
            foliage = max(foliage,l);
            sheen = max(sheen,l*(1.-smoothstep(0.025,0.055,abs(q.y+q.x*sign*1.1))));
        }
        let shade = 0.69+0.19*p.y+0.12*sheen+0.055*cos(p.x*85.+p.y*52.);
        return vec4(c*shade,in.color.a*max(stem,foliage));
    } else if in.kind > 18.5 {
        let grain = cos(p.x*125.+p.y*9.);
        let bevel = smoothstep(0.975,1.,max(abs(p.x),abs(p.y)));
        return vec4(c*(0.95+0.07*grain*(1.-smoothstep(0.7,3.,fwidth(p.x*125.)))-0.25*bevel),1.);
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
        // Original ThreadBloom hoop: a diagonal botanical branch with
        // three plied-silk blossoms over fine natural canvas.
        let r = length(p);
        let hoop = smoothstep(0.80,0.83,r)*(1.-smoothstep(0.94,0.97,r));
        let linen = 1.-smoothstep(0.80,0.83,r);
        let angle = atan2(p.y,p.x);
        let fabric = vec3(0.95,0.88,0.77)*(0.97+0.025*cos(p.x*145.)*cos(p.y*145.));
        let stem_x = 0.58*p.y + 0.05*sin(p.y*4.);
        let stem = (1.-smoothstep(0.016,0.034,abs(p.x-stem_x)))*(1.-smoothstep(0.55,0.67,abs(p.y)));
        let leaf1 = ellipse(vec2(p.x+0.30+0.45*(p.y+0.26),p.y+0.26),vec2(0.23,0.12));
        let leaf2 = ellipse(vec2(p.x-0.27-0.5*(p.y+0.18),p.y+0.18),vec2(0.19,0.12));
        let leaf3 = ellipse(vec2(p.x+0.21+0.4*(p.y-0.14),p.y-0.14),vec2(0.16,0.11));
        let foliage = max(stem,max(leaf1,max(leaf2,leaf3)));
        var col = mix(fabric,vec3(0.25,0.43,0.17)*(0.87+0.1*cos(p.x*92.+p.y*48.)),foliage);
        let big = blossom(p-vec2(0.30,0.40),0.28);
        let mid = blossom(p-vec2(-0.15,0.18),0.22);
        let small = blossom(p-vec2(0.25,-0.05),0.16);
        col = mix(col,c*big.y,big.x);
        col = mix(col,c*mid.y*1.12,mid.x);
        col = mix(col,c*small.y*1.20,small.x);
        let center = max(ellipse(p-vec2(0.30,0.40),vec2(0.055)),max(
            ellipse(p-vec2(-0.15,0.18),vec2(0.047)),ellipse(p-vec2(0.25,-0.05),vec2(0.034))));
        col = mix(col,vec3(0.77,0.46,0.13),center);
        col = mix(col,vec3(0.58,0.36,0.17)*(0.87+0.14*p.y+0.08*cos(r*170.+angle)),hoop);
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
        let ring = smoothstep(0.78, 0.84, d);
        let grain = 0.25 * cos(atan2(p.y, p.x) * 24.+d*15.);
        c = mix(vec3(0.14,0.009,0.25)*pow(0.81-0.65*p.y,2.), c*(0.9+grain+0.12*p.y), ring);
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
            let lip = smoothstep(0.10,0.17,edge);
            let suede = 0.026*sin(in.clip.x*2.7+sin(in.clip.y*1.7)*7.);
            c *= 0.99 + suede - (0.49+0.23*p.y)*smoothstep(-0.2,0.16,edge);
            c += lip*vec3(0.27,0.16,0.09)*(1.-p.y);
        } else {
            c *= 0.98+0.055*p.y-0.095*smoothstep(0.09,0.18,edge);
            if p.y>0.84 {c+=vec3(0.025);}
        }
    }
    return vec4(c, in.color.a);
}
