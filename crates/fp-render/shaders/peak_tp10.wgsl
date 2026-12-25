// A Q10C picture in the decoder's buffer, for peak.wgsl (build.rs joins them):
// each plane through the TP10 texture descriptors of the overlapping bands of
// rows the eye passes sample (planes_tp10.wgsl), 10-bit values and not P010's.

@group(0) @binding(1) var luma0: texture_2d<f32>;
@group(0) @binding(2) var luma1: texture_2d<f32>;
@group(0) @binding(3) var luma2: texture_2d<f32>;
@group(0) @binding(4) var luma3: texture_2d<f32>;
@group(0) @binding(5) var luma4: texture_2d<f32>;
@group(0) @binding(6) var luma5: texture_2d<f32>;
@group(0) @binding(7) var luma6: texture_2d<f32>;
@group(0) @binding(8) var luma7: texture_2d<f32>;
@group(0) @binding(9) var chroma0: texture_2d<f32>;
@group(0) @binding(10) var chroma1: texture_2d<f32>;
@group(0) @binding(11) var chroma2: texture_2d<f32>;
@group(0) @binding(12) var chroma3: texture_2d<f32>;

// The band with row `y` of a plane read in bands `b` (first-row step, count),
// and the row in it.
fn in_band(y: u32, b: vec2<u32>) -> vec2<u32> {
    let k = min(y / b.x, b.y - 1u);
    return vec2<u32>(k, y - k * b.x);
}

fn luma_texel(p: vec2<u32>) -> f32 {
    let b = in_band(p.y, m.bands.xy);
    let at = vec2<u32>(p.x, b.y);
    switch b.x {
        case 0u: { return textureLoad(luma0, at, 0).r; }
        case 1u: { return textureLoad(luma1, at, 0).r; }
        case 2u: { return textureLoad(luma2, at, 0).r; }
        case 3u: { return textureLoad(luma3, at, 0).r; }
        case 4u: { return textureLoad(luma4, at, 0).r; }
        case 5u: { return textureLoad(luma5, at, 0).r; }
        case 6u: { return textureLoad(luma6, at, 0).r; }
        default: { return textureLoad(luma7, at, 0).r; }
    }
}

fn chroma_texel(p: vec2<u32>) -> vec2<f32> {
    let b = in_band(p.y, m.bands.zw);
    let at = vec2<u32>(p.x, b.y);
    switch b.x {
        case 0u: { return textureLoad(chroma0, at, 0).rg; }
        case 1u: { return textureLoad(chroma1, at, 0).rg; }
        case 2u: { return textureLoad(chroma2, at, 0).rg; }
        default: { return textureLoad(chroma3, at, 0).rg; }
    }
}
