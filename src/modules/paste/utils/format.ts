export function formatTime(ms: number): string {
  const d = new Date(ms);
  if (Number.isNaN(d.getTime())) return "";
  const now = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  const hm = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  if (d.toDateString() === now.toDateString()) return hm;
  const ymd = d.getFullYear() === now.getFullYear() ? "" : `${d.getFullYear()}-`;
  return `${ymd}${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${hm}`;
}

export function sourceText(kind: string): string {
  if (kind === "html") return "HTML";
  if (kind === "text") return "文本";
  return "空";
}

export function itemCharCount(item: { textLength: number; htmlLength: number }): number {
  return item.textLength || item.htmlLength;
}
