struct Transform {
    mvp: mat4x4<f32>, previous_mvp: mat4x4<f32>, view: vec4<f32>,
    world: mat4x4<f32>, tint: vec4<f32>, light: vec4<f32>, flags: vec4<f32>,
    light_color: vec4<f32>,
}
@group(0) @binding(0) var<uniform> transform: Transform;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;
@group(3) @binding(0) var environment_cube: texture_cube<f32>;
@group(3) @binding(1) var environment_dfg: texture_2d<f32>;
@group(3) @binding(2) var environment_sampler: sampler;
@group(3) @binding(3) var diffuse_cube: texture_cube<f32>;
@group(3) @binding(4) var<uniform> environment_settings: vec4<f32>;

struct Output {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) world_position: vec3<f32>,
    @location(3) world_normal: vec3<f32>,
    @location(4) view_position: vec3<f32>,
    @location(5) local_from_world_x: vec3<f32>,
    @location(6) local_from_world_y: vec3<f32>,
    @location(7) local_from_world_z: vec3<f32>,
    @location(8) directional: f32,
    @location(9) local_origin: vec3<f32>,
    @location(10) output_srgb: f32,
}

@vertex fn vs_main(
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) normal: vec3<f32>,
) -> Output {
    var out: Output;
    out.position = transform.mvp * vec4<f32>(position, 1.0);
    // Geometry is posed on the CPU. The world slot carries the inverse gaze rotation
    // solely for object-space corneal ray tracing in the fragment shader.
    out.world_position = position;
    out.world_normal = normal;
    out.view_position = transform.view.xyz;
    out.local_from_world_x = transform.world[0].xyz;
    out.local_from_world_y = transform.world[1].xyz;
    out.local_from_world_z = transform.world[2].xyz;
    out.directional = transform.light.x;
    out.local_origin = transform.world[3].xyz;
    out.output_srgb = transform.tint.x;
    out.uv = uv;
    out.color = color;
    return out;
}

fn decode_data_texel(rgb: vec3<f32>) -> vec3<f32> {
    // The scene texture ABI is sRGB; normal/ORM panels must recover their linear bytes.
    return select(
        rgb * 12.92,
        1.055 * pow(rgb, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055),
        rgb > vec3<f32>(0.0031308),
    );
}

fn dielectric_fresnel(cosine: f32, ior: f32) -> f32 {
    // Unpolarized Fresnel reflectance at an air/water-like boundary.
    let c = clamp(cosine, 0.0001, 1.0);
    let transmitted = sqrt(max(1.0 - (1.0 - c * c) / (ior * ior), 0.0));
    let rs = (c - ior * transmitted) / max(c + ior * transmitted, 0.0001);
    let rp = (ior * c - transmitted) / max(ior * c + transmitted, 0.0001);
    return clamp(0.5 * (rs * rs + rp * rp), 0.0, 1.0);
}

fn cornea_normal(xy: vec2<f32>) -> vec3<f32> {
    // Default EyeAnatomy: 7.8 mm corneal sphere, centered 5.347 mm behind the origin.
    let center_z = 0.005347;
    let z = sqrt(max(0.0078 * 0.0078 - dot(xy, xy), 0.0));
    return normalize(vec3<f32>(xy, z));
}

fn sphere_entry(origin: vec3<f32>, direction: vec3<f32>, radius: f32) -> f32 {
    let offset = vec3<f32>(origin.xy, origin.z - 0.005347);
    let half_b = dot(offset, direction);
    let discriminant = half_b * half_b - dot(offset, offset) + radius * radius;
    return -half_b - sqrt(max(discriminant, 0.0));
}

fn sphere_exit(origin: vec3<f32>, direction: vec3<f32>, radius: f32) -> f32 {
    let offset = vec3<f32>(origin.xy, origin.z - 0.005347);
    let half_b = dot(offset, direction);
    let discriminant = half_b * half_b - dot(offset, offset) + radius * radius;
    return -half_b + sqrt(max(discriminant, 0.0));
}

fn refracted_iris_uv(camera: vec3<f32>, iris_point: vec3<f32>) -> vec2<f32> {
    // Trace air -> cornea (IOR 1.376) -> aqueous humour (IOR 1.336).
    // The posterior sphere is 0.55 mm thinner, matching PbrMaterial::thickness_m.
    let incident = normalize(iris_point - camera);
    let front = camera + incident * sphere_entry(camera, incident, 0.0078);
    let front_normal = normalize(vec3<f32>(front.xy, front.z - 0.005347));
    let corneal_ray = refract(incident, front_normal, 1.0 / 1.376);
    let back = front + corneal_ray * sphere_exit(front, corneal_ray, 0.00725);
    let back_normal = normalize(vec3<f32>(back.xy, back.z - 0.005347));
    let aqueous_ray = refract(corneal_ray, -back_normal, 1.376 / 1.336);
    let iris_z = 0.010299;
    let distance = (iris_z - back.z) / min(aqueous_ray.z, -0.0001);
    let visible_point = back + aqueous_ray * distance;
    return vec2<f32>(0.5 + visible_point.x / 0.0118, 0.5 - visible_point.y / 0.0118);
}

fn environment_specular(normal: vec3<f32>, view: vec3<f32>, roughness: f32, f0: vec3<f32>) -> vec3<f32> {
    let reflected = reflect(-view, normal);
    let radiance = textureSampleLevel(
        environment_cube,
        environment_sampler,
        reflected,
        roughness * f32(textureNumLevels(environment_cube) - 1u),
    ).rgb;
    let nv = max(dot(normal, view), 0.0001);
    let dfg = textureSampleLevel(environment_dfg, environment_sampler, vec2<f32>(nv, roughness), 0.0).rg;
    return radiance * (f0 * dfg.x + vec3<f32>(dfg.y)) * environment_settings.x;
}

fn environment_diffuse(normal: vec3<f32>) -> vec3<f32> {
    return textureSampleLevel(diffuse_cube, environment_sampler, normal, 0.0).rgb
        * environment_settings.x;
}

fn tonemap(color: vec3<f32>) -> vec3<f32> {
    return clamp(
        (color * (2.51 * color + 0.03)) / (color * (2.43 * color + 0.59) + 0.14),
        vec3<f32>(0.0),
        vec3<f32>(1.0),
    );
}

fn display_color(color: vec3<f32>, output_srgb: f32) -> vec3<f32> {
    let mapped = tonemap(color);
    return select(pow(mapped, vec3<f32>(1.0 / 2.2)), mapped, output_srgb > 0.5);
}

fn shade(in: Output) -> vec4<f32> {
    let geometric_normal = normalize(in.world_normal);
    let view = normalize(in.view_position - in.world_position);
    let local_from_world = mat3x3<f32>(
        in.local_from_world_x,
        in.local_from_world_y,
        in.local_from_world_z,
    );
    let local_position = local_from_world * (in.world_position + in.local_origin);
    let local_camera = local_from_world * (in.view_position + in.local_origin);
    let key = normalize(vec3<f32>(-0.46, 0.63, 0.72));
    let fill = normalize(vec3<f32>(0.62, -0.22, 0.55));

    if in.color.a < 0.5 {
        // A 0.04 mm-scale low-amplitude normal perturbation softens the digital edge
        // of the studio source without turning the cornea into hammered glass.
        let ripple = sin(local_position.x * 51000.0 + sin(local_position.y * 37000.0))
            * sin(local_position.y * 43000.0 - local_position.x * 29000.0);
        let micro_normal = normalize(geometric_normal + vec3<f32>(ripple * 0.0007, ripple * 0.0005, 0.0));
        let reflected_micro = reflect(-view, micro_normal);
        let fresnel = dielectric_fresnel(dot(geometric_normal, view), 1.376);
        let radiance = textureSampleLevel(environment_cube, environment_sampler, reflected_micro, 0.35).rgb;
        // Source-over must preserve the (1 - F) transmitted fraction. Using reflected
        // luminance as alpha made a bright environment erase the pupil with a white disc.
        // In this LDR preview the reflected radiance is display-mapped independently;
        // F remains the physical coverage and is not exaggerated to paint a catchlight.
        let reflected_color = radiance * environment_settings.x * in.color.r;
        return vec4<f32>(display_color(reflected_color, in.output_srgb), fresnel);
    }

    let iris_surface = in.color.a >= 0.5 && in.color.a < 0.9;
    var uv = in.uv;
    if iris_surface {
        uv = refracted_iris_uv(local_camera, local_position);
        let offset = uv - vec2<f32>(0.5);
        if length(offset) > 0.499 {
            // Forward ray mapping can overshoot the rasterized limbus; extend its dark rim,
            // never sample the adjacent normal/ORM panels of the material atlas.
            uv = vec2<f32>(0.5) + normalize(offset) * 0.499;
        }
    }
    let color_uv = vec2<f32>(uv.x / 3.0, uv.y);
    let sampled_color = textureSample(image, image_sampler, color_uv);
    if sampled_color.a <= 0.0 {
        discard;
    }
    let sample = vec4<f32>(sampled_color.rgb * in.color.rgb, 1.0);
    let darkest = max(sample.r, max(sample.g, sample.b)) < 0.012;
    if darkest {
        // The pupil transmits the same corneal catchlight as the iris; it is a dark
        // aperture, not a hole punched through the dielectric surface.
        let optical_normal = normalize(
            transpose(local_from_world) * cornea_normal(local_position.xy),
        );
        let fresnel = dielectric_fresnel(dot(optical_normal, view), 1.376);
        let f0 = pow((1.376 - 1.0) / (1.376 + 1.0), 2.0);
        let reflection = environment_specular(
            optical_normal,
            view,
            0.025,
            vec3<f32>(f0),
        ) * in.color.r;
        return vec4<f32>(
            display_color(sample.rgb * (1.0 - fresnel) + reflection, in.output_srgb),
            1.0,
        );
    }
    let normal_uv = vec2<f32>((uv.x + 1.0) / 3.0, uv.y);
    let orm_uv = vec2<f32>((uv.x + 2.0) / 3.0, uv.y);
    let tangent_normal = decode_data_texel(textureSample(image, image_sampler, normal_uv).rgb) * 2.0 - vec3<f32>(1.0);
    let orm = decode_data_texel(textureSample(image, image_sampler, orm_uv).rgb);

    var base_normal = geometric_normal;
    var tangent = vec3<f32>(1.0, 0.0, 0.0);
    if iris_surface {
        let optical_normal = normalize(
            transpose(local_from_world) * cornea_normal(local_position.xy),
        );
        base_normal = normalize(mix(geometric_normal, optical_normal, 0.28));
        tangent = normalize(vec3<f32>(1.0, 0.0, 0.0) - base_normal * base_normal.x);
    } else {
        let local_tangent = normalize(vec3<f32>(-local_position.y, local_position.x, 0.0) + vec3<f32>(0.000001, 0.0, 0.0));
        tangent = normalize(transpose(local_from_world) * local_tangent);
    }
    let bitangent = -cross(base_normal, tangent);
    let normal = normalize(
        tangent * tangent_normal.x + bitangent * tangent_normal.y + base_normal * tangent_normal.z,
    );
    let ndotl = max(dot(normal, key), 0.0);
    let ndotv = max(dot(normal, view), 0.0);
    let fill_light = max(dot(normal, fill), 0.0);

    if iris_surface {
        let diffuse = 0.22 + ndotl * 0.74 + fill_light * 0.06;
        let scattering = pow(1.0 - ndotv, 2.0) * 0.018;
        let indirect = environment_diffuse(normal) * 0.38 * orm.r;
        let cavity = 0.48 + orm.r * 0.52;
        let transmitted = sample.rgb * vec3<f32>(1.0, 0.72, 0.42)
            * pow(1.0 - ndotl, 2.0) * 0.040;
        var linear = sample.rgb * (vec3<f32>((diffuse + scattering) * cavity) + indirect)
            + transmitted;
        // Composite reflection before tone mapping, in linear space. Unlike a separate
        // opaque corneal draw this retains the pupil/iris and the eyelid depth ordering.
        let optical_normal = normalize(
            transpose(local_from_world) * cornea_normal(local_position.xy),
        );
        let fresnel = dielectric_fresnel(dot(optical_normal, view), 1.376);
        let f0 = pow((1.376 - 1.0) / (1.376 + 1.0), 2.0);
        let reflection = environment_specular(
            optical_normal,
            view,
            0.025,
            vec3<f32>(f0),
        ) * in.color.r;
        linear = linear * (1.0 - fresnel) + reflection;
        return vec4<f32>(display_color(linear, in.output_srgb), 1.0);
    }

    let directional = in.directional;
    let diffuse = mix(0.24, 0.15, directional) + ndotl * mix(0.70, 0.82, directional)
        + fill_light * mix(0.10, 0.035, directional);
    let film_roughness = clamp(orm.g, 0.045, 0.22);
    let film_ior = 1.336;
    let film_f0 = pow((film_ior - 1.0) / (film_ior + 1.0), 2.0);
    let film_fresnel = dielectric_fresnel(ndotv, film_ior);
    // The conjunctival vessels remain in the albedo beneath a smooth dielectric
    // tear film. Do not emboss them or add a uniform white rim at grazing angles.
    let subsurface = pow(1.0 - ndotl, 2.0) * 0.012 * vec3<f32>(1.0, 0.32, 0.20);
    let indirect = environment_diffuse(geometric_normal) * 0.32 * orm.r;
    let environment_reflection = environment_specular(
        normal,
        view,
        film_roughness,
        vec3<f32>(film_f0),
    );
    let limbal_shadow = (1.0 - smoothstep(0.0058, 0.0068, length(local_position.xy))) * 0.18;
    let sclera_tint = mix(vec3<f32>(1.0), vec3<f32>(0.72, 0.80, 0.81), limbal_shadow);
    let tissue = sample.rgb * (vec3<f32>(diffuse * 0.84) + indirect) * sclera_tint
        * (1.0 - film_fresnel) + subsurface * sample.rgb;
    return vec4<f32>(display_color(tissue + environment_reflection * in.color.r, in.output_srgb), 1.0);
}

@fragment fn fs_main(in: Output) -> @location(0) vec4<f32> {
    return shade(in);
}

@fragment fn fs_solid_opaque(in: Output) -> @location(0) vec4<f32> {
    return shade(in);
}
