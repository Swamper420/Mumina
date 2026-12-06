/**
 * WebGL2 renderer for natively decoded I420 pictures (BT.709 limited range → RGB on the GPU),
 * with a 2D-canvas `putImageData` path for RGBA pictures.
 */

import type { DecodedPictureView } from "./pull";

const VERTEX_SRC = `#version 300 es
in vec2 a_pos;
out vec2 v_uv;
void main() {
  v_uv = vec2((a_pos.x + 1.0) * 0.5, (1.0 - a_pos.y) * 0.5);
  gl_Position = vec4(a_pos, 0.0, 1.0);
}`;

const FRAGMENT_SRC = `#version 300 es
precision mediump float;
in vec2 v_uv;
uniform sampler2D u_y;
uniform sampler2D u_u;
uniform sampler2D u_v;
out vec4 outColor;
void main() {
  float y = 1.16438356 * (texture(u_y, v_uv).r - 0.0627451);
  float u = texture(u_u, v_uv).r - 0.5;
  float v = texture(u_v, v_uv).r - 0.5;
  outColor = vec4(
    clamp(y + 1.79274107 * v, 0.0, 1.0),
    clamp(y - 0.21324861 * u - 0.53290933 * v, 0.0, 1.0),
    clamp(y + 2.11240179 * u, 0.0, 1.0),
    1.0
  );
}`;

function compile(gl: WebGL2RenderingContext, type: number, src: string): WebGLShader {
  const shader = gl.createShader(type);
  if (!shader) throw new Error("createShader failed");
  gl.shaderSource(shader, src);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    const log = gl.getShaderInfoLog(shader);
    gl.deleteShader(shader);
    throw new Error(`shader compile failed: ${log ?? "unknown"}`);
  }
  return shader;
}

export class I420GlRenderer {
  private readonly gl: WebGL2RenderingContext;
  private readonly textures: WebGLTexture[];

  private constructor(private readonly canvas: HTMLCanvasElement, gl: WebGL2RenderingContext) {
    this.gl = gl;
    const program = gl.createProgram();
    if (!program) throw new Error("createProgram failed");
    gl.attachShader(program, compile(gl, gl.VERTEX_SHADER, VERTEX_SRC));
    gl.attachShader(program, compile(gl, gl.FRAGMENT_SHADER, FRAGMENT_SRC));
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      throw new Error(`program link failed: ${gl.getProgramInfoLog(program) ?? "unknown"}`);
    }
    gl.useProgram(program);

    const buffer = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    gl.bufferData(
      gl.ARRAY_BUFFER,
      new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]),
      gl.STATIC_DRAW
    );
    const loc = gl.getAttribLocation(program, "a_pos");
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);

    this.textures = ["u_y", "u_u", "u_v"].map((name, unit) => {
      const tex = gl.createTexture();
      if (!tex) throw new Error("createTexture failed");
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.uniform1i(gl.getUniformLocation(program, name), unit);
      return tex;
    });
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  }

  /** Returns `null` when WebGL2 is unavailable (caller falls back to RGBA pictures). */
  static create(canvas: HTMLCanvasElement): I420GlRenderer | null {
    const gl = canvas.getContext("webgl2", {
      alpha: false,
      antialias: false,
      depth: false,
      desynchronized: true,
      preserveDrawingBuffer: false,
    });
    if (!gl) return null;
    try {
      return new I420GlRenderer(canvas, gl);
    } catch {
      return null;
    }
  }

  draw(picture: DecodedPictureView): void {
    const { gl, canvas } = this;
    const { width: w, height: h, pixels } = picture;
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    gl.viewport(0, 0, w, h);
    const cw = w >> 1;
    const ch = h >> 1;
    const ySize = w * h;
    const cSize = cw * ch;
    const planes: [Uint8Array, number, number][] = [
      [pixels.subarray(0, ySize), w, h],
      [pixels.subarray(ySize, ySize + cSize), cw, ch],
      [pixels.subarray(ySize + cSize, ySize + 2 * cSize), cw, ch],
    ];
    planes.forEach(([plane, pw, ph], unit) => {
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, this.textures[unit]);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, pw, ph, 0, gl.RED, gl.UNSIGNED_BYTE, plane);
    });
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }
}

export function drawRgba(canvas: HTMLCanvasElement, picture: DecodedPictureView): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  if (canvas.width !== picture.width || canvas.height !== picture.height) {
    canvas.width = picture.width;
    canvas.height = picture.height;
  }
  const clamped = new Uint8ClampedArray(
    picture.pixels.buffer,
    picture.pixels.byteOffset,
    picture.pixels.byteLength
  );
  ctx.putImageData(new ImageData(clamped, picture.width, picture.height), 0, 0);
}
