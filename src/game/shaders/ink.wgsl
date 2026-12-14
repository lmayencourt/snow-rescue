// Ink: a drawn look over the baked colours (see `ink.rs`).
//
// * Outlines from the depth buffer: the camera is orthographic, so depth is linear on the
//   screen over any flat surface; where it bends sharply (a crease, a ridge) or jumps (a
//   silhouette, the skyline) an ink line is drawn. The small creases between facets are left
//   out. A jump is inked on its far side only, so lines go round things rather than over them.
// * Figures and their gear mark their pixels with alpha 0.5 (`figure.wgsl`): they are outlined
//   just outside, get finer lines inside (an arm in front of the body), and no hatching.
// * Shade drawn as hatching: diagonal strokes where the baked light falls into the blue shade,
//   crossed where it is deepest.
// * Lines and strokes wobble a little, as if drawn by hand, and fade into the haze far away.
// * Black and white (`mono`): ink on paper. The colours become light grey washes by their
//   brightness, and the shade is told by the hatching, which then follows how dark a surface is.

struct FullscreenVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

struct Ink {
    // 0: off, 1: on.
    strength: f32,
    // Width step of the lines, in physical pixels (about the screen's scale factor).
    line_px: f32,
    // Far minus near plane, metres: turns the depth buffer into metres.
    depth_range: f32,
    // Metres per physical pixel (orthographic: the same everywhere).
    metres_per_px: f32,
    // Distance from the camera where the lines start and finish fading into the haze.
    fade_start: f32,
    fade_end: f32,
    // 1: black and white, 0: colour.
    mono: f32,
    _pad: f32,
};

@group(0) @binding(0) var screen: texture_2d<f32>;
@group(0) @binding(1) var screen_sampler: sampler;
@group(0) @binding(2) var depth: texture_2d<f32>;
@group(0) @binding(3) var<uniform> ink: Ink;

const INK: vec3<f32> = vec3<f32>(0.035, 0.035, 0.07);
// Warm off-white paper (linear).
const PAPER: vec3<f32> = vec3<f32>(0.91, 0.88, 0.82);

// Distance from the camera plane, metres (reverse depth: 1 near, 0 far).
fn distance_at(p: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(depth));
    let q = clamp(p, vec2<i32>(0, 0), size - vec2<i32>(1, 1));
    return (1.0 - textureLoad(depth, q, 0).r) * ink.depth_range;
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x);
    let b = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(a, b, u.y);
}

// Whether pixel `p` belongs to a figure or their gear.
fn is_object(p: vec2<i32>) -> bool {
    let size = vec2<i32>(textureDimensions(screen));
    let q = clamp(p, vec2<i32>(0, 0), size - vec2<i32>(1, 1));
    return textureLoad(screen, q, 0).a < 0.75;
}

// How much of an outline there is at pixel `p`, looking `o` pixels to each side; `object`: the
// pixel is a figure's.
fn outline(p: vec2<i32>, o: i32, object: bool) -> f32 {
    let c = distance_at(p);
    let l = distance_at(p - vec2<i32>(o, 0));
    let r = distance_at(p + vec2<i32>(o, 0));
    let u = distance_at(p - vec2<i32>(0, o));
    let d = distance_at(p + vec2<i32>(0, o));
    let s = ink.metres_per_px * f32(o);
    // Bend: how much the surface turns from one side of the pixel to the other, as an angle
    // (the slope of the depth across the screen is the tangent of the surface's tilt).
    let bend = max(
        abs(atan((c - l) / s) - atan((r - c) / s)),
        abs(atan((c - u) / s) - atan((d - c) / s)),
    );
    // Jump: a step in depth, something in front of something else or of the sky, inked on the
    // far side only (where this pixel is behind its neighbour). Finer within a figure.
    let behind = max(-(l + r - 2.0 * c), -(u + d - 2.0 * c));
    var jump = smoothstep(0.25, 0.5, behind);
    if object {
        jump = smoothstep(0.06, 0.12, behind);
    } else if is_object(p - vec2<i32>(o, 0)) || is_object(p + vec2<i32>(o, 0)) || is_object(p - vec2<i32>(0, o))
        || is_object(p + vec2<i32>(0, o)) {
        // Just outside a figure: its outline.
        jump = 1.0;
    }
    return max(smoothstep(0.8, 1.15, bend), jump);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(screen, screen_sampler, in.uv);
    // Alpha only carries the figures' mark: the picture itself is opaque.
    if ink.strength <= 0.0 {
        return vec4<f32>(color.rgb, 1.0);
    }
    let object = color.a < 0.75;
    let px = in.position.xy;
    let o = max(i32(round(ink.line_px)), 1);
    let w = ink.line_px;

    // Lines, wobbling a little along their length.
    let wobble = vec2<f32>(noise(px / (45.0 * w)), noise(px / (45.0 * w) + vec2<f32>(17.3, 4.1))) - 0.5;
    let at = vec2<i32>(round(px + wobble * 1.5 * w));
    let far = distance_at(vec2<i32>(px));
    let fade = 1.0 - 0.85 * smoothstep(ink.fade_start, ink.fade_end, far);
    let line = outline(at, o, is_object(at)) * fade;

    // Hatching in the shade: where the baked light is dark and blue.
    let rgb = color.rgb;
    let lum = dot(rgb, vec3<f32>(0.299, 0.587, 0.114));
    let blue = rgb.b / max(rgb.r + rgb.g + rgb.b, 1e-3);
    // Black and white: by darkness alone (`tone`: brightness, roughly as the eye sees it).
    let tone = sqrt(lum);
    let mono = ink.mono > 0.5;
    var shade = smoothstep(0.42, 0.56, blue) * (1.0 - smoothstep(0.2, 0.5, lum));
    if mono {
        shade = 1.0 - smoothstep(0.35, 0.6, tone);
    }
    let spacing = 6.0 * w;
    let jitter = noise(px / (30.0 * w)) * 0.7;
    let stroke = 0.7 * w;
    let t1 = abs(fract((px.x - px.y) / spacing + jitter) - 0.5) * spacing;
    let t2 = abs(fract((px.x + px.y) / spacing + jitter * 0.8) - 0.5) * spacing;
    let hatch1 = (1.0 - smoothstep(stroke * 0.5, stroke, t1)) * smoothstep(0.25, 0.4, shade);
    let hatch2 = (1.0 - smoothstep(stroke * 0.5, stroke, t2)) * smoothstep(0.7, 0.85, shade);
    var hatch = max(hatch1, hatch2) * select(0.4, 0.75, mono) * fade;

    // A faint paper grain.
    var grain = 0.97 + 0.03 * noise(px * 0.8);
    if object {
        hatch = 0.0;
        grain = 1.0;
    }

    var base = rgb * grain;
    if mono {
        // A light grey wash by brightness, lighter still on figures so their lines read.
        var wash = mix(0.6, 1.0, smoothstep(0.2, 0.7, tone));
        if object {
            wash = mix(0.75, 1.0, smoothstep(0.1, 0.6, tone));
        }
        base = PAPER * wash * grain;
    }
    let inked = mix(base, INK, max(line, hatch));
    return vec4<f32>(mix(rgb, inked, ink.strength), 1.0);
}
