import type { SpringProfiles } from '../api';

/** Spring takes several profiles as a comma-separated list. */
export function splitProfiles(value: string): string[] {
  return [...new Set(value.split(',').map((name) => name.trim()).filter(Boolean))];
}

export function toggleProfile(value: string, name: string): string {
  const chosen = splitProfiles(value);
  const next = chosen.includes(name) ? chosen.filter((x) => x !== name) : [...chosen, name];
  return next.join(',');
}

/** What can be chosen: the profiles found in the project, then any others already entered. */
export function profileOptions(found: string[], value: string): string[] {
  return [...new Set([...found, ...splitProfiles(value)])];
}

/**
 * The expected port once a service runs with `value`. Only a port that comes from the project's
 * configuration follows the profile; one the user chose stays.
 */
export function portForProfile(
  found: Pick<SpringProfiles, 'active' | 'ports' | 'port'>,
  value: string,
  current: number | null,
): number | null {
  if (current === null || ![found.port, ...Object.values(found.ports)].includes(current)) {
    return current;
  }
  const chosen = splitProfiles(value);
  // Among several profiles the last one wins.
  const setter = [...(chosen.length ? chosen : found.active)]
    .reverse()
    .find((name) => found.ports[name] !== undefined);
  return (setter ? found.ports[setter] : found.port) ?? current;
}
