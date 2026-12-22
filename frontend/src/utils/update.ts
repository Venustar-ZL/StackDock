interface Download {
  phase: string;
  downloaded: number;
  total: number | null;
}

/** Whole percent, or null while the size is unknown. */
export function downloadPercent({ downloaded, total }: Download): number | null {
  return total ? Math.min(100, Math.floor((downloaded / total) * 100)) : null;
}

/** Release notes are shown as text, so links keep their label and headings lose their marks. */
export function plainNotes(notes: string): string {
  return notes
    .replace(/\[([^\]]+)\]\([^)\s]+\)/g, '$1')
    .replace(/^#{1,6}\s+/gm, '')
    .replace(/^[-*]\s+/gm, '• ')
    .replace(/\*\*(.+?)\*\*/g, '$1')
    .replace(/`([^`]+)`/g, '$1');
}
