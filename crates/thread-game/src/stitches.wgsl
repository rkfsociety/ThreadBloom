@group(0) @binding(0) var ui_font: texture_2d<f32>;
@group(0) @binding(1) var ui_sampler: sampler;
@group(0) @binding(2) var wine_material: texture_2d<f32>;
@group(0) @binding(3) var material_sampler: sampler;
@group(0) @binding(4) var linen_material: texture_2d<f32>;
@group(0) @binding(5) var linen_sampler: sampler;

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
fn weave(pixel: vec2<f32>) -> f32 {
    let p = pixel / 384.0;
    return 0.008*sin(p.x*6.283+p.y*1.7)+0.006*cos(p.y*6.283-p.x*1.3);
}
// The opaque backdrop covers the entire surface. Keep its fragment stage
// independent of the UI material selection.
@fragment fn fragment_backdrop(in: Vertex) -> @location(0) vec4<f32> {
    let p = in.uv;
    let velvet = textureSample(wine_material, material_sampler, in.clip.xy / 256.0).r;
    let nap = 0.82 + 0.50*velvet;
    let light = 1.04 + 0.09*p.y - 0.13*dot(p,p) + weave(in.clip.xy);
    return vec4(in.color.rgb*nap*light, 1.);
}
@fragment fn fragment(in: Vertex) -> @location(0) vec4<f32> {
    let p = in.uv;
    var c = in.color.rgb;
    if in.kind > 25.5 && in.kind < 26.5 {
        // Deep teal velvet with an independent, low contrast gold running seam.
        let q = abs(p)-vec2(0.82,0.82);
        let edge=length(max(q,vec2(0.)))+min(max(q.x,q.y),0.);
        if edge>0.18 { discard; }
        let fabric = textureSample(wine_material, material_sampler, in.clip.xy / 256.0).r;
        let seam = 1.-smoothstep(0.010,0.024,abs(edge-0.090));
        let dash = 0.60+0.40*smoothstep(-0.12,0.16,cos((p.x+p.y)*52.));
        c *= (0.87+0.16*p.y-0.04*p.x)*(0.82+0.42*fabric);
        c += vec3(0.74,0.48,0.20)*seam*dash*0.42;
        return vec4(c, in.color.a*(1.-smoothstep(0.15,0.19,edge)));
    }
    if in.kind > 26.5 && in.kind < 27.5 {
        // Flax panels and secondary controls share one softly woven material.
        let q = abs(p)-vec2(0.82,0.82);
        let edge=length(max(q,vec2(0.)))+min(max(q.x,q.y),0.);
        if edge>0.18 { discard; }
        let fabric = textureSample(linen_material, linen_sampler, in.clip.xy / 256.0).r;
        let seam = 1.-smoothstep(0.010,0.024,abs(edge-0.090));
        let dash = 0.58+0.42*smoothstep(-0.12,0.16,cos((p.x+p.y)*52.));
        c *= (0.88+0.14*p.y-0.04*p.x)*(0.82+0.42*fabric);
        c += vec3(0.37,0.22,0.09)*seam*dash*0.25;
        c -= vec3(0.07,0.04,0.02)*smoothstep(0.05,0.17,edge);
        return vec4(c, in.color.a*(1.-smoothstep(0.15,0.19,edge)));
    }
    if in.kind > 24.5 {
        let r = length(p);
        if r>1. { discard; }
        return vec4(mix(vec3(0.042,0.012,0.006),c,smoothstep(0.83,0.93,r))*(0.85+0.25*p.y),1.);
    }
    if in.kind > 23.5 {
        // Stitched linen icon and badge patches with low contrast cloth relief.
        let fabric = textureSample(linen_material, linen_sampler, in.clip.xy / 256.0).r;
        let half_size = 1. / max(fwidth(p),vec2(0.0001));
        let q = abs(p)*half_size;
        let radius = min(half_size.x,half_size.y)*0.25;
        let d = q-half_size+vec2(radius);
        let edge = radius-length(max(d,vec2(0.)))-min(max(d.x,d.y),0.);
        let hem = 1.-smoothstep(0.55,1.55,abs(edge-radius*0.48));
        let stitch = smoothstep(0.20,0.36,fract((q.x+q.y)/max(7.,radius*0.74)));
        let light = (0.98+0.12*p.y-0.08*dot(p,p)+weave(in.clip.xy))*(0.84+0.33*fabric);
        let bevel = 0.52+0.48*smoothstep(0.,radius*0.36,edge);
        return vec4(mix(c*light*bevel,select(vec3(0.35,0.12,0.04),vec3(0.94,0.68,0.32),c.r<0.1),hem*stitch),smoothstep(0.,1.3,edge));
    }
    if in.kind > 10.5 && in.kind < 11.5 {
        let code = u32(in.pattern + 0.5);
        let serif = code >= 2048u;
        let glyph = code - select(0u,2048u,serif);
        let face_offset = select(0.,1056.,serif);
        let tile = vec2<f32>(f32(glyph % 16u) * 80., f32(glyph / 16u) * 96.);
        let uv = (tile + vec2((p.x+1.)*40., (1.-p.y)*48. + face_offset)) / vec2(1280.,2112.);
        let alpha = textureSampleLevel(ui_font, ui_sampler, uv, 0.).r;
        return vec4(c, alpha);
    } else if in.kind > 22.5 {
        // Beveled cube: lit top and recessed side faces.
        let q = abs(p) - vec2(0.82);
        let edge = length(max(q, vec2(0.))) + min(max(q.x, q.y), 0.);
        let rim = smoothstep(0.015,0.14,edge);
        let fabric = textureSample(wine_material, material_sampler, in.clip.xy / 256.0).r;
        let light = 1.10+0.15*p.y-0.08*p.x+weave(in.clip.xy);
        let bevel = 0.84+0.37*(p.y-p.x);
        let cord = 1.-smoothstep(0.008,0.025,abs(edge+0.035));
        let twist = 0.91+0.09*cos((p.x+p.y)*38.);
        let face = c*light*(0.84+0.34*fabric)*mix(1.,bevel,rim);
        let piping = vec3(0.94,0.64,0.26)*twist;
        return vec4(mix(face,piping,cord),in.color.a*(1.-smoothstep(0.15,0.18,edge)));
    } else if in.kind > 21.5 {
        let q = vec2(p.x+0.05,p.y);
        let tick = select(abs(q.y+0.15+q.x),abs(q.y+0.12-q.x*0.9),q.x > -0.02);
        let mask = (1.-smoothstep(0.065,0.13,tick))*(1.-smoothstep(0.64,0.82,length(q)));
        return vec4(c,mask);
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
        let fabric = textureSample(linen_material, linen_sampler, in.clip.xy / 256.0).r;
        c *= 0.82 + 0.50*fabric;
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
        return vec4(c, in.color.a*(1.-smoothstep(0.04,1.,dot(p,p))));
    } else if in.kind < 3.5 {
        c *= 0.75 + 0.15 * cos((p.x + p.y) * 25.);
    } else if in.kind < 4.5 {
        c = c*(0.6+0.52*sqrt(max(0.,1.-p.y*p.y)))+vec3(0.13*max(0.,1.-abs(p.y-0.25)*2.));
    } else if in.kind > 9.5 {
        let d = length(p);
        if d > 1. { discard; }
        let wall = smoothstep(0.52,0.86,d);
        let well = vec3(0.009,0.004,0.003)+vec3(0.18,0.072,0.033)*wall*(0.68-0.60*p.y);
        let lip = c*(0.82+0.28*p.y-0.34*smoothstep(0.92,1.,d));
        c = mix(well,lip,smoothstep(0.83,0.89,d));
    } else if in.kind > 8.5 {
        // The small decorative motifs are drawn separately, at their own size.
        c *= 1.08 + 0.11*p.y - 0.21*dot(p,p) + weave(in.clip.xy);
    } else if in.kind > 5.5 {
        let q = abs(p)-vec2(0.82,0.82);
        let edge=length(max(q,vec2(0.)))+min(max(q.x,q.y),0.);
        if in.kind>7.5 {
            if length(max(abs(p)-vec2(0.925),vec2(0.)))>0.075 {discard;}
        } else if edge>0.18 {discard;}
        if in.kind>7.5 {
            let grain = sin(p.x*11.+sin(p.y*4.))*0.025+cos(p.x*23.+p.y*2.)*0.012;
            c *= 0.98+grain+0.10*p.y;
            if max(abs(p.x),abs(p.y))>0.98 {c *= 0.62;}
        } else if in.kind>6.5 {
            let lip = smoothstep(0.10,0.17,edge);
            let depth = smoothstep(-0.25,0.12,edge);
            let raised = smoothstep(0.20,0.85,c.r);
            c *= 0.96 - (0.56+0.30*p.y)*depth;
            c += lip*vec3(0.11,0.062,0.032)*(1.-p.y);
            c += raised*vec3(0.48,0.32,0.15)*lip*(1.+p.y);
        } else {
            c *= 0.98+0.055*p.y-0.095*smoothstep(0.09,0.18,edge);
            if p.y>0.84 {c+=vec3(0.025);}
        }
    }
    return vec4(c, in.color.a);
}
