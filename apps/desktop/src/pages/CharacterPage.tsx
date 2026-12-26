import { useEffect, useState } from "react";
import type {
  AnalyticsOverview,
  CharacterCustomization,
  CharacterSnapshot,
  CharacterState,
  CharacterType,
  CompanionSettings,
} from "@tabbit/types";
import { PixiCompanionStage } from "@/companion/PixiCompanionStage";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { cn } from "@/lib/utils";

const CHARACTER_STATES: Array<{ state: CharacterState; label: string }> = [
  { state: "IDLE", label: "Idle" },
  { state: "WALKING", label: "Walking" },
  { state: "HAPPY", label: "Happy" },
  { state: "CONCERNED", label: "Concerned" },
  { state: "WARNING", label: "Warning" },
  { state: "RUNNING", label: "Running" },
  { state: "BREAK", label: "Break" },
  { state: "SLEEPING", label: "Sleeping" },
  { state: "CELEBRATING", label: "Celebrating" },
];

const CHARACTER_TYPES: Array<{
  id: CharacterType;
  label: string;
  accentColor: string;
}> = [
  { id: "classic", label: "Classic Cream", accentColor: "#38a885" },
  { id: "mint", label: "Mint Breeze", accentColor: "#2d9d78" },
  { id: "sunset", label: "Warm Peach", accentColor: "#e8885a" },
  { id: "midnight", label: "Twilight", accentColor: "#6372d6" },
];

interface CharacterPageProps {
  snapshot: CharacterSnapshot;
  settings: CompanionSettings;
  analytics: AnalyticsOverview | null;
  onChangeState: (state: CharacterState, message?: string) => Promise<void>;
  onRename: (name: string) => Promise<void>;
  onUpdateCustomization: (
    characterType: CharacterType,
    customization: CharacterCustomization
  ) => Promise<void>;
  onUpdateSettings: (next: CompanionSettings) => Promise<void>;
}

export function CharacterPage({
  snapshot,
  settings,
  analytics,
  onChangeState,
  onRename,
  onUpdateCustomization,
  onUpdateSettings,
}: CharacterPageProps) {
  const [nameInput, setNameInput] = useState(snapshot.name);
  const [speechInput, setSpeechInput] = useState("");
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  useEffect(() => {
    setNameInput(snapshot.name);
  }, [snapshot.name]);

  const xpIntoLevel = snapshot.experience % 100;
  const achievements = analytics?.achievements ?? [];

  const handleRenameSubmit = async (event: React.FormEvent) => {
    event.preventDefault();
    setErrorMessage(null);
    try {
      await onRename(nameInput);
    } catch (err) {
      setErrorMessage(
        err instanceof Error ? err.message : "Failed to rename character"
      );
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Character</h1>
        <p className="text-sm text-muted-foreground">
          Customize your pixel companion, track experience, and unlock healthy habit achievements.
        </p>
      </div>

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Live Companion Preview</CardTitle>
          </CardHeader>
          <CardContent className="flex flex-col items-center gap-4">
            <div className="flex min-h-[190px] w-full flex-col items-center justify-center rounded-xl border border-dashed bg-secondary/40 p-4">
              {snapshot.message ? (
                <div className="mb-2 rounded-lg border bg-card px-3 py-1 text-xs font-medium shadow-sm">
                  {snapshot.message}
                </div>
              ) : null}
              <PixiCompanionStage
                state={snapshot.state}
                animationSpeed={settings.animationSpeed}
                characterType={snapshot.characterType}
                size={136}
              />
            </div>

            <div className="w-full space-y-2 text-sm">
              <div className="flex items-center justify-between">
                <div>
                  <p className="font-semibold">{snapshot.name}</p>
                  <p className="text-xs text-muted-foreground">
                    State: {snapshot.state} · Streak:{" "}
                    {analytics?.streaks.currentStreakDays ?? 0}d
                  </p>
                </div>
                <div className="text-right">
                  <p className="font-medium">Level {snapshot.level}</p>
                  <p className="text-xs text-muted-foreground">
                    {snapshot.experience} XP ({xpIntoLevel}/100)
                  </p>
                </div>
              </div>
              <div className="h-2 w-full overflow-hidden rounded-full bg-secondary">
                <div
                  className="h-full bg-primary transition-all"
                  style={{ width: `${xpIntoLevel}%` }}
                />
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Companion Appearance &amp; Window</CardTitle>
          </CardHeader>
          <CardContent className="space-y-5">
            <form onSubmit={handleRenameSubmit} className="space-y-2">
              <label
                htmlFor="character-name-input"
                className="text-xs font-medium text-muted-foreground"
              >
                Companion Name
              </label>
              <div className="flex gap-2">
                <input
                  id="character-name-input"
                  type="text"
                  value={nameInput}
                  onChange={(e) => setNameInput(e.target.value)}
                  maxLength={32}
                  className="h-9 flex-1 rounded-lg border border-input bg-background px-3 text-sm outline-none focus:ring-2 focus:ring-ring"
                />
                <Button type="submit" size="sm">
                  Save Name
                </Button>
              </div>
              {errorMessage ? (
                <p className="text-xs text-red-500">{errorMessage}</p>
              ) : null}
            </form>

            <div className="space-y-2">
              <p className="text-xs font-medium text-muted-foreground">
                Companion Style
              </p>
              <div className="grid grid-cols-2 gap-2">
                {CHARACTER_TYPES.map((variant) => (
                  <Button
                    key={variant.id}
                    type="button"
                    size="sm"
                    variant={
                      snapshot.characterType === variant.id
                        ? "default"
                        : "outline"
                    }
                    onClick={() =>
                      onUpdateCustomization(variant.id, {
                        accentColor: variant.accentColor,
                      })
                    }
                  >
                    {variant.label}
                  </Button>
                ))}
              </div>
            </div>

            <div className="space-y-2">
              <p className="text-xs font-medium text-muted-foreground">
                Window Controls
              </p>
              <div className="flex flex-wrap gap-2">
                <Button
                  type="button"
                  variant={settings.visible ? "default" : "outline"}
                  size="sm"
                  onClick={() =>
                    onUpdateSettings({ ...settings, visible: !settings.visible })
                  }
                >
                  {settings.visible ? "Hide Companion" : "Show Companion"}
                </Button>

                <Button
                  type="button"
                  variant={settings.alwaysOnTop ? "default" : "outline"}
                  size="sm"
                  onClick={() =>
                    onUpdateSettings({
                      ...settings,
                      alwaysOnTop: !settings.alwaysOnTop,
                    })
                  }
                >
                  Always on Top: {settings.alwaysOnTop ? "On" : "Off"}
                </Button>

                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={() =>
                    onUpdateSettings({
                      ...settings,
                      positionX: 80,
                      positionY: 80,
                    })
                  }
                >
                  Reset Position
                </Button>
              </div>
            </div>

            <div className="space-y-2">
              <div className="flex items-center justify-between text-xs">
                <label
                  htmlFor="animation-speed-range"
                  className="font-medium text-muted-foreground"
                >
                  Animation Speed
                </label>
                <span className="font-medium">
                  {settings.animationSpeed.toFixed(2)}x
                </span>
              </div>
              <input
                id="animation-speed-range"
                type="range"
                min="0.5"
                max="2"
                step="0.25"
                value={settings.animationSpeed}
                onChange={(e) =>
                  onUpdateSettings({
                    ...settings,
                    animationSpeed: Number(e.target.value),
                  })
                }
                className="w-full accent-primary"
              />
            </div>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Achievements</CardTitle>
        </CardHeader>
        <CardContent>
          {achievements.length === 0 ? (
            <p className="text-sm text-muted-foreground">
              Complete focus sessions and breaks to unlock achievements.
            </p>
          ) : (
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
              {achievements.map((item) => (
                <div
                  key={item.id}
                  className={cn(
                    "rounded-xl border p-3 text-xs transition-colors",
                    item.unlocked
                      ? "border-primary/40 bg-primary/5"
                      : "bg-card opacity-80"
                  )}
                >
                  <div className="flex items-center justify-between gap-2">
                    <p className="font-semibold text-foreground">{item.title}</p>
                    <span
                      className={cn(
                        "rounded-full px-2 py-0.5 text-[10px] font-semibold",
                        item.unlocked
                          ? "bg-primary text-primary-foreground"
                          : "bg-muted text-muted-foreground"
                      )}
                    >
                      {item.unlocked
                        ? "Unlocked"
                        : `${item.progress}/${item.target}`}
                    </span>
                  </div>
                  <p className="mt-1 text-muted-foreground">{item.description}</p>
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Animation States &amp; Speech Bubble</CardTitle>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="flex flex-wrap gap-2">
            <input
              type="text"
              placeholder="Optional custom speech bubble message..."
              value={speechInput}
              onChange={(e) => setSpeechInput(e.target.value)}
              className="h-9 min-w-[240px] flex-1 rounded-lg border border-input bg-background px-3 text-sm outline-none focus:ring-2 focus:ring-ring"
            />
          </div>
          <div className="grid grid-cols-3 gap-2 sm:grid-cols-5 lg:grid-cols-9">
            {CHARACTER_STATES.map(({ state, label }) => {
              const active = snapshot.state === state;
              return (
                <Button
                  key={state}
                  type="button"
                  size="sm"
                  variant={active ? "default" : "outline"}
                  className={cn("w-full", active && "shadow-sm")}
                  onClick={() => onChangeState(state, speechInput || undefined)}
                >
                  {label}
                </Button>
              );
            })}
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
