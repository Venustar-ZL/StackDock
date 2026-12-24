import type { DockState } from './useDockState';
import {
  AlertTriangle,
  ExternalLink,
  Hammer,
  Play,
  RefreshCw,
  RotateCw,
  Square,
} from 'lucide-react';
import { openExternalUrl } from '../../api';
import { Button, ServiceIconBadge, Tag } from '../../components/UiPrimitives';
import { isPending, otherPorts, servicePort } from '../../utils/launch';
import { canBuild, formatUptime, phaseLabel, statusLabel } from './labels';
import { formatMemoryMb } from '../../utils/memory';
import { JdkQuickMenu } from './JdkQuickMenu';
import { BuildActionMenu } from './BuildActionMenu';
import { BranchMenu } from './BranchMenu';
import { ProfileMenu } from './ProfileMenu';
import { serviceBranch } from '../../utils/branches';
import { ServiceMore } from './ServiceMore';
import { useI18n } from '../../i18n';

export function Header(props: DockState) {
  const { t } = useI18n();
  const {
    jdks,
    selectedService,
    selectedProject,
    selectedSnap,
    branches,
    isSelectedRunning,
    inheritedJdk,
    handleStart,
    handleStop,
    handleRestart,
    handleBuildAction,
    handleQuickSwitchJdk,
    handleUsePort,
    handleSwitchBranch,
    handleSwitchProfile,
    services,
    activeUrls,
    phaseOf,
    nowMs,
  } = props;
  if (!selectedService) return null;
  const branch = serviceBranch(selectedService.id, selectedSnap, branches);
  const phase = phaseOf(selectedService);
  const memory = formatMemoryMb(selectedSnap?.memory_mb);
  const ports = otherPorts(selectedService, selectedSnap);
  // A service that never logs its address still has one once its expected port is open.
  const port = servicePort(selectedService, selectedSnap);
  const url =
    activeUrls[0] ??
    (isSelectedRunning && selectedSnap?.ready_at && port ? `http://localhost:${port}` : null);
  return (
    <>
      <header className="service-heading shrink-0 pt-4 pb-3">
        <div className="flex items-center justify-between gap-3">
          <div className="flex min-w-0 flex-1 items-center gap-3">
            <ServiceIconBadge
              kind={selectedService.kind}
              status={isPending(phase) ? 'starting' : (selectedSnap?.status ?? 'stopped')}
              size="md"
            />
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-2 overflow-hidden">
                <h2
                  title={selectedService.name}
                  className="min-w-0 truncate text-[calc(20px*var(--ds-ui-scale))] leading-7 font-semibold tracking-[-0.015em] text-[var(--ds-fg)]"
                >
                  {selectedService.name}
                </h2>
                <span className="shrink-0">
                  <Tag
                    tone={
                      isPending(phase)
                        ? 'warn'
                        : selectedSnap?.status === 'running'
                          ? 'ok'
                          : selectedSnap?.status === 'crashed'
                            ? 'danger'
                            : selectedSnap?.status === 'stopping'
                              ? 'warn'
                              : 'neutral'
                    }
                  >
                    {phase && phase.kind !== 'ready'
                      ? phaseLabel(
                          // The address below already shows the other port.
                          phase.kind === 'waiting' ? { ...phase, other: null } : phase,
                        )
                      : statusLabel(selectedSnap?.status ?? 'stopped')}
                  </Tag>
                </span>
              </div>

              {/* Crisp Single-Line Metadata */}
              <div className="mt-0.5 flex items-center gap-1.5 overflow-hidden text-xs text-[var(--ds-fg-3)]">
                {url && (
                  <button
                    title={url}
                    type="button"
                    onClick={() => openExternalUrl(url)}
                    className="service-url flex min-w-0 items-center gap-1 font-mono-code text-xs font-medium text-[var(--ds-accent-text)] [@media(hover:hover)]:hover:underline cursor-pointer"
                  >
                    <span className="max-w-[220px] truncate">
                      {url.replace(/^https?:\/\/|\/$/g, '')}
                    </span>
                    <ExternalLink className="h-3 w-3 shrink-0" />
                  </button>
                )}
                {isSelectedRunning && selectedSnap?.started_at && (
                  <span
                    className={`${url ? 'service-meta' : ''} service-uptime shrink-0 tabular-nums font-mono-code text-2xs text-[var(--ds-fg-2)]`}
                  >
                    {formatUptime(selectedSnap.started_at, nowMs)}
                  </span>
                )}
                {isSelectedRunning && memory && (
                  <span className="service-meta service-memory shrink-0 tabular-nums font-mono-code text-2xs text-[var(--ds-fg-2)]">
                    {memory}
                  </span>
                )}
                {selectedProject && (
                  <span
                    title={selectedProject.name}
                    className={`truncate ${isSelectedRunning ? 'service-meta service-project' : ''}`}
                  >
                    {selectedProject.name}
                  </span>
                )}
                {branch && (
                  <>
                    <span
                      className={`shrink-0 ${isSelectedRunning && !url ? 'service-branch-dot' : ''}`}
                    >
                      ·
                    </span>
                    <BranchMenu
                      key={selectedService.id}
                      service={selectedService}
                      services={services}
                      branch={branch}
                      running={isSelectedRunning}
                      onSwitch={handleSwitchBranch}
                    />
                  </>
                )}
                {/* While running, the address and uptime need the room. */}
                {!isSelectedRunning &&
                  selectedService.module_name &&
                  selectedService.module_name !== selectedService.name && (
                    <>
                      <span className="shrink-0">·</span>
                      <span className="max-w-[110px] shrink-0 truncate font-mono-code text-2xs">
                        {selectedService.module_name}
                      </span>
                    </>
                  )}
                {selectedService.kind.startsWith('java_') && (
                  <ProfileMenu
                    key={`profile-${selectedService.id}`}
                    service={selectedService}
                    running={isSelectedRunning}
                    onSelect={handleSwitchProfile}
                  />
                )}
                {/* A service that was stopped ends with a code of its own, which says nothing. */}
                {selectedSnap?.status === 'crashed' &&
                  selectedSnap.exit_code !== null &&
                  selectedSnap.exit_code !== undefined && (
                    <>
                      <span className="shrink-0">·</span>
                      <span className="shrink-0 tabular-nums font-mono-code text-2xs">
                        exit {selectedSnap.exit_code}
                      </span>
                    </>
                  )}
              </div>
            </div>
          </div>

          {/* Fixed-Height Single-Row Right Action Cluster */}
          <div className="service-actions flex shrink-0 items-center gap-1.5">
            {selectedService.kind.startsWith('java_') && (
              <JdkQuickMenu
                jdks={jdks}
                selectedJdkId={selectedService.jdk_id}
                inheritedLabel={inheritedJdk}
                onSelect={(nextId) => handleQuickSwitchJdk(selectedService, nextId)}
              />
            )}

            {isSelectedRunning ? (
              <>
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => handleRestart(selectedService)}
                >
                  <RotateCw className="h-3.5 w-3.5" />
                  {t('header.restart')}
                </Button>
                <Button size="sm" variant="stop" onClick={() => handleStop(selectedService)}>
                  <Square className="h-3 w-3 fill-current" />
                  {t('header.stop')}
                </Button>
              </>
            ) : (
              <Button size="sm" variant="success" onClick={() => handleStart(selectedService)}>
                <Play className="h-3.5 w-3.5 fill-current" />
                {t('header.start')}
              </Button>
            )}

            {canBuild(selectedService) && (
              <BuildActionMenu
                service={selectedService}
                isRunning={isSelectedRunning}
                onAction={(act) => handleBuildAction(selectedService, act)}
              />
            )}

            <ServiceMore key={selectedService.id} {...props} />
          </div>
        </div>

        {ports.length > 0 && (
          <div className="mt-3 flex flex-wrap items-center justify-between gap-2.5 rounded-lg bg-[var(--ds-warn-soft)] px-3.5 py-2 text-xs text-[var(--ds-warn-text)]">
            <div className="flex min-w-0 items-center gap-2 font-medium">
              <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
              <span>
                {t(ports.length > 1 ? 'header.portChoice' : 'header.portMismatch', {
                  actual: ports.join(', '),
                  expected: selectedService.expected_port ?? '',
                })}
              </span>
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              {ports.map((port) => (
                <Button
                  key={port}
                  size="xs"
                  variant="accent"
                  onClick={() => handleUsePort(selectedService, port)}
                >
                  {ports.length > 1 ? port : t('header.usePort', { port })}
                </Button>
              ))}
            </div>
          </div>
        )}

        {/* Live JAR / Dependency / Multi-module Source Staleness Alert */}
        {isSelectedRunning && selectedSnap?.stale_reason && (
          <div className="mt-3 flex flex-wrap items-center justify-between gap-2.5 rounded-lg bg-[var(--ds-warn-soft)] px-3.5 py-2 text-xs text-[var(--ds-warn-text)]">
            <div className="flex min-w-0 items-center gap-2 font-medium">
              <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
              <span className="truncate">{selectedSnap.stale_reason}</span>
            </div>
            <div className="flex shrink-0 items-center gap-1.5">
              {selectedSnap.stale_kind === 'deps' ? (
                <Button
                  size="xs"
                  variant="accent"
                  onClick={() => handleBuildAction(selectedService, 'refresh_and_restart')}
                >
                  <RefreshCw className="h-3 w-3" />
                  {t('header.refreshAndRestart')}
                </Button>
              ) : selectedService.kind === 'java_jar' ? (
                <Button size="xs" variant="accent" onClick={() => handleRestart(selectedService)}>
                  <RotateCw className="h-3 w-3" />
                  {t('header.restartLoadJar')}
                </Button>
              ) : (
                <Button
                  size="xs"
                  variant="accent"
                  onClick={() => handleBuildAction(selectedService, 'build_and_restart')}
                >
                  <Hammer className="h-3 w-3" />
                  {t('header.buildAndRestart')}
                </Button>
              )}
            </div>
          </div>
        )}
      </header>
    </>
  );
}
