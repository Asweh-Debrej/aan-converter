import { Link, useRouterState } from '@tanstack/react-router';
import { Files, Settings as SettingsIcon, Github } from 'lucide-react';

import { Button } from '@/components/ui/button';
import { Separator } from '@/components/ui/separator';
import { TooltipProvider } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';

/**
 * App-wide shell: a thin sidebar with navigation + the main content area.
 *
 * Why not a resizable split here: the previous design had a resizable panel
 * group, but the navigation menu is fixed width and the main content fills
 * the rest. The intake area inside HomePage already has resizable panels for
 * its preset list / job queue split.
 */
export function AppShell({ children }: { children: React.ReactNode }) {
  const { location } = useRouterState();
  return (
    <TooltipProvider>
      <div className="flex h-screen w-screen overflow-hidden">
        <aside className="flex h-full w-14 flex-col items-center gap-1 border-r bg-card py-3">
          <NavLink to="/" active={location.pathname === '/'} icon={<Files className="h-5 w-5" />} label="Files" />
          <NavLink
            to="/settings"
            active={location.pathname === '/settings'}
            icon={<SettingsIcon className="h-5 w-5" />}
            label="Settings"
          />
          <div className="mt-auto flex flex-col items-center gap-1">
            <Separator />
            <Button
              size="icon"
              variant="ghost"
              aria-label="Project repository"
              asChild
            >
              <a
                href="https://github.com/"
                target="_blank"
                rel="noopener noreferrer"
                onClick={(e) => e.preventDefault()}
                title="Repository"
              >
                <Github className="h-5 w-5" />
              </a>
            </Button>
          </div>
        </aside>
        <main className="flex h-full flex-1 flex-col overflow-hidden">{children}</main>
      </div>
    </TooltipProvider>
  );
}

function NavLink({
  to,
  active,
  icon,
  label,
}: {
  to: string;
  active: boolean;
  icon: React.ReactNode;
  label: string;
}) {
  return (
    <Link
      to={to}
      aria-label={label}
      aria-current={active ? 'page' : undefined}
      className={cn(
        'flex h-10 w-10 items-center justify-center rounded-md transition-colors',
        active ? 'bg-accent text-accent-foreground' : 'text-muted-foreground hover:bg-accent/60 hover:text-foreground'
      )}
    >
      {icon}
    </Link>
  );
}
