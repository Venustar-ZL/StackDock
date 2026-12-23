export function formatMemoryMb(mb: number | null | undefined): string {
  if (mb === null || mb === undefined || mb <= 0) return '';
  if (mb >= 1024) return `${(mb / 1024).toFixed(1)} GB`;
  return mb >= 100 ? `${Math.round(mb)} MB` : `${mb.toFixed(1)} MB`;
}
