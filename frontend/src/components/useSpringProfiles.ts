import React from 'react';
import { api, type SpringProfiles, type SpringProfilesQuery } from '../api';

const NONE: SpringProfiles = { profiles: [], active: [], ports: {}, port: null };

/** The profiles named in the configuration files of a Java service; looked up again on `reload`. */
export function useSpringProfiles(query: SpringProfilesQuery | null) {
  const key = query && query.root_dir.trim() ? JSON.stringify(query) : null;
  const [found, setFound] = React.useState<{ key: string; value: SpringProfiles } | null>(null);
  const [round, setRound] = React.useState(0);
  React.useEffect(() => {
    if (!key) return;
    let cancelled = false;
    // The paths may still be being typed.
    const timer = window.setTimeout(() => {
      api.listSpringProfiles(JSON.parse(key) as SpringProfilesQuery).then(
        (value) => !cancelled && setFound({ key, value }),
        // Only suggestions: without them a profile can still be typed.
        () => !cancelled && setFound({ key, value: NONE }),
      );
    }, 200);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [key, round]);
  const reload = React.useCallback(() => setRound((n) => n + 1), []);
  return { ...(found && found.key === key ? found.value : NONE), reload };
}
