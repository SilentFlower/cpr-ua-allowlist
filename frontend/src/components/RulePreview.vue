<script setup lang="ts">
import { ZButton, ZCard, ZInput } from '@codex-proxy/ui'
import { shallowRef, watch } from 'vue'
import { preview } from '../api/modules/allowlist'

const props = defineProps<{ patterns: string[], disabled: boolean }>()
const emit = defineEmits<{ pending: [busy: boolean] }>()
const sample = shallowRef('')
const loading = shallowRef(false)
const result = shallowRef<string | null>()
const error = shallowRef('')

watch([
  sample,
  () => props.patterns,
], () => {
  result.value = undefined
  error.value = ''
})

async function testRule() {
  if (loading.value || props.disabled)
    return
  loading.value = true
  emit('pending', true)
  error.value = ''
  result.value = undefined
  try {
    result.value = await preview(props.patterns, sample.value)
  }
  catch (cause) {
    error.value = cause instanceof Error
      ? cause.message
      : '试匹配失败'
  }
  finally {
    loading.value = false
    emit('pending', false)
  }
}
</script>

<template>
  <ZCard class="min-w-0">
    <div class="grid gap-3">
      <div>
        <h2 class="text-z-base font-emphasis">
          规则试匹配
        </h2>
        <p class="mt-1 text-z-sm text-z-text-secondary">
          使用当前草稿测试一条 User-Agent
        </p>
      </div>
      <form class="flex flex-wrap gap-2" @submit.prevent="testRule">
        <ZInput v-model="sample" class="min-w-0 flex-1 basis-48" aria-label="测试 User-Agent" placeholder="codex-tui/0.177.4" :disabled="disabled || loading" autocomplete="off" spellcheck="false" />
        <ZButton native-type="submit" :loading="loading" :disabled="disabled">
          试匹配
        </ZButton>
      </form>
      <p v-if="error" role="alert" class="text-z-sm text-z-error">
        {{ error }}
      </p>
      <div v-else-if="result !== undefined" role="status" class="text-z-sm break-all">
        <span v-if="result" class="text-z-success">命中规则 <code>{{ result }}</code></span>
        <span v-else class="text-z-warning">{{ sample.trim() ? '未命中任何规则' : '空 UA 将被拦截' }}</span>
      </div>
    </div>
  </ZCard>
</template>
