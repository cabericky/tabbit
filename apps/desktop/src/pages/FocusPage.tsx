import { useEffect, useState } from "react";
import type {
  FocusHistory,
  FocusSettings,
  FocusTimerSnapshot,
} from "@tabbit/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { cn } from "@/lib/utils";

interface FocusPageProps {
  timer: FocusTimerSnapshot;
  settings: FocusSettings;
  history: FocusHistory;
  onStartFocus: () => Promise<void>;
  onPause: () => Promise<void>;
  onResume: () => Promise<void>;
  onEnd: () => Promise<void>;
  onStartBreak: (breakType?: "short" | "long") => Promise<void>;
  onSkipBreak: () => Promise<void>;
  onUpdateSettings: (next: FocusSettings) => Promise<void>;
}

export function formatTimerClock(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds));
  const mins = Math.floor(safe / 60);
  const secs = safe % 60;
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}

function modeLabel(mode: FocusTimerSnapshot["mode"]): string {
  switch (mode) {
    case "focus":
      return "Focus Session";
    case "short_break":
      return "Short Break";
    case "long_break":
      return "Long Break";
    default:
      return "Ready to Focus";
  }
}

export function FocusPage({
  timer,
  settings,
  history,
  onStartFocus,
  onPause,
  onResume,
  onEnd,
  onStartBreak,
  onSkipBreak,
  onUpdateSettings,
}: FocusPageProps) {
  const [draft, setDraft] = useState<FocusSettings>(settings);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  useEffect(() => {
    setDraft(settings);
  }, [settings]);

  const progressPct =
    timer.plannedSeconds > 0
      ? Math.min(
          100,
          Math.max(
            0,
            ((timer.plannedSeconds - timer.remainingSeconds) /
              timer.plannedSeconds) *
              100
          )
        )
      : 0;

  const isBreak = timer.mode === "short_break" || timer.mode === "long_break";
  const isIdle = timer.mode === "idle";

  const runAction = async (fn: () => Promise<void>) => {
    setErrorMessage(null);
    try {
      await fn();
    } catch (err) {
      setErrorMessage(err instanceof Error ? err.message : "Action failed");
    }
  };

  const handleSaveSettings = async (event: React.FormEvent) => {
    event.preventDefault();
    await runAction(() => onUpdateSettings(draft));
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Focus &amp; Breaks</h1>
        <p className="text-sm text-muted-foreground">
          Manage your focus timer, scheduled breaks, and Pomodoro cadence.
        </p>
      </div>

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <div className="flex items-center justify-between">
              <CardTitle>{modeLabel(timer.mode)}</CardTitle>
              <span className="rounded-full bg-secondary px-2.5 py-0.5 text-xs font-medium capitalize text-secondary-foreground">
                {timer.status}
              </span>
            </div>
          </CardHeader>
          <CardContent className="space-y-5">
            <div className="flex flex-col items-center justify-center rounded-xl border bg-secondary/35 py-8">
              <p
                className="font-mono text-5xl font-bold tracking-tight"
                data-testid="focus-clock"
              >
                {formatTimerClock(timer.remainingSeconds)}
              </p>
              <p className="mt-2 text-xs text-muted-foreground">
                Cycle progress: {timer.completedFocusInCycle} /{" "}
                {settings.longBreakInterval} sessions
              </p>
              <div className="mt-3 flex gap-1.5">
                {Array.from({ length: settings.longBreakInterval }).map(
                  (_, idx) => (
                    <span
                      key={idx}
                      className={cn(
                        "h-2.5 w-2.5 rounded-full",
                        idx < timer.completedFocusInCycle
                          ? "bg-primary"
                          : "bg-muted"
                      )}
                    />
                  )
                )}
              </div>
            </div>

            <div className="h-2 w-full overflow-hidden rounded-full bg-secondary">
              <div
                className="h-full bg-primary transition-all duration-500"
                style={{ width: `${progressPct}%` }}
              />
            </div>

            <div className="flex flex-wrap items-center justify-center gap-2">
              {isIdle ? (
                <>
                  <Button type="button" onClick={() => runAction(onStartFocus)}>
                    Start Focus
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    onClick={() => runAction(() => onStartBreak("short"))}
                  >
                    Short Break
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    onClick={() => runAction(() => onStartBreak("long"))}
                  >
                    Long Break
                  </Button>
                </>
              ) : (
                <>
                  {timer.status === "running" ? (
                    <Button
                      type="button"
                      variant="secondary"
                      disabled={timer.mandatoryBreakActive}
                      onClick={() => runAction(onPause)}
                    >
                      Pause
                    </Button>
                  ) : (
                    <Button type="button" onClick={() => runAction(onResume)}>
                      Resume
                    </Button>
                  )}
                  {isBreak ? (
                    <Button
                      type="button"
                      variant="outline"
                      disabled={timer.mandatoryBreakActive}
                      onClick={() => runAction(onSkipBreak)}
                    >
                      {timer.mandatoryBreakActive
                        ? "Mandatory Break Active"
                        : "Skip Break"}
                    </Button>
                  ) : (
                    <Button
                      type="button"
                      variant="outline"
                      onClick={() => runAction(onEnd)}
                    >
                      End Session
                    </Button>
                  )}
                </>
              )}
            </div>
            {errorMessage ? (
              <p className="text-center text-xs text-red-500">{errorMessage}</p>
            ) : null}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Focus &amp; Break Schedule</CardTitle>
          </CardHeader>
          <CardContent>
            <form onSubmit={handleSaveSettings} className="space-y-4">
              <div className="grid gap-3 sm:grid-cols-2">
                <label className="space-y-1 text-xs">
                  <span className="text-muted-foreground">Focus (minutes)</span>
                  <input
                    type="number"
                    min={1}
                    max={180}
                    value={draft.focusDurationMinutes}
                    onChange={(e) =>
                      setDraft((prev) => ({
                        ...prev,
                        focusDurationMinutes: Number(e.target.value) || 25,
                      }))
                    }
                    className="h-9 w-full rounded-lg border border-input bg-background px-3 text-sm"
                  />
                </label>

                <label className="space-y-1 text-xs">
                  <span className="text-muted-foreground">
                    Short Break (minutes)
                  </span>
                  <input
                    type="number"
                    min={1}
                    max={60}
                    value={draft.shortBreakMinutes}
                    onChange={(e) =>
                      setDraft((prev) => ({
                        ...prev,
                        shortBreakMinutes: Number(e.target.value) || 5,
                      }))
                    }
                    className="h-9 w-full rounded-lg border border-input bg-background px-3 text-sm"
                  />
                </label>

                <label className="space-y-1 text-xs">
                  <span className="text-muted-foreground">
                    Long Break (minutes)
                  </span>
                  <input
                    type="number"
                    min={1}
                    max={120}
                    value={draft.longBreakMinutes}
                    onChange={(e) =>
                      setDraft((prev) => ({
                        ...prev,
                        longBreakMinutes: Number(e.target.value) || 15,
                      }))
                    }
                    className="h-9 w-full rounded-lg border border-input bg-background px-3 text-sm"
                  />
                </label>

                <label className="space-y-1 text-xs">
                  <span className="text-muted-foreground">
                    Long Break Interval (sessions)
                  </span>
                  <input
                    type="number"
                    min={1}
                    max={12}
                    value={draft.longBreakInterval}
                    onChange={(e) =>
                      setDraft((prev) => ({
                        ...prev,
                        longBreakInterval: Number(e.target.value) || 4,
                      }))
                    }
                    className="h-9 w-full rounded-lg border border-input bg-background px-3 text-sm"
                  />
                </label>
              </div>

              <div className="space-y-2 border-t pt-3 text-xs">
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={draft.autoStartBreaks}
                    onChange={(e) =>
                      setDraft((prev) => ({
                        ...prev,
                        autoStartBreaks: e.target.checked,
                      }))
                    }
                    className="accent-primary"
                  />
                  <span>Automatically start break when focus session finishes</span>
                </label>
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={draft.mandatoryBreaks}
                    onChange={(e) =>
                      setDraft((prev) => ({
                        ...prev,
                        mandatoryBreaks: e.target.checked,
                      }))
                    }
                    className="accent-primary"
                  />
                  <span>Mandatory breaks (prevent skipping or pausing breaks)</span>
                </label>
              </div>

              <Button type="submit" size="sm">
                Save Schedule
              </Button>
            </form>
          </CardContent>
        </Card>
      </div>

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Recent Focus Sessions</CardTitle>
          </CardHeader>
          <CardContent>
            {history.focusSessions.length === 0 ? (
              <p className="text-sm text-muted-foreground">
                No focus sessions recorded yet.
              </p>
            ) : (
              <div className="space-y-2">
                {history.focusSessions.map((s) => (
                  <div
                    key={s.id}
                    className="flex items-center justify-between rounded-lg border px-3 py-2 text-xs"
                  >
                    <div>
                      <p className="font-medium capitalize">{s.status}</p>
                      <p className="text-[11px] text-muted-foreground">
                        {new Date(s.startedAt).toLocaleString()}
                      </p>
                    </div>
                    <span className="font-medium">
                      {formatTimerClock(s.durationSeconds)}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Recent Break Sessions</CardTitle>
          </CardHeader>
          <CardContent>
            {history.breakSessions.length === 0 ? (
              <p className="text-sm text-muted-foreground">
                No break sessions recorded yet.
              </p>
            ) : (
              <div className="space-y-2">
                {history.breakSessions.map((b) => (
                  <div
                    key={b.id}
                    className="flex items-center justify-between rounded-lg border px-3 py-2 text-xs"
                  >
                    <div>
                      <p className="font-medium capitalize">
                        {b.breakType} break ·{" "}
                        {b.completed ? "completed" : "ended early"}
                      </p>
                      <p className="text-[11px] text-muted-foreground">
                        {new Date(b.startedAt).toLocaleString()}
                      </p>
                    </div>
                    <span className="font-medium">
                      {formatTimerClock(b.durationSeconds)}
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
