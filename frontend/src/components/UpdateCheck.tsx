import React from 'react';
import { api, type Settings, type SettingsUpdateIn, type Update } from '../api';
import { useI18n } from '../i18n';
import { AppleSwitch, Button } from './UiPrimitives';

export function UpdateCheck({
  settings,
  onChange,
  onOpenUpdate,
}: {
  settings: Settings;
  onChange: (patch: SettingsUpdateIn) => void;
  onOpenUpdate: () => void;
}) {
  const { t } = useI18n();
  const [result, setResult] = React.useState<Update>();
  const [loading, setLoading] = React.useState(false);
  const [error, setError] = React.useState('');
  async function check() {
    setLoading(true);
    setError('');
    setResult(undefined);
    try {
      const update = await api.checkUpdate();
      setResult(update);
      if (update.available) onOpenUpdate();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }
  return (
    <section className="space-y-2.5">
      <h2 className="px-1 text-sm font-semibold text-[var(--ds-fg)]">{t('update.title')}</h2>
      <div className="divide-y divide-[var(--ds-hairline)] rounded-xl bg-[var(--ds-card-bg)] shadow-[var(--ds-card-shadow)] ring-1 ring-inset ring-[var(--ds-hairline)]">
        <div className="flex items-center justify-between gap-6 px-5 py-3.5">
          <div>
            <div className="text-sm font-medium">{t('update.auto')}</div>
            <p className="mt-0.5 text-xs text-[var(--ds-fg-3)]">{t('update.hint')}</p>
          </div>
          <AppleSwitch
            checked={settings.auto_update_check}
            onChange={(auto_update_check) => onChange({ auto_update_check })}
            label={t('update.auto')}
          />
        </div>
        <div className="flex items-center justify-between gap-6 px-5 py-3.5">
          <div className="min-w-0">
            <div className="text-sm font-medium">StackDock v{settings.app_version}</div>
            {error && (
              <p role="alert" className="mt-0.5 text-xs text-[var(--ds-danger-text)]">
                {error}
              </p>
            )}
            {result && (
              <p role="status" className="mt-0.5 text-xs text-[var(--ds-ok-text)]">
                {t(result.available ? 'update.new' : 'update.current', { version: result.version })}
              </p>
            )}
          </div>
          <Button size="sm" disabled={loading} onClick={result?.available ? onOpenUpdate : check}>
            {t(loading ? 'update.checking' : result?.available ? 'update.view' : 'update.check')}
          </Button>
        </div>
      </div>
    </section>
  );
}
