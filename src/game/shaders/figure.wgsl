// Figures and their gear: their baked vertex colours, as the plain unlit material draws them,
// with alpha 0.5 marking the pixels as an object's for the ink pass (see `ink.rs`): no hatching
// over them, outlines kept outside them.

struct FragmentInput {
    // Bevy's mesh vertex shader passes the vertex colours at location 5.
    @location(5) color: vec4<f32>,
};

@fragment
fn fragment(in: FragmentInput) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color.rgb, 0.5);
}
