<script setup lang="ts">
import { ZSwitch, ZTextarea } from '@codex-proxy/ui'
import { computed } from 'vue'

const props = defineProps<{ kind: 'allow' | 'block', disabled: boolean }>()
const enabled = defineModel<boolean>('enabled', { required: true })
const text = defineModel<string>('text', { required: true })
const isBlock = computed(() => props.kind === 'block')
const name = computed(() => isBlock.value ? '黑名单' : '白名单')
const examples = computed(() => isBlock.value ? 'ExampleBot/\n*TestClient/' : 'codex-tui/\nCodex Desktop/\npi/*node/')
const hasWildcard = computed(() => text.value.split(/\r?\n/).some(line => /^\*+$/.test(line.trim())))
</script>

<template>
  <section class="flex min-w-0 flex-col gap-2">
    <div class="flex flex-wrap items-center gap-3">
      <h2 class="text-z-base font-emphasis">
        {{ name }}
      </h2>
      <ZSwitch v-model="enabled" :aria-label="`开启${name}`" :label="enabled ? '已开启' : '已关闭'" :disabled="disabled" />
    </div>
    <p :id="`${kind}-hint`" class="text-z-sm text-z-text-secondary">
      {{ isBlock ? '优先拦截命中的 UA' : '只允许命中的 UA' }}
    </p>
    <ZTextarea
      v-model="text" :aria-label="`${name}规则`" :aria-describedby="`${kind}-hint`"
      :rows="7" :disabled="disabled" :placeholder="examples" autocomplete="off" spellcheck="false"
    />
    <p v-if="enabled && !text.trim()" role="alert" class="text-z-sm text-z-error">
      请至少填写一条{{ name }}规则
    </p>
    <p v-else-if="hasWildcard" role="alert" class="text-z-sm text-z-warning">
      {{ isBlock ? '仅含星号的黑名单规则会拦截所有非空 UA' : '仅含星号的白名单规则会匹配所有非空 UA' }}
    </p>
  </section>
</template>
