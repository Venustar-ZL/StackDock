import React from 'react';
import { nextItem, placePopup, type PopupPlace } from '../utils/popup';

const ITEMS = '[role=option]:not(:disabled), [role=menuitem]:not(:disabled), [data-item]:not(:disabled)';

/** Moves the focus to the item an arrow, Home or End key asks for. */
export function moveFocus(e: KeyboardEvent | React.KeyboardEvent, list: HTMLElement | null) {
  const typing = e.target instanceof HTMLInputElement;
  if (!list || (typing && (e.key === 'Home' || e.key === 'End'))) return;
  const items = [...list.querySelectorAll<HTMLElement>(ITEMS)];
  const next = nextItem(e.key, items.indexOf(document.activeElement as HTMLElement), items.length);
  if (next === null) return;
  e.preventDefault();
  items[next].focus();
}

/**
 * A list or menu that belongs to a trigger. Render it into `document.body` with `style`, so that
 * no scrolling area cuts it off. It closes on Escape (only the list, not the drawer behind it),
 * on a click elsewhere and when the page scrolls away under it.
 */
export function usePopup<T extends HTMLElement = HTMLButtonElement>({
  width,
  align,
  maxHeight,
  combobox = false,
}: {
  /** As wide as the trigger when left out. */
  width?: number;
  align?: 'start' | 'end';
  maxHeight?: number;
  /** The focus stays in a text field, which handles the arrow keys itself. */
  combobox?: boolean;
} = {}) {
  const [place, setPlace] = React.useState<PopupPlace | null>(null);
  const trigger = React.useRef<T>(null);
  const panel = React.useRef<HTMLDivElement>(null);
  const isOpen = place !== null;

  const measure = React.useCallback(
    (height: number) => {
      const box = trigger.current?.getBoundingClientRect();
      if (!box) return null;
      return placePopup(
        box,
        { width: window.innerWidth, height: window.innerHeight },
        { width: width ?? box.width, height, align, maxHeight },
      );
    },
    [width, align, maxHeight],
  );

  const close = React.useCallback(() => setPlace(null), []);
  /** After a choice or Escape the keyboard continues where it was. */
  const closeToTrigger = React.useCallback(() => {
    setPlace(null);
    trigger.current?.focus();
  }, []);

  // The height is only known once the panel is there; this runs before it is painted.
  React.useLayoutEffect(() => {
    if (isOpen && panel.current) setPlace(measure(panel.current.scrollHeight + 2));
  }, [isOpen, measure]);

  React.useEffect(() => {
    if (!isOpen || combobox) return;
    const list = panel.current;
    const chosen = list?.querySelector<HTMLElement>('[aria-selected=true]:not(:disabled)');
    (chosen ?? list?.querySelector<HTMLElement>(ITEMS))?.focus();
  }, [isOpen, combobox]);

  React.useEffect(() => {
    if (!isOpen) return;
    const outside = (e: PointerEvent) => {
      const target = e.target as Node;
      if (!panel.current?.contains(target) && !trigger.current?.contains(target)) close();
    };
    const onScroll = (e: Event) => {
      const target = e.target as Node;
      if (target !== trigger.current && target.contains(trigger.current)) close();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        closeToTrigger();
      } else if (combobox) {
        return;
      } else if (e.key === 'Tab' && !(e.target instanceof HTMLInputElement)) {
        // Tab goes on from the trigger.
        closeToTrigger();
      } else {
        moveFocus(e, panel.current);
      }
    };
    document.addEventListener('pointerdown', outside, true);
    window.addEventListener('scroll', onScroll, true);
    // Capturing, so that Escape does not reach what is open behind the list.
    window.addEventListener('keydown', onKey, true);
    window.addEventListener('resize', close);
    return () => {
      document.removeEventListener('pointerdown', outside, true);
      window.removeEventListener('scroll', onScroll, true);
      window.removeEventListener('keydown', onKey, true);
      window.removeEventListener('resize', close);
    };
  }, [isOpen, combobox, close, closeToTrigger]);

  const open = () => setPlace(measure(0));
  return {
    isOpen,
    style: place ?? undefined,
    trigger,
    panel,
    open,
    close,
    closeToTrigger,
    toggle: () => (isOpen ? close() : open()),
  };
}
