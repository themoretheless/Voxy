// Explicit solved material director; independent tangent stream following TressFX data flow.
// Uses the same shared physically based fibre BSDF (`hair_bsdf.wgsl`) as the
// geometric-tangent material; only the strand tangent source differs.
struct Transform { mvp: mat4x4<f32>, previous_mvp: mat4x4<f32>, camera: vec4<f32> }
@group(0) @binding(0) var<uniform> transform: Transform;
struct Output {
 @builtin(position) position: vec4<f32>,
 @location(0) color: vec4<f32>,
 @location(1) point: vec3<f32>,
 @location(2) normal: vec3<f32>,
 @location(3) arc: f32,
 @location(4) to_camera: vec3<f32>,
 @location(5) tangent: vec3<f32>,
}
fn unit(v: vec3<f32>) -> vec3<f32> { return v * inverseSqrt(max(dot(v,v),1e-12)); }
@vertex fn vs_main(@location(0) position: vec3<f32>, @location(1) uv: vec2<f32>,
 @location(2) color: vec4<f32>, @location(3) normal: vec3<f32>, @location(6) tangent: vec4<f32>) -> Output {
 var out: Output;
 out.position = transform.mvp*vec4<f32>(position,1.0);
 out.color = color;
 out.point = position;
 out.normal = normal;
 out.tangent = tangent.xyz;
 out.arc = uv.y;
 out.to_camera = transform.camera.xyz-position;
 return out;
}
@fragment fn fs_main(in: Output) -> @location(0) vec4<f32> {
 let n = unit(in.normal);
 let fallback = cross(n,vec3<f32>(0.31,0.57,0.76));
 let t = unit(select(fallback,in.tangent,dot(in.tangent,in.tangent)>1e-12));
 let l = unit(vec3<f32>(-0.4,0.7,0.6));
 let v = unit(in.to_camera);
 let radiance = hair_shade(t,n,l,v,in.color.rgb,in.color.a,in.arc);
 return vec4<f32>(radiance,1.0);
}
