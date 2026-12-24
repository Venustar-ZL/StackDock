import React from 'react';
import { AlertTriangle } from 'lucide-react';
import { api, pickJarPath, type JarInfo, type ServiceKind, type Toolchain } from '../api';
import { useI18n } from '../i18n';
import { IS_MAC } from '../utils/platform';
import { javaRelease } from '../utils/runtimes';

/** Lets the user choose a JAR. `onPick` only gets ones that can be started. */
export function useJarPicker(onPick: (info: JarInfo) => void) {
  const { t } = useI18n();
  const [info, setInfo] = React.useState<JarInfo | null>(null);
  const [error, setError] = React.useState('');
  const [busy, setBusy] = React.useState(false);

  async function pick(startIn: string) {
    setBusy(true);
    try {
      const path = await pickJarPath(startIn);
      if (!path) return;
      setError('');
      const next = await api.inspectJar(path);
      if (!next.runnable) {
        setError(t('jar.notRunnable', { name: path.split(/[\\/]/).pop() ?? path }));
        return;
      }
      onPick(next);
      setInfo(next);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }

  const reset = React.useCallback(() => {
    setInfo(null);
    setError('');
  }, []);
  /** The chosen JAR, as long as the command still starts it. */
  const infoFor = (kind: ServiceKind, command: string) =>
    kind === 'java_jar' && info?.command === command.trim() ? info : null;
  return { info, infoFor, error, busy, pick, reset };
}

/** What to know about the chosen JAR, or why the last choice was not taken. */
export function JarNotes({ info, error }: { info: JarInfo | null; error: string }) {
  const { t } = useI18n();
  if (error) {
    return (
      <p role="alert" className="text-2xs leading-relaxed text-[var(--ds-danger-text)]">
        {error}
      </p>
    );
  }
  if (!info) return null;
  return (
    <div className="space-y-1 text-2xs leading-relaxed text-[var(--ds-fg-3)]">
      {info.java_version !== null && <p>{t('jar.javaVersion', { need: info.java_version })}</p>}
      {!IS_MAC && <p>{t('jar.locked')}</p>}
    </div>
  );
}

/** Goes with the JDK choice: the JAR would fail to start with this one. */
export function JarJdkWarning({ info, jdk }: { info: JarInfo; jdk: Toolchain | undefined }) {
  const { t } = useI18n();
  const need = info.java_version;
  const have = jdk ? javaRelease(jdk.version) : null;
  if (!jdk || need === null || have === null || have >= need) return null;
  return (
    <p
      role="alert"
      className="flex gap-1.5 rounded-sm bg-[var(--ds-warn-soft)] px-2 py-1.5 text-2xs leading-relaxed text-[var(--ds-warn-text)]"
    >
      <AlertTriangle className="mt-0.5 h-3 w-3 shrink-0" />
      {t('jar.needsJava', { need, jdk: jdk.name })}
    </p>
  );
}
