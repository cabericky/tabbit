import { useEffect, useState } from "react";
import type {
  BrowserExtensionStatus,
  InterventionEventRecord,
  InterventionSettings,
  InterventionStatusEntry,
  NativeMessagingRegistrationStatus,
  WebsiteCategory,
  WebsiteRecord,
} from "@tabbit/types";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { cn } from "@/lib/utils";

const WEBSITE_CATEGORIES: Array<{ value: WebsiteCategory; label: string }> = [
  { value: "social_media", label: "Social Media" },
  { value: "video_entertainment", label: "Video Entertainment" },
  { value: "communication", label: "Communication" },
  { value: "distracting", label: "Distracting" },
  { value: "productive", label: "Productive" },
  { value: "neutral", label: "Neutral" },
  { value: "custom", label: "Custom" },
];

interface WebsitesPageProps {
  websites: WebsiteRecord[];
  browserStatus: BrowserExtensionStatus | null;
  nmStatus: NativeMessagingRegistrationStatus | null;
  interventionSettings: InterventionSettings;
  activeInterventions: InterventionStatusEntry[];
  interventionEvents: InterventionEventRecord[];
  onSaveWebsite: (params: {
    domain: string;
    exceptionPattern: string | null;
    category: WebsiteCategory;
    dailyLimitSeconds: number | null;
    isBlocked: boolean;
    isEnabled: boolean;
  }) => Promise<void>;
  onDeleteWebsite: (id: number) => Promise<void>;
  onRegisterNativeHost: (chromiumExtensionId?: string) => Promise<void>;
  onUpdateInterventionSettings: (next: InterventionSettings) => Promise<void>;
  onGrantOverride: (domain: string) => Promise<void>;
  onClearIntervention: (domain: string) => Promise<void>;
}

function formatDuration(seconds: number): string {
  if (seconds < 60) return `${seconds}s`;
  const mins = Math.floor(seconds / 60);
  const hrs = Math.floor(mins / 60);
  const remMins = mins % 60;
  return hrs > 0 ? `${hrs}h ${remMins}m` : `${mins}m`;
}

export function WebsitesPage({
  websites,
  browserStatus,
  nmStatus,
  interventionSettings,
  activeInterventions,
  interventionEvents,
  onSaveWebsite,
  onDeleteWebsite,
  onRegisterNativeHost,
  onUpdateInterventionSettings,
  onGrantOverride,
  onClearIntervention,
}: WebsitesPageProps) {
  const [domainInput, setDomainInput] = useState("");
  const [categoryInput, setCategoryInput] =
    useState<WebsiteCategory>("social_media");
  const [exceptionInput, setExceptionInput] = useState("");
  const [limitMinutesInput, setLimitMinutesInput] = useState("");
  const [blockOnAdd, setBlockOnAdd] = useState(false);
  const [chromiumIdInput, setChromiumIdInput] = useState("");
  const [policyDraft, setPolicyDraft] =
    useState<InterventionSettings>(interventionSettings);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  useEffect(() => {
    setPolicyDraft(interventionSettings);
  }, [interventionSettings]);

  const handleAddWebsite = async (event: React.FormEvent) => {
    event.preventDefault();
    setErrorMessage(null);
    const parsedMins = Number(limitMinutesInput);
    const dailyLimitSeconds =
      limitMinutesInput.trim() !== "" && Number.isFinite(parsedMins) && parsedMins > 0
        ? Math.round(parsedMins * 60)
        : null;

    try {
      await onSaveWebsite({
        domain: domainInput,
        exceptionPattern: exceptionInput.trim() || null,
        category: categoryInput,
        dailyLimitSeconds,
        isBlocked: blockOnAdd,
        isEnabled: true,
      });
      setDomainInput("");
      setExceptionInput("");
      setLimitMinutesInput("");
      setBlockOnAdd(false);
    } catch (err) {
      setErrorMessage(
        err instanceof Error ? err.message : "Failed to save website rule"
      );
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Websites</h1>
        <p className="text-sm text-muted-foreground">
          Configure distracting domains, exception paths, daily limits, and browser extension connectivity.
        </p>
      </div>

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Browser Extension Bridge</CardTitle>
          </CardHeader>
          <CardContent className="space-y-3 text-sm">
            <div className="flex items-center justify-between">
              <span className="text-muted-foreground">Extension Status</span>
              <span
                className={cn(
                  "rounded-full px-2.5 py-0.5 text-xs font-semibold",
                  browserStatus?.connected
                    ? "bg-emerald-500/15 text-emerald-600 dark:text-emerald-400"
                    : "bg-muted text-muted-foreground"
                )}
              >
                {browserStatus?.connected
                  ? `Connected (${browserStatus.browser ?? "browser"})`
                  : "Waiting for extension"}
              </span>
            </div>

            <div className="flex items-center justify-between text-xs">
              <span className="text-muted-foreground">Active Domain</span>
              <span className="font-medium">
                {browserStatus?.activeDomain ?? "None"}
              </span>
            </div>

            <div className="flex flex-wrap gap-2 text-[11px]">
              <span className="rounded border px-2 py-0.5">
                Chrome: {nmStatus?.chromiumRegistered ? "Registered" : "Not set"}
              </span>
              <span className="rounded border px-2 py-0.5">
                Edge: {nmStatus?.edgeRegistered ? "Registered" : "Not set"}
              </span>
              <span className="rounded border px-2 py-0.5">
                Firefox: {nmStatus?.firefoxRegistered ? "Registered" : "Not set"}
              </span>
            </div>

            <div className="space-y-2 border-t pt-3">
              <label
                htmlFor="chromium-ext-id"
                className="block text-xs font-medium text-muted-foreground"
              >
                Unpacked Chromium Extension ID (optional)
              </label>
              <div className="flex gap-2">
                <input
                  id="chromium-ext-id"
                  type="text"
                  value={chromiumIdInput}
                  onChange={(e) => setChromiumIdInput(e.target.value)}
                  placeholder="Paste ID from chrome://extensions"
                  className="h-9 flex-1 rounded-lg border border-input bg-background px-3 text-xs outline-none focus:ring-2 focus:ring-ring"
                />
                <Button
                  type="button"
                  size="sm"
                  onClick={() =>
                    onRegisterNativeHost(chromiumIdInput || undefined)
                  }
                >
                  Register Native Host
                </Button>
              </div>
              <p className="text-[11px] text-muted-foreground">
                {nmStatus?.message} Host binary:{" "}
                <code>{nmStatus?.hostBinaryPath}</code>
              </p>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Add or Update Website Rule</CardTitle>
          </CardHeader>
          <CardContent>
            <form onSubmit={handleAddWebsite} className="space-y-3">
              <div className="grid gap-3 sm:grid-cols-2">
                <input
                  type="text"
                  required
                  value={domainInput}
                  onChange={(e) => setDomainInput(e.target.value)}
                  placeholder="e.g. youtube.com or reddit.com"
                  className="h-9 rounded-lg border border-input bg-background px-3 text-sm outline-none focus:ring-2 focus:ring-ring"
                />
                <select
                  value={categoryInput}
                  onChange={(e) =>
                    setCategoryInput(e.target.value as WebsiteCategory)
                  }
                  className="h-9 rounded-lg border border-input bg-background px-3 text-sm outline-none focus:ring-2 focus:ring-ring"
                >
                  {WEBSITE_CATEGORIES.map((c) => (
                    <option key={c.value} value={c.value}>
                      {c.label}
                    </option>
                  ))}
                </select>
              </div>

              <div className="grid gap-3 sm:grid-cols-2">
                <input
                  type="text"
                  value={exceptionInput}
                  onChange={(e) => setExceptionInput(e.target.value)}
                  placeholder="Exceptions (e.g. music.youtube.com, /docs)"
                  className="h-9 rounded-lg border border-input bg-background px-3 text-xs outline-none focus:ring-2 focus:ring-ring"
                />
                <input
                  type="number"
                  min={1}
                  max={1440}
                  value={limitMinutesInput}
                  onChange={(e) => setLimitMinutesInput(e.target.value)}
                  placeholder="Daily limit (minutes, optional)"
                  className="h-9 rounded-lg border border-input bg-background px-3 text-xs outline-none focus:ring-2 focus:ring-ring"
                />
              </div>

              <div className="flex flex-wrap items-center justify-between gap-3">
                <label className="flex items-center gap-2 text-xs text-muted-foreground">
                  <input
                    type="checkbox"
                    checked={blockOnAdd}
                    onChange={(e) => setBlockOnAdd(e.target.checked)}
                    className="rounded border-input accent-primary"
                  />
                  Block domain immediately
                </label>
                <Button type="submit" size="sm">
                  Save Website Rule
                </Button>
              </div>
              {errorMessage ? (
                <p className="text-xs text-red-500">{errorMessage}</p>
              ) : null}
            </form>
          </CardContent>
        </Card>
      </div>

      <div className="space-y-3">
        {websites.length === 0 ? (
          <Card>
            <CardContent className="py-8 text-center text-sm text-muted-foreground">
              No websites tracked yet. Add a domain above or browse with the Tabbit extension connected.
            </CardContent>
          </Card>
        ) : (
          websites.map((site) => {
            const limitPct =
              site.dailyLimitSeconds && site.dailyLimitSeconds > 0
                ? Math.min(100, (site.todaySeconds / site.dailyLimitSeconds) * 100)
                : null;

            return (
              <Card key={site.id}>
                <CardContent className="space-y-3 p-5">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div>
                      <p className="text-base font-semibold">{site.domain}</p>
                      <p className="text-xs text-muted-foreground">
                        Today: {formatDuration(site.todaySeconds)}
                        {site.dailyLimitSeconds
                          ? ` / ${formatDuration(site.dailyLimitSeconds)} limit`
                          : ""}
                        {site.exceptionPattern
                          ? ` · Exceptions: ${site.exceptionPattern}`
                          : ""}
                      </p>
                    </div>

                    <div className="flex flex-wrap items-center gap-2">
                      <select
                        value={site.category}
                        aria-label={`Category for ${site.domain}`}
                        onChange={(e) =>
                          onSaveWebsite({
                            domain: site.domain,
                            exceptionPattern: site.exceptionPattern,
                            category: e.target.value as WebsiteCategory,
                            dailyLimitSeconds: site.dailyLimitSeconds,
                            isBlocked: site.isBlocked,
                            isEnabled: site.isEnabled,
                          })
                        }
                        className="h-8 rounded-md border border-input bg-background px-2 text-xs"
                      >
                        {WEBSITE_CATEGORIES.map((c) => (
                          <option key={c.value} value={c.value}>
                            {c.label}
                          </option>
                        ))}
                      </select>

                      <Button
                        type="button"
                        size="sm"
                        variant={site.isBlocked ? "default" : "outline"}
                        onClick={() =>
                          onSaveWebsite({
                            domain: site.domain,
                            exceptionPattern: site.exceptionPattern,
                            category: site.category,
                            dailyLimitSeconds: site.dailyLimitSeconds,
                            isBlocked: !site.isBlocked,
                            isEnabled: site.isEnabled,
                          })
                        }
                      >
                        {site.isBlocked ? "Blocked" : "Allowed"}
                      </Button>

                      <Button
                        type="button"
                        size="sm"
                        variant={site.isEnabled ? "secondary" : "outline"}
                        onClick={() =>
                          onSaveWebsite({
                            domain: site.domain,
                            exceptionPattern: site.exceptionPattern,
                            category: site.category,
                            dailyLimitSeconds: site.dailyLimitSeconds,
                            isBlocked: site.isBlocked,
                            isEnabled: !site.isEnabled,
                          })
                        }
                      >
                        {site.isEnabled ? "Tracked" : "Ignored"}
                      </Button>

                      <Button
                        type="button"
                        size="sm"
                        variant="outline"
                        onClick={() => onGrantOverride(site.domain)}
                      >
                        Override
                      </Button>

                      <Button
                        type="button"
                        size="sm"
                        variant="ghost"
                        onClick={() => onDeleteWebsite(site.id)}
                      >
                        Remove
                      </Button>
                    </div>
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
          })
        )}
      </div>

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Progressive Intervention Policy</CardTitle>
          </CardHeader>
          <CardContent className="space-y-4">
            <div className="grid gap-3 sm:grid-cols-3">
              <label className="space-y-1 text-xs">
                <span className="text-muted-foreground">
                  Warning threshold (%)
                </span>
                <input
                  type="number"
                  min={50}
                  max={99}
                  value={policyDraft.approachingThresholdPercent}
                  onChange={(e) =>
                    setPolicyDraft((prev) => ({
                      ...prev,
                      approachingThresholdPercent: Number(e.target.value) || 80,
                    }))
                  }
                  className="h-9 w-full rounded-lg border border-input bg-background px-3 text-sm"
                />
              </label>
              <label className="space-y-1 text-xs">
                <span className="text-muted-foreground">
                  Grace period (sec)
                </span>
                <input
                  type="number"
                  min={0}
                  max={300}
                  value={policyDraft.gracePeriodSeconds}
                  onChange={(e) =>
                    setPolicyDraft((prev) => ({
                      ...prev,
                      gracePeriodSeconds: Math.max(0, Number(e.target.value) || 0),
                    }))
                  }
                  className="h-9 w-full rounded-lg border border-input bg-background px-3 text-sm"
                />
              </label>
              <label className="space-y-1 text-xs">
                <span className="text-muted-foreground">
                  Override length (min)
                </span>
                <input
                  type="number"
                  min={1}
                  max={120}
                  value={policyDraft.overrideDurationMinutes}
                  onChange={(e) =>
                    setPolicyDraft((prev) => ({
                      ...prev,
                      overrideDurationMinutes: Number(e.target.value) || 15,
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
                  checked={policyDraft.requireBreakToRestore}
                  onChange={(e) =>
                    setPolicyDraft((prev) => ({
                      ...prev,
                      requireBreakToRestore: e.target.checked,
                    }))
                  }
                  className="accent-primary"
                />
                <span>Restore enforced websites after completing a break</span>
              </label>
              <label className="flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={policyDraft.notificationsEnabled}
                  onChange={(e) =>
                    setPolicyDraft((prev) => ({
                      ...prev,
                      notificationsEnabled: e.target.checked,
                    }))
                  }
                  className="accent-primary"
                />
                <span>Send native reminders during grace &amp; enforcement</span>
              </label>
              <label className="flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={policyDraft.closeTabEnabled}
                  onChange={(e) =>
                    setPolicyDraft((prev) => ({
                      ...prev,
                      closeTabEnabled: e.target.checked,
                    }))
                  }
                  className="accent-primary"
                />
                <span>
                  Close distracting tab instead of showing block page (opt-in)
                </span>
              </label>
            </div>

            <Button
              type="button"
              size="sm"
              onClick={() => onUpdateInterventionSettings(policyDraft)}
            >
              Save Intervention Policy
            </Button>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Active Interventions &amp; Audit Log</CardTitle>
          </CardHeader>
          <CardContent className="space-y-4">
            <div className="space-y-2">
              <p className="text-xs font-medium text-muted-foreground">
                Active Domain States
              </p>
              {activeInterventions.length === 0 ? (
                <p className="text-xs text-muted-foreground">
                  No active interventions right now.
                </p>
              ) : (
                activeInterventions.map((item) => (
                  <div
                    key={item.domain}
                    className="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2 text-xs"
                  >
                    <div>
                      <p className="font-medium">
                        {item.domain}{" "}
                        <span className="rounded bg-accent px-1.5 py-0.5 text-[10px] uppercase text-accent-foreground">
                          {item.stage.replace("_", " ")}
                        </span>
                      </p>
                      <p className="text-[11px] text-muted-foreground">
                        {item.reason}
                      </p>
                    </div>
                    <div className="flex gap-1.5">
                      <Button
                        type="button"
                        size="sm"
                        variant="outline"
                        onClick={() => onGrantOverride(item.domain)}
                      >
                        Emergency Override
                      </Button>
                      <Button
                        type="button"
                        size="sm"
                        variant="ghost"
                        onClick={() => onClearIntervention(item.domain)}
                      >
                        Clear
                      </Button>
                    </div>
                  </div>
                ))
              )}
            </div>

            <div className="space-y-2 border-t pt-3">
              <p className="text-xs font-medium text-muted-foreground">
                Recent Intervention Events
              </p>
              {interventionEvents.length === 0 ? (
                <p className="text-xs text-muted-foreground">
                  No intervention events recorded yet.
                </p>
              ) : (
                <div className="max-h-40 space-y-1.5 overflow-y-auto pr-1">
                  {interventionEvents.map((ev) => (
                    <div
                      key={ev.id}
                      className="flex items-center justify-between rounded border px-2.5 py-1.5 text-[11px]"
                    >
                      <span>
                        <strong>{ev.targetName}</strong> · {ev.stage} (
                        {ev.actionTaken})
                        {ev.overridden ? " · overridden" : ""}
                      </span>
                      <span className="text-muted-foreground">
                        {new Date(ev.occurredAt).toLocaleTimeString()}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
