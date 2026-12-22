<script setup>
import { computed, ref, watch } from 'vue'
import {
  CalendarDays,
  CheckCircle2,
  ChevronDown,
  Circle,
  CirclePlay,
  Clock3,
  Expand,
  Gamepad2,
  Heart,
  History,
  PauseCircle,
  Play,
  RefreshCw,
  ScanSearch,
  Settings2,
  Star,
  Tag,
  X,
} from 'lucide-vue-next'

const props = defineProps({
  game: Object,
  title: String,
  cover: String,
  source: String,
  duration: String,
  statuses: Array,
  pending: Boolean,
  busy: Boolean,
})
defineEmits(['play', 'favorite', 'edit', 'match', 'refresh', 'status'])
const viewer = ref()
const ratio = ref(0.71)
const failed = ref(false)
const poster = computed(() => props.cover && !failed.value)
const recent = computed(() =>
  props.game.last
    ? new Date(props.game.last).toLocaleDateString('zh-CN', {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
      })
    : '尚未游玩',
)
watch(
  () => props.cover,
  () => {
    failed.value = false
  },
)
function measure(e) {
  const { naturalWidth: w, naturalHeight: h } = e.target
  if (w && h) ratio.value = w / h
}
</script>
<template>
  <div
    class="hero"
    :class="{ wide: poster && ratio > 1.14 }"
    :style="{ '--ratio': poster ? ratio : 0.71 }"
  >
    <div class="artwork">
      <button class="art-open" v-if="poster" aria-label="放大查看封面" @click="viewer.showModal()">
        <img class="large" :src="cover" :alt="title + ' 封面'" @load="measure" @error="failed = true" />
        <span><Expand /></span>
      </button>
      <div v-else class="art-empty">
        <Gamepad2 /><b>{{ title }}</b
        ><span>{{ pending ? '正在获取封面' : '暂无封面' }}</span>
      </div>
    </div>
    <div class="info">
      <div class="bookmarks">
        <label class="sort status-picker">
          <component :is="[Circle, CirclePlay, CheckCircle2, PauseCircle][game.status]" />
          {{ statuses[game.status] }}<ChevronDown />
          <select
            aria-label="切换游玩状态"
            :value="game.status"
            @change="$emit('status', $event.target.value)"
          >
            <option v-for="(s, i) in statuses" :key="s" :value="i">{{ s }}</option>
          </select>
        </label>
        <button class="category" @click="$emit('edit')" :title="game.tags.join('、') || '添加分类'">
          <Tag /><span class="cut">{{ game.tags[0] || '添加分类' }}</span
          ><span v-if="game.tags.length > 1">+{{ game.tags.length - 1 }}</span>
        </button>
      </div>
      <h2>{{ title }}</h2>
      <p class="original" v-if="game.original && game.original !== title">{{ game.original }}</p>
      <div class="facts">
        <span class="score"
          ><Star /><strong>{{ game.score ? game.score.toFixed(1) : '暂无评分' }}</strong
          ><span v-if="game.subject" :title="source">{{
            game.subject < 0 ? 'VNDB' : source
          }}</span></span
        >
        <span v-if="game.date" class="issued"><CalendarDays />{{ game.date }}</span>
      </div>
      <div class="launch-row">
        <button class="primary" @click="$emit('play')" :disabled="busy || game.running">
          <Play fill="currentColor" />{{ game.running ? '运行中' : '开始游戏' }}
        </button>
        <button
          class="glass"
          :class="{ liked: game.fav }"
          title="切换收藏"
          :aria-pressed="game.fav"
          @click="$emit('favorite')"
        >
          <Heart />
        </button>
        <button class="glass" title="管理游戏" @click="$emit('edit')"><Settings2 /></button>
      </div>
      <div class="stats">
        <span
          ><Clock3 />累计游玩 <b>{{ duration }}</b><i v-if="game.running" class="on">正在计时</i></span
        >
        <span
          ><History />最近游玩 <b>{{ recent }}</b></span
        >
      </div>
      <div v-if="game.hint && !pending" class="warn">{{ game.hint }}</div>
      <section class="summary">
        <h3>作品简介</h3>
        <p>{{ game.summary || '暂无简介' }}</p>
        <div class="controls">
          <button :disabled="pending" @click="$emit('match')">
            <ScanSearch />{{ game.subject ? '纠正匹配' : '匹配作品' }}
          </button>
          <button :disabled="pending" @click="$emit('refresh')">
            <RefreshCw :class="{ spin: pending }" />刷新资料
          </button>
        </div>
        <small v-if="game.updated"
          >资料来自{{ source }} · 更新于 {{ new Date(game.updated).toLocaleDateString('zh-CN') }}</small
        >
      </section>
    </div>
    <dialog
      ref="viewer"
      class="cover-viewer"
      aria-label="封面大图"
      @click="viewer.close()"
      @keydown.esc.stop
    >
      <button autofocus title="关闭大图" @click.stop="viewer.close()"><X /></button>
      <img v-if="viewer && poster" :src="cover" :alt="title + ' 封面大图'" />
    </dialog>
  </div>
</template>
