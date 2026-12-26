import {
  Activity,
  AppWindow,
  Globe,
  LayoutDashboard,
  Moon,
  Settings,
  Sparkles,
  Sun,
  Timer,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

export type NavSection =
  | "dashboard"
  | "activity"
  | "focus"
  | "websites"
  | "applications"
  | "character"
  | "settings";

const NAV_ITEMS: Array<{
  id: NavSection;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
}> = [
  { id: "dashboard", label: "Dashboard", icon: LayoutDashboard },
  { id: "activity", label: "Activity", icon: Activity },
  { id: "focus", label: "Focus", icon: Timer },
  { id: "websites", label: "Websites", icon: Globe },
  { id: "applications", label: "Applications", icon: AppWindow },
  { id: "character", label: "Character", icon: Sparkles },
  { id: "settings", label: "Settings", icon: Settings },
];

interface SidebarProps {
  activeSection: NavSection;
  onSelectSection: (section: NavSection) => void;
  isDark: boolean;
  onToggleTheme: () => void;
}

export function Sidebar({
  activeSection,
  onSelectSection,
  isDark,
  onToggleTheme,
}: SidebarProps) {
  return (
    <aside className="flex w-60 flex-col border-r bg-card/70 p-4">
      <div className="mb-6 flex items-center justify-between px-2">
        <div className="flex items-center gap-2.5">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-primary text-sm font-bold text-primary-foreground shadow-sm">
            T
          </div>
          <div>
            <p className="text-sm font-semibold leading-none">Tabbit</p>
            <p className="text-xs text-muted-foreground">Focus Companion</p>
          </div>
        </div>
        <Button
          variant="ghost"
          size="icon"
          aria-label="Toggle theme"
          onClick={onToggleTheme}
        >
          {isDark ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
        </Button>
      </div>

      <nav className="flex flex-1 flex-col gap-1" aria-label="Main navigation">
        {NAV_ITEMS.map(({ id, label, icon: Icon }) => {
          const isActive = activeSection === id;
          return (
            <button
              key={id}
              type="button"
              onClick={() => onSelectSection(id)}
              className={cn(
                "flex items-center gap-3 rounded-lg px-3 py-2 text-sm font-medium transition-colors",
                isActive
                  ? "bg-primary/15 text-primary"
                  : "text-muted-foreground hover:bg-secondary hover:text-foreground"
              )}
            >
              <Icon className="h-4 w-4" />
              <span>{label}</span>
            </button>
          );
        })}
      </nav>
    </aside>
  );
}
