/** The newer release found in the background, and its installation. */
import React from 'react';
import { api, isTauriRuntime, subscribeUpdateStatus, type UpdateStatus } from '../api';

const IDLE: UpdateStatus = { update: null, phase: 'idle', downloaded: 0, total: null, error: null };

export function useUpdateStatus(): UpdateStatus {
  const [status, setStatus] = React.useState(IDLE);
  React.useEffect(() => {
    if (!isTauriRuntime()) return;
    let cancelled = false;
    let changed = false;
    const off = subscribeUpdateStatus((next) => {
      changed = true;
      if (!cancelled) setStatus(next);
    });
    void off
      .then(() => api.getUpdateStatus())
      .then((current) => {
        if (!cancelled && !changed) setStatus(current);
      })
      .catch(console.warn);
    return () => {
      cancelled = true;
      void off.then((fn) => fn());
    };
  }, []);
  return status;
}
