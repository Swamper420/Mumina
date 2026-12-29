//! Shaders that turn a picture, or the pointer on top of it, into one plane of the output.

pub const VERTEX: &str = "#version 300 es
uniform vec4 dst;
uniform vec4 src;
out highp vec2 uv;
void main() {
    vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    uv = mix(src.xy, src.zw, corner);
    gl_Position = vec4(mix(dst.xy, dst.zw, corner), 0.0, 1.0);
}
";

/// What the fragment shader writes (`plane`).
pub const PLANE_Y: i32 = 0;
pub const PLANE_UV: i32 = 1;
pub const PLANE_BGRA: i32 = 2;

/// Everything after the declaration of `tex` and `fetch`. Colours come in multiplied with alpha;
/// the offsets of the limited range are too, so that blending works on the planes directly.
const BODY: &str = "
uniform int plane;
uniform vec2 spread;
uniform vec4 bounds;
in highp vec2 uv;
out vec4 color;
vec4 at(vec2 offset) {
    return fetch(clamp(uv + offset, bounds.xy, bounds.zw));
}
void main() {
    vec4 c = spread == vec2(0.0)
        ? at(vec2(0.0))
        : 0.25 * (at(-spread) + at(spread) + at(vec2(spread.x, -spread.y)) + at(vec2(-spread.x, spread.y)));
    float y = dot(c.rgb, vec3(0.2126, 0.7152, 0.0722));
    if (plane == 0) {
        color = vec4((16.0 * c.a + 219.0 * y) / 255.0, 0.0, 0.0, c.a);
    } else if (plane == 1) {
        vec2 uv = vec2((c.b - y) / 1.8556, (c.r - y) / 1.5748);
        color = vec4((128.0 * c.a + 224.0 * uv) / 255.0, 0.0, c.a);
    } else {
        color = vec4(c.bgr, c.a);
    }
}
";

/// For the picture, from a DMA-BUF. It has no transparency, whatever its alpha channel says.
pub fn picture() -> String {
    format!(
        "#version 300 es
#extension GL_OES_EGL_image_external_essl3 : require
precision highp float;
uniform highp samplerExternalOES tex;
vec4 fetch(vec2 p) {{ return vec4(texture(tex, p).rgb, 1.0); }}
{BODY}"
    )
}

/// For the pointer, from BGRA bytes uploaded as RGBA.
pub fn pointer() -> String {
    format!(
        "#version 300 es
precision highp float;
uniform highp sampler2D tex;
vec4 fetch(vec2 p) {{ return texture(tex, p).bgra; }}
{BODY}"
    )
}
