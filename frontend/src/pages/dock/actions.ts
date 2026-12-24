import {
  api,
  isTauriRuntime,
  pickSaveLogPath,
  type BuildAction,
  type LogEntry,
  type Project,
  type Service,
  type ServiceRuntimeSnapshot,
} from '../../api';
import { buildDefaultLogFileName } from './labels';
import { leaveConfig } from './ConfigGuard';
import { portsReady } from '../../components/PortGuard';
import { t } from '../../i18n';

export function dockActions({
  onToast,
  snapshots,
  rawLogs,
  buildPlainLogDump,
  selectedId,
  showLogs,
}: {
  onToast: (msg: string, tone?: 'error' | 'ok') => void;
  snapshots: Record<string, ServiceRuntimeSnapshot>;
  rawLogs: LogEntry[];
  buildPlainLogDump: () => string;
  selectedId: string | undefined;
  showLogs: () => void;
}) {
  /** Launching the open service shows its log; any other one leaves the view alone. */
  function launch(
    svc: Service,
    run: () => Promise<unknown>,
    failed: () => string,
    starts = true,
  ) {
    const start = async () => {
      if (starts && !(await portsReady(svc.project_id, [svc.id]))) return;
      try {
        await run();
      } catch (err) {
        onToast(err instanceof Error ? err.message : failed(), 'error');
      }
    };
    if (svc.id !== selectedId) return void start();
    leaveConfig(() => {
      showLogs();
      void start();
    });
  }

  function handleStart(svc: Service) {
    launch(
      svc,
      () => api.startService(svc.id),
      () => t('common.startFailed'),
    );
  }

  async function handleStop(svc: Service) {
    try {
      await api.stopService(svc.id);
    } catch (err) {
      onToast(err instanceof Error ? err.message : t('common.stopFailed'), 'error');
    }
  }

  function handleRestart(svc: Service) {
    launch(
      svc,
      () => api.restartService(svc.id),
      () => t('common.restartFailed'),
    );
  }

  function handleBuildAction(svc: Service, action: BuildAction) {
    launch(
      svc,
      () => api.runServiceBuildAction(svc.id, action),
      () => t('dockActions.buildFailed'),
      action.endsWith('start'),
    );
  }

  async function handleStartProject(project: Project) {
    if (!(await portsReady(project.id, null))) return;
    try {
      await api.startProject(project.id);
      onToast(
        project.wait_for_port_ready
          ? t('dockActions.startGroupOrdered', { name: project.name })
          : t('dockActions.startGroup', { name: project.name }),
      );
    } catch (err) {
      onToast(err instanceof Error ? err.message : t('dockActions.startGroupFailed'), 'error');
    }
  }

  async function handleStopProject(project: Project) {
    try {
      await api.stopProject(project.id);
      onToast(t('dockActions.stopGroup', { name: project.name }));
    } catch (err) {
      onToast(err instanceof Error ? err.message : t('dockActions.stopGroupFailed'), 'error');
    }
  }

  async function handleQuickSwitchJdk(svc: Service, nextJdkId: string) {
    try {
      await api.updateService(svc.id, { jdk_id: nextJdkId || null });
      const running =
        snapshots[svc.id]?.status === 'running' || snapshots[svc.id]?.status === 'starting';
      onToast(running ? t('dockActions.jdkUpdatedRunning') : t('dockActions.jdkUpdated'));
      return true;
    } catch (err) {
      onToast(err instanceof Error ? err.message : t('dockActions.jdkSwitchFailed'), 'error');
      return false;
    }
  }

  async function handleSwitchProfile(svc: Service, profile: string, port: number | null) {
    const moved = port !== svc.expected_port;
    try {
      await api.updateService(svc.id, {
        spring_profile: profile,
        ...(moved && { expected_port: port }),
      });
      const status = snapshots[svc.id]?.status;
      const running = status === 'running' || status === 'starting';
      const done = t(running ? 'profile.updatedRunning' : 'profile.updated');
      onToast(moved && port ? `${done} · ${t('profile.portMoved', { port })}` : done);
    } catch (err) {
      onToast(err instanceof Error ? err.message : t('config.saveFailed'), 'error');
    }
  }

  async function handleUsePort(svc: Service, port: number) {
    try {
      await api.updateService(svc.id, { expected_port: port });
      onToast(t('dockActions.portUpdated', { port }));
    } catch (err) {
      onToast(err instanceof Error ? err.message : t('config.saveFailed'), 'error');
    }
  }

  async function handleSwitchBranch(svc: Service, branch: string, restart: boolean) {
    try {
      await api.switchBranch(svc.id, branch, restart);
      onToast(t(restart ? 'branch.doneRestarting' : 'branch.done', { name: branch }));
      return true;
    } catch (err) {
      onToast(err instanceof Error ? err.message : t('branch.failed'), 'error');
      return false;
    }
  }

  async function handleDeleteService(svc: Service) {
    try {
      await api.deleteService(svc.id);
      onToast(t('dockActions.removedService', { name: svc.name }));
    } catch (err) {
      onToast(err instanceof Error ? err.message : t('dockActions.deleteServiceFailed'), 'error');
    }
  }

  async function handleOpenDir(path: string) {
    try {
      await api.openPathInExplorer(path);
    } catch (err) {
      onToast(err instanceof Error ? err.message : t('common.openDirFailed'), 'error');
    }
  }

  async function handleExportLogs(svc: Service) {
    if (rawLogs.length === 0) {
      onToast(t('dockActions.noLogsToExport'), 'error');
      return;
    }
    const defaultName = buildDefaultLogFileName(svc.name);
    if (!isTauriRuntime()) {
      const blob = new Blob([buildPlainLogDump() + '\n'], { type: 'text/plain;charset=utf-8' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = defaultName;
      a.click();
      URL.revokeObjectURL(url);
      onToast(t('dockActions.exportedCount', { count: rawLogs.length }));
      return;
    }
    try {
      const targetPath = await pickSaveLogPath(defaultName);
      if (!targetPath) return;
      const count = await api.exportServiceLogs(svc.id, targetPath, true);
      onToast(
        t('dockActions.exportedToFile', {
          count,
          file: targetPath.split(/[\\/]/).pop() ?? targetPath,
        }),
      );
    } catch (err) {
      onToast(err instanceof Error ? err.message : t('dockActions.exportFailed'), 'error');
    }
  }

  return {
    handleStart,
    handleStop,
    handleRestart,
    handleBuildAction,
    handleStartProject,
    handleStopProject,
    handleQuickSwitchJdk,
    handleSwitchProfile,
    handleUsePort,
    handleSwitchBranch,
    handleDeleteService,
    handleOpenDir,
    handleExportLogs,
  };
}
