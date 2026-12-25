// The stars of the aurora's sky and of a cinema room under the open sky.

fn sky_hash(p: vec3<i32>) -> u32 {
    var h = (bitcast<u32>(p.x) * 1597334673u) ^ (bitcast<u32>(p.y) * 3812015801u)
        ^ (bitcast<u32>(p.z) * 2798796415u);
    h = (h ^ (h >> 16u)) * 2246822519u;
    return h ^ (h >> 13u);
}

// Below this, a cell of the sky's grid has no star: one in a hundred has.
const STAR_CHANCE: f32 = 0.99;

// Stars along `d` (a unit direction): at most one in each cell of a grid
// through the sky, about two thirds of a degree across, drawn as a soft
// dot at least a pixel or so wide (`pixel`, radians), so none flickers.
// Where foveated rendering shades a block of pixels as one (`block`, the
// angle a block spans), a star spreads its light over a block, dimmer as
// it widens, rather than being hit or missed: each star gives the same
// light wherever you look. The panorama is too coarse for points this fine.
fn stars(d: vec3<f32>, pixel: f32, block: f32) -> vec3<f32> {
    // None near the horizon, in the aurora's glow, and none sought there.
    if (abs(d.y) < 0.1) {
        return vec3<f32>(0.0);
    }
    let cells = 90.0;
    let cell = floor(d * cells);
    let h = sky_hash(vec3<i32>(cell));
    let chance = f32(h & 0xffffu) / 65535.0;
    if (chance < STAR_CHANCE) {
        return vec3<f32>(0.0);
    }
    // Kept well inside its cell, so a star spread over a block isn't cut
    // off at the cell's edge.
    let jitter = vec3<f32>(f32((h >> 16u) & 0xffu), f32((h >> 24u) & 0xffu), f32((h >> 8u) & 0xffu))
        / 255.0 - 0.5;
    let star = normalize((cell + 0.5 + jitter * 0.4) / cells);
    let off = length(d - star * dot(d, star));
    let radius = max(pixel * 1.1, 0.0004);
    let spread = max(radius, 0.75 * block);
    // A few bright, many faint; fainter towards the horizon.
    let bright = (chance - STAR_CHANCE) / (1.0 - STAR_CHANCE);
    let level = (0.03 + 0.5 * bright * bright * bright) * smoothstep(0.1, 0.35, abs(d.y))
        * (radius * radius) / (spread * spread);
    return vec3<f32>(0.9, 0.95, 1.0) * level * exp(-(off * off) / (spread * spread));
}
