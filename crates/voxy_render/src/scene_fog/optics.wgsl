// Both paths reconstruct the same opaque ray. Orthographic rays start
// on the near plane. Perspective rays start at the camera.
struct FogRay {
    start: vec3f,
    endpoint: vec3f,
}
fn fog_ray(pixel: vec2u, depth: f32, metadata: u32) -> FogRay {
    let width = scene_word(metadata+20u);
    let height = scene_word(metadata+21u);
    var columns:array<vec4<f32>,4>;
    for (var column=0u;column<4u;column+=1u) {
        let at=metadata+4u*column;
        columns[column]=vec4<f32>(value(at),value(at+1u),value(at+2u),value(at+3u));
    }
    let inverse=mat4x4<f32>(columns[0],columns[1],columns[2],columns[3]);
    let xy=vec2<f32>(2.0*(f32(pixel.x)+0.5)/f32(width)-1.0,1.0-2.0*(f32(pixel.y)+0.5)/f32(height));
    let position=inverse*vec4<f32>(xy,depth,1.0);
    let endpoint=position.xyz/position.w;
    var start=vec3<f32>(value(metadata+16u),value(metadata+17u),value(metadata+18u));
    if scene_word(metadata+19u)==1u {let near=inverse*vec4<f32>(xy,0.0,1.0);start=near.xyz/near.w;}
    return FogRay(start,endpoint);
}

// When both interior extremes are inside one cell, their interpolated
// samples lie inside too. Require that their offset endpoints clear a
// common face, so each interior shadow ray only needs an exit distance.
fn interior_shadow_ray(first: vec3f, last: vec3f, offset: vec3f, origin: vec3f, upper: vec3f) -> bool {
    let lo = min(first, last);
    let hi = max(first, last);
    let inside = all((lo >= origin) & (hi < upper));
    let outside = any(((lo + offset) >= upper) | ((hi + offset) < origin));
    return inside && outside;
}

// Keep the round trip through the actual endpoint. Replacing delta
// with the light offset changes the rounded extinction near a face.
fn cell_exit_tau(start: vec3f, end: vec3f, plane: vec3f) -> f32 {
    let delta = end - start;
    let parallel = delta == vec3f(0.0);
    let divisor = select(delta, vec3f(1.0), parallel);
    let far = select((plane - start) / divisor, vec3f(1.0), parallel);
    let hi = min(1.0, min(far.x, min(far.y, far.z)));
    if hi <= 0.0 { return 0.0; }
    return value(12u) * length(delta) * hi;
}

// A one-cell volume has no internal grid planes. The first and only cell
// visit ends at the same clipped exit as the full traversal. Keep the
// half-open convention for parallel rays resting on the upper face.
fn single_cell_tau(start: vec3f, end: vec3f) -> f32 {
    let origin = vec3f(value(6u), value(7u), value(8u));
    let upper = origin + vec3f(value(9u), value(10u), value(11u));
    let delta = end - start;
    let parallel = delta == vec3f(0.0);
    let inside = (start >= origin) & (start < upper);
    if all(inside) {
        if all((end >= origin) & (end < upper)) { return value(12u) * length(delta); }
        let plane = select(origin, upper, delta > vec3f(0.0));
        return cell_exit_tau(start, end, plane);
    }
    if any(parallel & !inside) { return 0.0; }
    let divisor = select(delta, vec3f(1.0), parallel);
    let a = (origin - start) / divisor;
    let b = (upper - start) / divisor;
    let near = select(min(a, b), vec3f(0.0), parallel);
    let far = select(max(a, b), vec3f(1.0), parallel);
    let lo = max(0.0, max(near.x, max(near.y, near.z)));
    let hi = min(1.0, min(far.x, min(far.y, far.z)));
    if hi <= lo { return 0.0; }
    return value(12u) * length(delta) * (hi - lo);
}

// Stable absorption weight for optically thin subsegments.
fn extinction_weight(tau:f32)->f32 { return medium_extinction_weight(tau); }

fn directional_scattering(start:vec3<f32>,end:vec3<f32>,metadata:u32)->vec3<f32> {
    if scene_word(5u)==0u {return vec3<f32>(0.0);}
    let light=metadata+22u;
    let toward_light=vec3<f32>(value(light),value(light+1u),value(light+2u));
    let irradiance=vec3<f32>(value(light+3u),value(light+4u),value(light+5u));
    let albedo=value(light+6u);let g=value(light+7u);let samples=scene_word(light+8u);
    let delta=end-start;let distance=length(delta);
    if distance==0.0 || albedo==0.0 {return vec3<f32>(0.0);}
    let cosine=clamp(dot(toward_light,delta/distance),-1.0,1.0);
    let magnitude=abs(g);
    let denominator=(1.0-magnitude)*(1.0-magnitude)+2.0*magnitude*(1.0-sign(g)*cosine);
    let phase=(1.0-g*g)/(12.566370614359172*denominator*sqrt(denominator));
    let shape=vec3<u32>(scene_word(0u),scene_word(1u),scene_word(2u));
    let origin=vec3<f32>(value(6u),value(7u),value(8u));
    let spacing=vec3<f32>(value(9u),value(10u),value(11u));
    let extent=vec3<f32>(shape)*spacing;let upper=origin+extent;
    var lo=0.0;var hi=1.0;
    for (var axis=0u;axis<3u;axis+=1u) {
        if delta[axis]==0.0 {
            if start[axis]<origin[axis] || start[axis]>=upper[axis] {return vec3<f32>(0.0);}
        } else {
            let a=(origin[axis]-start[axis])/delta[axis];let b=(upper[axis]-start[axis])/delta[axis];
            lo=max(lo,min(a,b));hi=min(hi,max(a,b));
        }
    }
    if hi<=lo {return vec3<f32>(0.0);}
    var entry=start+delta*lo;var exit=end;
    if hi<1.0 {exit=start+delta*hi;}
    // Clipping identifies exact boundary coordinates. Avoid cancellation in
    // camera-origin interpolation, amplified by dense-medium extinction.
    let moving=delta!=vec3<f32>(0.0);
    let divisor=select(vec3<f32>(1.0),delta,moving);
    let backward=delta<vec3<f32>(0.0);
    let near_plane=select(origin,upper,backward);
    let far_plane=select(upper,origin,backward);
    if lo>0.0 {
        entry=select(entry,near_plane,moving&(vec3<f32>(lo)==(near_plane-start)/divisor));
    }
    if hi<1.0 {
        exit=select(exit,far_plane,moving&(vec3<f32>(hi)==(far_plane-start)/divisor));
    }
    let span=exit-entry;
    let shadow_distance=2.0*length(extent);
    let offset = toward_light * shadow_distance;
    var interior = false;
    if samples > 2u && all(shape == vec3u(1u)) {
        let first = entry + span * (1.0 / f32(samples));
        let last = entry + span * (f32(samples - 1u) / f32(samples));
        interior = interior_shadow_ray(first, last, offset, origin, upper);
    }
    let plane = select(origin, upper, offset > vec3f(0.0));
    var prefix_tau=0.0;var scattered=0.0;
    // Two adjacent intervals share their endpoint and the entire light ray.
    var begin = entry;
    var shadow_a = scene_segment_tau(begin, begin + offset);
    for (var i=0u;i<samples;i+=1u) {
        let finish=entry+span*(f32(i+1u)/f32(samples));
        var tau: f32;
        var shadow_b: f32;
        if interior && i > 0u && i + 1u < samples {
            tau = value(12u) * length(finish - begin);
            shadow_b = cell_exit_tau(finish, finish + offset, plane);
        } else {
            tau = scene_segment_tau(begin, finish);
            shadow_b = scene_segment_tau(finish, finish + offset);
        }
        let rate=abs(tau+shadow_b-shadow_a);
        var ratio=1.0;
        if rate>0.0 {ratio=extinction_weight(rate)/rate;}
        let minimum=min(prefix_tau+shadow_a,prefix_tau+tau+shadow_b);
        scattered+=solid_visibility((begin+finish)*0.5)*tau*ratio*exp(-minimum);
        prefix_tau+=tau;
        begin = finish;
        shadow_a = shadow_b;
    }
    return irradiance*(albedo*phase)*scattered;
}

fn solid_visibility(world:vec3<f32>)->f32 {return 1.0;}
