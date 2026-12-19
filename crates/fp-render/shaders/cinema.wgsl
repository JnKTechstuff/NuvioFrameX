// A cinema room's meshes with textured materials and dynamic house lighting.

struct PushConstants {
    view_proj_model: mat4x4<f32>,
    lights: f32,
    // What bends with the screen bends round a circle this curved, 1 over
    // its radius, centred on the seats' side of the screen's centre.
    curvature: f32,
    screen_x: f32,
    // How much of the dimmed light stays on with the lights down, 0 to 1.
    lights_down: f32,
    // The screen's centre (height, depth) and its width and height, room
    // metres.
    screen: vec4<f32>,
    season_tint: vec4<f32>,
};

@group(0) @binding(0) var samp: sampler;
@group(0) @binding(1) var atlas: texture_2d<f32>;
// Tiling patterns about mid-grey, one a channel (cinema_mesh::Vertex).
@group(1) @binding(0) var tiling: sampler;
@group(1) @binding(1) var detail: texture_2d<f32>;
var<immediate> pc: PushConstants;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    // The atlas's coordinates, then the detail texture's.
    @location(0) uv: vec4<f32>,
    // The exposure, then the pattern's strength.
    @location(1) shade: vec2<f32>,
    // The pattern, then bit 6 for plain white.
    @location(2) @interpolate(flat) pattern: u32,
    // Room-space position, used for the cinema's dynamic light falloff.
    @location(3) world_pos: vec3<f32>,
    @location(4) @interpolate(flat) light_flags: u32,
};

// `packed` is cinema_mesh::Vertex's flags, strength and tile; `place` is
// where this copy of the mesh stands, room metres, and its turn about the
// vertical.
@vertex
fn vs_main(
    @location(0) local: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) packed: vec4<u32>,
    @location(3) place: vec4<f32>,
) -> VsOut {
    let c = cos(place.w);
    let s = sin(place.w);
    var pos = vec3<f32>(c * local.x + s * local.z, local.y, c * local.z - s * local.x) + place.xyz;
    let flags = packed.x;
    let k = pc.curvature;
    if ((flags & 128u) != 0u && k > 1e-5) {
        // Along the screen stays along the curve; nearer the seats, nearer
        // its centre.
        let r = 1.0 / k;
        let a = (pos.x - pc.screen_x) * k;
        let d = r - (pos.z - pc.screen.y);
        pos.x = pc.screen_x + d * sin(a);
        pos.z = pc.screen.y + r - d * cos(a);
    }
    var out: VsOut;
    out.pos = pc.view_proj_model * vec4<f32>(pos, 1.0);
    out.world_pos = pos;
    out.light_flags = flags;
    // The pattern lies across the axis the face mostly faces, in the mesh's
    // own metres.
    let axis = (flags >> 3u) & 3u;
    let across = select(select(local.xy, local.xz, axis == 1u), local.yz, axis == 0u);
    out.uv = vec4<f32>(uv, across * (100.0 / max(f32(packed.z), 1.0)));
    out.pattern = ((flags >> 1u) & 3u) | (flags & 64u);
    out.shade = vec2<f32>(0.0, f32(packed.y) / 255.0);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Lettering is finer than the atlas's texels, so it is white by its shape.
    let base = select(textureSample(atlas, samp, in.uv.xy).rgb, vec3<f32>(1.0),
        (in.pattern & 64u) != 0u);
    let patterns = textureSample(detail, tiling, in.uv.zw) - vec4<f32>(0.5);
    let pick = select(vec4<f32>(0.0), vec4<f32>(1.0),
        vec4<u32>(0u, 1u, 2u, 3u) == vec4<u32>(in.pattern & 3u));
    let grain = max(1.0 + 2.0 * in.shade.y * dot(patterns, pick), 0.0);
    // The screen is an actual light source in the room. The atlas still
    // supplies material colour and baked detail, while these terms provide
    // directional falloff as the house lights change.
    let sc = pc.screen;
    let pos = in.world_pos;
    let spill = (1.0 - smoothstep(sc.x - 0.39 * sc.w, sc.x + 0.53 * sc.w, pos.y))
        * (1.0 - smoothstep(sc.y + 0.18 * sc.z, sc.y + 1.43 * sc.z, pos.z));
    let normal = normalize(cross(dpdx(pos), dpdy(pos)));
    let screen_pos = vec3<f32>(pc.screen_x, sc.x, sc.y);
    let screen_to_surface = normalize(pos - screen_pos);
    let screen_facing = abs(dot(normal, screen_to_surface));
    let screen_distance = distance(pos, screen_pos);
    let screen_falloff = 1.0 / (1.0 + 0.035 * screen_distance * screen_distance);
    let screen_light = screen_facing * screen_falloff;
    let ceiling_pos = vec3<f32>(0.0, sc.x + 3.5, sc.y * 0.45);
    let ceiling_to_surface = normalize(pos - ceiling_pos);
    let ceiling_facing = abs(dot(normal, ceiling_to_surface));
    let ceiling_distance = distance(pos, ceiling_pos);
    let ceiling_light = ceiling_facing / (1.0 + 0.02 * ceiling_distance * ceiling_distance);
    let residual = pc.lights_down * (1.0 - pc.lights);
    let glow = f32(in.light_flags & 1u) * (residual + pc.lights);
    let exit_light = residual * select(0.02 + 0.035 * spill, 0.0, (in.light_flags & 32u) != 0u);
    // `lights_down` is the residual emergency/exit level; `lights` controls
    // the actual room fixtures. The screen remains a small source when the
    // house lights fade, while the ceiling contribution follows the control.
    // The atlas is material colour only.  Every visible room contribution is
    // multiplied by an explicit light control, so zero really means dark.
    let ambient = 0.025 * residual;
    let direct = screen_light * (0.35 * residual + 0.65 * pc.lights)
        + 0.35 * pc.lights * ceiling_light;
    let exposure = ambient + direct + exit_light + 0.82 * glow;
    return vec4<f32>(base * pc.season_tint.rgb * grain * exposure, 1.0);
}
