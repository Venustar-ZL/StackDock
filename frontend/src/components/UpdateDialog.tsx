import React from 'react';
import { api, openExternalUrl, type UpdateStatus } from '../api';
import { useI18n } from '../i18n';
import { leaveConfig } from '../pages/dock/ConfigGuard';
import { downloadPercent, plainNotes } from '../utils/update';
import { Button } from './UiPrimitives';

const megabytes = (bytes: number) => (bytes / 1024 / 1024).toFixed(1);

export function UpdateDialog({
  status,
  runningCount,
  onClose,
}: {
  status: UpdateStatus;
  runningCount: number;
  onClose: () => void;
}) {
  const { t } = useI18n();
  const ref = React.useRef<HTMLDialogElement>(null);
  const [linkError, setLinkError] = React.useState('');
  const { update, phase } = status;
  const percent = downloadPercent(status);
  const error = status.error || linkError;

  React.useLayoutEffect(() => {
    if (!ref.current?.open) ref.current?.showModal();
  }, []);
  // A newer check may withdraw the release while the dialog is open.
  React.useEffect(() => {
    if (!update) onClose();
  }, [update, onClose]);
  if (!update) return null;

  function openPage() {
    setLinkError('');
    openExternalUrl(update!.url).catch((err) => setLinkError(String(err)));
  }
  function install() {
    // Restarting would lose unsaved service settings, so ask about those first.
    leaveConfig(() => void api.installUpdate().catch((err) => setLinkError(String(err))));
  }

  return (
    <dialog
      ref={ref}
      aria-labelledby="update-title"
      onCancel={(event) => {
        event.preventDefault();
        if (phase === 'idle') onClose();
      }}
      className="m-auto w-[min(480px,calc(100vw-32px))] rounded-xl border border-[var(--ds-hairline)] bg-[var(--ds-surface)] p-5 text-[var(--ds-fg)] shadow-xl backdrop:bg-black/40"
    >
      <h3 id="update-title" className="text-sm font-semibold">
        {t('update.new', { version: update.version })}
      </h3>
      {update.notes && (
        <p className="selectable mt-3 max-h-60 overflow-auto rounded-md bg-[var(--ds-canvas)] p-3 text-xs leading-relaxed break-words whitespace-pre-wrap text-[var(--ds-fg-2)]">
          {plainNotes(update.notes)}
        </p>
      )}

      {phase === 'idle' ? (
        <>
          <p className="mt-3 text-xs text-[var(--ds-fg-2)]">
            {!update.installable
              ? t('update.manualHint')
              : runningCount > 0
                ? t('update.stopHint', { count: runningCount })
                : t('update.restartHint')}
          </p>
          {error && (
            <p role="alert" className="mt-2 text-xs break-words text-[var(--ds-danger-text)]">
              {error}
            </p>
          )}
          <div className="mt-5 flex flex-wrap justify-end gap-2">
            <Button size="sm" onClick={onClose}>
              {t('update.later')}
            </Button>
            {(error || !update.installable) && (
              <Button
                size="sm"
                variant={update.installable ? 'secondary' : 'accent'}
                onClick={openPage}
              >
                {t('update.open')}
              </Button>
            )}
            {update.installable && (
              <Button size="sm" variant="accent" onClick={install}>
                {t(error ? 'update.retry' : runningCount > 0 ? 'update.stopAndInstall' : 'update.install')}
              </Button>
            )}
          </div>
        </>
      ) : (
        <>
          <div
            role="progressbar"
            aria-label={t('update.downloading')}
            aria-valuenow={percent ?? undefined}
            aria-valuemin={0}
            aria-valuemax={100}
            className="mt-4 h-1.5 overflow-hidden rounded-full bg-[var(--ds-hairline-strong)]"
          >
            <div
              className={`h-full origin-left bg-[var(--ds-accent)] transition-transform duration-150 ease-out ${
                percent === null ? 'animate-pulse' : ''
              }`}
              style={{ transform: `scaleX(${(phase === 'installing' ? 100 : (percent ?? 100)) / 100})` }}
            />
          </div>
          <div className="mt-3 flex min-h-8 items-center justify-between gap-3 text-xs text-[var(--ds-fg-2)]">
            <span role="status" className="tabular-nums">
              {phase === 'installing'
                ? t('update.installing')
                : `${t('update.downloading')} ${megabytes(status.downloaded)}${
                    status.total ? ` / ${megabytes(status.total)}` : ''
                  } MB`}
            </span>
            {phase === 'downloading' && (
              <Button size="sm" onClick={() => void api.cancelUpdate()}>
                {t('common.cancel')}
              </Button>
            )}
          </div>
        </>
      )}
    </dialog>
  );
}
