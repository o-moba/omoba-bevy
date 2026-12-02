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
    let along = in.uv.x;
    // The second UV is distance from the nearest bank in gameplay metres,
    // or -1 on a bank cap. The mesh has a vertex row at the river center.
    let cross = dot(in.world_position.xz, vec2(0.70710678));
    let shore = in.uv.y;
    let time = globals.time;
    let drift = along - 1.40 * time;

    let swell = river_noise(vec2(drift * 0.28, cross * 0.72));
    let chop = river_noise(vec2(drift * 0.76, cross * 1.28) + swell * 1.1);
    let eddies = river_noise(vec2(drift * 0.83 + chop * 0.75, cross * 0.96 - swell));
    let phase = drift * 0.35 + cross * 1.38 + swell * 2.1 + chop * 0.63 + eddies * 0.65;
    let second_phase = drift * 0.52 - cross * 1.03 + swell * 1.35 + chop * 0.7;
    let crest = river_line(abs(fract(phase) - 0.5), 0.072, fwidth(phase));
    let seam = river_line(abs(fract(second_phase) - 0.5), 0.057, fwidth(second_phase));
    let glints = crest * smoothstep(0.53, 0.76, chop) * smoothstep(0.45, 0.70, eddies)
        * smoothstep(0.47, 2.0, shore);
    let reflected_light = seam * smoothstep(0.39, 0.69, swell) * smoothstep(0.27, 0.60, eddies);

    let bank_side = select(24.1, 0.0, cross < 0.0);
    let bank = river_noise(vec2(along * 0.66 + bank_side, shore * 0.6));
    let wash = river_noise(vec2((along - time * 0.52) * 1.44 + bank_side, shore * 2.6));
    let cells = river_noise(vec2((along - time * 0.79) * 2.63 + bank_side, shore * 4.8) + wash);
    let edge_distance = abs(shore - mix(0.07, 0.59, wash));
    let edge_foam = river_line(edge_distance, mix(0.047, 0.15, cells), fwidth(shore))
        * smoothstep(0.38, 0.67, bank) * smoothstep(0.26, 0.63, cells);
    let lace = river_line(abs(cells - 0.55), 0.083, fwidth(cells))
        * (1.0 - smoothstep(0.34, mix(1.08, 2.05, bank), shore))
        * smoothstep(0.34, 0.60, wash) * smoothstep(0.28, 0.70, bank);
    let foam = max(edge_foam, lace * 0.85);

    // Darken the deepest part of the channel, with bright turquoise where
    // the bed comes up to meet the land. Crossings still cover the surface.
    let shelf = 1.0 - smoothstep(0.18, 3.3, shore + (swell - 0.51) * 1.22);
    let depth_color = mix(vec3(0.003, 0.039, 0.066), vec3(0.006, 0.10, 0.155), swell);
    let shelf_color = mix(vec3(0.006, 0.235, 0.235), vec3(0.013, 0.44, 0.40), chop);
    let ripples = sin(phase * 6.2831853);
    let blue_green = mix(depth_color, shelf_color, shelf) * (0.73 + chop * 0.54 + ripples * 0.045);
    let light = blue_green + vec3(0.020, 0.18, 0.20) * reflected_light * (0.20 + 0.38 * shelf);
    let albedo = mix(light, vec3(0.82, 0.94, 0.93), max(foam, glints * 0.57));
    let slope = vec2(ripples * 0.033, sin(second_phase * 6.2831853) * 0.026);
    let normal_fade = 1.0 - smoothstep(0.15, 0.54, fwidth(phase));
    if in.uv.y >= 0.0 {
        pbr.material.base_color = vec4(albedo, 1.0);
        pbr.material.perceptual_roughness = mix(0.39, 0.70, foam);
        pbr.material.emissive = vec4(blue_green * 0.08 + vec3(0.17, 0.26, 0.26) * foam, 0.0);
        // Rotate the two slopes into the Verdant river's diagonal world axes.
        pbr.N = normalize(pbr.N + vec3(slope.x + slope.y, 0.0, slope.y - slope.x) * normal_fade);
    } else {
        pbr.material.perceptual_roughness = 0.91;
    }

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
