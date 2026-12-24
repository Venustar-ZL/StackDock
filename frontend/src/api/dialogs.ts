import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import { t } from '../i18n';
import { isTauriRuntime } from './runtime';

export async function pickDirectory(title = t('api.pickDirDefault')): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const selected = await openDialog({
    directory: true,
    multiple: false,
    title,
  });
  return typeof selected === 'string' ? selected : null;
}

export async function pickSaveLogPath(defaultFileName: string): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const selected = await saveDialog({
    title: t('api.saveLogTitle'),
    defaultPath: defaultFileName,
    filters: [
      { name: t('api.logFileFilter'), extensions: ['log'] },
      { name: t('api.txtFileFilter'), extensions: ['txt'] },
    ],
  });
  return typeof selected === 'string' ? selected : null;
}

export async function pickSaveBundlePath(defaultFileName: string): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const selected = await saveDialog({
    title: t('api.saveBundleTitle'),
    defaultPath: defaultFileName,
    filters: [{ name: t('api.bundleFileFilter'), extensions: ['json'] }],
  });
  return typeof selected === 'string' ? selected : null;
}

export async function pickOpenBundlePath(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  const selected = await openDialog({
    directory: false,
    multiple: false,
    title: t('api.openBundleTitle'),
    filters: [{ name: t('api.bundleFileFilter'), extensions: ['json'] }],
  });
  return typeof selected === 'string' ? selected : null;
}

export async function pickJarPath(startIn: string): Promise<string | null> {
  if (!isTauriRuntime()) {
    // The browser preview has sample data for this file.
    return 'E:\\work\\mall-stack\\dist\\order-service-1.2.0.jar';
  }
  const selected = await openDialog({
    directory: false,
    multiple: false,
    title: t('jar.pick'),
    defaultPath: startIn.trim() || undefined,
    filters: [{ name: 'JAR', extensions: ['jar'] }],
  });
  return typeof selected === 'string' ? selected : null;
}

export async function openExternalUrl(url: string): Promise<void> {
  if (isTauriRuntime()) {
    await openUrl(url);
  } else {
    window.open(url, '_blank', 'noopener,noreferrer');
  }
}
