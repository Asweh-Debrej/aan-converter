import { useEffect, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { CheckCircle, ExternalLink, Folder, Keyboard, Loader2, XCircle } from 'lucide-react';
import { toast } from 'sonner';

import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { Separator } from '@/components/ui/separator';
import { Switch } from '@/components/ui/switch';
import { tauri } from '@/lib/tauri';
import type { SystemToolStatus } from '@/lib/types';
import type { Theme } from '@/lib/theme';
import { useSettingsStore } from '@/stores/settings-store';

const THEMES: Theme[] = ['system', 'light', 'dark'];

/** Available history retention options: null = keep forever. */
const RETENTION_OPTIONS: { label: string; days: number | null }[] = [
  { label: 'Forever', days: null },
  { label: '7 days', days: 7 },
  { label: '30 days', days: 30 },
  { label: '90 days', days: 90 },
];

type FfmpegStatus = 'idle' | 'checking' | 'ok' | 'error';
type PandocStatus = 'idle' | 'checking' | 'ok' | 'error';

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
  const historyRetentionDays = useSettingsStore((s) => s.historyRetentionDays);
  const setHistoryRetentionDays = useSettingsStore((s) => s.setHistoryRetentionDays);

  const [busy, setBusy] = useState(false);
  const [ffmpegStatus, setFfmpegStatus] = useState<FfmpegStatus>('idle');
  const [ffmpegVersion, setFfmpegVersion] = useState<string | null>(null);
  const [pandocStatus, setPandocStatus] = useState<PandocStatus>('idle');
  const [pandocVersion, setPandocVersion] = useState<string | null>(null);
  const [systemTools, setSystemTools] = useState<SystemToolStatus[] | null>(null);
  const [systemToolsLoading, setSystemToolsLoading] = useState(false);

  useEffect(() => {
    void useSettingsStore.getState().hydrate();
    void checkSystemTools();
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

  async function checkPandoc() {
    setPandocStatus('checking');
    try {
      const v = await tauri.checkPandocVersion();
      setPandocVersion(v);
      setPandocStatus('ok');
    } catch (e) {
      setPandocVersion(String(e));
      setPandocStatus('error');
    }
  }

  async function checkSystemTools() {
    setSystemToolsLoading(true);
    try {
      const tools = await tauri.checkSystemTools();
      setSystemTools(tools);
    } catch (e) {
      toast.error(`System tools check failed: ${String(e)}`);
    } finally {
      setSystemToolsLoading(false);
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

        {/* Pandoc sidecar status */}
        <section>
          <div className="flex items-center justify-between">
            <div>
              <Label>Pandoc sidecar</Label>
              <p className="text-xs text-muted-foreground">
                Required for document conversion (Markdown, DOCX, HTML, EPUB, etc.).
              </p>
            </div>
            <Button
              variant="outline"
              size="sm"
              disabled={pandocStatus === 'checking'}
              onClick={() => void checkPandoc()}
            >
              {pandocStatus === 'checking' ? (
                <Loader2 className="mr-2 h-4 w-4 animate-spin" />
              ) : null}
              Check
            </Button>
          </div>
          {pandocStatus !== 'idle' && (
            <div className="mt-2 flex items-center gap-2 rounded-md border p-3 text-sm">
              {pandocStatus === 'checking' && (
                <Loader2 className="h-4 w-4 animate-spin text-muted-foreground" />
              )}
              {pandocStatus === 'ok' && (
                <CheckCircle className="h-4 w-4 shrink-0 text-green-500" />
              )}
              {pandocStatus === 'error' && (
                <XCircle className="h-4 w-4 shrink-0 text-destructive" />
              )}
              <span className="truncate text-muted-foreground">{pandocVersion ?? 'Checking...'}</span>
            </div>
          )}
        </section>

        <Separator />

        {/* Optional system tools */}
        <section>
          <div className="flex items-center justify-between">
            <div>
              <Label>Optional system tools</Label>
              <p className="text-xs text-muted-foreground">
                Install these to unlock additional conversion presets.
              </p>
            </div>
            <Button
              variant="outline"
              size="sm"
              disabled={systemToolsLoading}
              onClick={() => void checkSystemTools()}
            >
              {systemToolsLoading ? <Loader2 className="mr-2 h-4 w-4 animate-spin" /> : null}
              Recheck
            </Button>
          </div>
          {systemToolsLoading && !systemTools && (
            <div className="mt-2 flex items-center gap-2 text-sm text-muted-foreground">
              <Loader2 className="h-4 w-4 animate-spin" />
              Checking...
            </div>
          )}
          {systemTools && (
            <div className="mt-3 divide-y rounded-md border">
              {systemTools.map((tool) => (
                <div key={tool.key} className="flex items-center justify-between gap-3 px-3 py-2.5">
                  <div className="flex items-center gap-2 min-w-0">
                    {tool.available ? (
                      <CheckCircle className="h-4 w-4 shrink-0 text-green-500" aria-label="Available" />
                    ) : (
                      <XCircle className="h-4 w-4 shrink-0 text-destructive" aria-label="Not found" />
                    )}
                    <div className="min-w-0">
                      <p className="text-sm font-medium">{tool.name}</p>
                      <p className="truncate text-xs text-muted-foreground">
                        {tool.available && tool.path ? tool.path : tool.description}
                      </p>
                    </div>
                  </div>
                  {!tool.available && (
                    <Button
                      variant="outline"
                      size="sm"
                      className="shrink-0"
                      onClick={() => void tauri.openFile(tool.installUrl)}
                    >
                      <ExternalLink className="mr-1.5 h-3.5 w-3.5" aria-hidden="true" />
                      Install
                    </Button>
                  )}
                </div>
              ))}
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

        <Separator />

        {/* Phase 18: History retention */}
        <section>
          <Label>Job history retention</Label>
          <p className="text-xs text-muted-foreground">
            Finished jobs older than the selected period are removed automatically
            on the next app launch.
          </p>
          <div className="mt-2 flex gap-1" role="radiogroup" aria-label="History retention">
            {RETENTION_OPTIONS.map(({ label, days }) => {
              const active = historyRetentionDays === days;
              return (
                <Button
                  key={label}
                  size="sm"
                  variant={active ? 'default' : 'outline'}
                  role="radio"
                  aria-checked={active}
                  onClick={() => void setHistoryRetentionDays(days)}
                >
                  {label}
                </Button>
              );
            })}
          </div>
        </section>

        <Separator />

        {/* Phase 19: Keyboard shortcuts reference */}
        <section>
          <div className="flex items-center gap-2">
            <Keyboard className="h-4 w-4 text-muted-foreground" aria-hidden="true" />
            <Label>Keyboard shortcuts</Label>
          </div>
          <p className="mb-3 text-xs text-muted-foreground">
            These shortcuts work even when the app window is not focused.
          </p>
          <table className="w-full text-sm" aria-label="Keyboard shortcuts">
            <tbody className="divide-y">
              <tr>
                <td className="py-1.5 pr-4 text-muted-foreground">Open file picker</td>
                <td className="py-1.5">
                  <kbd className="rounded border bg-muted px-1.5 py-0.5 text-xs font-mono">
                    Ctrl+Shift+O
                  </kbd>
                </td>
              </tr>
            </tbody>
          </table>
        </section>
      </div>
    </div>
  );
}
