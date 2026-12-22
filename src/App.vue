<script setup>
import { enhanceCover, vCoverSize } from './upscale.js'
import { ref, reactive, computed, watch, onMounted, nextTick } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import {
  LibraryBig,
  Heart,
  Circle,
  CirclePlay,
  CheckCircle2,
  PauseCircle,
  Plus,
  Search,
  RefreshCw,
  X,
  Minus,
  Square,
  Settings2,
  Folder,
  FolderOpen,
  FilePlus2,
  ArrowLeft,
  Star,
  Play,
  Clock3,
  ChevronDown,
  ChevronRight,
  Check,
  Trash2,
  Tag,
  ScanSearch,
  Power,
  LayoutGrid,
  GalleryHorizontalEnd,
  ChevronLeft,
  List,
  ArrowDownWideNarrow,
  LoaderCircle,
  ImageOff,
  Wallpaper,
  Pencil,
  ArrowRight,
  Gamepad2,
  Info,
  Palette,
  RotateCcw,
} from 'lucide-vue-next'
import { themes, paletteFor } from './themes.js'

const win = getCurrentWindow()
const status = ['未开始', '在玩', '已通关', '搁置']
const icons = [Circle, CirclePlay, CheckCircle2, PauseCircle]
const sorts = ['最近游玩', '最近添加', '游戏名称', '游玩时长', '作品评分']
const db = ref({ games: [], tags: [], pending: [] }),
  ready = ref(false)
const games = computed(() => db.value.games)
const pending = (id) => db.value.pending.includes(id)
const active = ref('all'),
  selected = ref(0),
  query = ref(''),
  sort = ref(sorts[0]),
  panel = ref(''),
  menu = ref(''),
  tag = ref(''),
  toast = ref(''),
  notice = ref(''),
  busy = ref(false)
const detail = computed(() => games.value.find((g) => g.id === selected.value))
const covers = reactive({}),
  colors = reactive({})
const alias = ref('')
const name = (g) => g.alias || g.name || g.title
const waiting = (g) => !g.subject && !g.manual && !pending(g.id)
const filter = (g, id) =>
  id === 'all' ||
  (id === 'fav' && g.fav) ||
  (id === 'wait' && waiting(g)) ||
  g.status === id ||
  (typeof id === 'string' && id.startsWith('tag:') && g.tags.includes(id.slice(4)))
const count = (id) => games.value.filter((g) => filter(g, id)).length
const nav = computed(() => [
  ['all', '全部', LibraryBig],
  ['fav', '收藏', Heart],
  ...(count('wait') ? [['wait', '待匹配', ScanSearch]] : []),
])
const title = computed(
  () =>
    (active.value === 'all' && '全部游戏') ||
    nav.value.find((a) => a[0] === active.value)?.[1] ||
    status[active.value] ||
    String(active.value).slice(4),
)
const list = computed(() =>
  games.value
    .filter(
      (g) =>
        filter(g, active.value) &&
        [name(g), g.name, g.original, g.title].some((s) =>
          (s || '').toLowerCase().includes(query.value.trim().toLowerCase()),
        ),
    )
    .sort((a, b) => {
      switch (sort.value) {
        case sorts[0]:
          return b.last - a.last
        case sorts[2]:
          return name(a).localeCompare(name(b), 'zh')
        case sorts[3]:
          return b.seconds - a.seconds
        case sorts[4]:
          return b.score - a.score
        default:
          return b.id - a.id
      }
    }),
)
const view = ref(localStorage.getItem('library-view') || 'grid')
const compact = computed(() => view.value === 'list')
const cinema = computed(() => view.value === 'cinema' && !detail.value && games.value.length > 0)
const featuredId = ref(null)
const featured = computed(() => list.value.find((g) => g.id === featuredId.value) || list.value[0])
const strip = ref()
watch(view, (mode) => {
  localStorage.setItem('library-view', mode)
  main.value.scrollTop = 0
})
watch([cinema, () => featured.value?.id, sort], async () => {
  await nextTick()
  strip.value
    ?.querySelector('[aria-pressed="true"]')
    ?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
})
function showArtwork(event) {
  const img = event.currentTarget
  img.parentElement.classList.toggle('portrait', img.naturalHeight > img.naturalWidth)
  enhanceCover(event)
}
function stepGame(delta) {
  if (!featured.value) return
  const index = list.value.indexOf(featured.value)
  featuredId.value = list.value[(index + delta + list.value.length) % list.value.length].id
}
function wheelStrip(e) {
  if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
    e.preventDefault()
    strip.value.scrollLeft += e.deltaY * (e.deltaMode === 1 ? 32 : 1)
  }
}
const recent = computed(() => {
  if (active.value !== 'all' || query.value) return null
  return games.value.reduce((best, g) => {
    if (!best || g.last > best.last || (g.last === best.last && g.id > best.id)) return g
    return best
  }, null)
})
const coverBackground = ref(true)
const backgroundGame = computed(() => detail.value || (cinema.value && featured.value))
const customImage = ref('')
const backgroundFile = computed(() => backgroundGame.value?.wallpaper)
watch(backgroundFile, async (file, _, onCleanup) => {
  customImage.value = ''
  if (!file) return
  let current = true
  onCleanup(() => (current = false))
  try {
    const url = await invoke('cover', { file })
    if (current) customImage.value = url
  } catch {
    if (current) msg('高清背景读取失败，已切回游戏封面')
  }
})
const artwork = computed(() => customImage.value || covers[backgroundGame.value?.cover])
const artworkKey = computed(() =>
  customImage.value ? backgroundFile.value : backgroundGame.value?.cover,
)
const backdrop = computed(() => coverBackground.value && detail.value && artwork.value)
const wallpaperPicker = ref()
async function setWallpaper(event) {
  const file = event.target.files[0]
  event.target.value = ''
  if (!file || !detail.value) return
  const id = detail.value.id
  if (file.size > 20 * 1024 * 1024) return msg('背景图片不能超过 20 MB')
  try {
    const image = new Image()
    const reader = new FileReader()
    const url = await new Promise((resolve, reject) => {
      reader.onload = () => resolve(reader.result)
      reader.onerror = reject
      reader.readAsDataURL(file)
    })
    image.src = url
    await image.decode()
    if (await act('wallpaper', url.split(',')[1], id)) {
      if (!coverBackground.value) await toggleBackground()
      msg('已设置高清背景')
    }
  } catch {
    msg('无法读取图片，请选择有效的高清图片')
  }
}
async function toggleBackground() {
  try {
    const config = await invoke('setting', { coverBackground: !coverBackground.value })
    coverBackground.value = config.coverBackground
  } catch (e) {
    msg(e)
  }
}
const savedTheme = ref(themes[0][1]),
  draft = ref(savedTheme.value)
const appearance = computed(() =>
  paletteFor(panel.value === 'theme' ? draft.value : savedTheme.value),
)
const themeVars = computed(() => {
  const [, bg, accent, hue] = appearance.value
  return {
    '--base': bg,
    '--lav': accent,
    '--accent': accent,
    '--rotate': hue + 'deg',
    '--saturation': bg === '#070809' ? '0.12' : '1',
    '--game-color': colors[detail.value?.cover] || accent,
  }
})
function openTheme() {
  draft.value = savedTheme.value
  modal('theme')
}
async function saveTheme() {
  try {
    const choice = draft.value
    await invoke('setting', { theme: choice, sort: null })
    savedTheme.value = choice
    modal('')
    msg('主题已保存')
  } catch (e) {
    msg(e)
  }
}
const main = ref(),
  searchBox = ref(),
  dlg = ref()
let toastTimer,
  top = 0,
  seq = 0
function msg(t) {
  toast.value = String(t)
  clearTimeout(toastTimer)
  toastTimer = setTimeout(() => (toast.value = ''), 4200)
}
function pretty(n) {
  return n >= 3600
    ? Math.floor(n / 3600) + ' 小时 ' + Math.floor((n / 60) % 60) + ' 分钟'
    : n >= 60
      ? Math.floor(n / 60) + ' 分钟 ' + (n % 60) + ' 秒'
      : n + ' 秒'
}
async function load() {
  const s = ++seq
  try {
    const data = await invoke('library')
    if (s !== seq) return
    db.value = data
    ready.value = true
    const keep = new Set(data.games.map((g) => g.cover))
    for (const file of Object.keys(covers))
      if (!keep.has(file)) {
        delete covers[file]
        delete colors[file]
      }
    if (active.value === 'wait' && !count('wait')) active.value = 'all'
    for (const g of data.games) {
      if (!g.cover || g.cover in covers) continue
      covers[g.cover] = ''
      invoke('cover', { file: g.cover })
        .then((url) => {
          covers[g.cover] = url
          palette(url, g.cover)
        })
        .catch(() => {})
    }
  } catch (e) {
    msg(e)
  }
}
function palette(url, key) {
  const img = new Image()
  img.onload = () => {
    const c = document.createElement('canvas').getContext('2d')
    c.drawImage(img, 0, 0, 12, 12)
    const p = c.getImageData(0, 0, 12, 12).data
    let best = 0
    for (let i = 0; i < p.length; i += 4) {
      const a = [p[i], p[i + 1], p[i + 2]],
        v = Math.max(...a) - Math.min(...a)
      if (v > best) {
        best = v
        colors[key] = 'rgb(' + a.map((x) => Math.round(x * 0.52 + 111)).join(',') + ')'
      }
    }
  }
  img.src = url
}
async function act(op, arg = '', id = selected.value) {
  menu.value = ''
  try {
    await invoke('action', { op, id, arg: String(arg) })
    if (op !== 'exit') await load()
    return true
  } catch (e) {
    msg(e)
    return false
  }
}
function go(key) {
  featuredId.value = null
  active.value = key
  selected.value = 0
  query.value = ''
  menu.value = ''
  main.value.scrollTop = 0
}
function openGame(g) {
  top = main.value.scrollTop
  selected.value = g.id
  main.value.scrollTop = 0
}
async function back() {
  selected.value = 0
  await nextTick()
  main.value.scrollTop = top
}
function modal(p) {
  menu.value = ''
  panel.value = p
  nextTick(() => {
    if (p) {
      if (!dlg.value.open) dlg.value.showModal()
      if (p !== 'theme') dlg.value.querySelector('input')?.focus()
    } else dlg.value.close()
  })
}
function tagDialog(remove) {
  tag.value = remove ? active.value.slice(4) : ''
  modal(remove ? 'removeTag' : 'tag')
}
async function addTag() {
  if (await act('newTag', tag.value)) {
    tag.value = ''
    modal(detail.value ? 'edit' : '')
  }
}
function edit() {
  alias.value = detail.value.alias
  modal('edit')
}
async function removeTag() {
  if (await act('removeTag', tag.value)) {
    if (active.value === 'tag:' + tag.value) go('all')
    tag.value = ''
    modal('')
  }
}
async function relink(op) {
  try {
    let p = await invoke('pick', { folder: false })
    if (p && (await act(op, p))) msg('已更新程序路径')
  } catch (e) {
    msg(e)
  }
}
const results = ref([]),
  root = ref(''),
  keyword = ref(''),
  choices = ref([]),
  looking = ref(false)
const added = computed(() => results.value.filter((r) => r.state === '已添加').length)
async function add(row) {
  try {
    let [id, created] = await invoke('import_game', { path: row.pick })
    row.id = id
    row.state = created ? '已添加' : '已在库中'
    row.reason = ''
  } catch (e) {
    row.reason = String(e)
    row.state = '失败'
  }
}
async function choose(folder) {
  if (busy.value) return
  try {
    let p = await invoke('pick', { folder })
    if (!p) return
    root.value = p
    await scan(folder, p)
  } catch (e) {
    msg(e)
  }
}
async function scan(folder, p) {
  modal('result')
  busy.value = true
  results.value = []
  notice.value = ''
  try {
    const rows = folder
      ? await invoke('scan', { root: p })
      : [{ title: p.split(/[\\/]/).pop(), paths: [p] }]
    for (const row of rows) {
      row.pick = row.paths[0]
      row.state = row.reason ? '失败' : row.paths.length === 1 ? '导入中' : '待选程序'
      results.value.push(row)
      if (row.state === '导入中') await add(results.value.at(-1))
    }
    if (!rows.length) notice.value = '没有找到游戏程序。可改用单个导入。'
    go('all')
    await load()
  } catch (e) {
    notice.value = String(e)
  } finally {
    busy.value = false
  }
}
async function retry(r) {
  if (r.reason === '无法访问目录') {
    await scan(true, r.paths[0])
    return
  }
  await add(r)
  await load()
}
let lookup = 0
const source = ref('auto')
const sources = { auto: '全游戏检索', bgm: '番组计划', vndb: 'VNDB（视觉小说数据库）' }
const provider = (id) => (id < 0 ? 'VNDB（视觉小说数据库）' : '番组计划')
function changeSource(key) {
  source.value = key
  if (keyword.value.trim()) find()
}
async function find() {
  let s = ++lookup
  notice.value = ''
  choices.value = []
  looking.value = true
  const keys = source.value === 'auto' ? ['bgm', 'vndb'] : [source.value]
  const results = await Promise.allSettled(
    keys.map((key) => invoke('search', { keyword: keyword.value, source: key })),
  )
  if (s !== lookup) return
  looking.value = false
  const errors = []
  const groups = results.map((result) => {
    if (result.status === 'fulfilled') return result.value
    errors.push(String(result.reason))
    return []
  })
  // 两站交替显示，保留各自的相关性排序。
  for (let i = 0; i < Math.max(...groups.map((group) => group.length)); i++) {
    for (const group of groups) if (group[i]) choices.value.push(group[i])
  }
  notice.value =
    [...new Set(errors)].join(' ') ||
    (choices.value.length ? '' : '没有找到匹配的游戏，请换个名称。')
}
function match() {
  source.value = 'auto'
  keyword.value = name(detail.value)
  modal('match')
  find()
}
async function bind(i) {
  if (await act('match', i.id)) {
    modal('')
    msg('正在获取作品资料')
  }
}
async function play(id) {
  if (busy.value) return
  busy.value = true
  if (await act('play', '', id)) msg('已启动游戏')
  busy.value = false
}
async function refresh(all = false) {
  if (await act(all ? 'refreshAll' : 'refresh')) msg(all ? '已安排刷新游戏资料' : '正在刷新资料')
}
function shortcuts(e) {
  if (
    cinema.value &&
    !panel.value &&
    !e.target.closest('input,select') &&
    !e.altKey &&
    !e.ctrlKey
  ) {
    if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
      e.preventDefault()
      stepGame(e.key === 'ArrowLeft' ? -1 : 1)
      nextTick(() =>
        strip.value?.querySelector('[aria-pressed="true"]')?.focus({ preventScroll: true }),
      )
    }
    if (e.key === 'Enter' && featured.value && !e.target.closest('button')) openGame(featured.value)
  }
  if (e.key === 'Escape' && !panel.value) {
    if (menu.value) menu.value = ''
    else if (detail.value) back()
    else query.value = ''
  }
  if (e.ctrlKey && e.key.toLowerCase() === 'f' && !panel.value && !detail.value) {
    e.preventDefault()
    searchBox.value?.focus()
  }
}
watch(sort, (s) => {
  invoke('setting', { sort: s, theme: null }).catch(msg)
})
onMounted(async () => {
  document.addEventListener('keydown', shortcuts)
  await load()
  invoke('setting', { sort: null, theme: null })
    .then((s) => {
      coverBackground.value = s.coverBackground !== false
      if (sorts.includes(s.sort)) sort.value = s.sort
      if (/^#[a-f0-9]{6}$/i.test(s.theme)) savedTheme.value = s.theme.toLowerCase()
    })
    .catch(msg)
  setInterval(() => {
    if (!document.hidden) load()
  }, 2100)
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) load()
  })
})
</script>
<template>
  <div
    class="shell"
    :class="{ light: appearance[1] === '#ffffff', cinema }"
    @click="menu = ''"
    :style="themeVars"
  >
    <div v-if="cinema" :key="artworkKey" class="cinema-art" aria-hidden="true">
      <template v-if="featured && artwork">
        <img :src="artwork" alt="" @load="showArtwork" /><canvas v-cover-size hidden></canvas>
      </template>
      <Gamepad2 v-else />
    </div>
    <aside>
      <div class="brand" data-tauri-drag-region>
        <img src="/mascot.png" alt="" draggable="false" /><span>Gplay</span>
      </div>
      <nav>
        <button
          v-for="[id, n, i] in nav"
          :key="id"
          :title="n"
          :class="{ active: active === id }"
          @click="go(id)"
        >
          <component :is="i" />{{ n }}<small v-if="count(id)">{{ count(id) }}</small>
        </button>
        <h4>进度</h4>
        <button
          v-for="(s, i) in status"
          :key="s"
          :title="s"
          :class="{ active: active === i }"
          @click="go(i)"
        >
          <component :is="icons[i]" :class="'dot d' + i" />{{ s
          }}<small v-if="count(i)">{{ count(i) }}</small>
        </button>
        <h4>
          分类<button
            v-if="db.tags.length"
            aria-label="新建分类"
            title="新建分类"
            @click="tagDialog(false)"
          >
            <Plus />
          </button>
        </h4>
        <button
          v-for="t in db.tags"
          :key="t"
          :title="t"
          :class="{ active: active === 'tag:' + t }"
          @click="go('tag:' + t)"
        >
          <Folder /><span class="cut">{{ t }}</span
          ><small v-if="count('tag:' + t)">{{ count('tag:' + t) }}</small>
        </button>
        <button v-if="!db.tags.length" class="create" title="新建分类" @click="tagDialog(false)">
          <Plus />新建分类
        </button>
      </nav>
      <footer>
        <button title="主题" @click="openTheme"><Palette />主题</button>
        <button title="设置" @click="modal('settings')">
          <LoaderCircle v-if="db.pending.length" class="spin" /><Settings2 v-else />设置
        </button>
      </footer>
    </aside>
    <section class="body" :class="{ illustrated: backdrop }">
      <div v-if="backdrop" :key="artworkKey" class="backdrop" aria-hidden="true">
        <img :src="backdrop" alt="" @load="enhanceCover" /><canvas v-cover-size hidden></canvas>
      </div>
      <header data-tauri-drag-region>
        <button v-if="detail" @click="back()" class="back"><ArrowLeft />返回游戏库</button>
        <label v-else class="search"
          ><Search /><input
            ref="searchBox"
            v-model="query"
            placeholder="搜索游戏库"
            aria-label="搜索游戏"
          /><button v-if="query" @click="query = ''"><X /></button><kbd v-else>Ctrl F</kbd></label
        >
        <div class="grow" data-tauri-drag-region></div>
        <button
          v-if="detail"
          class="background-toggle"
          :aria-pressed="coverBackground"
          :title="coverBackground ? '关闭所有游戏的封面背景' : '开启所有游戏的封面背景'"
          @click="toggleBackground"
        >
          <Wallpaper />封面背景
        </button>
        <button v-if="!detail && games.length" class="primary add-game" @click="modal('import')">
          <Plus />导入游戏
        </button>
        <button title="最小化" @click="win.minimize()"><Minus /></button
        ><button title="最大化或还原" @click="win.toggleMaximize()"><Square /></button
        ><button class="close" title="关闭到系统托盘" @click="win.close()"><X /></button>
      </header>
      <main ref="main">
        <div v-if="db.warning" class="warn">{{ db.warning }}</div>
        <template v-if="!ready"><LoaderCircle class="spin" /></template>
        <template v-else-if="!detail">
          <section v-if="cinema && featured" class="spotlight">
            <h2 :title="name(featured)">{{ name(featured) }}</h2>
            <p v-if="featured.original && featured.original !== name(featured)" class="cut">
              {{ featured.original }}
            </p>
            <div class="film-meta">
              <span v-if="featured.score"
                ><Star fill="currentColor" />{{ featured.score.toFixed(1) }}</span
              >
              <span v-if="featured.date">{{ featured.date }}</span>
              <span>{{ status[featured.status] }}</span>
              <span><Clock3 />{{ pretty(featured.seconds) }}</span>
            </div>
            <div class="row">
              <button
                class="primary"
                @click="play(featured.id)"
                :disabled="busy || featured.running"
              >
                <Play fill="currentColor" />{{
                  featured.running ? '运行中' : featured.last ? '继续游玩' : '开始游戏'
                }}
              </button>
              <button class="glass" @click="openGame(featured)">详情<ChevronRight /></button>
              <button
                class="glass"
                title="切换收藏"
                :aria-pressed="featured.fav"
                :class="{ liked: featured.fav }"
                @click="act('favorite', '', featured.id)"
              >
                <Heart />
              </button>
            </div>
          </section>
          <div v-if="recent && !cinema" class="recent">
            <button class="resume-title" @click="openGame(recent)">
              <img v-if="covers[recent.cover]" :src="covers[recent.cover]" alt="" />
              <Gamepad2 v-else />
              <span class="grow"
                ><small class="chapter">{{ recent.last ? '最近游玩' : '最近添加' }}</small>
                <b class="cut">{{ name(recent) }}</b>
                <span class="resume-time"><Clock3 />{{ pretty(recent.seconds) }}</span></span
              >
            </button>
            <button class="glass" @click="play(recent.id)" :disabled="busy || recent.running">
              <Play fill="currentColor" />{{
                recent.running ? '运行中' : recent.last ? '继续游玩' : '开始游戏'
              }}
            </button>
          </div>
          <div v-if="games.length || active !== 'all' || query" class="bar">
            <h1>
              {{ title }}<span>{{ list.length }}</span>
            </h1>
            <div class="grow"></div>
            <template v-if="games.length">
              <label class="sort"
                ><ArrowDownWideNarrow />{{ sort }}<ChevronDown /><select
                  aria-label="游戏排序"
                  v-model="sort"
                >
                  <option v-for="s in sorts" :key="s">{{ s }}</option>
                </select></label
              >
              <button title="刷新全部资料" class="round" @click="refresh(true)">
                <RefreshCw :class="{ spin: db.pending.length }" />
              </button>
              <div class="view-switch">
                <button title="海报视图" :aria-pressed="view === 'grid'" @click="view = 'grid'">
                  <LayoutGrid />
                </button>
                <button title="列表视图" :aria-pressed="compact" @click="view = 'list'">
                  <List />
                </button>
                <button title="沉浸视图" :aria-pressed="cinema" @click="view = 'cinema'">
                  <GalleryHorizontalEnd />
                </button>
              </div>
            </template>
            <button
              v-if="String(active).startsWith('tag:')"
              title="删除分类"
              class="round"
              @click="tagDialog(true)"
            >
              <Trash2 />
            </button>
          </div>
          <div v-if="!games.length && active === 'all' && !query" class="welcome">
            <div class="intro">
              <div class="peek"><img src="/mascot.png" alt="" draggable="false" /></div>
              <h2>游戏库还是空的</h2>
              <div class="import-options">
                <button @click="choose(false)">
                  <FilePlus2 /><span>单个导入<small>选择游戏启动程序</small></span
                  ><ChevronRight />
                </button>
                <button @click="choose(true)">
                  <FolderOpen /><span>扫描文件夹<small>批量查找本地游戏</small></span
                  ><ChevronRight />
                </button>
              </div>
            </div>
          </div>
          <div v-else-if="!list.length" class="blank">
            <Search v-if="query" /><LibraryBig v-else />
            <h3>{{ query ? '没有找到相关游戏' : '这里还没有游戏' }}</h3>
            <button class="plain" @click="go('all')">查看全部游戏 <ArrowRight /></button>
          </div>
          <div v-else-if="cinema" class="film-row">
            <button v-if="list.length > 1" class="film-prev" title="上一款" @click="stepGame(-1)">
              <ChevronLeft />
            </button>
            <div class="film-strip" ref="strip" @wheel="wheelStrip">
              <button
                v-for="g in list"
                :key="g.id"
                :title="name(g)"
                :aria-label="name(g)"
                :aria-pressed="featured.id === g.id"
                @click="featuredId = g.id"
                @dblclick="openGame(g)"
                @keydown.enter.prevent="openGame(g)"
              >
                <img v-if="covers[g.cover]" :src="covers[g.cover]" loading="lazy" alt="" />
                <span v-else class="placeholder"
                  ><Gamepad2 /><b>{{ name(g) }}</b></span
                >
              </button>
            </div>
            <button v-if="list.length > 1" class="film-next" title="下一款" @click="stepGame(1)">
              <ChevronRight />
            </button>
          </div>
          <div v-else class="grid" :class="{ compact }">
            <article v-for="g in list" :key="g.id">
              <button class="card" @click="openGame(g)">
                <div class="poster">
                  <img v-if="covers[g.cover]" :src="covers[g.cover]" alt="" />
                  <div v-else class="placeholder">
                    <Gamepad2 /><b>{{ name(g) }}</b>
                  </div>
                  <span v-if="g.running" class="badge live">运行中</span
                  ><span v-else-if="pending(g.id)" class="badge"
                    ><LoaderCircle class="spin" />更新中</span
                  ><span v-else-if="waiting(g)" class="badge">待匹配</span>
                </div>
                <b class="cut" :title="name(g)">{{ name(g) }}</b>
                <span v-if="compact" class="list-status"
                  ><component :is="icons[g.status]" />{{ status[g.status] }}</span
                >
                <div class="meta">
                  <span :title="g.subject ? provider(g.subject) : ''"
                    ><Star />{{ g.score ? g.score.toFixed(1) : '暂无评分' }}</span
                  ><span><Clock3 />{{ pretty(g.seconds) }}</span>
                </div>
              </button>
              <button
                class="fav"
                :class="{ liked: g.fav }"
                title="切换收藏"
                @click="act('favorite', '', g.id)"
              >
                <Heart />
              </button>
            </article>
          </div>
        </template>
        <template v-else>
          <div class="hero">
            <img
              v-if="covers[detail.cover]"
              class="large"
              :src="covers[detail.cover]"
              alt="作品封面"
            />
            <div v-else class="large placeholder"><Gamepad2 />{{ detail.title }}</div>
            <div class="info">
              <span class="score"
                ><Star />{{ detail.score ? detail.score.toFixed(1) : '暂无评分' }}
                <small v-if="detail.subject">{{ provider(detail.subject) }}</small><span
                  v-if="detail.date"
                  >{{ detail.date }}</span
                ></span
              >
              <h2>{{ name(detail) }}</h2>
              <p v-if="detail.original && detail.original !== name(detail)">
                {{ detail.original }}
              </p>
              <div class="row stats">
                <Clock3 />累计游玩 {{ pretty(detail.seconds)
                }}<span v-if="detail.running" class="on">正在计时</span>
              </div>
              <div class="row">
                <button class="primary" @click="play(detail.id)" :disabled="busy || detail.running">
                  <Play fill="currentColor" />{{ detail.running ? '运行中' : '开始游戏' }}
                </button>
                <button
                  class="glass"
                  :class="{ liked: detail.fav }"
                  title="切换收藏"
                  @click="act('favorite')"
                >
                  <Heart />
                </button>
                <button class="glass" title="管理游戏" @click="edit"><Settings2 /></button>
              </div>
            </div>
          </div>
          <div class="controls">
            <label class="sort glass"
              ><component :is="icons[detail.status]" />{{ status[detail.status]
              }}<ChevronDown /><select
                aria-label="切换游玩状态"
                :value="detail.status"
                @change="act('status', $event.target.value)"
              >
                <option v-for="(s, i) in status" :key="s" :value="i">{{ s }}</option>
              </select></label
            >
            <button class="glass" @click="edit">
              <Tag />{{ detail.tags.length ? '分类 · ' + detail.tags.length : '添加分类' }}
            </button>
            <div class="grow"></div>
            <button :disabled="pending(detail.id)" @click="match">
              <ScanSearch />{{ detail.subject ? '纠正匹配' : '匹配作品' }}
            </button>
            <button :disabled="pending(detail.id)" @click="refresh(false)">
              <RefreshCw :class="{ spin: pending(detail.id) }" />刷新资料
            </button>
          </div>
          <div v-if="detail.hint && !pending(detail.id)" class="warn">{{ detail.hint }}</div>
          <section class="summary">
            <h3 class="story-heading">作品简介</h3>
            <p>{{ detail.summary || '暂无简介' }}</p>
            <small v-if="detail.updated"
              >资料来自{{ provider(detail.subject) }} · 更新于
              {{ new Date(detail.updated).toLocaleDateString('zh-CN') }}</small
            >
          </section>
        </template>
      </main>
    </section>
    <dialog ref="dlg" @cancel.prevent="!busy && modal('')" @click.self="!busy && modal('')">
      <div class="dialog">
        <button class="dismiss" aria-label="关闭" :disabled="busy" @click="modal('')"><X /></button>
        <template v-if="panel === 'import'">
          <h2>导入游戏</h2>
          <p>仅记录程序位置，不会移动你的游戏。</p>
          <button class="opt" @click="choose(false)">
            <FilePlus2 />单个导入<small>选择游戏启动程序</small><ChevronRight />
          </button>
          <button class="opt" @click="choose(true)">
            <FolderOpen />扫描文件夹<small>批量查找本地游戏</small><ChevronRight />
          </button>
        </template>
        <template v-if="panel === 'result'">
          <h2>{{ busy ? '正在扫描…' : '导入结果' }}</h2>
          <p>已添加 {{ added }} 款 · 共 {{ results.length }} 项。游戏资料将在后台匹配。</p>
          <div class="rows">
            <div class="item" v-for="r in results" :key="r.paths[0]">
              <div class="grow">
                <b>{{ r.title }}</b>
                <p class="path">{{ r.pick }}</p>
                <small v-if="r.reason">{{ r.reason }}</small>
                <select v-if="r.state === '待选程序'" v-model="r.pick">
                  <option v-for="p in r.paths" :key="p" :value="p">
                    {{ p.split('\\').pop() }}
                  </option>
                </select>
              </div>
              <button
                v-if="r.state === '待选程序' || r.state === '失败'"
                class="glass"
                @click="retry(r)"
              >
                {{ r.reason ? '重试' : '确认导入' }}</button><small v-else>{{ r.state }}</small>
            </div>
          </div>
          <p v-if="notice">{{ notice }}</p>
          <button class="primary end" :disabled="busy" @click="modal('')">返回游戏库</button>
        </template>
        <template v-if="panel === 'tag'"
          ><h2>新建分类</h2>
          <form @submit.prevent="addTag" class="row">
            <input placeholder="输入分类名称" maxlength="32" v-model="tag" /><button
              class="primary"
              :disabled="!tag.trim()"
            >
              创建
            </button>
          </form></template
        >
        <template v-if="panel === 'theme'">
          <h2>主题外观</h2>
          <p>选择背景色，预览游戏库和侧边栏的配色。</p>
          <div class="palette-grid">
            <button
              v-for="[label, bg, tone, angle] in themes"
              :key="bg"
              :aria-pressed="draft === bg"
              :style="{ '--swatch': bg, '--tone': tone, '--angle': angle + 'deg' }"
              @click="draft = bg"
            >
              <span class="swatch"><Check v-if="bg === draft" /></span>{{ label }}
            </button>
          </div>
          <label class="color-row">
            <span class="color-sample" :style="{ background: draft }"></span>
            <span>自定义背景色</span><code>{{ draft.toUpperCase() }}</code
            ><Pencil />
            <input aria-label="自定义背景色" type="color" v-model="draft" />
          </label>
          <p class="helper">选「纯白」可使用浅色界面。其他自定义浅色会自动调暗。</p>
          <div class="row">
            <button class="plain" @click="draft = themes[0][1]"><RotateCcw />恢复默认</button>
            <div class="grow"></div>
            <button class="glass" @click="modal('')">取消</button>
            <button class="primary" @click="saveTheme">保存主题</button>
          </div>
        </template>
        <template v-if="panel === 'settings'">
          <h2>设置</h2>
          <button class="opt" @click="openTheme">
            <Palette />主题外观<small>{{ appearance[0] }}</small
            ><ChevronRight />
          </button>
          <h3>游戏库资料</h3>
          <p>
            每七天按原来源刷新。用名称或条目编号查询番组计划和
            VNDB（视觉小说数据库），游玩记录保存在本机。
          </p>
          <button class="glass" :disabled="!games.length" @click="refresh(true)">
            <RefreshCw :class="{ spin: db.pending.length }" />刷新全部资料
          </button>
          <h3>后台运行</h3>
          <p>关闭窗口后会继续在系统托盘计时。要迁移游戏库，请先完全退出，再复制整个 Gplay 目录。</p>
          <button class="glass" @click="act('exit')"><Power />完全退出 Gplay</button>
        </template>
        <template v-if="panel === 'edit' && detail">
          <h2>管理游戏</h2>
          <h3>本地显示名称</h3>
          <form
            class="row"
            @submit.prevent="act('alias', alias).then((ok) => ok && msg('已保存游戏名称'))"
          >
            <input
              v-model="alias"
              maxlength="120"
              :placeholder="detail.name || detail.title"
            /><button class="glass">保存</button>
          </form>
          <h3>自定义分类</h3>
          <div class="tags">
            <button
              v-for="t in db.tags"
              :key="t"
              :class="['glass', { active: detail.tags.includes(t) }]"
              @click="act('tag', t)"
            >
              <Check v-if="detail.tags.includes(t)" />{{ t }}</button
            ><button class="plain" @click="tagDialog(false)"><Plus />新建分类</button>
          </div>
          <h3>游戏背景</h3>
          <input
            ref="wallpaperPicker"
            hidden
            type="file"
            accept="image/jpeg,image/png,image/webp"
            @change="setWallpaper"
          />
          <div class="row">
            <button class="glass" @click="wallpaperPicker.click()">
              <Wallpaper />选择高清背景
            </button>
            <button v-if="detail.wallpaper" class="plain" @click="act('wallpaper')">
              恢复封面
            </button>
          </div>
          <p>仅用于这款游戏的详情和沉浸视图。建议使用 1920 × 1080 或更大的横版图片。</p>
          <h3>启动程序</h3>
          <button class="opt path" @click="relink('path')">{{ detail.path }}<Pencil /></button>
          <h3>计时程序</h3>
          <button class="opt path" @click="relink('target')">{{ detail.target }}<Pencil /></button>
          <p>若启动窗口会打开另一个游戏程序，请把计时程序指定为实际游戏本体。</p>
          <div class="row">
            <button class="danger" @click="modal('remove')"><Trash2 />移出游戏库</button>
            <div class="grow"></div>
            <button class="primary" @click="act('alias', alias).then((ok) => ok && modal(''))">
              完成
            </button>
          </div>
        </template>
        <template v-if="panel === 'removeTag' || panel === 'remove'">
          <h2>{{ panel === 'remove' ? '移出游戏库？' : '删除分类？' }}</h2>
          <p>
            {{
              panel === 'remove'
                ? '将移除这款游戏的本地资料和游玩记录，保留游戏文件和存档。'
                : '将删除分类「' + tag + '」，保留其中的游戏和游玩记录。'
            }}
          </p>
          <div class="row end">
            <button class="glass" @click="modal('')">取消</button
            ><button
              class="danger"
              @click="
                panel === 'removeTag'
                  ? removeTag()
                  : act('remove').then((ok) => {
                      if (ok) {
                        selected = 0
                        modal('')
                      }
                    })
              "
            >
              确认移除
            </button>
          </div>
        </template>
        <template v-if="panel === 'match' && detail">
          <h2>匹配作品</h2>
          <div class="source-picker">
            <button
              v-for="(label, key) in sources"
              :key="key"
              :class="{ active: source === key }"
              :aria-pressed="source === key"
              @click="changeSource(key)"
            >
              {{ label }}
            </button>
          </div>
          <form @submit.prevent="find" class="row">
            <input v-model="keyword" placeholder="输入作品名称" /><button
              class="primary"
              :disabled="looking || !keyword.trim()"
            >
              <Search />搜索
            </button>
          </form>
          <p v-if="looking">正在查询游戏资料…</p>
          <p v-else>不限游戏类型和年龄分级，结果以资料源的收录和访问权限为准。</p>
          <p v-if="notice">{{ notice }}</p>
          <div class="rows">
            <button class="item candidate" v-for="c in choices" :key="c.id" @click="bind(c)">
              <img v-if="c.cover" :src="c.cover" referrerpolicy="no-referrer" alt="" /><ImageOff
                v-else
              />
              <div class="grow">
                <b>{{ c.name }}</b>
                <p v-if="c.original !== c.name">{{ c.original }}</p>
                <small
                  >{{ c.id < 0 ? 'VNDB' : '番组计划' }} · {{ c.date || '日期未知' }} ·
                  {{ c.score ? c.score.toFixed(1) : '暂无评分' }}</small
                >
              </div>
              <ChevronRight />
            </button>
          </div>
          <button class="plain end" @click="act('detach').then((ok) => ok && modal(''))">
            仅保留本地游戏，不关联资料
          </button>
        </template>
        <div v-if="toast" class="inline">{{ toast }}</div>
      </div>
    </dialog>
    <div v-if="toast && !panel" class="toast" role="status"><Info />{{ toast }}</div>
  </div>
</template>
