<script setup lang="ts">
import type { Configuration, PreviewResult } from '../api/modules/allowlist'
import { ZButton, ZCard, ZInput, ZTag } from '@codex-proxy/ui'
import { shallowRef, watch } from 'vue'
import { preview } from '../api/modules/allowlist'

const props = defineProps<{ configuration: Configuration, disabled: boolean }>()
const emit = defineEmits<{ pending: [busy: boolean] }>()
const sample = shallowRef('')
const loading = shallowRef(false)
const result = shallowRef<PreviewResult>()
const error = shallowRef('')

watch([
  sample,
  () => props.configuration,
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
    result.value = await preview(props.configuration, sample.value)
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
          使用上方开关和规则预览保存后的效果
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
      <div v-else-if="result" role="status" class="flex flex-wrap items-center gap-x-4 gap-y-2 text-z-sm break-all">
        <ZTag :type="result.allowed ? 'success' : 'danger'">
          {{ result.allowed ? '放行' : '拦截' }}
        </ZTag>
        <span :class="configuration.enforce ? 'text-z-text' : 'text-z-text-secondary'">
          白名单{{ configuration.enforce ? '' : '（已关闭）' }}
          <template v-if="result.allowMatch">命中 <code>{{ result.allowMatch }}</code></template>
          <template v-else>未命中</template>
        </span>
        <span :class="configuration.blockEnabled ? 'text-z-text' : 'text-z-text-secondary'">
          黑名单{{ configuration.blockEnabled ? '' : '（已关闭）' }}
          <template v-if="result.blockMatch">命中 <code>{{ result.blockMatch }}</code></template>
          <template v-else>未命中</template>
        </span>
      </div>
    </div>
  </ZCard>
</template>
