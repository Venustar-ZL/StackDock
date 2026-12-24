/** Distance between a panel and its trigger, and the least distance to the window edge. */
const GAP = 4;
const EDGE = 8;

export type PopupPlace = {
  left: number;
  width: number;
  maxHeight: number;
  top?: number;
  bottom?: number;
};

/** Puts a panel below its trigger, or above it when it only fits there, always inside the window. */
export function placePopup(
  box: { left: number; right: number; top: number; bottom: number },
  view: { width: number; height: number },
  panel: { width: number; height: number; align?: 'start' | 'end'; maxHeight?: number },
): PopupPlace {
  const limit = panel.maxHeight ?? Infinity;
  const below = view.height - box.bottom - GAP - EDGE;
  const above = box.top - GAP - EDGE;
  const wanted = panel.align === 'end' ? box.right - panel.width : box.left;
  const left = Math.max(EDGE, Math.min(wanted, view.width - panel.width - EDGE));
  if (Math.min(panel.height, limit) > below && above > below) {
    return {
      left,
      width: panel.width,
      maxHeight: Math.min(limit, above),
      bottom: view.height - box.top + GAP,
    };
  }
  return {
    left,
    width: panel.width,
    maxHeight: Math.min(limit, Math.max(below, 0)),
    top: box.bottom + GAP,
  };
}

/** The item an arrow, Home or End key moves to, or null for any other key. */
export function nextItem(key: string, current: number, count: number): number | null {
  if (!count) return null;
  if (key === 'Home') return 0;
  if (key === 'End') return count - 1;
  if (key === 'ArrowDown') return current < 0 ? 0 : (current + 1) % count;
  if (key === 'ArrowUp') return current <= 0 ? count - 1 : current - 1;
  return null;
}
