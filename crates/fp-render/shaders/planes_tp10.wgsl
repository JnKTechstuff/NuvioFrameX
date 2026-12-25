// A Q10C picture sampled in the decoder's buffer, for scene.wgsl (build.rs
// joins them into scene_tp10): each plane through TP10 texture descriptors
// (src/q10c.rs, src/tp10_eyes.rs). One descriptor can't hold a whole 8K
// plane, so each plane is read in overlapping bands of rows, and a sample
// comes from the band whose middle is nearest: its bilinear neighbours are
// then always in the same band. TP10 gives 10-bit values, not P010's.

@group(0) @binding(2) var luma0: texture_2d<f32>;
@group(0) @binding(3) var luma1: texture_2d<f32>;
@group(0) @binding(4) var luma2: texture_2d<f32>;
@group(0) @binding(5) var luma3: texture_2d<f32>;
@group(0) @binding(6) var luma4: texture_2d<f32>;
@group(0) @binding(7) var luma5: texture_2d<f32>;
@group(0) @binding(8) var luma6: texture_2d<f32>;
@group(0) @binding(9) var luma7: texture_2d<f32>;
@group(0) @binding(10) var chroma0: texture_2d<f32>;
@group(0) @binding(11) var chroma1: texture_2d<f32>;
@group(0) @binding(12) var chroma2: texture_2d<f32>;
@group(0) @binding(13) var chroma3: texture_2d<f32>;

// Where `uv` falls in a plane read in bands `b` (Params.tp10): the
// coordinates in its band, the band, and the plane's height in its own.
fn in_band(uv: vec2<f32>, b: vec4<f32>) -> vec4<f32> {
    let y = uv.y * b.z;
    let k = clamp(round((y - 0.5 * b.y) / b.x), 0.0, b.w - 1.0);
    let row0 = k * b.x;
    let rows = min(b.y, b.z - row0);
    return vec4<f32>(uv.x, (y - row0) / rows, k, b.z / rows);
}

fn luma_read(uv: vec2<f32>) -> f32 {
    let p = in_band(uv, params.tp10);
    switch u32(p.z) {
        case 0u: { return textureSampleLevel(luma0, samp, p.xy, 0.0).r; }
        case 1u: { return textureSampleLevel(luma1, samp, p.xy, 0.0).r; }
        case 2u: { return textureSampleLevel(luma2, samp, p.xy, 0.0).r; }
        case 3u: { return textureSampleLevel(luma3, samp, p.xy, 0.0).r; }
        case 4u: { return textureSampleLevel(luma4, samp, p.xy, 0.0).r; }
        case 5u: { return textureSampleLevel(luma5, samp, p.xy, 0.0).r; }
        case 6u: { return textureSampleLevel(luma6, samp, p.xy, 0.0).r; }
        default: { return textureSampleLevel(luma7, samp, p.xy, 0.0).r; }
    }
}

fn chroma_read(uv: vec2<f32>) -> vec2<f32> {
    let p = in_band(uv, params.tp10_uv);
    switch u32(p.z) {
        case 0u: { return textureSampleLevel(chroma0, samp, p.xy, 0.0).rg; }
        case 1u: { return textureSampleLevel(chroma1, samp, p.xy, 0.0).rg; }
        case 2u: { return textureSampleLevel(chroma2, samp, p.xy, 0.0).rg; }
        default: { return textureSampleLevel(chroma3, samp, p.xy, 0.0).rg; }
    }
}

// The average of four reads round `uv`, `dx` and `dy` either side of it, all
// from its band: bands overlap by far more than a pixel spans.
fn luma_four(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    let p = in_band(uv, params.tp10);
    let x = vec2<f32>(dx.x, dx.y * p.w);
    let y = vec2<f32>(dy.x, dy.y * p.w);
    switch u32(p.z) {
        case 0u: { return four(luma0, p.xy, x, y).r; }
        case 1u: { return four(luma1, p.xy, x, y).r; }
        case 2u: { return four(luma2, p.xy, x, y).r; }
        case 3u: { return four(luma3, p.xy, x, y).r; }
        case 4u: { return four(luma4, p.xy, x, y).r; }
        case 5u: { return four(luma5, p.xy, x, y).r; }
        case 6u: { return four(luma6, p.xy, x, y).r; }
        default: { return four(luma7, p.xy, x, y).r; }
    }
}

fn chroma_four(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
    let p = in_band(uv, params.tp10_uv);
    let x = vec2<f32>(dx.x, dx.y * p.w);
    let y = vec2<f32>(dy.x, dy.y * p.w);
    switch u32(p.z) {
        case 0u: { return four(chroma0, p.xy, x, y); }
        case 1u: { return four(chroma1, p.xy, x, y); }
        case 2u: { return four(chroma2, p.xy, x, y); }
        default: { return four(chroma3, p.xy, x, y); }
    }
}
