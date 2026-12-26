import { useState } from "react";
import type { ApplicationRecord, ProductivityCategory } from "@tabbit/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { cn } from "@/lib/utils";

interface ApplicationsPageProps {
  applications: ApplicationRecord[];
  onUpdateApp: (
    id: number,
    category: ProductivityCategory,
    dailyLimitSeconds: number | null,
    isEnabled: boolean
  ) => Promise<void>;
}

const CATEGORIES: ProductivityCategory[] = [
  "productive",
  "neutral",
  "distracting",
];

function formatMinutesOrSeconds(seconds: number): string {
  if (seconds < 60) return `${seconds}s`;
  const mins = Math.floor(seconds / 60);
  const hrs = Math.floor(mins / 60);
  const remMins = mins % 60;
  return hrs > 0 ? `${hrs}h ${remMins}m` : `${mins}m`;
}

export function ApplicationsPage({
  applications,
  onUpdateApp,
}: ApplicationsPageProps) {
  const [search, setSearch] = useState("");
  const [limitDrafts, setLimitDrafts] = useState<Record<number, string>>({});

  const filtered = applications.filter((app) => {
    const query = search.trim().toLowerCase();
    if (!query) return true;
    return (
      app.appName.toLowerCase().includes(query) ||
      app.executableIdentifier.toLowerCase().includes(query)
    );
  });

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Applications</h1>
          <p className="text-sm text-muted-foreground">
            Categorize detected desktop apps and configure daily usage limits.
          </p>
        </div>
        <input
          type="search"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          placeholder="Filter applications..."
          className="h-9 w-64 rounded-lg border border-input bg-card px-3 text-sm outline-none focus:ring-2 focus:ring-ring"
        />
      </div>

      {filtered.length === 0 ? (
        <Card>
          <CardContent className="py-8 text-center text-sm text-muted-foreground">
            No applications detected yet. Switch to other desktop apps while monitoring is active to track them automatically.
          </CardContent>
        </Card>
      ) : (
        <div className="space-y-3">
          {filtered.map((app) => {
            const draftMinutes =
              limitDrafts[app.id] ??
              (app.dailyLimitSeconds
                ? String(Math.round(app.dailyLimitSeconds / 60))
                : "");
            const limitPct =
              app.dailyLimitSeconds && app.dailyLimitSeconds > 0
                ? Math.min(100, (app.todaySeconds / app.dailyLimitSeconds) * 100)
                : null;

            return (
              <Card key={app.id}>
                <CardHeader className="pb-2">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div>
                      <CardTitle className="text-base font-semibold text-foreground">
                        {app.appName}
                      </CardTitle>
                      <p className="text-xs text-muted-foreground">
                        {app.executableIdentifier} · Today:{" "}
                        <span className="font-medium text-foreground">
                          {formatMinutesOrSeconds(app.todaySeconds)}
                        </span>
                        {app.dailyLimitSeconds
                          ? ` / ${formatMinutesOrSeconds(app.dailyLimitSeconds)} limit`
                          : ""}
                      </p>
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                      {CATEGORIES.map((category) => (
                        <Button
                          key={category}
                          type="button"
                          size="sm"
                          variant={
                            app.category === category ? "default" : "outline"
                          }
                          className="capitalize"
                          onClick={() =>
                            onUpdateApp(
                              app.id,
                              category,
                              app.dailyLimitSeconds,
                              app.isEnabled
                            )
                          }
                        >
                          {category}
                        </Button>
                      ))}

                      <Button
                        type="button"
                        size="sm"
                        variant={app.isEnabled ? "secondary" : "outline"}
                        onClick={() =>
                          onUpdateApp(
                            app.id,
                            app.category,
                            app.dailyLimitSeconds,
                            !app.isEnabled
                          )
                        }
                      >
                        {app.isEnabled ? "Tracked" : "Ignored"}
                      </Button>
                    </div>
                  </div>
                </CardHeader>

                <CardContent className="space-y-3">
                  <div className="flex flex-wrap items-center gap-2 text-xs">
                    <label
                      htmlFor={`limit-${app.id}`}
                      className="text-muted-foreground"
                    >
                      Daily limit (minutes):
                    </label>
                    <input
                      id={`limit-${app.id}`}
                      type="number"
                      min={1}
                      max={1440}
                      value={draftMinutes}
                      onChange={(e) =>
                        setLimitDrafts((prev) => ({
                          ...prev,
                          [app.id]: e.target.value,
                        }))
                      }
                      placeholder="None"
                      className="h-8 w-24 rounded-md border border-input bg-background px-2 text-xs outline-none focus:ring-2 focus:ring-ring"
                    />
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      onClick={() => {
                        const parsed = Number(draftMinutes);
                        if (!Number.isFinite(parsed) || parsed <= 0) return;
                        onUpdateApp(
                          app.id,
                          app.category,
                          Math.round(parsed * 60),
                          app.isEnabled
                        );
                      }}
                    >
                      Set Limit
                    </Button>
                    {app.dailyLimitSeconds !== null ? (
                      <Button
                        type="button"
                        size="sm"
                        variant="ghost"
                        onClick={() => {
                          setLimitDrafts((prev) => ({
                            ...prev,
                            [app.id]: "",
                          }));
                          onUpdateApp(app.id, app.category, null, app.isEnabled);
                        }}
                      >
                        Clear
                      </Button>
                    ) : null}
                  </div>

                  {limitPct !== null ? (
                    <div className="h-2 w-full overflow-hidden rounded-full bg-secondary">
                      <div
                        className={cn(
                          "h-full transition-all",
                          limitPct >= 100
                            ? "bg-red-500"
                            : limitPct >= 80
                              ? "bg-amber-500"
                              : "bg-primary"
                        )}
                        style={{ width: `${limitPct}%` }}
                      />
                    </div>
                  ) : null}
                </CardContent>
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}
