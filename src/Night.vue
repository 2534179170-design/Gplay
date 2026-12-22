<script setup>
// All scenery is local vector artwork. Seed the sky so it stays still on re-render.
let seed = 76
function random() {
  seed = (seed * 16807) % 2147483647
  return seed / 2147483647
}
const stars = Array.from({ length: 340 }, () => [
  random() * 1150,
  random() * 385,
  random() ** 3 * 1.55 + 0.28,
  random() * 0.65 + 0.24,
])
function ridge(y, h, n) {
  let line = 'M0 800'
  for (let x = 0; x <= 1160; x += 4) {
    const fog =
      Math.sin(x / 145 + n) * 0.39 +
      Math.sin(x / 44 + n) * 0.18 +
      Math.sin(x / 19 + n) * 0.06 +
      (random() - 0.5) * 0.05
    line += 'L' + x + ' ' + (y + (fog + 0.53 * Math.sin(x / 244 - 1.35)) * h).toFixed(1)
  }
  return line + 'V800Z'
}
const ridges = [ridge(390, 110, 7), ridge(430, 76, 2), ridge(483, 80, 8)]
const trees = Array.from({ length: 125 }, (_, i) => {
  const x = i * 9.7
  return [x, 627 + Math.sin(x / 110) * 24, 36 + random() * 50 + Math.max(0, x - 920) * 0.63]
})
const lights = Array.from({ length: 150 }, () => [
  random() * 1160,
  469 + random() * 55,
  random() * 3 + 0.5,
  random() * 0.75 + 0.2,
])
const rays = Array.from({ length: 125 }, () => [
  842 + (random() - 0.5) * 250,
  512 + random() * 146,
  random() * 54 + 3,
  random() * 0.45,
])
</script>
<template>
  <svg
    class="night"
    viewBox="0 0 1150 710"
    preserveAspectRatio="xMidYMid slice"
    xmlns="http://www.w3.org/2000/svg"
    aria-hidden="true"
  >
    <defs>
      <linearGradient id="sky" x2="0" y2="1">
        <stop stop-color="#141942" />
        <stop offset=".36" stop-color="#4b4893" />
        <stop offset=".58" stop-color="#b280bc" />
        <stop offset=".68" stop-color="#ffa9a0" />
        <stop offset="1" stop-color="#382e6a" />
      </linearGradient>
      <linearGradient id="water" x2="0" y2="1">
        <stop stop-color="#c28acc" />
        <stop offset="1" stop-color="#292a61" />
      </linearGradient>
      <linearGradient id="train" x2="0" y2="1">
        <stop stop-color="#ffe4bc" />
        <stop offset="1" stop-color="#ffad8d" />
      </linearGradient>
      <linearGradient id="trail" x2="1" y2="0">
        <stop stop-color="#fff" />
        <stop offset="1" stop-color="#98ceff" stop-opacity="0" />
      </linearGradient>
      <radialGradient id="aura">
        <stop stop-color="#ffe1ff" stop-opacity=".63" />
        <stop offset=".5" stop-color="#ffcbff" stop-opacity=".15" />
        <stop offset="1" stop-color="#e4ceff" stop-opacity="0" />
      </radialGradient>
      <path
        id="tree"
        d="M0 0l-9 26 5-2-10 21 6-3-11 25 8-5-15 28 23-7v20h6V83l22 6-16-27 8 3L7 42l6 4-9-22 5 2Z"
      />
      <path id="spark" d="M0 -8Q.8 -.7 6 0Q.8 .7 0 8Q-.8 .7 -6 0Q-.8 -.7 0 -8" fill="#ffebff" />
      <g id="car">
        <rect width="118" height="33" rx="5" fill="#353153" />
        <path d="M6 0h106" stroke="#e9b3d3" stroke-width="3" />
        <path d="M0 24h118" stroke="#d4708f" stroke-width="3" />
        <g v-for="i in 8" :key="i">
          <rect
            :x="i * 14 - 10"
            y="6"
            width="11"
            :height="i === 2 || i === 7 ? 21 : 12"
            rx="1.5"
            fill="url(#train)"
          />
          <rect :x="i * 14 - 10" y="6" width="11" height="3" fill="#fbbe8a" />
        </g>
      </g>
    </defs>
    <path fill="url(#sky)" d="M0 0h1150v710H0z" />
    <circle
      v-for="([x, y, r, o], i) in stars"
      :key="i"
      :cx="x"
      :cy="y"
      :r="r"
      :opacity="o"
      fill="#fffafa"
    />
    <g
      v-for="(p, i) of [
        [638, 94],
        [1020, 221],
        [898, 66],
        [684, 318],
        [371, 178],
        [775, 164],
        [958, 305],
        [525, 240],
      ]"
      :key="i"
      :transform="'translate(' + p + ')'"
    >
      <use href="#spark" />
      <circle r="14" fill="url(#aura)" />
    </g>
    <circle cx="851" cy="211" r="215" fill="url(#aura)" />
    <circle cx="851" cy="211" r="79" fill="#ffeaff" opacity=".08" />
    <circle cx="851" cy="211" r="66" fill="#fff2e7" />
    <path
      d="M496 218L832 52 500 222Z M919 97l180-83-176 86Z M681 299l110-48-108 50Z"
      fill="url(#trail)"
    />
    <g
      v-for="(p, i) in [
        [499, 220],
        [920, 98],
        [682, 300],
      ]"
      :key="i"
      :transform="'translate(' + p + ')'"
    >
      <circle r="19" fill="url(#aura)" />
      <circle r="2" fill="#fff" />
    </g>
    <g fill="#ffd5df" opacity=".36">
      <path d="M701 280l91-14 71-2 52-17 29 4 26-12 58 4 36-9 86 2v16l-140 4-100 14Z" />
      <path
        d="M531 359l97-22 57-3 36-11 37 3 108-17-141 30-80 4ZM769 367l199-36 90-3 92-21v19l-185 13Z"
      />
    </g>
    <path v-for="(d, i) in ridges" :key="i" :d="d" :fill="['#7061a3', '#4a4787', '#36356d'][i]" />
    <rect
      v-for="([x, y, s, o], i) in lights"
      :key="i"
      :x="x"
      :y="y"
      :width="s"
      height="1.8"
      fill="#ffd8a6"
      :opacity="o"
    />
    <path d="M0 510h1150v200H0z" fill="url(#water)" />
    <rect
      v-for="([x, y, s, o], i) in rays"
      :key="i"
      :x="x"
      :y="y"
      :width="s"
      height="1.7"
      fill="#ffe6d4"
      :opacity="o"
    />
    <g fill="#201f44">
      <path d="M0 477h1150v17H0z" />
      <path
        v-for="n in 9"
        :key="n"
        :transform="'translate(' + (n * 152 - 156) + ',491)'"
        d="M-55 0h110Q12 9 12 60v26h-24V60Q-12 9-55 0Z"
      />
      <path d="M0 482h1150" stroke="#795f90" stroke-width="2" />
    </g>
    <g transform="translate(566 443)">
      <use href="#car" />
      <use href="#car" x="120" />
      <use href="#car" x="240" />
    </g>
    <path
      d="M0 476h1150M0 432q150 8 300-7t300 0 300 0 300 0M0 402q150 20 300 0t300 0 300 0 300 0"
      fill="none"
      stroke="#282242"
      stroke-width="2"
    />
    <g v-for="x in [300, 600, 900]" :key="x" :transform="'translate(' + x + ',390)'">
      <path d="M0 0v90m-16-77h34m-18 18 20 14" stroke="#292343" stroke-width="4" />
    </g>
    <g fill="#1d1c3d">
      <use
        v-for="([x, y, s], i) in trees"
        :key="i"
        href="#tree"
        :transform="'translate(' + x + ' ' + (y - s) + ') scale(' + s / 96 + ')'"
      />
    </g>
    <path d="M0 558Q340 555 600 612T1150 534V710H0Z" fill="#16172f" />
    <path d="M0 603Q332 560 652 653L1150 576V710H0Z" fill="#111226" />
  </svg>
</template>
