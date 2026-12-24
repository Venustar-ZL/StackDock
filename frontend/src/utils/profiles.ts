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
