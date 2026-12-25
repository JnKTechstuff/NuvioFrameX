// The video as uploaded or converted planes (I420, NV12 or P010), for
// peak.wgsl (build.rs joins them).

@group(0) @binding(1) var plane0: texture_2d<f32>;
@group(0) @binding(2) var plane1: texture_2d<f32>;
@group(0) @binding(3) var plane2: texture_2d<f32>;

fn luma_texel(p: vec2<u32>) -> f32 {
    return textureLoad(plane0, p, 0).r;
}

fn chroma_texel(p: vec2<u32>) -> vec2<f32> {
    let at = min(p, textureDimensions(plane1) - 1u);
    if (m.mode.x == 0u) {
        return vec2<f32>(textureLoad(plane1, at, 0).r, textureLoad(plane2, at, 0).r);
    }
    return textureLoad(plane1, at, 0).rg;
}
