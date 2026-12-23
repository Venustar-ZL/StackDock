import React from 'react';
import { createPortal } from 'react-dom';
import { Check, ChevronDown, GitBranch, LoaderCircle, RotateCw } from 'lucide-react';
import { api, type BranchChoices, type Service } from '../../api';
import { menuClass } from '../../components/Menu';
import { Button } from '../../components/UiPrimitives';
import { filterBranches, type ServiceBranch } from '../../utils/branches';
import { useI18n } from '../../i18n';
import { BranchLabel } from './BranchLabel';

const WIDTH = 288;
/** More branches than this get a filter field. */
const FILTER_FROM = 8;

type Props = {
  service: Service;
  services: Service[];
  branch: ServiceBranch;
  running: boolean;
  onSwitch: (service: Service, branch: string, restart: boolean) => Promise<boolean>;
};

/** The branch in the service header; opens a list of local branches to switch to. */
export function BranchMenu(props: Props) {
  const { t } = useI18n();
  const [place, setPlace] = React.useState<{ left: number; top: number } | null>(null);
  const [busy, setBusy] = React.useState(false);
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
      left: Math.max(8, Math.min(box.left, window.innerWidth - WIDTH - 8)),
      top: box.bottom + 6,
    });
  }

  async function run(branch: string, restart: boolean) {
    setBusy(true);
    const done = await props.onSwitch(props.service, branch, restart);
    setBusy(false);
    if (done) close();
  }

  return (
    <>
      <button
        ref={trigger}
        type="button"
        onClick={toggle}
        aria-haspopup="dialog"
        aria-expanded={place !== null}
        aria-label={t('branch.switchAria', { name: props.branch.current ?? props.branch.name })}
        className="flex min-w-[56px] items-center gap-0.5 rounded-sm text-[var(--ds-fg-3)] [@media(hover:hover)]:hover:bg-[var(--ds-hover)] cursor-pointer"
      >
        <BranchLabel branch={props.branch} running={props.running} />
        <ChevronDown aria-hidden className="h-3 w-3 shrink-0" />
      </button>
      {place &&
        createPortal(
          <div
            ref={panel}
            role="dialog"
            aria-label={t('branch.switchTitle')}
            style={{ ...place, width: WIDTH }}
            className={`${menuClass} fixed z-50`}
          >
            <BranchChooser {...props} busy={busy} run={run} />
          </div>,
          document.body,
        )}
    </>
  );
}

function BranchChooser({
  service,
  services,
  busy,
  run,
}: Props & { busy: boolean; run: (branch: string, restart: boolean) => Promise<void> }) {
  const { t } = useI18n();
  const [choices, setChoices] = React.useState<BranchChoices | null>(null);
  const [error, setError] = React.useState<string | null>(null);
  const [query, setQuery] = React.useState('');
  const [target, setTarget] = React.useState<string | null>(null);

  React.useEffect(() => {
    let cancelled = false;
    api.listLocalBranches(service.id).then(
      (next) => !cancelled && setChoices(next),
      (err) => !cancelled && setError(err instanceof Error ? err.message : String(err)),
    );
    return () => {
      cancelled = true;
    };
  }, [service.id]);

  if (error) return <p className="px-2.5 py-2 text-[var(--ds-danger-text)]">{error}</p>;
  if (!choices || (busy && !target)) {
    return (
      <p className="flex items-center gap-2 px-2.5 py-2 text-[var(--ds-fg-3)]">
        <LoaderCircle className="h-3.5 w-3.5 animate-spin" />
        {t(busy ? 'branch.switching' : 'branch.loading')}
      </p>
    );
  }
  if (target) {
    const names = choices.running.map((id) => services.find((s) => s.id === id)?.name ?? id);
    return (
      <div className="space-y-2.5 px-2.5 py-2">
        <p className="break-all font-medium text-[var(--ds-fg)]">
          {t('branch.confirmTitle', { name: target })}
        </p>
        <p className="leading-relaxed text-[var(--ds-fg-2)]">
          {t('branch.confirmRunning', { count: names.length, names: names.join(', ') })}
        </p>
        <div className="flex flex-wrap justify-end gap-1.5">
          <Button size="xs" variant="ghost" disabled={busy} onClick={() => setTarget(null)}>
            {t('common.cancel')}
          </Button>
          <Button size="xs" variant="secondary" disabled={busy} onClick={() => run(target, false)}>
            {t('branch.switchOnly')}
          </Button>
          <Button size="xs" variant="accent" disabled={busy} onClick={() => run(target, true)}>
            {busy ? (
              <LoaderCircle className="h-3 w-3 animate-spin" />
            ) : (
              <RotateCw className="h-3 w-3" />
            )}
            {t('branch.switchRestart')}
          </Button>
        </div>
      </div>
    );
  }

  const blocked = choices.changed_files > 0;
  const shown = filterBranches(choices.branches, query);
  return (
    <>
      <div className="px-2.5 py-1 text-2xs font-medium text-[var(--ds-fg-3)]">
        {t('branch.switchTitle')}
      </div>
      {blocked && (
        <p className="mb-1 rounded-sm bg-[var(--ds-warn-soft)] px-2.5 py-1.5 leading-relaxed text-[var(--ds-warn-text)]">
          {t('branch.dirty', { count: choices.changed_files })}
        </p>
      )}
      {choices.branches.length > FILTER_FROM && (
        <input
          autoFocus
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={t('branch.filter')}
          aria-label={t('branch.filter')}
          className="mb-1 h-7 w-full rounded-sm border border-[var(--ds-hairline-strong)] bg-[var(--ds-input)] px-2.5 text-xs text-[var(--ds-fg)] placeholder:text-[var(--ds-fg-3)] focus:border-[var(--ds-accent)] focus:outline-none"
        />
      )}
      <div className="max-h-[45vh] overflow-y-auto">
        {shown.map((item) => (
          <button
            key={item.name}
            type="button"
            disabled={item.current || item.elsewhere || blocked}
            aria-current={item.current || undefined}
            title={item.elsewhere ? t('branch.elsewhere') : item.name}
            onClick={() =>
              choices.running.length > 0 ? setTarget(item.name) : void run(item.name, false)
            }
            className={`flex w-full items-center gap-2 rounded-sm px-2.5 py-1.5 text-left font-mono-code ${
              item.current
                ? 'text-[var(--ds-accent-text)]'
                : item.elsewhere || blocked
                  ? 'text-[var(--ds-fg-3)]'
                  : 'text-[var(--ds-fg)] cursor-pointer [@media(hover:hover)]:hover:bg-[var(--ds-hover)]'
            }`}
          >
            {item.current ? (
              <Check aria-hidden className="h-3.5 w-3.5 shrink-0" />
            ) : (
              <GitBranch aria-hidden className="h-3.5 w-3.5 shrink-0 text-[var(--ds-fg-3)]" />
            )}
            <span className="truncate">{item.name}</span>
          </button>
        ))}
        {shown.length === 0 && (
          <p className="px-2.5 py-2 text-[var(--ds-fg-3)]">{t('branch.none')}</p>
        )}
      </div>
    </>
  );
}
