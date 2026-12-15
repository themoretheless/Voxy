// Supply the same raw layout used by the production source transform.
// Coordinate units on output are 2^-298. No float loads or arithmetic.
var<private> exact_instances:array<u32,28>;
var<private> exact_vertices:array<u32,12>;
fn axis_bits(offset:u32)->u32 {
 return audit_input[offset]|(audit_input[offset+1u]<<16u);
}
@compute @workgroup_size(1) fn main_axis_audit(@builtin(global_invocation_id) id:vec3<u32>) {
 let base=id.x*512u;
 if base+511u>=arrayLength(&audit_input) {return;}
 ex_begin=id.x*EX_ARENA_WORDS;
 let axis=id.x%3u;
 ex_cursor=audit_input[base+18u];ex_peak=ex_cursor;
 exact_instances[12u+axis]=axis_bits(base);
 for(var k=0u;k<3u;k+=1u) {
  exact_instances[k*4u+axis]=axis_bits(base+2u+4u*k);
  exact_vertices[k]=axis_bits(base+4u+4u*k);
 }
 let result=exact_axis(0u,0u,axis,axis_bits(base+14u),axis_bits(base+16u));
 let out=id.x*132u;
 audit_output[out]=result.valid;
 audit_output[out+1u]=result.length;
 audit_output[out+2u]=result.negative;
 audit_output[out+3u]=ex_peak;
 for(var k=0u;k<128u;k+=1u) {audit_output[out+4u+k]=ex_word(result,k);}
}
