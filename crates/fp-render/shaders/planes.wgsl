// The video as uploaded or converted planes (I420, NV12 or P010), for
// scene.wgsl (build.rs joins them).

@group(0) @binding(2) var plane0: texture_2d<f32>;
@group(0) @binding(3) var plane1: texture_2d<f32>;
@group(0) @binding(4) var plane2: texture_2d<f32>;

fn luma_read(uv: vec2<f32>) -> f32 {
    return textureSampleLevel(plane0, samp, uv, 0.0).r;
}

fn chroma_read(uv: vec2<f32>) -> vec2<f32> {
    if (params.mode.w == 0u) {
        return vec2<f32>(textureSampleLevel(plane1, samp, uv, 0.0).r, textureSampleLevel(plane2, samp, uv, 0.0).r);
    }
    return textureSampleLevel(plane1, samp, uv, 0.0).rg;
}

// The average of four reads round `uv`, `dx` and `dy` either side of it.
fn luma_four(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    return four(plane0, uv, dx, dy).r;
}

fn chroma_four(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
    if (params.mode.w == 0u) {
        return vec2<f32>(four(plane1, uv, dx, dy).r, four(plane2, uv, dx, dy).r);
    }
    return four(plane1, uv, dx, dy);
}
