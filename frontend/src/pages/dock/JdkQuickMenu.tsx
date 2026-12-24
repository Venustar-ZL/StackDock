import { createPortal } from 'react-dom';
import { Check, ChevronDown, Coffee } from 'lucide-react';
import { type Toolchain } from '../../api';
import { shortJdkBadge } from './labels';
import { menuClass } from '../../components/Menu';
import { usePopup } from '../../components/usePopup';
import { useI18n } from '../../i18n';

export function JdkQuickMenu({
  jdks,
  selectedJdkId,
  inheritedLabel,
  onSelect,
}: {
  jdks: Toolchain[];
  selectedJdkId: string | null;
  inheritedLabel: string;
  onSelect: (nextJdkId: string) => void;
}) {
  const { t } = useI18n();
  const { isOpen, style, trigger, panel, toggle, closeToTrigger } = usePopup({
    width: 230,
    align: 'end',
  });

  function choose(id: string) {
    closeToTrigger();
    if (id !== (selectedJdkId ?? '')) onSelect(id);
  }

  const activeTc = selectedJdkId ? jdks.find((j) => j.id === selectedJdkId) : null;
  const compactInherited = inheritedLabel.replace(/^(?:默认|Default)\s*·\s*/, '');
  const triggerLabel = activeTc ? shortJdkBadge(activeTc) : compactInherited;

  return (
    <>
      <button
        ref={trigger}
        type="button"
        onClick={toggle}
        aria-label={t('jdk.switchAria', { current: triggerLabel })}
        aria-haspopup="listbox"
        aria-expanded={isOpen}
        title={
          activeTc
            ? t('jdk.serviceAssignedTitle', { name: activeTc.name })
            : t('jdk.inheritedTitle', { label: inheritedLabel })
        }
        className="shadow-[var(--ds-card-shadow)] inline-flex h-8 items-center gap-1.5 rounded-md bg-[var(--ds-surface-raised)] px-2.5 text-xs font-medium leading-none text-[var(--ds-fg)] ring-1 ring-inset ring-[var(--ds-control-border)] [@media(hover:hover)]:hover:bg-[var(--ds-surface)] active:scale-[0.97] transition-[transform,background-color] duration-150 cursor-pointer"
      >
        <Coffee
          className={`h-3.5 w-3.5 shrink-0 ${
            activeTc ? 'text-[var(--ds-accent-text)]' : 'text-[var(--ds-fg-3)]'
          }`}
        />
        <span className="max-w-[92px] truncate font-mono-code text-xs">{triggerLabel}</span>
        <ChevronDown
          className={`h-3 w-3 shrink-0 text-[var(--ds-fg-3)] transition-transform duration-150 ${
            isOpen ? 'rotate-180' : ''
          }`}
        />
      </button>

      {isOpen &&
        createPortal(
          <div
            ref={panel}
            role="listbox"
            aria-label={t('jdk.switchAria', { current: triggerLabel })}
            style={style}
            className={`${menuClass} fixed z-50 !overflow-y-auto`}
          >
            <button
              type="button"
              role="option"
              aria-selected={!selectedJdkId}
              onClick={() => choose('')}
              className={`flex w-full items-center justify-between gap-3 rounded-sm px-2.5 py-2 text-left text-xs transition-colors cursor-pointer ${
                !selectedJdkId
                  ? 'bg-[var(--ds-accent-soft)] text-[var(--ds-accent-text)] font-medium'
                  : 'text-[var(--ds-fg-2)] [@media(hover:hover)]:hover:bg-[var(--ds-hover)] [@media(hover:hover)]:hover:text-[var(--ds-fg)]'
              }`}
            >
              <span className="truncate">{inheritedLabel}</span>
              {!selectedJdkId && <Check className="h-3.5 w-3.5 shrink-0" />}
            </button>

            {jdks.length > 0 && <div className="my-1 h-px bg-[var(--ds-hairline)]" />}

            {jdks.map((jdk) => {
              const isSelected = selectedJdkId === jdk.id;
              return (
                <button
                  key={jdk.id}
                  type="button"
                  role="option"
                  aria-selected={isSelected}
                  onClick={() => choose(jdk.id)}
                  className={`flex w-full items-center justify-between gap-3 rounded-sm px-2.5 py-2 text-left text-xs transition-colors cursor-pointer ${
                    isSelected
                      ? 'bg-[var(--ds-accent-soft)] text-[var(--ds-accent-text)] font-medium'
                      : 'text-[var(--ds-fg)] [@media(hover:hover)]:hover:bg-[var(--ds-hover)]'
                  }`}
                >
                  <div className="min-w-0">
                    <div className="truncate">{jdk.name}</div>
                    {jdk.version && (
                      <div className="font-mono-code text-2xs text-[var(--ds-fg-3)]">
                        {jdk.version}
                      </div>
                    )}
                  </div>
                  {isSelected && <Check className="h-3.5 w-3.5 shrink-0" />}
                </button>
              );
            })}
          </div>,
          document.body,
        )}
    </>
  );
}
