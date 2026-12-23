<script setup lang="ts">
import type { Configuration, Settings } from './api/modules/allowlist'
import { ZButton, ZCard, ZConfigProvider, ZTag } from '@codex-proxy/ui'
import { zhHans } from '@codex-proxy/ui/locale'
import { computed, onMounted, shallowRef, watch } from 'vue'
import { loadSettings, saveSettings } from './api/modules/allowlist'
import { RequestError } from './api/request'
import RuleList from './components/RuleList.vue'
import RulePreview from './components/RulePreview.vue'

const snapshot = shallowRef<Settings>()
const enforce = shallowRef(false)
const allowText = shallowRef('')
const blockEnabled = shallowRef(false)
const blockText = shallowRef('')
const testing = shallowRef(false)
const state = shallowRef<'loading' | 'ready' | 'saving' | 'saved' | 'stale'>('loading')
const error = shallowRef('')
const draft = computed<Configuration>(() => ({
  enforce: enforce.value,
  patterns: allowText.value.split(/\r?\n/),
  blockEnabled: blockEnabled.value,
  blockPatterns: blockText.value.split(/\r?\n/),
}))
const dirty = computed(() => {
  const saved = snapshot.value?.configuration
  return saved && (enforce.value !== saved.enforce || blockEnabled.value !== saved.blockEnabled
    || allowText.value !== saved.patterns.join('\n') || blockText.value !== saved.blockPatterns.join('\n'))
})
const disabled = computed(() => state.value !== 'ready' || testing.value)
const incomplete = computed(() => (enforce.value && !allowText.value.trim()) || (blockEnabled.value && !blockText.value.trim()))
const summary = computed(() => {
  if (blockEnabled.value)
    return enforce.value ? '先拦截黑名单，其余请求须命中白名单' : '仅拦截黑名单命中的 UA'
  return enforce.value ? '仅放行白名单命中的 UA' : '两个开关均关闭，放行所有 UA'
})

watch(draft, () => {
  error.value = ''
})

function reset() {
  if (snapshot.value) {
    enforce.value = snapshot.value.configuration.enforce
    allowText.value = snapshot.value.configuration.patterns.join('\n')
    blockEnabled.value = snapshot.value.configuration.blockEnabled
    blockText.value = snapshot.value.configuration.blockPatterns.join('\n')
    error.value = ''
  }
}

async function load() {
  state.value = 'loading'
  error.value = ''
  try {
    snapshot.value = await loadSettings()
    reset()
  }
  catch (cause) {
    error.value = cause instanceof Error
      ? cause.message
      : '读取黑白名单失败'
  }
  finally { state.value = 'ready' }
}

async function save() {
  if (disabled.value || incomplete.value || !dirty.value || !snapshot.value)
    return
  state.value = 'saving'
  error.value = ''
  try {
    await saveSettings(snapshot.value.revision, draft.value)
    // 发布后原页面绑定的版本已失效，避免继续向旧实例提交请求
    state.value = 'saved'
  }
  catch (cause) {
    if (cause instanceof RequestError && cause.status === 400) {
      state.value = 'ready'
      error.value = cause.message
    }
    else {
      state.value = 'stale'
      error.value = cause instanceof RequestError && cause.status === 409
        ? cause.message
        : '保存结果待确认，请刷新页面核对'
    }
  }
}

onMounted(load)
</script>

<template>
  <ZConfigProvider :locale="zhHans">
    <main class="grid min-w-0 gap-4 text-z-text">
      <p v-if="state === 'loading'" role="status" class="text-z-sm text-z-text-secondary">
        正在读取黑白名单…
      </p>
      <div v-else-if="!snapshot" class="flex flex-wrap items-center gap-3">
        <p role="alert" class="text-z-sm text-z-error">
          {{ error }}
        </p>
        <ZButton @click="load">
          重新读取
        </ZButton>
      </div>
      <template v-else>
        <ZCard class="min-w-0">
          <div class="grid gap-4">
            <p v-if="!snapshot.bound" role="alert" class="text-z-sm text-z-warning">
              请先在插件高级设置中启用模型请求绑定
            </p>
            <div class="grid gap-5 md:grid-cols-2">
              <RuleList v-model:enabled="enforce" v-model:text="allowText" kind="allow" :disabled="disabled" />
              <RuleList v-model:enabled="blockEnabled" v-model:text="blockText" kind="block" :disabled="disabled" />
            </div>
            <p class="text-z-xs text-z-text-secondary">
              每行一个 UA 前缀，忽略大小写，支持 * 通配符，每份名单最多 32 条，每条 256 字节
            </p>
            <div class="flex flex-wrap items-center justify-between gap-3">
              <div class="text-z-sm">
                <p v-if="error" role="alert" class="text-z-error">
                  {{ error }}
                </p>
                <p v-else-if="state === 'saved'" role="status" class="text-z-success">
                  已保存，请刷新页面查看新配置，已有 WebSocket 连接需重连
                </p>
                <div v-else class="flex flex-wrap items-center gap-2">
                  <ZTag v-if="dirty" type="warning" size="small">
                    未保存
                  </ZTag>
                  <span class="text-z-text-secondary">{{ summary }}</span>
                </div>
              </div>
              <div class="ml-auto flex gap-2">
                <ZButton :disabled="disabled || !dirty" @click="reset">
                  撤销修改
                </ZButton>
                <ZButton type="primary" :loading="state === 'saving'" :disabled="disabled || incomplete || !dirty" @click="save">
                  保存设置
                </ZButton>
              </div>
            </div>
          </div>
        </ZCard>
        <RulePreview :configuration="draft" :disabled="state !== 'ready'" @pending="testing = $event" />
      </template>
    </main>
  </ZConfigProvider>
</template>
