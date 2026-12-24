import { createPortal } from 'react-dom';
import { Check, ChevronDown, Leaf } from 'lucide-react';
import type { Service } from '../../api';
import { menuClass } from '../../components/Menu';
import { useSpringProfiles } from '../../components/useSpringProfiles';
import { useI18n } from '../../i18n';
import { useHeaderPopup } from './useHeaderPopup';

const WIDTH = 220;

/** The Spring profile in the service header. Choosing one replaces the current ones; combining
 * several is done in the configuration. */
export function ProfileMenu({
  service,
  running,
  onSelect,
}: {
  service: Service;
  running: boolean;
  onSelect: (service: Service, profile: string) => void;
}) {
  const { t } = useI18n();
  const { place, trigger, panel, toggle, close } = useHeaderPopup(WIDTH);
  const { profiles, active, reload } = useSpringProfiles({
    kind: service.kind,
    root_dir: service.root_dir,
    working_dir: service.working_dir,
    module_name: service.module_name,
    command: service.command,
  });
  const current = service.spring_profile;
  if (!current && !profiles.length) return null;

  const defaults = active.join(',');
  // A combination, or a name that is no longer in the project, stays visible as the current one.
  const names = current && !profiles.includes(current) ? [current, ...profiles] : profiles;
  const items = [
    {
      value: '',
      label: defaults ? t('profile.useProject', { names: defaults }) : t('profile.useProjectPlain'),
    },
    ...names.map((name) => ({ value: name, label: name })),
  ];

  return (
    <>
      <span className={`shrink-0 ${running ? 'service-profile' : ''}`}>·</span>
      <button
        ref={trigger}
        type="button"
        onClick={() => {
          if (!place) reload();
          toggle();
        }}
        aria-haspopup="listbox"
        aria-expanded={place !== null}
        aria-label={t('profile.switchAria', { name: current || defaults || t('profile.unset') })}
        title={current ? `Spring Profile: ${current}` : t('profile.inheritedTitle')}
        className={`flex min-w-[48px] items-center gap-0.5 rounded-sm font-mono-code text-2xs [@media(hover:hover)]:hover:bg-[var(--ds-hover)] cursor-pointer ${
          current ? 'text-[var(--ds-fg-2)]' : 'text-[var(--ds-fg-3)]'
        } ${running ? 'service-profile' : ''}`}
      >
        <Leaf aria-hidden className="h-3 w-3 shrink-0" />
        <span className="truncate">{current || defaults || 'profile'}</span>
        <ChevronDown aria-hidden className="h-3 w-3 shrink-0" />
      </button>
      {place &&
        createPortal(
          <div
            ref={panel}
            role="listbox"
            aria-label="Spring Profile"
            style={{ ...place, width: WIDTH }}
            className={`${menuClass} fixed z-50`}
          >
            <div className="px-2.5 py-1 text-2xs font-medium text-[var(--ds-fg-3)]">
              {t(running ? 'profile.menuRunning' : 'profile.menuTitle')}
            </div>
            <div className="max-h-[45vh] overflow-y-auto">
              {items.map((item) => {
                const picked = item.value === current;
                return (
                  <button
                    key={item.value}
                    type="button"
                    role="option"
                    aria-selected={picked}
                    title={item.label}
                    onClick={() => {
                      close();
                      if (!picked) onSelect(service, item.value);
                    }}
                    className={`flex w-full items-center gap-2 rounded-sm px-2.5 py-1.5 text-left cursor-pointer [@media(hover:hover)]:hover:bg-[var(--ds-hover)] ${
                      item.value ? 'font-mono-code' : ''
                    } ${picked ? 'text-[var(--ds-accent-text)]' : 'text-[var(--ds-fg)]'}`}
                  >
                    <Check
                      aria-hidden
                      className={`h-3.5 w-3.5 shrink-0 ${picked ? '' : 'invisible'}`}
                    />
                    <span className="truncate">{item.label}</span>
                  </button>
                );
              })}
            </div>
          </div>,
          document.body,
        )}
    </>
  );
}
