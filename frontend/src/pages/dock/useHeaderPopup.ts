import React from 'react';

/** A panel below a button in the service header, placed so that it stays inside the window. */
export function useHeaderPopup(width: number) {
  const [place, setPlace] = React.useState<{ left: number; top: number } | null>(null);
  const trigger = React.useRef<HTMLButtonElement>(null);
  const panel = React.useRef<HTMLDivElement>(null);
  const close = React.useCallback(() => setPlace(null), []);

  React.useEffect(() => {
    if (!place) return;
    const outside = (e: PointerEvent) => {
      const target = e.target as Node;
      if (!panel.current?.contains(target) && !trigger.current?.contains(target)) close();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      close();
      trigger.current?.focus();
    };
    document.addEventListener('pointerdown', outside);
    window.addEventListener('keydown', onKey);
    window.addEventListener('resize', close);
    return () => {
      document.removeEventListener('pointerdown', outside);
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('resize', close);
    };
  }, [place, close]);

  function toggle() {
    const box = trigger.current?.getBoundingClientRect();
    if (place || !box) return close();
    setPlace({
      left: Math.max(8, Math.min(box.left, window.innerWidth - width - 8)),
      top: box.bottom + 6,
    });
  }

  return { place, trigger, panel, toggle, close };
}
