import React from 'react';
import { createPortal } from 'react-dom';
import { Check, ChevronDown } from 'lucide-react';
import type { SpringProfilesQuery } from '../api';
import { useI18n } from '../i18n';
import { portForProfile, profileOptions, splitProfiles, toggleProfile } from '../utils/profiles';
import { inputClass } from './UiPrimitives';
import { usePopup } from './usePopup';
import { useSpringProfiles } from './useSpringProfiles';

/** Spring profiles: several can be picked from the ones found in the project, or typed. */
export function SpringProfileField({
  value,
  onChange,
  port,
  onPort,
  query,
}: {
  value: string;
  onChange: (value: string) => void;
  /** The expected port of the form. It follows the profile if it came from the project. */
  port: string;
  onPort: (port: string) => void;
  query: SpringProfilesQuery;
}) {
  const { t } = useI18n();
  const found = useSpringProfiles(query);
  const { profiles, active: defaults } = found;
  const [moved, setMoved] = React.useState<number | null>(null);
  const {
    isOpen: open,
    style,
    trigger: wrap,
    panel,
    open: openList,
    close,
  } = usePopup<HTMLDivElement>({ maxHeight: 240, combobox: true });
  const [cursor, setCursor] = React.useState(-1);
  const input = React.useRef<HTMLInputElement>(null);
  const listId = React.useId();
  const chosen = splitProfiles(value);
  const options = profileOptions(profiles, value);

  React.useEffect(() => {
    panel.current?.children[cursor]?.scrollIntoView({ block: 'nearest' });
  }, [cursor, panel]);

  function change(next: string) {
    onChange(next);
    const before = Number(port) || null;
    const after = portForProfile(found, next, before);
    if (after === before) return;
    onPort(String(after));
    setMoved(after);
  }

  function show() {
    setCursor(-1);
    openList();
  }

  function onKeyDown(e: React.KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (!open) return show();
      const step = e.key === 'ArrowDown' ? 1 : -1;
      setCursor((i) => Math.max(0, Math.min(options.length - 1, i + step)));
    } else if (e.key === 'Enter' && open && options[cursor]) {
      e.preventDefault();
      change(toggleProfile(value, options[cursor]));
    } else if (e.key === 'Tab') {
      close();
    }
  }

  return (
    <>
      <div ref={wrap} className="relative">
        <input
          ref={input}
          role="combobox"
          aria-expanded={open}
          aria-controls={listId}
          aria-activedescendant={open && options[cursor] ? `${listId}-${cursor}` : undefined}
          value={value}
          onChange={(e) => change(e.target.value)}
          onClick={() => !open && show()}
          onKeyDown={onKeyDown}
          title={value || undefined}
          placeholder={
            defaults.length ? t('profile.placeholder', { names: defaults.join(',') }) : 'dev / local'
          }
          className={`${inputClass} pr-8 font-mono-code`}
        />
        <button
          type="button"
          tabIndex={-1}
          aria-label={t('profile.choose')}
          onClick={() => {
            input.current?.focus();
            if (open) close();
            else show();
          }}
          className="absolute inset-y-0 right-0 flex w-8 items-center justify-center text-[var(--ds-fg-3)] cursor-pointer"
        >
          <ChevronDown
            className={`h-3.5 w-3.5 transition-transform duration-150 ${open ? 'rotate-180' : ''}`}
          />
        </button>
        {open &&
          createPortal(
            <div
              ref={panel}
              style={style}
              id={listId}
              role="listbox"
              aria-multiselectable
              aria-label="Spring Profile"
              // Keeps the text field focused while choosing.
              onMouseDown={(e) => e.preventDefault()}
              className="mac-glass shadow-[var(--ds-workspace-shadow)] animate-toast-in fixed z-50 overflow-y-auto rounded-lg border border-[var(--ds-hairline-strong)] p-1"
            >
              {options.map((name, i) => {
                const picked = chosen.includes(name);
                return (
                  <button
                    key={name}
                    id={`${listId}-${i}`}
                    type="button"
                    role="option"
                    tabIndex={-1}
                    aria-selected={picked}
                    onClick={() => change(toggleProfile(value, name))}
                    onMouseMove={() => setCursor(i)}
                    className={`flex w-full items-center gap-2 rounded-sm px-2.5 py-1.5 text-left text-xs cursor-pointer ${
                      picked
                        ? 'bg-[var(--ds-accent-soft)] font-medium text-[var(--ds-accent-text)]'
                        : 'text-[var(--ds-fg)]'
                    } ${i === cursor && !picked ? 'bg-[var(--ds-hover)]' : ''}`}
                  >
                    <span className="min-w-0 flex-1 truncate font-mono-code">{name}</span>
                    {defaults.includes(name) && (
                      <span className="shrink-0 text-2xs font-normal text-[var(--ds-fg-3)]">
                        {t('profile.projectDefault')}
                      </span>
                    )}
                    <Check className={`h-3.5 w-3.5 shrink-0 ${picked ? '' : 'invisible'}`} />
                  </button>
                );
              })}
              {options.length === 0 && (
                <p className="px-2.5 py-1.5 text-xs text-[var(--ds-fg-3)]">{t('profile.none')}</p>
              )}
            </div>,
            document.body,
          )}
      </div>
      {moved !== null && String(moved) === port && (
        <p role="status" className="text-2xs text-[var(--ds-fg-3)]">
          {t('profile.portMoved', { port })}
        </p>
      )}
    </>
  );
}
