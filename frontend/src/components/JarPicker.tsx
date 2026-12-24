import React from 'react';
import { AlertTriangle } from 'lucide-react';
import { api, pickJarPath, type JarInfo, type ServiceKind, type Toolchain } from '../api';
import { useI18n } from '../i18n';
import { jarFile, startsSameJar } from '../utils/jar';
import { IS_MAC } from '../utils/platform';
import { javaRelease, jdkFor } from '../utils/runtimes';
import { Button } from './UiPrimitives';

/** Lets the user choose a JAR. `onPick` only gets ones that can be started. */
export function useJarPicker(onPick: (info: JarInfo) => void) {
  const { t } = useI18n();
  const [info, setInfo] = React.useState<JarInfo | null>(null);
  const [error, setError] = React.useState('');
  const busy = React.useRef(false);

  async function pick(startIn: string) {
    if (busy.current) return;
    busy.current = true;
    setError('');
    try {
      const path = await pickJarPath(startIn);
      if (!path) return;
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
      busy.current = false;
    }
  }

  const reset = React.useCallback(() => {
    setInfo(null);
    setError('');
  }, []);
  /** The chosen JAR, as long as the command still starts it. */
  const infoFor = (kind: ServiceKind, command: string) =>
    kind === 'java_jar' && info && startsSameJar(info.command, command) ? info : null;
  return { info, infoFor, error, pick, reset };
}

/** What to know about the chosen JAR, or why the last choice was not taken. */
export function JarNotes({
  info,
  error,
  jdk,
  toolchains,
  onUseJdk,
}: {
  info: JarInfo | null;
  error: string;
  /** The JDK the service would run with. */
  jdk: Toolchain | undefined;
  toolchains: Toolchain[];
  onUseJdk: (id: string) => void;
}) {
  const { t } = useI18n();
  const file = info && jarFile(info.command);
  const need = info?.java_version ?? null;
  const have = jdk ? javaRelease(jdk.version) : null;
  const tooOld = need !== null && have !== null && have < need;
  const better = tooOld ? jdkFor(need, toolchains) : undefined;
  if (!info && !error) return null;
  return (
    <div className="space-y-1.5 text-2xs leading-relaxed text-[var(--ds-fg-3)]">
      {error && (
        <p role="alert" className="text-[var(--ds-danger-text)]">
          {error}
          {file && t('jar.kept', { name: file })}
        </p>
      )}
      {!error && file && (
        <p className="break-all text-[var(--ds-fg-2)]">{t('jar.chosen', { name: file })}</p>
      )}
      {tooOld ? (
        <div
          role="alert"
          className="flex flex-wrap items-center gap-x-2 gap-y-1.5 rounded-sm bg-[var(--ds-warn-soft)] px-2 py-1.5 text-[var(--ds-warn-text)]"
        >
          <AlertTriangle className="h-3 w-3 shrink-0" />
          <span className="min-w-0 flex-1 basis-40">
            {t('jar.needsJava', { need, jdk: jdk!.name })}
            {!better && t('java.missing')}
          </span>
          {better && (
            <Button type="button" size="xs" onClick={() => onUseJdk(better.id)}>
              {t('java.use', { jdk: better.name })}
            </Button>
          )}
        </div>
      ) : (
        need !== null && <p>{t('jar.javaVersion', { need })}</p>
      )}
      {info && !IS_MAC && <p>{t('jar.locked')}</p>}
    </div>
  );
}
