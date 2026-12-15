import { isObject, request } from '../request'

/** 宿主维护的白名单配置和请求阶段绑定状态 */
export interface Settings {
  revision: number
  bound: boolean
  configuration: { enforce: boolean, patterns: string[] }
}

/**
 * 获取本实例的设置
 * @return 当前版本和完整草稿基线
 */
export async function loadSettings(): Promise<Settings> {
  const { revision, bound, configuration } = await request('settings')
  if (typeof revision !== 'number' || !Number.isSafeInteger(revision) || typeof bound !== 'boolean'
    || !isObject(configuration) || typeof configuration.enforce !== 'boolean'
    || !Array.isArray(configuration.patterns) || !configuration.patterns.every(item => typeof item === 'string')) {
    throw new Error('白名单配置格式异常')
  }

  return {
    revision,
    bound,
    configuration: { enforce: configuration.enforce, patterns: configuration.patterns },
  }
}

/**
 * 仅在宿主确认提交后报告保存完成
 * @param expectedRevision 打开页面时读取的配置版本
 * @param configuration 待提交的拦截开关和规则
 * @return 保存状态由返回或抛出的异常表达
 */
export async function saveSettings(expectedRevision: number, configuration: Settings['configuration']): Promise<void> {
  const result = await request('settings', { expectedRevision, configuration })
  if (result.saved !== true)
    throw new Error('保存结果待确认，请刷新页面核对')
}

/**
 * 调用与入站检查相同的匹配器，样本按单次测试处理
 * @param patterns 编辑中的规则
 * @param userAgent 待测试的 UA
 * @return 首条命中规则，未命中时返回空值
 */
export async function preview(patterns: string[], userAgent: string): Promise<string | null> {
  const { matched } = await request('preview', { patterns, userAgent })
  if (matched !== null && typeof matched !== 'string')
    throw new Error('试匹配结果异常')
  return matched
}
