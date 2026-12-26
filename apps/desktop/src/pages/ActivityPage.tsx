import type {
  ActivityLogEntry,
  AnalyticsOverview,
  LiveActivityStatus,
} from "@tabbit/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

interface ActivityPageProps {
  analytics: AnalyticsOverview | null;
  periodDays: 1 | 7;
  onChangePeriod: (days: 1 | 7) => void;
  logs: ActivityLogEntry[];
  liveStatus: LiveActivityStatus | null;
}

function formatDuration(seconds: number): string {
  if (seconds < 60) return `${seconds}s`;
  const mins = Math.floor(seconds / 60);
  const hrs = Math.floor(mins / 60);
  const remMins = mins % 60;
  return hrs > 0 ? `${hrs}h ${remMins}m` : `${mins}m`;
}

export function ActivityPage({
  analytics,
  periodDays,
  onChangePeriod,
  logs,
  liveStatus,
}: ActivityPageProps) {
  const topApps = analytics?.topApplications ?? [];
  const maxAppSeconds = topApps[0]?.totalSeconds || 1;

  const topSites = analytics?.topDistractingWebsites ?? [];
  const maxSiteSeconds = topSites[0]?.totalSeconds || 1;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">
            Activity &amp; Analytics
          </h1>
          <p className="text-sm text-muted-foreground">
            Daily and weekly screen-time trends, top apps, and distracting websites.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button
            type="button"
            size="sm"
            variant={periodDays === 1 ? "default" : "outline"}
            onClick={() => onChangePeriod(1)}
          >
            Today
          </Button>
          <Button
            type="button"
            size="sm"
            variant={periodDays === 7 ? "default" : "outline"}
            onClick={() => onChangePeriod(7)}
          >
            Last 7 Days
          </Button>

          <div className="rounded-full border bg-card px-3 py-1 text-xs text-muted-foreground">
            {liveStatus?.monitoringEnabled ? (
              liveStatus.isIdle ? (
                <span>Idle ({liveStatus.idleSeconds}s)</span>
              ) : (
                <span>
                  Active:{" "}
                  <strong className="text-foreground">
                    {liveStatus.currentAppName ?? "Detecting..."}
                  </strong>
                </span>
              )
            ) : (
              <span>Monitoring paused</span>
            )}
          </div>
        </div>
      </div>

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <Card>
          <CardHeader>
            <CardTitle>Daily Screen Time</CardTitle>
          </CardHeader>
          <CardContent>
            <p className="text-2xl font-semibold">
              {formatDuration(analytics?.dailyScreenTimeSeconds ?? 0)}
            </p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Weekly Screen Time</CardTitle>
          </CardHeader>
          <CardContent>
            <p className="text-2xl font-semibold">
              {formatDuration(analytics?.weeklyScreenTimeSeconds ?? 0)}
            </p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Total Focus Time</CardTitle>
          </CardHeader>
          <CardContent>
            <p className="text-2xl font-semibold">
              {analytics?.streaks.totalFocusMinutes ?? 0}m
            </p>
            <p className="text-xs text-muted-foreground">
              {analytics?.streaks.totalCompletedFocus ?? 0} completed sessions
            </p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Completed Breaks</CardTitle>
          </CardHeader>
          <CardContent>
            <p className="text-2xl font-semibold">
              {analytics?.streaks.totalCompletedBreaks ?? 0}
            </p>
            <p className="text-xs text-muted-foreground">
              Streak: {analytics?.streaks.currentStreakDays ?? 0}d (best{" "}
              {analytics?.streaks.longestStreakDays ?? 0}d)
            </p>
          </CardContent>
        </Card>
      </div>

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>
              Most-Used Applications ({periodDays === 1 ? "Today" : "7 Days"})
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-3">
            {topApps.length === 0 ? (
              <p className="text-sm text-muted-foreground">
                No active application usage recorded in this period.
              </p>
            ) : (
              topApps.map((app) => (
                <div key={app.identifier} className="space-y-1">
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-medium">
                      {app.name}{" "}
                      <span className="capitalize text-muted-foreground">
                        ({app.category})
                      </span>
                    </span>
                    <span className="text-muted-foreground">
                      {formatDuration(app.totalSeconds)}
                    </span>
                  </div>
                  <div className="h-2 w-full overflow-hidden rounded-full bg-secondary">
                    <div
                      className="h-full bg-primary transition-all"
                      style={{
                        width: `${Math.max(4, (app.totalSeconds / maxAppSeconds) * 100)}%`,
                      }}
                    />
                  </div>
                </div>
              ))
            )}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>
              Most-Visited Distracting Websites (
              {periodDays === 1 ? "Today" : "7 Days"})
            </CardTitle>
          </CardHeader>
          <CardContent className="space-y-3">
            {topSites.length === 0 ? (
              <p className="text-sm text-muted-foreground">
                No distracting website usage recorded in this period.
              </p>
            ) : (
              topSites.map((site) => (
                <div key={site.identifier} className="space-y-1">
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-medium">
                      {site.name}{" "}
                      <span className="capitalize text-muted-foreground">
                        ({site.category.replace("_", " ")})
                      </span>
                    </span>
                    <span className="text-muted-foreground">
                      {formatDuration(site.totalSeconds)}
                    </span>
                  </div>
                  <div className="h-2 w-full overflow-hidden rounded-full bg-secondary">
                    <div
                      className="h-full bg-amber-500 transition-all"
                      style={{
                        width: `${Math.max(4, (site.totalSeconds / maxSiteSeconds) * 100)}%`,
                      }}
                    />
                  </div>
                </div>
              ))
            )}
          </CardContent>
        </Card>

        <Card className="lg:col-span-2">
          <CardHeader>
            <CardTitle>Recent Timeline</CardTitle>
          </CardHeader>
          <CardContent>
            {logs.length === 0 ? (
              <p className="text-sm text-muted-foreground">
                No activity segments logged yet.
              </p>
            ) : (
              <div className="max-h-80 space-y-2 overflow-y-auto pr-1">
                {logs.map((entry) => (
                  <div
                    key={entry.id}
                    className="flex items-center justify-between rounded-lg border px-3 py-2 text-xs"
                  >
                    <div>
                      <p className="font-medium">
                        {entry.targetName}{" "}
                        {entry.isIdle ? (
                          <span className="rounded bg-muted px-1.5 py-0.5 text-[10px] text-muted-foreground">
                            Idle
                          </span>
                        ) : null}
                      </p>
                      <p className="text-[11px] text-muted-foreground">
                        {new Date(entry.startedAt).toLocaleTimeString()} ·{" "}
                        <span className="capitalize">{entry.category}</span>
                      </p>
                    </div>
                    <span className="font-medium">
                      {formatDuration(entry.durationSeconds)}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
