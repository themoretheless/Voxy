// Character hair surface material. The shared physically based fibre BSDF
// (`hair_bsdf.wgsl`) is prepended by `FEMALE_HAIR_MATERIAL_SHADER`; this file
// owns the pipeline ABI and derives the geometric strand tangent from the arc
// parameter. UV.y is arc position along the guide; vertex rgb is the linear
// fibre colour from pigment and vertex alpha is fibre exposure/AO.
struct Transform { mvp: mat4x4<f32>, previous_mvp: mat4x4<f32>, camera: vec4<f32> }
@group(0) @binding(0) var<uniform> transform: Transform;
struct Output {
 @builtin(position) position: vec4<f32>,
 @location(0) color: vec4<f32>,
 @location(1) point: vec3<f32>,
 @location(2) normal: vec3<f32>,
 @location(3) arc: f32,
 @location(4) to_camera: vec3<f32>,
}
fn unit(v: vec3<f32>) -> vec3<f32> { return v * inverseSqrt(max(dot(v,v),1e-24)); }
@vertex fn vs_main(@location(0) position: vec3<f32>, @location(1) uv: vec2<f32>,
 @location(2) color: vec4<f32>, @location(3) normal: vec3<f32>) -> Output {
 var out: Output;
 out.position = transform.mvp*vec4<f32>(position,1.0);
 out.color = color;
 out.point = position;
 out.normal = normal;
 out.arc = uv.y;
 out.to_camera = transform.camera.xyz-position;
 return out;
}
@fragment fn fs_main(in: Output) -> @location(0) vec4<f32> {
 let n = unit(in.normal);
 // Invert the screen metric. The constant-arc direction crosses the
 // fibre. Crossing it with the face normal recovers root-to-tip even
 // when the projected triangle is narrow or seen at a grazing angle.
 let dx = dpdx(in.point);
 let dy = dpdy(in.point);
 let across = dx * dpdy(in.arc) - dy * dpdx(in.arc);
 let gradient = cross(cross(unit(dx),unit(dy)),across);
 let projected = gradient-n*dot(gradient,n);
 let fallback = cross(n,vec3<f32>(0.31,0.57,0.76));
 // Arc-derivative gradients of long subpixel fibres can be tiny; keep the
 // geometric tangent down to 1e-20 squared length before falling back.
 let t = unit(select(fallback,projected,dot(projected,projected)>1e-20));
 let l = unit(vec3<f32>(-0.4,0.7,0.6));
 let v = unit(in.to_camera);
 let radiance = hair_shade(t,n,l,v,in.color.rgb,in.color.a,in.arc);
 return vec4<f32>(radiance,1.0);
}
