import type { LocalBranch, ServiceRuntimeSnapshot } from '../api';

/** Branch currently checked out in each service's working directory, by service id. */
export type BranchMap = Record<string, string>;

export interface ServiceBranch {
  /** The branch a running service was started from; otherwise the one checked out now. */
  name: string;
  /** Set when the directory has moved to another branch since the service was started. */
  current: string | null;
}

export function serviceBranch(
  id: string,
  snap: ServiceRuntimeSnapshot | undefined,
  branches: BranchMap,
): ServiceBranch | null {
  const current = branches[id] ?? null;
  const active = snap && ['running', 'starting', 'stopping'].includes(snap.status);
  const name = (active && snap.git_branch) || current;
  if (!name) return null;
  return { name, current: current && current !== name ? current : null };
}

/** The branch shared by every service that is in a Git repository, or null when they differ. */
export function sharedBranch(ids: readonly string[], branches: BranchMap): string | null {
  const names = new Set(ids.flatMap((id) => branches[id] ?? []));
  return names.size === 1 ? [...names][0] : null;
}

/** Branches whose name contains every word of the query. */
export function filterBranches(branches: LocalBranch[], query: string): LocalBranch[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return branches.filter(({ name }) => words.every((word) => name.toLowerCase().includes(word)));
}

export function sameBranches(a: BranchMap, b: BranchMap): boolean {
  const keys = Object.keys(a);
  return keys.length === Object.keys(b).length && keys.every((key) => a[key] === b[key]);
}
