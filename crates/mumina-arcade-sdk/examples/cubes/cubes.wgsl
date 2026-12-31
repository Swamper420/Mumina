struct Camera { view: mat4x4f }
@group(0) @binding(0) var<uniform> camera: Camera;

struct Corner {
    @builtin(position) at: vec4f,
    @location(0) color: vec3f,
    @location(1) normal: vec3f,
}

// A cube without vertices: six faces of two triangles, counted from `i`.
@vertex fn corner(
    @builtin(vertex_index) i: u32,
    @location(0) a: vec4f, @location(1) b: vec4f, @location(2) c: vec4f, @location(3) d: vec4f,
    @location(4) color: vec4f,
) -> Corner {
    let face = i / 6u;
    let k = array(0u, 1u, 2u, 2u, 1u, 3u)[i % 6u];
    let u = f32(k & 1u) * 2. - 1.;
    let v = f32(k >> 1u) * 2. - 1.;
    let side = f32(face & 1u) * 2. - 1.;
    var at: vec3f;
    var normal: vec3f;
    switch face >> 1u {
        case 0u: { at = vec3f(side, u, v); normal = vec3f(side, 0., 0.); }
        case 1u: { at = vec3f(u, side, v); normal = vec3f(0., side, 0.); }
        default: { at = vec3f(u, v, side); normal = vec3f(0., 0., side); }
    }
    let model = mat4x4f(a, b, c, d);
    var out: Corner;
    out.at = camera.view * model * vec4f(at * 0.5, 1.);
    out.color = color.rgb;
    out.normal = (model * vec4f(normal, 0.)).xyz;
    return out;
}

@fragment fn light(in: Corner) -> @location(0) vec4f {
    let sun = max(dot(normalize(in.normal), normalize(vec3f(0.4, 0.9, 0.5))), 0.);
    return vec4f(in.color * (0.25 + 0.75 * sun), 1.);
}
