import { motion } from "framer-motion";
import type {
  AnalyticsOverview,
  CompanionSettings,
  DashboardSummary,
  FocusTimerSnapshot,
} from "@tabbit/types";
import type { BackendHealth } from "@/services/tauriClient";
import { formatTimerClock } from "@/pages/FocusPage";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

interface DashboardPageProps {
  summary: DashboardSummary | null;
  analytics: AnalyticsOverview | null;
  health: BackendHealth | null;
  companionSettings: CompanionSettings;
  focusTimer: FocusTimerSnapshot;
  onToggleCompanion: () => void;
  onOpenCharacterPage: () => void;
  onOpenFocusPage: () => void;
}

function formatDuration(seconds: number): string {
  const hrs = Math.floor(seconds / 3600);
  const mins = Math.floor((seconds % 3600) / 60);
  if (hrs > 0) return `${hrs}h ${mins}m`;
  return `${mins}m`;
}

export function DashboardPage({
  summary,
  analytics,
  health,
  companionSettings,
  focusTimer,
  onToggleCompanion,
  onOpenCharacterPage,
  onOpenFocusPage,
}: DashboardPageProps) {
  const screenTime = formatDuration(summary?.dailyScreenTimeSeconds ?? 0);
  const distractingApps = formatDuration(summary?.distractingAppSeconds ?? 0);
  const distractingWeb = formatDuration(summary?.distractingWebsiteSeconds ?? 0);

  const isBreak =
    focusTimer.mode === "short_break" || focusTimer.mode === "long_break";
  const timerStatusLabel =
    focusTimer.mode === "idle"
      ? "No active session"
      : isBreak
        ? `${focusTimer.mode === "long_break" ? "Long" : "Short"} break (${focusTimer.status})`
        : `Focusing (${focusTimer.status})`;

  const trends = analytics?.dailyTrends ?? [];
  const maxTrendSeconds = Math.max(
    1,
    ...trends.map((d) => d.appSeconds + d.websiteSeconds)
  );

  return (
    <motion.div
      initial={{ opacity: 0, y: 6 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.2 }}
      className="space-y-6"
    >
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Dashboard</h1>
          <p className="text-sm text-muted-foreground">
            Your daily screen-time overview and companion status.
          </p>
        </div>
        <div className="rounded-full border bg-card px-3 py-1 text-xs text-muted-foreground">
          Backend:{" "}
          <span className="font-medium text-foreground">
            {health ? `${health.status} (${health.platform})` : "connecting..."}
          </span>
          {health?.databaseConnected ? " · SQLite ready" : ""}
        </div>
      </div>

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <Card>
          <CardHeader>
            <CardTitle>Daily Screen Time</CardTitle>
          </CardHeader>
          <CardContent>
            <p className="text-2xl font-semibold">{screenTime}</p>
            <p className="text-xs text-muted-foreground">
              Weekly: {formatDuration(analytics?.weeklyScreenTimeSeconds ?? 0)}
            </p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Distracting Apps</CardTitle>
          </CardHeader>
          <CardContent>
            <p className="text-2xl font-semibold">{distractingApps}</p>
            <p className="text-xs text-muted-foreground">Desktop limit tracking</p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Distracting Websites</CardTitle>
          </CardHeader>
          <CardContent>
            <p className="text-2xl font-semibold">{distractingWeb}</p>
            <p className="text-xs text-muted-foreground">Browser extension events</p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Focus Sessions</CardTitle>
          </CardHeader>
          <CardContent>
            <p className="text-2xl font-semibold">
              {summary?.focusCompletedToday ?? 0}
            </p>
            <p className="text-xs text-muted-foreground">
              {summary?.breaksCompletedToday ?? 0} breaks ·{" "}
              {analytics?.streaks.currentStreakDays ?? 0}d streak
            </p>
          </CardContent>
        </Card>
      </div>

      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Current Focus &amp; Break Status</CardTitle>
          </CardHeader>
          <CardContent className="flex flex-wrap items-center justify-between gap-4">
            <div>
              <p className="font-mono text-2xl font-semibold">
                {formatTimerClock(focusTimer.remainingSeconds)}
              </p>
              <p className="text-xs text-muted-foreground">{timerStatusLabel}</p>
            </div>
            <Button size="sm" variant="outline" onClick={onOpenFocusPage}>
              Open Timer
            </Button>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Companion Status</CardTitle>
          </CardHeader>
          <CardContent className="flex flex-wrap items-center justify-between gap-4">
            <div className="space-y-1">
              <p className="text-lg font-medium">
                {summary?.character.name ?? "Tabbit"}{" "}
                <span className="rounded-md bg-accent px-2 py-0.5 text-xs font-semibold text-accent-foreground">
                  {summary?.character.state ?? "IDLE"}
                </span>
              </p>
              <p className="text-sm text-muted-foreground">
                {summary?.character.message ?? "Ready to help you focus today!"}
              </p>
            </div>
            <div className="flex flex-wrap items-center gap-3">
              <div className="text-right text-sm">
                <p className="font-medium">
                  Level {summary?.character.level ?? 1}
                </p>
                <p className="text-xs text-muted-foreground">
                  {summary?.character.experience ?? 0} XP
                </p>
              </div>
              <Button variant="outline" size="sm" onClick={onToggleCompanion}>
                {companionSettings.visible ? "Hide Floating" : "Show Floating"}
              </Button>
              <Button size="sm" onClick={onOpenCharacterPage}>
                Customize
              </Button>
            </div>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <CardTitle>7-Day Screen Time &amp; Focus Trends</CardTitle>
            <span className="text-xs text-muted-foreground">
              Total focus: {analytics?.streaks.totalFocusMinutes ?? 0}m
            </span>
          </div>
        </CardHeader>
        <CardContent>
          {trends.length === 0 ? (
            <p className="text-sm text-muted-foreground">
              Usage trends will appear as activity is logged.
            </p>
          ) : (
            <div className="grid grid-cols-7 items-end gap-3 pt-2">
              {trends.map((point) => {
                const total = point.appSeconds + point.websiteSeconds;
                const barHeight = Math.max(
                  6,
                  Math.round((total / maxTrendSeconds) * 96)
                );
                const dayLabel = point.date.slice(5);
                return (
                  <div
                    key={point.date}
                    className="flex flex-col items-center gap-1.5 text-center"
                  >
                    <span className="text-[10px] text-muted-foreground">
                      {point.focusMinutes > 0 ? `${point.focusMinutes}m` : ""}
                    </span>
                    <div className="flex h-24 w-full items-end justify-center rounded-md bg-secondary/40 p-1">
                      <div
                        className="w-full max-w-[28px] rounded bg-primary transition-all"
                        style={{ height: `${barHeight}px` }}
                        title={`${point.date}: ${formatDuration(total)} active, ${point.focusMinutes}m focus`}
                      />
                    </div>
                    <span className="text-[11px] font-medium text-muted-foreground">
                      {dayLabel}
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </CardContent>
      </Card>
    </motion.div>
  );
}
