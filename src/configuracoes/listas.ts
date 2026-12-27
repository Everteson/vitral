export const sem = <T>(l: T[], i: number) => l.filter((_, k) => k !== i);
export function subir<T>(l: T[], i: number) { const n = [...l]; [n[i - 1], n[i]] = [n[i], n[i - 1]]; return n; }
