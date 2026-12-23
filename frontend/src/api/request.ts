// @env browser

/** 宿主在隔离页面中提供的管理桥 */
interface PluginBridge {
  readonly version: 2
  request: (input: { method: 'GET' | 'POST', path: string, contentType?: string, body?: string }) => Promise<{ status: number, contentType: string, body: ArrayBuffer }>
}

declare global {
  /** 当前插件页面只通过宿主注册的相对路由通信 */
  interface Window { readonly codexProxyPlugin?: PluginBridge }
}

/** 保留服务端明确拒绝的状态，避免把连接中断当作保存失败 */
export class RequestError extends Error {
  /**
   * 构造已知响应错误
   * @param status 服务端状态码
   * @param message 可展示的错误提示
   */
  constructor(readonly status: number, message: string) { super(message) }
}

/**
 * 判断管理响应是否为普通 JSON 对象
 * @param value 待检查的值
 * @return 是否可读取对象字段
 */
export function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/**
 * 只向当前页面绑定的插件版本发起一次请求
 * @param path 已注册的管理路径
 * @param body 传入正文时使用 POST
 * @return 通过内容类型校验的原始 JSON
 */
export async function request(path: string, body?: unknown): Promise<Record<string, unknown>> {
  const bridge = window.codexProxyPlugin
  if (bridge?.version !== 2)
    throw new Error('请从插件管理打开 UA 黑白名单')

  const response = await bridge.request(body === undefined
    ? { method: 'GET', path }
    : {
        method: 'POST',
        path,
        contentType: 'application/json',
        body: JSON.stringify(body),
      })
  if (response.status === 409)
    throw new RequestError(409, '配置已变化，请刷新页面后核对')
  if (response.contentType.split(';', 1)[0]?.trim().toLowerCase() !== 'application/json')
    throw new Error('响应格式异常，请刷新页面后核对')

  let value: unknown
  try {
    value = JSON.parse(new TextDecoder().decode(response.body))
  }
  catch { throw new Error('响应格式异常，请刷新页面后核对') }
  if (!isObject(value))
    throw new Error('响应格式异常，请刷新页面后核对')
  if (response.status < 200 || response.status >= 300) {
    const message = isObject(value.error) && typeof value.error.message === 'string'
      ? value.error.message
      : '请求失败，请刷新页面后核对'
    throw new RequestError(response.status, message)
  }
  return value
}
