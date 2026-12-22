// https://github.com/bloc97/Anime4K/blob/master/glsl/Upscale/Anime4K_Upscale_CNN_x2_S.glsl
// https://github.com/bloc97/Anime4K/blob/master/glsl/Restore/Anime4K_Restore_CNN_S.glsl
// Adapt the mpv convolution passes to WebGL 2. The final pass interleaves
// the four residual channels into a 2x image, preserving the source alpha.
import restore from './Anime4K_Restore_CNN_S.glsl?raw'
import model from './Anime4K_Upscale_CNN_x2_S.glsl?raw'
// https://github.com/bloc97/Anime4K/blob/master/glsl/Upscale/Anime4K_Upscale_CNN_x2_M.glsl
import medium from './Anime4K_Upscale_CNN_x2_M.glsl?raw'

const vertex = `#version 300 es
out vec2 uv;
void main() {
  vec2 p = vec2(gl_VertexID == 1 ? 2. : 0., gl_VertexID == 2 ? 2. : 0.);
  uv = p;
  gl_Position = vec4(p * 2. - 1., 0., 1.);
}`
const header = `#version 300 es
precision highp float;
precision highp sampler2D;
in vec2 uv;
out vec4 pixel;
uniform sampler2D src;
`
const convolutions = (source) =>
  source
    .split(/\/\/!DESC[^\n]*\n/)
    .slice(1)
    .filter((layer) => layer.includes('_texOff'))
    .map((layer) => {
      const input = layer.match(/(\w+)_texOff/)[1]
      return (
        header +
        `
uniform sampler2D original;
#define MAIN_pos uv
#define MAIN_tex(p) texture(original,p)
#define ${input}_texOff(offset) texture(src, uv + (offset) / vec2(textureSize(src, 0)))
${layer}
void main() { pixel = hook(); }`
      )
    })
const repair = convolutions(restore)
const layers = convolutions(model)
// The medium model fuses all seven feature maps.
const features = convolutions(medium)
const merge =
  header +
  features.map((_, i) => 'uniform sampler2D feature' + i + ';').join('\n') +
  '\n' +
  medium
    .split(/\/\/!DESC[^\n]*\n/)
    .at(-2)
    .replace(
      /conv2d(?:_(\d+))?_tf_tex\(conv2d(?:_\d+)?_tf_pos\)/g,
      (_, index) => 'texture(feature' + (index || 0) + ',uv)',
    ) +
  '\nvoid main(){pixel=hook();}'
const combine =
  header +
  `
uniform sampler2D original;
void main() {
  vec2 pos = vec2(uv.x, 1. - uv.y);
  ivec2 sub = ivec2(fract(pos * vec2(textureSize(src,0))) * 2.);
  float correction = texture(src,pos)[sub.y*2 + sub.x];
  vec4 base = texture(original,pos);
  vec2 dx = vec2(1.,0.) / vec2(textureSize(original,0));
  vec2 dy = vec2(0.,1.) / vec2(textureSize(original,0));
  vec3 mean = 0.25*(texture(original,pos+dx).rgb+texture(original,pos-dx).rgb+
                    texture(original,pos+dy).rgb+texture(original,pos-dy).rgb);
  vec3 sharpen = clamp((base.rgb-mean)*0.32,vec3(-0.035),vec3(0.035));
  pixel = vec4(base.rgb+vec3(correction)+sharpen,base.a);
}`

function createRenderer() {
  const canvas = document.createElement('canvas')
  const gl = canvas.getContext('webgl2', {
    antialias: false,
    depth: false,
    premultipliedAlpha: false,
  })
  if (
    !gl ||
    !(gl.getExtension('EXT_color_buffer_float') || gl.getExtension('EXT_color_buffer_half_float'))
  )
    return null
  const compile = (type, source) => {
    const shader = gl.createShader(type)
    gl.shaderSource(shader, source)
    gl.compileShader(shader)
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(shader))
    return shader
  }
  const vs = compile(gl.VERTEX_SHADER, vertex)
  const programFor = (source) => {
    const program = gl.createProgram()
    gl.attachShader(program, vs)
    const fs = compile(gl.FRAGMENT_SHADER, source)
    gl.attachShader(program, fs)
    gl.linkProgram(program)
    gl.deleteShader(fs)
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(program))
    return program
  }
  const programs = [...repair, ...layers, combine].map(programFor)
  let detailed
  try {
    detailed = [...features, merge].map(programFor)
    const fusion = detailed.at(-1)
    gl.useProgram(fusion)
    features.forEach((_, i) => gl.uniform1i(gl.getUniformLocation(fusion, 'feature' + i), i))
  } catch (e) {
    console.warn('改用轻量超分。', e)
  }
  gl.deleteShader(vs)
  const final = programs.at(-1)
  for (const pass of [programs[repair.length - 1], final]) {
    gl.useProgram(pass)
    gl.uniform1i(gl.getUniformLocation(pass, 'original'), 1)
  }
  const target = gl.createFramebuffer()
  const limit = gl.getParameter(gl.MAX_TEXTURE_SIZE)
  return (image, output, first) => {
    const w = image.naturalWidth || image.width,
      h = image.naturalHeight || image.height
    if (gl.isContextLost() || Math.max(w, h) * 2 > limit) return
    canvas.width = 2 * w
    canvas.height = 2 * h
    const high = first && detailed && w * h <= 625000
    const textures = Array.from({ length: high ? 4 + features.length : first ? 4 : 3 }, () =>
      gl.createTexture(),
    )
    const [original, a, b, restored, ...maps] = textures
    try {
      for (const texture of textures) {
        gl.bindTexture(gl.TEXTURE_2D, texture)
        for (const key of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T])
          gl.texParameteri(gl.TEXTURE_2D, key, gl.CLAMP_TO_EDGE)
        for (const key of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER])
          gl.texParameteri(
            gl.TEXTURE_2D,
            key,
            texture === original || texture === restored ? gl.LINEAR : gl.NEAREST,
          )
        if (texture === original)
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image)
        else gl.texStorage2D(gl.TEXTURE_2D, 1, texture === restored ? gl.RGBA8 : gl.RGBA16F, w, h)
      }
      gl.bindFramebuffer(gl.FRAMEBUFFER, target)
      gl.viewport(0, 0, w, h)
      gl.activeTexture(gl.TEXTURE1)
      gl.bindTexture(gl.TEXTURE_2D, original)
      gl.activeTexture(gl.TEXTURE0)
      let input = original
      const passes = high
        ? [...programs.slice(0, repair.length), ...detailed]
        : programs.slice(0, -1)
      for (let i = first ? 0 : repair.length; i < passes.length; i++) {
        const next =
          high && i >= repair.length
            ? maps[i - repair.length] || a
            : i === repair.length - 1
              ? restored
              : i % 2
                ? b
                : a
        gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, next, 0)
        if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) return
        gl.useProgram(passes[i])
        if (high && i === passes.length - 1) {
          maps.forEach((map, index) => {
            gl.activeTexture(gl.TEXTURE0 + index)
            gl.bindTexture(gl.TEXTURE_2D, map)
          })
          gl.activeTexture(gl.TEXTURE0)
        } else gl.bindTexture(gl.TEXTURE_2D, input)
        gl.drawArrays(gl.TRIANGLES, 0, 3)
        input = next
      }
      gl.bindFramebuffer(gl.FRAMEBUFFER, null)
      gl.activeTexture(gl.TEXTURE1)
      gl.bindTexture(gl.TEXTURE_2D, restored || original)
      gl.activeTexture(gl.TEXTURE0)
      gl.bindTexture(gl.TEXTURE_2D, input)
      gl.useProgram(final)
      gl.viewport(0, 0, 2 * w, 2 * h)
      gl.drawArrays(gl.TRIANGLES, 0, 3)
      if (gl.getError() !== gl.NO_ERROR || gl.isContextLost()) return
      output.width = 2 * w
      output.height = 2 * h
      output.getContext('2d').drawImage(canvas, 0, 0)
      if (first) output.dataset.model = high ? 'M' : 'S'
      return true
    } finally {
      gl.bindFramebuffer(gl.FRAMEBUFFER, target)
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, null, 0)
      gl.bindFramebuffer(gl.FRAMEBUFFER, null)
      textures.forEach((t) => gl.deleteTexture(t))
      canvas.width = canvas.height = 1
    }
  }
}

let render
// A small cover can become undersized when the window moves to a larger display.
const observers = new WeakMap()
export const vCoverSize = {
  beforeUnmount(canvas) {
    observers.get(canvas)?.disconnect()
    observers.delete(canvas)
  },
}
export function enhanceCover(event) {
  const image = event.currentTarget
  // Keep the original visible on unsupported hardware and bound GPU memory on large covers.
  if (image.naturalWidth * image.naturalHeight > 2500000) return
  requestAnimationFrame(() => {
    if (!image.isConnected) return
    try {
      if (render === undefined) render = createRenderer()
      const output = image.nextElementSibling
      if (!render?.(image, output, true)) return
      output.hidden = false
      image.hidden = true
      let scale = 2
      function refine() {
        if (!output.isConnected || output.width * output.height > 2500000) return
        if (
          scale >= 4 &&
          (scale >= 8 ||
            (output.width >= output.clientWidth * devicePixelRatio &&
              output.height >= output.clientHeight * devicePixelRatio))
        )
          return
        try {
          if (render(output, output, false)) {
            scale *= 2
            if (scale === 4 && output.width * output.height <= 2500000) {
              const observer = new ResizeObserver(refine)
              observers.set(output, observer)
              observer.observe(output, { box: 'device-pixel-content-box' })
              requestAnimationFrame(refine)
            } else {
              observers.get(output)?.disconnect()
            }
          }
        } catch (e) {
          console.warn('已保留当前超分结果。', e)
        }
      }
      requestAnimationFrame(refine)
    } catch (error) {
      console.warn('封面超分不可用，已保留原图。', error)
    }
  })
}
