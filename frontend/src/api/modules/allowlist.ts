import { isObject, request } from '../request'

/** 旧字段保留白名单设置，新字段独立控制黑名单 */
export interface Configuration {
  enforce: boolean
  patterns: string[]
  blockEnabled: boolean
  blockPatterns: string[]
}

/** 宿主维护的配置和请求阶段绑定状态 */
export interface Settings {
  revision: number
  bound: boolean
  configuration: Configuration
}

/** 试匹配返回两份名单的命中项和按当前开关判定的结果 */
export interface PreviewResult {
  allowed: boolean
  allowMatch: string | null
  blockMatch: string | null
}

function isPatterns(value: unknown): value is string[] {
  return Array.isArray(value) && value.every(item => typeof item === 'string')
}

/**
 * 获取本实例的设置
 * @return 当前版本和完整草稿基线
 */
export async function loadSettings(): Promise<Settings> {
  const { revision, bound, configuration } = await request('settings')
  if (typeof revision !== 'number' || !Number.isSafeInteger(revision) || typeof bound !== 'boolean'
    || !isObject(configuration) || typeof configuration.enforce !== 'boolean'
    || typeof configuration.blockEnabled !== 'boolean'
    || !isPatterns(configuration.patterns) || !isPatterns(configuration.blockPatterns)) {
    throw new Error('UA 黑白名单配置格式异常')
  }

  const { enforce, patterns, blockEnabled, blockPatterns } = configuration
  return {
    revision,
    bound,
    configuration: {
      enforce,
      patterns,
      blockEnabled,
      blockPatterns,
    },
  }
}

/**
 * 仅在宿主确认提交后报告保存完成
 * @param expectedRevision 打开页面时读取的配置版本
 * @param configuration 待提交的拦截开关和规则
 * @return 保存状态由返回或抛出的异常表达
 */
export async function saveSettings(expectedRevision: number, configuration: Configuration): Promise<void> {
  const result = await request('settings', { expectedRevision, configuration })
  if (result.saved !== true)
    throw new Error('保存结果待确认，请刷新页面核对')
}

/**
 * 使用与入站检查相同的匹配器，样本只用于本次测试
 * @param configuration 当前草稿的两份名单与开关
 * @param userAgent 待测试的 UA
 * @return 是否放行及两份名单的首条匹配规则
 */
export async function preview(configuration: Configuration, userAgent: string): Promise<PreviewResult> {
  const { allowed, allowMatch, blockMatch } = await request('preview', { configuration, userAgent })
  if (typeof allowed !== 'boolean'
    || (allowMatch !== null && typeof allowMatch !== 'string')
    || (blockMatch !== null && typeof blockMatch !== 'string')) {
    throw new Error('试匹配结果异常')
  }
  return { allowed, allowMatch, blockMatch }
}
