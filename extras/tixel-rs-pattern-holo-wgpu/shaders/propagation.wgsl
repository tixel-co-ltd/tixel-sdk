const TWO_PI: f32 = 6.283185307179586;

struct Dims {
    rows: u32,
    cols: u32,
    wavenumber: f32,
    p0: f32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
    _pad3: u32,
}

@group(0) @binding(0) var<storage, read> tr_pos: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read> foci: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> out: array<vec2<f32>>;
@group(0) @binding(3) var<uniform> d: Dims;

@compute @workgroup_size(256)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= d.rows * d.cols) {
        return;
    }
    let i = idx / d.cols;
    let j = idx % d.cols;

    let dist = length(foci[i].xyz - tr_pos[j].xyz);
    let r = d.p0 / dist;

    let phase = d.wavenumber * dist;
    let reduced = phase - TWO_PI * floor(phase / TWO_PI);

    out[idx] = vec2<f32>(r * cos(reduced), r * sin(reduced));
}
