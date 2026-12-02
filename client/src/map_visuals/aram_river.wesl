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

fn river_line(distance: f32, half_width: f32, pixel_width: f32) -> f32 {
    let feather = max(pixel_width * 0.5, 0.005);
    return (1.0 - smoothstep(max(half_width - feather, 0.0), half_width + feather, distance))
        * min(half_width / feather, 1.0);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let cross = in.world_position.x;
    let along = in.world_position.z;
    let across = in.uv.y;
    let shore = min(across, 1.0 - across);
    let time = globals.time;
    let drift = along - 1.70 * time;

    let swell = river_noise(vec2(drift * 0.31, across * 4.2));
    let chop = river_noise(vec2(drift * 0.90, cross * 1.60) + swell * 1.2);
    let eddies = river_noise(vec2(drift * 0.72 + chop * 0.8, cross * 1.18 - swell));
    let phase = drift * 0.36 + cross * 1.62 + swell * 2.4 + chop * 0.62 + eddies * 0.82;
    let second_phase = drift * 0.48 - cross * 1.15 + swell * 1.8 + chop * 0.75;
    let crest = river_line(abs(fract(phase) - 0.5), 0.065, fwidth(phase));
    let seam = river_line(abs(fract(second_phase) - 0.5), 0.054, fwidth(second_phase));
    let open_water = smoothstep(0.065, 0.21, shore);
    let glints = crest * smoothstep(0.56, 0.8, chop) * smoothstep(0.46, 0.70, eddies) * open_water;
    let reflected_light = seam * smoothstep(0.42, 0.73, swell) * smoothstep(0.26, 0.59, eddies);

    // The contact foam sticks to short sections of each bank while the
    // smaller cells slide downstream and thin as they leave the rocks.
    let bank_side = select(19.7, 0.0, across < 0.5);
    let bank = river_noise(vec2(along * 0.90 + bank_side, shore * 4.0));
    let wash = river_noise(vec2((along - time * 0.64) * 1.58 + bank_side, shore * 25.0));
    let cells = river_noise(vec2((along - time * 0.91) * 2.75 + bank_side, shore * 44.0) + wash);
    let edge_distance = abs(shore - mix(0.010, 0.055, wash));
    let edge_foam = river_line(edge_distance, mix(0.006, 0.016, cells), fwidth(shore))
        * smoothstep(0.41, 0.65, bank) * smoothstep(0.28, 0.66, cells);
    let lace = river_line(abs(cells - 0.53), 0.070, fwidth(cells))
        * (1.0 - smoothstep(0.028, mix(0.11, 0.22, bank), shore))
        * smoothstep(0.35, 0.62, wash) * smoothstep(0.29, 0.68, bank);
    let foam = max(edge_foam, lace * 0.78);

    let shelf = 1.0 - smoothstep(0.047, 0.31, shore + (swell - 0.52) * 0.16);
    let inlet = 1.0 - smoothstep(11.0, 26.0, abs(along));
    let depth_color = mix(vec3(0.002, 0.035, 0.056), vec3(0.005, 0.076, 0.125), inlet * 0.76);
    let shelf_color = mix(vec3(0.008, 0.23, 0.20), vec3(0.012, 0.43, 0.36), swell);
    let water_color = mix(depth_color, shelf_color, shelf * mix(0.61, 1.0, inlet));
    let ripples = sin(phase * 6.2831853);
    let blue_green = water_color * (0.69 + chop * 0.56 + ripples * 0.055);
    let light = blue_green + vec3(0.018, 0.14, 0.15) * reflected_light * (0.19 + 0.31 * shelf);
    let albedo = mix(light, vec3(0.78, 0.92, 0.92), max(foam, glints * 0.43));
    pbr.material.base_color = vec4(albedo, 1.0);
    pbr.material.perceptual_roughness = mix(0.43, 0.70, foam);

    let slope = vec2(ripples * 0.040, sin(second_phase * 6.2831853) * 0.029);
    let normal_fade = 1.0 - smoothstep(0.13, 0.47, fwidth(phase));
    pbr.N = normalize(pbr.N + vec3(slope.x + slope.y, 0.0, slope.y - slope.x) * normal_fade);
    pbr.material.emissive = vec4(blue_green * 0.10 + vec3(0.15, 0.24, 0.23) * foam, 0.0);

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
