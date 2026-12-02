import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

fn river_hash(cell: vec2<f32>) -> f32 {
    var point = fract(cell.xyx * 0.1031);
    point += dot(point, point.yzx + 33.33);
    return fract((point.x + point.y) * point.z);
}

fn river_noise(position: vec2<f32>) -> f32 {
    let cell = floor(position);
    let fraction = fract(position);
    let weight = fraction * fraction * (3.0 - 2.0 * fraction);
    return mix(
        mix(river_hash(cell), river_hash(cell + vec2(1.0, 0.0)), weight.x),
        mix(river_hash(cell + vec2(0.0, 1.0)), river_hash(cell + vec2(1.0, 1.0)), weight.x),
        weight.y,
    );
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let along = in.world_position.z;
    let across = in.uv.y;
    let shore = min(across, 1.0 - across);
    let time = globals.time;
    let drift = along - 1.55 * time;

    // Wide strokes of color follow the river, while the warp breaks the long
    // highlights into irregular arcs and keeps the water off a visible grid.
    let broad = river_noise(vec2(drift * 0.25, across * 4.8));
    let eddies = river_noise(vec2(drift * 0.60 + broad, across * 9.0 + broad * 1.5));
    let phase = drift * 0.86 + across * 29.0 + broad * 8.5 + eddies * 2.8;
    let ripples = sin(phase);
    let fine = sin(drift * 1.75 - across * 43.0 + broad * 3.5);
    let fine_visibility = 1.0 - smoothstep(0.45, 1.6, fwidth(phase));
    let crests = smoothstep(0.72, 0.98, ripples) * fine_visibility;
    let glints = crests * smoothstep(0.57, 0.88, eddies)
        * smoothstep(0.38, 0.70, river_noise(vec2(drift * 0.92, across * 6.0)));

    // The eddies at the stone banks gather foam into loose patches. Keep the
    // outermost edge clear so the foam never reads as a painted road line.
    let bank_side = select(17.7, 0.0, across < 0.5);
    let breakers = river_noise(vec2(drift * 0.67 + bank_side, shore * 17.0));
    let bank_foam = smoothstep(0.57, 0.78, breakers)
        * (1.0 - smoothstep(0.018, 0.11, shore))
        * smoothstep(0.002, 0.015, shore)
        * (0.35 + 0.65 * smoothstep(-0.25, 0.84, ripples));
    let foam = max(bank_foam, glints * 0.68);

    let edge = 1.0 - smoothstep(0.02, 0.28, shore);
    let shallow = clamp(edge * 0.67 + (broad * 0.68 + eddies * 0.32) * 0.44, 0.0, 1.0);
    let water = mix(vec3(0.004, 0.064, 0.105), vec3(0.012, 0.34, 0.34), shallow);
    let blue_green = water * (0.82 + 0.16 * ripples + 0.13 * fine);
    let albedo = mix(blue_green, vec3(0.54, 0.89, 0.86), foam);
    pbr.material.base_color = vec4(albedo, 1.0);
    pbr.material.perceptual_roughness = mix(0.29, 0.68, foam);

    // Subtle gradients catch daylight on the moving crests without
    // displacing the surface or changing bridge depth and collision.
    let slope = fine_visibility * vec2(ripples * 0.11, fine * 0.08);
    pbr.N = normalize(pbr.N + vec3(slope.x + slope.y, 0.0, slope.y - slope.x));
    pbr.material.emissive = vec4(
        blue_green * 0.32 + vec3(0.22, 0.32, 0.30) * foam,
        0.0,
    );

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
