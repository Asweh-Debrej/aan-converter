import { useEffect, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { CheckCircle, Folder, Loader2, XCircle } from 'lucide-react';
import { toast } from 'sonner';

import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Separator } from '@/components/ui/separator';
import { Switch } from '@/components/ui/switch';
import { tauri } from '@/lib/tauri';
import type { Theme } from '@/lib/theme';
import { useSettingsStore } from '@/stores/settings-store';

const THEMES: Theme[] = ['system', 'light', 'dark'];

type FfmpegStatus = 'idle' | 'checking' | 'ok' | 'error';

export function SettingsPage() {
  const theme = useSettingsStore((s) => s.theme);
  const setTheme = useSettingsStore((s) => s.setTheme);
  const defaultOutputDir = useSettingsStore((s) => s.defaultOutputDir);
  const setDefaultOutputDir = useSettingsStore((s) => s.setDefaultOutputDir);
  const onboarded = useSettingsStore((s) => s.onboarded);
  const setOnboarded = useSettingsStore((s) => s.setOnboarded);
  const notificationsEnabled = useSettingsStore((s) => s.notificationsEnabled);
  const setNotificationsEnabled = useSettingsStore((s) => s.setNotificationsEnabled);
  const maxConcurrency = useSettingsStore((s) => s.maxConcurrency);
  const setMaxConcurrency = useSettingsStore((s) => s.setMaxConcurrency);

  const [busy, setBusy] = useState(false);
  const [ffmpegStatus, setFfmpegStatus] = useState<FfmpegStatus>('idle');
  const [ffmpegVersion, setFfmpegVersion] = useState<string | null>(null);

  useEffect(() => {
    void useSettingsStore.getState().hydrate();
  }, []);

  async function checkFfmpeg() {
    setFfmpegStatus('checking');
    try {
      const v = await tauri.checkFfmpegVersion();
      setFfmpegVersion(v);
      setFfmpegStatus('ok');
    } catch (e) {
      setFfmpegVersion(String(e));
      setFfmpegStatus('error');
    }
  }

  return (
    <div className="flex-1 overflow-auto">
      <div className="mx-auto flex max-w-2xl flex-col gap-6 p-8">
        <header>
          <h1 className="text-xl font-semibold">Settings</h1>
          <p className="text-sm text-muted-foreground">Preferences are stored locally.</p>
        </header>

        {/* Theme */}
        <section className="flex items-center justify-between">
          <div>
            <Label>Theme</Label>
            <p className="text-xs text-muted-foreground">Follow your OS or pick light / dark.</p>
          </div>
          <div className="flex gap-1" role="radiogroup" aria-label="Theme">
            {THEMES.map((t) => (
              <Button
                key={t}
                size="sm"
                variant={theme === t ? 'default' : 'outline'}
                onClick={() => void setTheme(t)}
                role="radio"
                aria-checked={theme === t}
              >
                {t}
              </Button>
            ))}
          </div>
        </section>

        <Separator />

        {/* Default output folder */}
        <section>
          <Label>Default output folder</Label>
          <p className="text-xs text-muted-foreground">
            New jobs save here unless you pick another location at submission.
          </p>
          <div className="mt-2 flex items-center gap-2">
            <div className="flex-1 truncate rounded-md border bg-card px-3 py-2 text-sm">
              {defaultOutputDir || <span className="text-muted-foreground">Same folder as input</span>}
            </div>
            <Button
              variant="outline"
              size="sm"
              disabled={busy}
              onClick={() => {
                void (async () => {
                  setBusy(true);
                  try {
                    const result = await open({ directory: true, multiple: false });
                    if (typeof result === 'string') {
                      await setDefaultOutputDir(result);
                      toast.success('Default output folder updated');
                    }
                  } finally {
                    setBusy(false);
                  }
                })();
              }}
            >
              <Folder className="mr-2 h-4 w-4" /> Choose…
            </Button>
            <Button
              size="sm"
              variant="ghost"
              disabled={busy || !defaultOutputDir}
              onClick={() => {
                void setDefaultOutputDir(null);
              }}
            >
              Clear
            </Button>
          </div>
        </section>

        <Separator />

        {/* Concurrency */}
        <section>
          <div className="flex items-center justify-between">
            <div>
              <Label>Parallel jobs</Label>
              <p className="text-xs text-muted-foreground">
                Maximum conversions running at once. Takes effect on next launch.
              </p>
            </div>
            <span className="text-sm font-medium tabular-nums">{maxConcurrency}</span>
          </div>
          <input
            type="range"
            min={1}
            max={16}
            value={maxConcurrency}
            onChange={(e) => void setMaxConcurrency(Number(e.target.value))}
            aria-label="Parallel jobs"
            className="mt-2 h-2 w-full cursor-pointer accent-primary"
          />
          <div className="mt-1 flex justify-between text-[10px] text-muted-foreground">
            <span>1 (sequential)</span>
            <span>16 (max)</span>
          </div>
        </section>

        <Separator />

        {/* Notifications */}
        <section className="flex items-center justify-between">
          <div>
            <Label>Completion notifications</Label>
            <p className="text-xs text-muted-foreground">
              Show a desktop notification when a batch of jobs finishes.
            </p>
          </div>
          <Switch
            checked={notificationsEnabled}
            onCheckedChange={(v) => void setNotificationsEnabled(v)}
            aria-label="Enable completion notifications"
          />
        </section>

        <Separator />

        {/* FFmpeg sidecar status */}
        <section>
          <div className="flex items-center justify-between">
            <div>
              <Label>FFmpeg sidecar</Label>
              <p className="text-xs text-muted-foreground">
                Required for video and audio conversion.
              </p>
            </div>
            <Button
              variant="outline"
              size="sm"
              disabled={ffmpegStatus === 'checking'}
              onClick={() => void checkFfmpeg()}
            >
              {ffmpegStatus === 'checking' ? (
                <Loader2 className="mr-2 h-4 w-4 animate-spin" />
              ) : null}
              Check
            </Button>
          </div>
          {ffmpegStatus !== 'idle' && (
            <div className="mt-2 flex items-center gap-2 rounded-md border p-3 text-sm">
              {ffmpegStatus === 'checking' && (
                <Loader2 className="h-4 w-4 animate-spin text-muted-foreground" />
              )}
              {ffmpegStatus === 'ok' && (
                <CheckCircle className="h-4 w-4 shrink-0 text-green-500" />
              )}
              {ffmpegStatus === 'error' && (
                <XCircle className="h-4 w-4 shrink-0 text-destructive" />
              )}
              <span className="truncate text-muted-foreground">{ffmpegVersion ?? 'Checking…'}</span>
            </div>
          )}
        </section>

        <Separator />

        {/* Onboarding reset */}
        <section className="flex items-center justify-between">
          <div>
            <Label>Show onboarding next launch</Label>
            <p className="text-xs text-muted-foreground">Re-display the welcome guide.</p>
          </div>
          <Switch
            checked={!onboarded}
            onCheckedChange={(v) => void setOnboarded(!v)}
            aria-label="Show onboarding next launch"
          />
        </section>
      </div>
    </div>
  );
}
