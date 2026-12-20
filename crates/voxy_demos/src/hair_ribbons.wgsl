// Material coordinates carry signed radius, signed footprint factor and local visibility.
// Vertex normals carry the smooth root-to-tip derivative for this pipeline.
struct Transform { mvp: mat4x4<f32>, previous_mvp: mat4x4<f32>, camera: vec4<f32>, world: mat4x4<f32>, viewport: vec4<f32> }
@group(0) @binding(0) var<uniform> transform: Transform;
struct Output {
 @location(6) @interpolate(perspective,centroid) radial: vec2<f32>,
 @location(5) @interpolate(flat) fringe:f32,
 @builtin(position) position: vec4<f32>,
 @location(0) @interpolate(perspective, centroid) color: vec4<f32>,
 @location(1) @interpolate(perspective, centroid) tangent: vec3<f32>,
 @location(2) view: vec3<f32>,
 @location(4) @interpolate(perspective, centroid) coverage: f32,
 @location(3) @interpolate(perspective, centroid) params: vec3<f32>,
}
@vertex fn vs_main(@location(0) p: vec3<f32>, @location(1) uv: vec2<f32>,
 @location(2) color: vec4<f32>, @location(3) tangent: vec3<f32>, @location(5) coord:vec3<f32>) -> Output {
 var out: Output;
 let local_view = transform.camera.xyz-p;
 let axis = hair_unit(cross(tangent,local_view));
 out.view = (transform.world*vec4<f32>(local_view,0.0)).xyz;
 // Project the local diameter. Give thin tips a raster footprint and
 // attenuate by area ratio with partial compensation for depth rejection.
 let center = transform.mvp*vec4<f32>(p,1.0);
 // Rigid grooms can draw nested index sets from the same vertex buffer.
 // Compensate strip width only for the missing samples in that buffer.
 let width = clamp(transform.viewport.z,1.0,16.0);
 let offset = transform.mvp*vec4<f32>(axis*(coord.x*width),0.0);
 let w = max(1e-5,abs(center.w));
 let diameter = length((offset.xy-center.xy*offset.w/w)*transform.viewport.xy)/w;
 let fringe = abs(coord.y)<0.60;
 let gathered=abs(coord.y)<0.80 && !fringe;
 let undercoat=abs(coord.y)<0.40;
 let fringe_core=select(0.32,0.88,undercoat)*(1.0-smoothstep(0.40,0.91,uv.y));
 let crown=select(0.30,0.86,abs(coord.y)<0.70)*(1.-smoothstep(0.050,0.17,uv.y));
 let core=select(select(0.0,crown,gathered),fringe_core,fringe);
 let emerge=select(1.0,0.28+0.72*smoothstep(0.0,0.052,uv.y),gathered);
 let floor_px = (mix(1.08, 0.69, smoothstep(0.60,1.0,uv.y)) + 1.24*core)*emerge;
 let support=diameter*mix(1.0,1.12,core)+mix(0.12,0.19,core);
 let scale = clamp(max(floor_px,support)/max(0.0001,diameter),1.0,21.0);
 out.position = center+offset*scale;
 let r = diameter*0.5;
 out.radial = vec2<f32>(r,sign(coord.y)*scale*r);
 // Integrate the footprint across a pixel. Only the outer strands near
 // the ends are truly isolated.
 let tip=smoothstep(0.58,0.95,uv.y);
 out.coverage = pow(1.0/scale,mix(select(0.39,0.19,undercoat),0.72,tip));
 out.tangent=(transform.world*vec4<f32>(tangent,0.0)).xyz;
 out.color=color;
 out.fringe=select(select(0.0,-1.0,gathered), select(0.55,1.0,undercoat),fringe);
 // Average the cylinder over the projected pixel footprint even
 // where the strand is just wide enough to avoid expansion.
 let resolved = smoothstep(0.42,1.85,diameter);
 out.params=vec3<f32>(uv.y,sign(coord.y)*mix(0.16,1.0,resolved),coord.z);
 // A fringe spans many pixel samples across nearby short guides. Suppress
 // azimuthal sparkle by averaging the reflected energy over the cylinder.
 if abs(coord.y)<0.60 {
    out.params.y *= 0.21;
    out.params.z = mix(coord.z,0.58,0.32);
 }
 return out;
}
@fragment fn fs_main(in:Output)->@location(0) vec4<f32> {
 let fringe=max(in.fringe,0.0);
 let root_weight=select(0.46+0.54*smoothstep(0.0,0.048,in.params.x),0.40+0.60*smoothstep(0.0,0.023,in.params.x),in.fringe<0.);
 let radius=in.radial.x;
 let area=clamp(min(2.0*radius,radius+0.5-abs(in.radial.y)),0.0,1.0);
 let front=mix(in.coverage,area,0.15*(1.0-fringe));
 let near_root=1.0-smoothstep(0.065,0.29,in.params.x);
 let alpha=(1.0-(1.0-front)*exp(-(0.79+0.72*fringe+1.45*near_root)*front*(1.0-smoothstep(0.52,0.86,in.params.x))))*root_weight;
 let t=hair_unit(in.tangent);
 let v=hair_unit(in.view);
 let s=hair_unit(cross(t,v));
 // A subpixel strip samples the whole fibre, not a single sharp
 // cylinder normal at the MSAA centroid. Reduce its azimuthal swing.
 let h=clamp(in.params.y,-0.98,0.98)*mix(0.24,1.0,alpha);
 let n=hair_unit(cross(s,t)*sqrt(1.0-h*h)+s*h);
 let key=hair_unit(vec3<f32>(-0.4,0.7,0.6));
 // Two directions across the key source distribute specular energy
 // over different tangent angles. Keep the weights normalized.
 let edge=hair_unit(vec3<f32>(0.32,0.42,0.85));
 let base=hair_shade(t,n,hair_unit(0.83*key+0.17*edge),v,in.color.rgb,in.color.a,in.params.x);
 // Broad studio fill at the back of the groom. Density attenuates
 // this lobe independently from the frontal key.
 let rim=hair_unit(HAIR_RIM_DIR);
 let half_vec=hair_unit(rim+v);
 let longitudinal=dot(t,half_vec);
 // A broad rear source reflects off the cylinder facing the light.
 // Integrate a pair of differently oriented studio lobes. Each
 // responds to the local fibre tangent, with less direct reflection
 // below the layer exposed to the rear source.
 let side = hair_unit(vec3<f32>(-0.72,0.46,-0.51));
 let secondary = dot(t,hair_unit(side+v));
 let tilt=HAIR_CUTICLE_TILT*(0.94+0.26*cos(87.0*in.color.r+47.0*in.color.b+2.6*in.params.x));
 let s1=longitudinal-tilt;
 let s2=secondary+0.66*tilt;
 let sheen = 0.52*exp(-s1*s1/0.027)*(0.45+0.55*max(dot(n,rim),0.0))
     + 0.48*exp(-s2*s2/0.045)*(0.45+0.55*max(dot(n,side),0.0));
 let fill=HAIR_RIM_GAIN*in.params.z*max(dot(rim,v),0.0)
     * (0.23*in.color.rgb+vec3<f32>(0.223,0.197,0.172)*sheen*in.params.z);
 let rear=max(dot(rim,v),0.0);
 let diffuse=in.color.rgb*(0.50+0.53*in.params.z)*in.color.a;
 // Only a fraction of the broad, pigment-filtered scattered light
 // escapes the dense inner layers. The exposed surface keeps its sheen.
 let visibility = clamp(in.params.z,0.0,1.0);
 let scatter = (1.0-visibility)*in.color.a*in.color.rgb*vec3<f32>(0.27,0.21,0.16);
 // Forward scattering through partially exposed locks, attenuated
 // by buried layers. Project the incident light across the tangent.
 let across = 1.0-pow(abs(dot(t,key)),2.0);
 let transmit = max(dot(-v,key),0.0)*across*visibility;
 // Integrate the broader angular spread of the short underlayer.
 let under = fringe;
 // Integrate the reflection over the bright side of a large
 // overhead source. An exposed strand is still much brighter than
 // a buried one even when its tangent aligns with the light.
 let half_front=hair_unit(v+edge);
 let angle=dot(t,half_front);
 let turn=dot(t,hair_unit(v+key));
 let sparkle=0.45*exp(-angle*angle/0.062) + 0.55*exp(-turn*turn/0.037);
 let path=sqrt(max(0.0,in.color.a*visibility));
 let exposed=max(dot(v,edge),0.0)*path;
 let front_fill=exposed*(0.22*in.color.rgb+vec3<f32>(0.062,0.058,0.051)*sparkle);
 let lit = mix(base,diffuse,0.16*rear+0.43*under)+fill+front_fill+0.15*transmit*in.color.rgb;
 return vec4<f32>(lit*(0.46+0.54*visibility)+scatter,alpha);
}
