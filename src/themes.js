// 名称、游戏库底色、按钮颜色、插画色相偏移。
export const themes = [
  ['薄荷暮色', '#101625', '#9cead6', 0],
  ['纯白', '#ffffff', '#087966', 0],
  ['石墨灰', '#141517', '#a4ebd1', 0],
  ['星夜紫', '#101119', '#b59bff', 0],
  ['深海蓝', '#091c33', '#80c9ff', -35],
  ['松石青', '#092825', '#74e0c5', -82],
  ['森林绿', '#142614', '#a4da93', -132],
  ['暮樱粉', '#301927', '#ffa5c6', 78],
  ['琥珀橙', '#2e1f15', '#ffc485', 142],
  ['葡萄紫', '#251437', '#d7a1ff', 32],
  ['曜石黑', '#070809', '#d1d5e4', 0],
]

export function paletteFor(hex) {
  const known = themes.find((t) => t[1] === hex)
  if (known) return known
  const [r, g, b] = hex
    .slice(1)
    .match(/../g)
    .map((v) => parseInt(v, 16))
  const hi = Math.max(r, g, b),
    lo = Math.min(r, g, b),
    delta = hi - lo
  const h =
    delta === 0
      ? 0
      : 60 * (hi === r ? (g - b) / delta : hi === g ? 2 + (b - r) / delta : 4 + (r - g) / delta)
  // Keep pale colors legible by lowering luminance, preserving the chosen hue.
  const scale = Math.min(1, 54 / Math.max(1, 0.2126 * r + 0.7152 * g + 0.0722 * b))
  const base = 'rgb(' + [r, g, b].map((c) => Math.round(c * scale)).join(',') + ')'
  const accent = delta < 5 ? '#d8d9e3' : 'hsl(' + h + ' 72% 79%)'
  return ['自定义', base, accent, delta < 5 ? 0 : h - 250]
}
