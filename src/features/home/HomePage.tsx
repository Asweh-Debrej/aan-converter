import { useEffect } from 'react';

import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from '@/components/ui/resizable';
import { DropZone } from '@/features/intake/DropZone';
import { PresetList } from '@/features/presets/PresetList';
import { QueueView } from '@/features/queue/QueueView';
import { OnboardingDialog } from '@/features/onboarding/OnboardingDialog';
import { useCompletionNotification } from '@/hooks/useCompletionNotification';
import { useQueueStore } from '@/stores/queue-store';
import { usePresetsStore } from '@/stores/presets-store';

export function HomePage() {
  const subscribe = useQueueStore((s) => s.subscribe);
  const unsubscribe = useQueueStore((s) => s.unsubscribe);
  const hydrate = useQueueStore((s) => s.hydrate);
  const loadPresets = usePresetsStore((s) => s.loadPresets);

  useEffect(() => {
    void hydrate();
    void subscribe();
    void loadPresets();
    return () => unsubscribe();
  }, [hydrate, subscribe, unsubscribe, loadPresets]);

  // Desktop notification when a batch completes.
  useCompletionNotification();

  return (
    <>
      <OnboardingDialog />
      <ResizablePanelGroup direction="horizontal" className="flex-1">
        <ResizablePanel defaultSize={28} minSize={20}>
          <PresetList />
        </ResizablePanel>
        <ResizableHandle />
        <ResizablePanel defaultSize={72} minSize={50}>
          <ResizablePanelGroup direction="vertical">
            <ResizablePanel defaultSize={45} minSize={25}>
              <DropZone />
            </ResizablePanel>
            <ResizableHandle />
            <ResizablePanel defaultSize={55} minSize={30}>
              <QueueView />
            </ResizablePanel>
          </ResizablePanelGroup>
        </ResizablePanel>
      </ResizablePanelGroup>
    </>
  );
}
