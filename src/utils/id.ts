const CHARSET = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/** 生成 {prefix}{10 位 [0-9A-Za-z]}，与 Rust 侧格式一致 */
export function genId(prefix: string): string {
  const bytes = new Uint8Array(10);
  crypto.getRandomValues(bytes);
  let out = prefix;
  for (let i = 0; i < 10; i++) {
    const b = bytes[i] ?? 0;
    out += CHARSET[b % CHARSET.length];
  }
  return out;
}

export const newWorkspaceId = (): string => genId("ws_");
export const newActionId = (): string => genId("a_");
