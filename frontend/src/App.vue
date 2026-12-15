<script setup lang="ts">
import type { Settings } from './api/modules/allowlist'
import { ZButton, ZCard, ZConfigProvider, ZSwitch, ZTag, ZTextarea } from '@codex-proxy/ui'
import { zhHans } from '@codex-proxy/ui/locale'
import { computed, onMounted, shallowRef } from 'vue'
import { loadSettings, saveSettings } from './api/modules/allowlist'
import { RequestError } from './api/request'
import RulePreview from './components/RulePreview.vue'

const examples = 'codex-tui/\nCodex Desktop/\npi/*node/'
const snapshot = shallowRef<Settings>()
const enforce = shallowRef(false)
const text = shallowRef('')
const testing = shallowRef(false)
const state = shallowRef<'loading' | 'ready' | 'saving' | 'saved' | 'stale'>('loading')
const error = shallowRef('')
const patterns = computed(() => text.value.split(/\r?\n/))
const dirty = computed(() => snapshot.value && (enforce.value !== snapshot.value.configuration.enforce
  || text.value !== snapshot.value.configuration.patterns.join('\n')))
const disabled = computed(() => state.value !== 'ready' || testing.value)
const hasWildcard = computed(() => patterns.value.some(line => /^\*+$/.test(line.trim())))

function reset() {
  if (snapshot.value) {
    enforce.value = snapshot.value.configuration.enforce
    text.value = snapshot.value.configuration.patterns.join('\n')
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
      : '读取白名单失败'
  }
  finally { state.value = 'ready' }
}

async function save() {
  if (disabled.value || !dirty.value || !snapshot.value)
    return
  state.value = 'saving'
  error.value = ''
  try {
    await saveSettings(snapshot.value.revision, { enforce: enforce.value, patterns: patterns.value })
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
        正在读取白名单…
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
            <div class="flex flex-wrap items-center justify-between gap-3">
              <div class="flex flex-wrap items-center gap-2">
                <h2 class="text-z-base font-emphasis">
                  放行规则
                </h2>
                <ZTag v-if="dirty && state !== 'saved'" type="warning" size="small">
                  未保存
                </ZTag>
              </div>
              <ZSwitch v-model="enforce" label="开启白名单拦截" :disabled="disabled" />
            </div>
            <p v-if="!snapshot.bound" role="alert" class="text-z-sm text-z-warning">
              请先在插件高级设置中启用模型请求绑定
            </p>
            <div class="grid gap-2">
              <p id="rule-hint" class="text-z-sm text-z-text-secondary">
                每行一个 UA 前缀，忽略大小写，支持 * 匹配任意字符
              </p>
              <ZTextarea v-model="text" aria-label="允许的 UA 前缀" aria-describedby="rule-hint" :rows="7" :disabled="disabled" :placeholder="examples" autocomplete="off" spellcheck="false" />
              <p class="text-z-xs text-z-text-secondary">
                最多 32 条，每条 256 字节，空行和重复项自动忽略
              </p>
              <p v-if="hasWildcard" role="alert" class="text-z-sm text-z-warning">
                仅含星号的规则会放行任意非空 UA
              </p>
            </div>
            <div class="flex flex-wrap items-center justify-between gap-3">
              <div class="text-z-sm">
                <p v-if="error" role="alert" class="text-z-error">
                  {{ error }}
                </p>
                <p v-else-if="state === 'saved'" role="status" class="text-z-success">
                  已保存，请刷新页面查看新配置，已有 WebSocket 连接需重连
                </p>
                <p v-else class="text-z-text-secondary">
                  {{ enforce ? '仅放行命中规则的请求，已有 WebSocket 连接需重连' : '关闭拦截时放行所有 UA，完全停用请前往插件管理' }}
                </p>
              </div>
              <div class="ml-auto flex gap-2">
                <ZButton :disabled="disabled || !dirty" @click="reset">
                  撤销修改
                </ZButton>
                <ZButton type="primary" :loading="state === 'saving'" :disabled="disabled || !dirty" @click="save">
                  保存设置
                </ZButton>
              </div>
            </div>
          </div>
        </ZCard>
        <RulePreview :patterns="patterns" :disabled="state !== 'ready'" @pending="testing = $event" />
      </template>
    </main>
  </ZConfigProvider>
</template>
