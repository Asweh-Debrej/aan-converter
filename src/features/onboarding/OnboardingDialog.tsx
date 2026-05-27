import { useEffect, useState } from 'react';

import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { useSettingsStore } from '@/stores/settings-store';

const STEPS = [
  {
    title: 'Welcome to Aan Converter',
    body: 'Convert images, videos, and audio entirely on your device. Nothing is uploaded.',
  },
  {
    title: 'How it works',
    body: 'Pick a preset on the left, then drop files anywhere in the window. The queue runs in parallel automatically.',
  },
  {
    title: 'Broad format support',
    body: 'Supports PNG, JPEG, WebP, AVIF, GIF, TIFF, BMP, ICO, SVG (rasterise), JPEG XL, and RAW camera files (CR2, NEF, ARW, DNG, and more). HEIC/HEIF photos from iPhones are also supported.',
  },
  {
    title: 'FFmpeg sidecar',
    body: 'Video and audio conversions need the FFmpeg sidecar. Run `pnpm fetch-binaries` once before building.',
  },
];

export function OnboardingDialog() {
  const onboarded = useSettingsStore((s) => s.onboarded);
  const setOnboarded = useSettingsStore((s) => s.setOnboarded);
  const [open, setOpen] = useState(false);
  const [step, setStep] = useState(0);

  useEffect(() => {
    if (!onboarded) setOpen(true);
  }, [onboarded]);

  const close = async () => {
    await setOnboarded(true);
    setOpen(false);
  };

  const current = STEPS[step] ?? STEPS[0]!;

  return (
    <Dialog open={open} onOpenChange={(v) => !v && void close()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{current.title}</DialogTitle>
          <DialogDescription>{current.body}</DialogDescription>
        </DialogHeader>
        <div className="flex justify-center gap-1 pt-2" aria-hidden="true">
          {STEPS.map((_, i) => (
            <span
              key={i}
              className={`h-1.5 w-6 rounded-full ${i === step ? 'bg-primary' : 'bg-border'}`}
            />
          ))}
        </div>
        <DialogFooter>
          <Button variant="ghost" onClick={() => void close()}>
            Skip
          </Button>
          {step < STEPS.length - 1 ? (
            <Button onClick={() => setStep((s) => s + 1)}>Next</Button>
          ) : (
            <Button onClick={() => void close()}>Get started</Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
