/**
 * Sends a desktop notification when a batch of queued jobs finishes.
 *
 * The notification fires once when the count of active (queued + running)
 * jobs transitions from greater than zero down to zero and at least one
 * job succeeded. It respects the `notificationsEnabled` setting.
 *
 * This hook must be mounted for the lifetime of the home page so that it can
 * track the transition correctly.
 */
import { useEffect, useRef } from 'react';
import { isPermissionGranted, requestPermission, sendNotification } from '@tauri-apps/plugin-notification';

import { useQueueStore } from '@/stores/queue-store';
import { useSettingsStore } from '@/stores/settings-store';

export function useCompletionNotification() {
  const jobs = useQueueStore((s) => s.jobs);
  const notificationsEnabled = useSettingsStore((s) => s.notificationsEnabled);
  const prevActiveRef = useRef(0);

  useEffect(() => {
    const jobList = Object.values(jobs);
    const activeCount = jobList.filter(
      (j) => j.status === 'queued' || j.status === 'running'
    ).length;
    const successCount = jobList.filter((j) => j.status === 'success').length;

    const wasBusy = prevActiveRef.current > 0;
    const nowIdle = activeCount === 0;

    if (wasBusy && nowIdle && successCount > 0 && notificationsEnabled) {
      void (async () => {
        try {
          let granted = await isPermissionGranted();
          if (!granted) {
            const status = await requestPermission();
            granted = status === 'granted';
          }
          if (granted) {
            sendNotification({
              title: 'Aan Converter',
              body: `${successCount} file${successCount === 1 ? '' : 's'} converted successfully.`,
            });
          }
        } catch {
          // Notifications not available in this environment — silently ignore.
        }
      })();
    }

    prevActiveRef.current = activeCount;
  }, [jobs, notificationsEnabled]);
}
