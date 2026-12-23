import React from 'react';
import { TriangleAlert } from 'lucide-react';
import { HealthLabel } from '../../components/HealthLabel';
import { api, type PortHolder } from '../../api';
import { Button } from '../../components/UiPrimitives';
import { useI18n } from '../../i18n';
import { diagnoseFailure } from '../../utils/diagnostics';
import type { DockState } from './useDockState';

export function ServiceFeedback({ selectedService, selectedSnap, rawLogs, detailTab, setDetailTab,
  logNav, setLogSearch, setLevelFilter, handleStart, onToast }: DockState) {
  const { t } = useI18n();
  const status = selectedSnap?.status ?? 'stopped';
  const finding = React.useMemo(() => diagnoseFailure(rawLogs, status), [rawLogs, status]);
  const [issues, setIssues] = React.useState<string[]>();
  const [busy, setBusy] = React.useState(false);
  /** Who holds the port now, or null while unknown. */
  const [holders, setHolders] = React.useState<PortHolder[] | null>(null);
  const portService = finding?.key === 'port' && selectedService?.expected_port ? selectedService : null;
  const portServiceId = portService?.id;
  const projectId = portService?.project_id;
  React.useEffect(() => {
    if (!portServiceId || !projectId) return;
    let live = true;
    api.findPortConflicts(projectId, [portServiceId]).then(
      (found) => live && setHolders(found.flatMap((conflict) => conflict.holders)),
      // Without an answer the general advice stays.
      () => {},
    );
    return () => {
      live = false;
    };
  }, [portServiceId, projectId]);
  if (!selectedService || logNav.focused || detailTab === 'config') return null;
  const id = selectedService.id;
  async function inspect() {
    setBusy(true);
    try {
      setIssues(await api.diagnose(id));
    } catch (err) {
      onToast(err instanceof Error ? err.message : String(err), 'error');
    } finally {
      setBusy(false);
    }
  }
  if (selectedSnap?.health && status !== 'crashed') {
    return (
      <div className="service-feedback mb-2 flex shrink-0 text-xs">
        <HealthLabel sample={selectedSnap.health} />
      </div>
    );
  }
  if (!finding) return null;
  const describe = (holder: PortHolder) =>
    holder.managed_service_name
      ? t('portGuard.managed', { name: holder.managed_service_name, pid: holder.pid })
      : t('portGuard.process', { name: holder.process_name, pid: holder.pid });
  let advice = t(`diagnosis.${finding.key}`);
  if (portService && holders) {
    const port = portService.expected_port!;
    advice = holders.length
      ? t('diagnosis.portHeld', { port, holder: holders.map(describe).join(', ') })
      : t('diagnosis.portFree', { port });
  }
  return (
    <div className="service-feedback mb-2 shrink-0">
      <section className="max-h-40 space-y-1.5 overflow-auto rounded-lg border border-[var(--ds-warn)]/25 bg-[var(--ds-warn-soft)]/35 px-3.5 py-2.5 text-xs">
        <div className="flex items-center gap-2">
          <TriangleAlert className="size-3.5 shrink-0 text-[var(--ds-warn-text)]" />
          <strong className="mr-auto text-[var(--ds-fg)]">{t('diagnosis.title')}</strong>
          {finding.seq !== null && (
            <Button size="xs" variant="ghost" onClick={() => {
              setLogSearch('');
              setLevelFilter('all');
              setDetailTab('logs');
              logNav.jump(finding.seq!);
            }}>{t('diagnosis.locate', { seq: finding.seq })}</Button>
          )}
          <Button size="xs" disabled={busy} title={t('diagnosis.checkTitle')} onClick={inspect}>
            {t('diagnosis.check')}
          </Button>
          {/* Starting asks what to do with the process that holds the port. */}
          {portService && !!holders?.length && (
            <Button size="xs" variant="primary" onClick={() => handleStart(portService)}>
              {t('diagnosis.freePort')}
            </Button>
          )}
        </div>
        <p className="leading-relaxed text-[var(--ds-fg-2)]">{advice}</p>
        {issues && <p className="break-words text-[var(--ds-fg-2)]">{issues.join(' · ') || t('rules.diagnoseOk')}</p>}
      </section>
    </div>
  );
}
