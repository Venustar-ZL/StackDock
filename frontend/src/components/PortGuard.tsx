/** Asks what to do when another process already listens on the port of a service being started. */
import React from 'react';
import { api, type PortConflict, type PortHolder } from '../api';
import { useI18n } from '../i18n';
import { canFreePorts, portTargets } from '../utils/ports';
import { Button } from './UiPrimitives';

type Request = {
  project: string;
  services: string[] | null;
  conflicts: PortConflict[];
  answer: (proceed: boolean) => void;
};
// The app has one window and shows one question at a time.
let ask: ((request: Request) => void) | undefined;

/** Resolves to false when the user cancels. `services` is null for a whole project. */
export async function portsReady(project: string, services: string[] | null): Promise<boolean> {
  let conflicts: PortConflict[];
  try {
    conflicts = await api.findPortConflicts(project, services);
  } catch (err) {
    // The check only informs. Whatever is wrong, the launch itself reports it better.
    console.warn(err);
    return true;
  }
  const show = ask;
  if (!conflicts.length || !show) return true;
  return new Promise((answer) => show({ project, services, conflicts, answer }));
}

export function PortGuard() {
  const [queue, setQueue] = React.useState<Request[]>([]);
  React.useEffect(() => {
    ask = (request) => setQueue((prev) => [...prev, request]);
    return () => {
      ask = undefined;
    };
  }, []);
  const [request] = queue;
  if (!request) return null;
  return (
    <PortDialog
      key={queue.length}
      request={request}
      done={(proceed) => {
        setQueue((prev) => prev.filter((item) => item !== request));
        request.answer(proceed);
      }}
    />
  );
}

function PortDialog({ request, done }: { request: Request; done: (proceed: boolean) => void }) {
  const { t } = useI18n();
  const ref = React.useRef<HTMLDialogElement>(null);
  const [conflicts, setConflicts] = React.useState(request.conflicts);
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState('');
  const freeable = canFreePorts(conflicts);

  React.useLayoutEffect(() => {
    const dialog = ref.current;
    dialog?.showModal();
    // Closing, unlike removing, gives the focus back to where the launch was asked for.
    return () => dialog?.close();
  }, []);

  async function free() {
    setBusy(true);
    setError('');
    let failure = '';
    try {
      await api.releasePorts(portTargets(conflicts));
    } catch (err) {
      failure = err instanceof Error ? err.message : String(err);
    }
    try {
      // Something may have restarted the process, so look again before starting.
      const left = await api.findPortConflicts(request.project, request.services);
      if (!left.length) return done(true);
      setConflicts(left);
      setError(failure || t('portGuard.takenAgain'));
    } catch (err) {
      setError(failure || (err instanceof Error ? err.message : String(err)));
    }
    setBusy(false);
  }

  const describe = (holder: PortHolder) =>
    holder.managed_service_name
      ? t('portGuard.managed', { name: holder.managed_service_name, pid: holder.pid })
      : t('portGuard.process', { name: holder.process_name, pid: holder.pid });

  return (
    <dialog
      ref={ref}
      aria-labelledby="port-guard-title"
      aria-describedby="port-guard-hint"
      // The panels behind this dialog also close on Escape.
      onKeyDown={(event) => event.stopPropagation()}
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) done(false);
      }}
      className="m-auto w-[min(480px,calc(100vw-32px))] rounded-xl border border-[var(--ds-hairline)] bg-[var(--ds-surface)] p-5 text-[var(--ds-fg)] shadow-xl backdrop:bg-black/40"
    >
      <h3 id="port-guard-title" className="text-sm font-semibold">
        {conflicts.length === 1
          ? t('portGuard.title', { port: conflicts[0].port })
          : t('portGuard.titleMany', { count: conflicts.length })}
      </h3>
      <ul className="mt-3 max-h-60 space-y-3 overflow-auto rounded-md bg-[var(--ds-canvas)] p-3 text-xs">
        {conflicts.map((conflict) => (
          <li key={conflict.service_id}>
            <p className="text-[var(--ds-fg-2)]">
              <span className="font-mono">:{conflict.port}</span> · {conflict.service_name}
            </p>
            {conflict.holders.map((holder) => (
              <div key={holder.pid} className="mt-1">
                <p className="font-medium break-words">{describe(holder)}</p>
                {!holder.managed_service_name && holder.executable_path && (
                  <p className="selectable mt-0.5 font-mono text-[11px] break-all text-[var(--ds-fg-3)]">
                    {holder.executable_path}
                  </p>
                )}
              </div>
            ))}
          </li>
        ))}
      </ul>
      <p id="port-guard-hint" className="mt-3 text-xs leading-relaxed text-[var(--ds-fg-2)]">
        {t(freeable ? 'portGuard.hint' : 'portGuard.hintLocked')}
      </p>
      {error && (
        <p role="alert" className="mt-2 text-xs break-words text-[var(--ds-danger-text)]">
          {error}
        </p>
      )}
      <div className="mt-5 flex flex-wrap justify-end gap-2">
        <Button size="sm" disabled={busy} onClick={() => done(false)}>
          {t('common.cancel')}
        </Button>
        <Button size="sm" disabled={busy} onClick={() => done(true)}>
          {t('portGuard.startAnyway')}
        </Button>
        {freeable && (
          <Button size="sm" variant="danger" disabled={busy} onClick={() => void free()}>
            {t(busy ? 'portGuard.freeing' : 'portGuard.free')}
          </Button>
        )}
      </div>
    </dialog>
  );
}
