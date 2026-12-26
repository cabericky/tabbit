import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { DEFAULT_FOCUS_SETTINGS } from "@tabbit/constants";
import type {
  ActivityLogEntry,
  AnalyticsOverview,
  ApplicationRecord,
  BrowserExtensionStatus,
  CharacterCustomization,
  CharacterSnapshot,
  CharacterState,
  CharacterType,
  CompanionSettings,
  DashboardSummary,
  FocusHistory,
  FocusSettings,
  FocusTimerSnapshot,
  InterventionEventRecord,
  InterventionSettings,
  InterventionStatusEntry,
  LiveActivityStatus,
  MonitoringPermissionStatus,
  MonitoringSettings,
  NativeMessagingRegistrationStatus,
  ProductivityCategory,
  WebsiteCategory,
  WebsiteRecord,
} from "@tabbit/types";

export interface BackendHealth {
  status: string;
  databaseConnected: boolean;
  platform: string;
  version: string;
}

export const EVENT_CHARACTER_STATE_CHANGED = "character:state-changed";
export const EVENT_COMPANION_SETTINGS_CHANGED = "character:settings-changed";
export const EVENT_ACTIVITY_UPDATED = "activity:updated";
export const EVENT_BROWSER_STATUS_CHANGED = "browser:status-changed";
export const EVENT_FOCUS_TIMER_UPDATED = "focus:timer-updated";
export const EVENT_INTERVENTION_UPDATED = "intervention:updated";

const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

let previewSnapshot: CharacterSnapshot = {
  name: "Tabbit",
  characterType: "classic",
  state: "IDLE",
  experience: 0,
  level: 1,
  message: "Ready to help you focus today!",
  customization: { accentColor: "#38a885" },
};

let previewSettings: CompanionSettings = {
  visible: true,
  alwaysOnTop: true,
  positionX: null,
  positionY: null,
  animationSpeed: 1.0,
};

let previewMonitoringSettings: MonitoringSettings = {
  enabled: true,
  idleThresholdSeconds: 120,
};

let previewApps: ApplicationRecord[] = [
  {
    id: 1,
    appName: "Code",
    executableIdentifier: "code.exe",
    category: "productive",
    dailyLimitSeconds: null,
    isEnabled: true,
    todaySeconds: 1800,
  },
  {
    id: 2,
    appName: "Discord",
    executableIdentifier: "discord.exe",
    category: "distracting",
    dailyLimitSeconds: 1800,
    isEnabled: true,
    todaySeconds: 600,
  },
];

let previewWebsites: WebsiteRecord[] = [
  {
    id: 1,
    domain: "youtube.com",
    exceptionPattern: "music.youtube.com",
    category: "video_entertainment",
    dailyLimitSeconds: 1800,
    isBlocked: false,
    isEnabled: true,
    todaySeconds: 420,
  },
];

let previewFocusSettings: FocusSettings = { ...DEFAULT_FOCUS_SETTINGS };

let previewFocusTimer: FocusTimerSnapshot = {
  mode: "idle",
  status: "idle",
  activeSessionId: null,
  activeFocusSessionId: null,
  plannedSeconds: DEFAULT_FOCUS_SETTINGS.focusDurationMinutes * 60,
  remainingSeconds: DEFAULT_FOCUS_SETTINGS.focusDurationMinutes * 60,
  elapsedSeconds: 0,
  completedFocusInCycle: 0,
  mandatoryBreakActive: false,
  startedAt: null,
};

let previewFocusHistory: FocusHistory = {
  focusSessions: [],
  breakSessions: [],
};

let previewInterventionSettings: InterventionSettings = {
  approachingThresholdPercent: 80,
  gracePeriodSeconds: 60,
  closeTabEnabled: false,
  requireBreakToRestore: true,
  overrideDurationMinutes: 15,
  notificationsEnabled: true,
};

let previewActiveInterventions: InterventionStatusEntry[] = [];
let previewInterventionEvents: InterventionEventRecord[] = [];

const STATE_DEFAULT_MESSAGES: Record<CharacterState, string | null> = {
  IDLE: null,
  WALKING: null,
  HAPPY: "You're making great progress!",
  CONCERNED: "You've been scrolling for a while!",
  WARNING: "Maybe it's time for a break?",
  RUNNING: "Let's get back to work!",
  BREAK: "Time to rest!",
  SLEEPING: "Zzz...",
  CELEBRATING: "You did great today!",
};

/** Fetches backend health status via Tauri IPC. */
export async function getBackendHealth(): Promise<BackendHealth> {
  if (!isTauriRuntime()) {
    return {
      status: "browser-preview",
      databaseConnected: false,
      platform: "web",
      version: "0.1.0",
    };
  }
  return invoke<BackendHealth>("get_backend_health");
}

/** Fetches the dashboard summary from the Rust backend and SQLite DB. */
export async function getDashboardSummary(): Promise<DashboardSummary> {
  if (!isTauriRuntime()) {
    const total = previewApps.reduce((sum, a) => sum + a.todaySeconds, 0);
    const distracting = previewApps
      .filter((a) => a.category === "distracting")
      .reduce((sum, a) => sum + a.todaySeconds, 0);
    return {
      dailyScreenTimeSeconds: total,
      distractingAppSeconds: distracting,
      distractingWebsiteSeconds: 0,
      focusCompletedToday: 0,
      breaksCompletedToday: 0,
      character: previewSnapshot,
    };
  }
  return invoke<DashboardSummary>("get_dashboard_summary");
}

/** Fetches the current character snapshot from Rust CharacterStateManager. */
export async function getCharacterSnapshot(): Promise<CharacterSnapshot> {
  if (!isTauriRuntime()) {
    return { ...previewSnapshot };
  }
  return invoke<CharacterSnapshot>("get_character_snapshot");
}

/** Updates the character animation state and optional speech bubble message. */
export async function setCharacterState(
  nextState: CharacterState,
  message?: string | null
): Promise<CharacterSnapshot> {
  if (!isTauriRuntime()) {
    previewSnapshot = {
      ...previewSnapshot,
      state: nextState,
      message: message?.trim() || STATE_DEFAULT_MESSAGES[nextState],
    };
    return { ...previewSnapshot };
  }
  return invoke<CharacterSnapshot>("set_character_state", {
    nextState,
    message: message ?? null,
  });
}

/** Renames the companion character and persists to SQLite. */
export async function renameCharacter(name: string): Promise<CharacterSnapshot> {
  if (!isTauriRuntime()) {
    const trimmed = name.trim();
    if (!trimmed) throw new Error("Character name cannot be empty");
    previewSnapshot = { ...previewSnapshot, name: trimmed };
    return { ...previewSnapshot };
  }
  return invoke<CharacterSnapshot>("rename_character", { name });
}

/** Updates companion character type and appearance customization. */
export async function updateCharacterCustomization(
  characterType: CharacterType,
  customization: CharacterCustomization
): Promise<CharacterSnapshot> {
  if (!isTauriRuntime()) {
    previewSnapshot = {
      ...previewSnapshot,
      characterType,
      customization,
    };
    return { ...previewSnapshot };
  }
  return invoke<CharacterSnapshot>("update_character_customization", {
    characterType,
    customization,
  });
}

/** Loads daily/weekly usage analytics, focus streaks, and achievements. */
export async function getAnalyticsOverview(
  periodDays = 7
): Promise<AnalyticsOverview> {
  if (!isTauriRuntime()) {
    const appSeconds = previewApps.reduce((sum, a) => sum + a.todaySeconds, 0);
    const webSeconds = previewWebsites.reduce(
      (sum, w) => sum + w.todaySeconds,
      0
    );
    const distractingSeconds =
      previewApps
        .filter((a) => a.category === "distracting")
        .reduce((sum, a) => sum + a.todaySeconds, 0) + webSeconds;
    const todayIso = new Date().toISOString().slice(0, 10);
    const trends = Array.from({ length: 7 }).map((_, i) => {
      const d = new Date(Date.now() - (6 - i) * 86_400_000)
        .toISOString()
        .slice(0, 10);
      return {
        date: d,
        appSeconds: d === todayIso ? appSeconds : 0,
        websiteSeconds: d === todayIso ? webSeconds : 0,
        distractingSeconds: d === todayIso ? distractingSeconds : 0,
        focusMinutes: 0,
        breaksCompleted: 0,
      };
    });
    return {
      periodDays,
      dailyScreenTimeSeconds: appSeconds,
      weeklyScreenTimeSeconds: appSeconds,
      dailyDistractingSeconds: distractingSeconds,
      weeklyDistractingSeconds: distractingSeconds,
      dailyTrends: trends,
      topApplications: previewApps.map((a) => ({
        name: a.appName,
        identifier: a.executableIdentifier,
        category: a.category,
        totalSeconds: a.todaySeconds,
      })),
      topDistractingWebsites: previewWebsites.map((w) => ({
        name: w.domain,
        identifier: w.domain,
        category: w.category,
        totalSeconds: w.todaySeconds,
      })),
      streaks: {
        currentStreakDays: 0,
        longestStreakDays: 0,
        totalFocusMinutes: 0,
        totalCompletedFocus: 0,
        totalCompletedBreaks: 0,
      },
      achievements: [
        {
          id: "first_focus",
          title: "First Focus",
          description: "Complete your very first focus session.",
          unlocked: false,
          progress: 0,
          target: 1,
        },
        {
          id: "break_taker",
          title: "Mindful Rest",
          description: "Complete a scheduled break session.",
          unlocked: false,
          progress: 0,
          target: 1,
        },
      ],
    };
  }
  return invoke<AnalyticsOverview>("get_analytics_overview", { periodDays });
}

/** Loads companion window settings (visibility, alwaysOnTop, position, animationSpeed). */
export async function getCompanionSettings(): Promise<CompanionSettings> {
  if (!isTauriRuntime()) {
    return { ...previewSettings };
  }
  return invoke<CompanionSettings>("get_companion_settings");
}

/** Updates and persists companion window settings. */
export async function updateCompanionSettings(
  settings: CompanionSettings
): Promise<CompanionSettings> {
  if (!isTauriRuntime()) {
    previewSettings = { ...settings };
    return { ...previewSettings };
  }
  return invoke<CompanionSettings>("update_companion_settings", { settings });
}

/** Persists the companion window position after dragging. */
export async function setCompanionPosition(
  x: number,
  y: number
): Promise<CompanionSettings> {
  if (!isTauriRuntime()) {
    previewSettings = { ...previewSettings, positionX: x, positionY: y };
    return { ...previewSettings };
  }
  return invoke<CompanionSettings>("set_companion_position", { x, y });
}

/** Toggles floating companion visibility. */
export async function toggleCompanionVisibility(): Promise<CompanionSettings> {
  if (!isTauriRuntime()) {
    previewSettings = { ...previewSettings, visible: !previewSettings.visible };
    return { ...previewSettings };
  }
  return invoke<CompanionSettings>("toggle_companion_visibility");
}

/** Lists monitored desktop applications with today's usage. */
export async function listApplications(): Promise<ApplicationRecord[]> {
  if (!isTauriRuntime()) {
    return previewApps.map((app) => ({ ...app }));
  }
  return invoke<ApplicationRecord[]>("list_applications");
}

/** Updates category, daily limit, or enabled flag for an application. */
export async function updateApplicationConfig(
  id: number,
  category: ProductivityCategory,
  dailyLimitSeconds: number | null,
  isEnabled: boolean
): Promise<ApplicationRecord> {
  if (!isTauriRuntime()) {
    previewApps = previewApps.map((app) =>
      app.id === id
        ? { ...app, category, dailyLimitSeconds, isEnabled }
        : app
    );
    const updated = previewApps.find((app) => app.id === id);
    if (!updated) throw new Error("Application not found");
    return { ...updated };
  }
  return invoke<ApplicationRecord>("update_application_config", {
    id,
    category,
    dailyLimitSeconds,
    isEnabled,
  });
}

/** Loads recent activity timeline entries. */
export async function listRecentActivityLogs(
  limit = 50
): Promise<ActivityLogEntry[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invoke<ActivityLogEntry[]>("list_recent_activity_logs", { limit });
}

/** Fetches desktop monitoring configuration. */
export async function getMonitoringSettings(): Promise<MonitoringSettings> {
  if (!isTauriRuntime()) {
    return { ...previewMonitoringSettings };
  }
  return invoke<MonitoringSettings>("get_monitoring_settings");
}

/** Updates desktop monitoring configuration. */
export async function updateMonitoringSettings(
  settings: MonitoringSettings
): Promise<MonitoringSettings> {
  if (!isTauriRuntime()) {
    previewMonitoringSettings = { ...settings };
    return { ...previewMonitoringSettings };
  }
  return invoke<MonitoringSettings>("update_monitoring_settings", {
    settings,
  });
}

/** Checks OS monitoring permissions transparently. */
export async function getMonitoringPermissions(): Promise<MonitoringPermissionStatus> {
  if (!isTauriRuntime()) {
    return {
      platform: "web",
      granted: true,
      canRequest: false,
      message: "Running in browser preview mode.",
    };
  }
  return invoke<MonitoringPermissionStatus>("get_monitoring_permissions");
}

/** Fetches live foreground app status from the Rust monitor. */
export async function getLiveActivityStatus(): Promise<LiveActivityStatus> {
  if (!isTauriRuntime()) {
    return {
      currentAppName: "Preview",
      currentExecutable: "preview",
      isIdle: false,
      idleSeconds: 0,
      monitoringEnabled: previewMonitoringSettings.enabled,
    };
  }
  return invoke<LiveActivityStatus>("get_live_activity_status");
}

/** Deletes stored activity history logs. */
export async function clearActivityHistory(): Promise<void> {
  if (!isTauriRuntime()) {
    previewApps = previewApps.map((app) => ({ ...app, todaySeconds: 0 }));
    previewWebsites = previewWebsites.map((site) => ({ ...site, todaySeconds: 0 }));
    return;
  }
  return invoke<void>("clear_activity_history");
}

/** Lists configured and tracked websites. */
export async function listWebsites(): Promise<WebsiteRecord[]> {
  if (!isTauriRuntime()) {
    return previewWebsites.map((site) => ({ ...site }));
  }
  return invoke<WebsiteRecord[]>("list_websites");
}

/** Creates or updates a website rule in SQLite and pushes RULES_SYNC to connected browsers. */
export async function upsertWebsiteConfig(params: {
  domain: string;
  exceptionPattern: string | null;
  category: WebsiteCategory;
  dailyLimitSeconds: number | null;
  isBlocked: boolean;
  isEnabled: boolean;
}): Promise<WebsiteRecord> {
  if (!isTauriRuntime()) {
    const raw = params.domain.trim();
    let normalized = raw.toLowerCase().replace(/^www\./, "");
    try {
      const parsed = new URL(raw.includes("://") ? raw : `https://${raw}`);
      normalized = parsed.hostname.toLowerCase().replace(/^www\./, "");
    } catch {
      // Keep fallback normalization if URL parsing fails
    }
    const existing = previewWebsites.find((w) => w.domain === normalized);
    if (existing) {
      Object.assign(existing, params, { domain: normalized });
      return { ...existing };
    }
    const created: WebsiteRecord = {
      id: Date.now(),
      domain: normalized,
      exceptionPattern: params.exceptionPattern,
      category: params.category,
      dailyLimitSeconds: params.dailyLimitSeconds,
      isBlocked: params.isBlocked,
      isEnabled: params.isEnabled,
      todaySeconds: 0,
    };
    previewWebsites = [created, ...previewWebsites];
    return { ...created };
  }
  return invoke<WebsiteRecord>("upsert_website_config", params);
}

/** Deletes a website configuration entry. */
export async function deleteWebsite(id: number): Promise<void> {
  if (!isTauriRuntime()) {
    previewWebsites = previewWebsites.filter((w) => w.id !== id);
    return;
  }
  return invoke<void>("delete_website", { id });
}

/** Fetches current browser extension connection state. */
export async function getBrowserExtensionStatus(): Promise<BrowserExtensionStatus> {
  if (!isTauriRuntime()) {
    return {
      connected: false,
      browser: null,
      extensionVersion: null,
      activeDomain: null,
      lastSeenAt: null,
    };
  }
  return invoke<BrowserExtensionStatus>("get_browser_extension_status");
}

/** Checks Native Messaging host manifest registration status. */
export async function getNativeMessagingStatus(): Promise<NativeMessagingRegistrationStatus> {
  if (!isTauriRuntime()) {
    return {
      hostName: "com.tabbit.desktop",
      hostBinaryPath: "tabbit-nm-host",
      hostBinaryExists: false,
      chromiumRegistered: false,
      edgeRegistered: false,
      firefoxRegistered: false,
      message: "Browser preview mode.",
    };
  }
  return invoke<NativeMessagingRegistrationStatus>("get_native_messaging_status");
}

/** Registers Native Messaging host manifests for Chrome, Edge, and Firefox. */
export async function registerNativeMessagingHosts(
  chromiumExtensionId?: string
): Promise<NativeMessagingRegistrationStatus> {
  if (!isTauriRuntime()) {
    return getNativeMessagingStatus();
  }
  return invoke<NativeMessagingRegistrationStatus>("register_native_messaging_hosts", {
    chromiumExtensionId: chromiumExtensionId ?? null,
  });
}

/** Fetches focus & break schedule configuration. */
export async function getFocusSettings(): Promise<FocusSettings> {
  if (!isTauriRuntime()) {
    return { ...previewFocusSettings };
  }
  return invoke<FocusSettings>("get_focus_settings");
}

/** Updates focus & break schedule configuration. */
export async function updateFocusSettings(
  settings: FocusSettings
): Promise<FocusSettings> {
  if (!isTauriRuntime()) {
    previewFocusSettings = { ...settings };
    if (previewFocusTimer.mode === "idle") {
      const secs = settings.focusDurationMinutes * 60;
      previewFocusTimer = {
        ...previewFocusTimer,
        plannedSeconds: secs,
        remainingSeconds: secs,
      };
    }
    return { ...previewFocusSettings };
  }
  return invoke<FocusSettings>("update_focus_settings", { settings });
}

/** Fetches the active focus/break timer snapshot. */
export async function getFocusTimerStatus(): Promise<FocusTimerSnapshot> {
  if (!isTauriRuntime()) {
    return { ...previewFocusTimer };
  }
  return invoke<FocusTimerSnapshot>("get_focus_timer_status");
}

/** Starts a new focus session. */
export async function startFocusSession(): Promise<FocusTimerSnapshot> {
  if (!isTauriRuntime()) {
    const secs = previewFocusSettings.focusDurationMinutes * 60;
    previewFocusTimer = {
      ...previewFocusTimer,
      mode: "focus",
      status: "running",
      activeSessionId: Date.now(),
      activeFocusSessionId: Date.now(),
      plannedSeconds: secs,
      remainingSeconds: secs,
      elapsedSeconds: 0,
      mandatoryBreakActive: false,
      startedAt: new Date().toISOString(),
    };
    return { ...previewFocusTimer };
  }
  return invoke<FocusTimerSnapshot>("start_focus_session");
}

/** Pauses the active focus or optional break session. */
export async function pauseFocusSession(): Promise<FocusTimerSnapshot> {
  if (!isTauriRuntime()) {
    previewFocusTimer = { ...previewFocusTimer, status: "paused" };
    return { ...previewFocusTimer };
  }
  return invoke<FocusTimerSnapshot>("pause_focus_session");
}

/** Resumes a paused focus or break session. */
export async function resumeFocusSession(): Promise<FocusTimerSnapshot> {
  if (!isTauriRuntime()) {
    previewFocusTimer = { ...previewFocusTimer, status: "running" };
    return { ...previewFocusTimer };
  }
  return invoke<FocusTimerSnapshot>("resume_focus_session");
}

/** Ends the current focus or optional break session early. */
export async function endFocusSession(): Promise<FocusTimerSnapshot> {
  if (!isTauriRuntime()) {
    const secs = previewFocusSettings.focusDurationMinutes * 60;
    previewFocusTimer = {
      ...previewFocusTimer,
      mode: "idle",
      status: "idle",
      activeSessionId: null,
      activeFocusSessionId: null,
      plannedSeconds: secs,
      remainingSeconds: secs,
      elapsedSeconds: 0,
      mandatoryBreakActive: false,
      startedAt: null,
    };
    return { ...previewFocusTimer };
  }
  return invoke<FocusTimerSnapshot>("end_focus_session");
}

/** Starts a short or long break session. */
export async function startBreakSession(
  breakType?: "short" | "long"
): Promise<FocusTimerSnapshot> {
  if (!isTauriRuntime()) {
    const resolved = breakType ?? "short";
    const secs =
      (resolved === "long"
        ? previewFocusSettings.longBreakMinutes
        : previewFocusSettings.shortBreakMinutes) * 60;
    previewFocusTimer = {
      ...previewFocusTimer,
      mode: resolved === "long" ? "long_break" : "short_break",
      status: "running",
      activeSessionId: Date.now(),
      plannedSeconds: secs,
      remainingSeconds: secs,
      elapsedSeconds: 0,
      mandatoryBreakActive: previewFocusSettings.mandatoryBreaks,
      startedAt: new Date().toISOString(),
    };
    return { ...previewFocusTimer };
  }
  return invoke<FocusTimerSnapshot>("start_break_session", {
    breakType: breakType ?? null,
  });
}

/** Skips an active optional break session. */
export async function skipBreakSession(): Promise<FocusTimerSnapshot> {
  if (!isTauriRuntime()) {
    return endFocusSession();
  }
  return invoke<FocusTimerSnapshot>("skip_break_session");
}

/** Lists recent focus and break session records. */
export async function listFocusHistory(limit = 20): Promise<FocusHistory> {
  if (!isTauriRuntime()) {
    return { ...previewFocusHistory };
  }
  return invoke<FocusHistory>("list_focus_history", { limit });
}

/** Subscribes to 1-second focus/break timer broadcasts from the Rust backend. */
export async function listenFocusTimer(
  handler: (snapshot: FocusTimerSnapshot) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<FocusTimerSnapshot>(EVENT_FOCUS_TIMER_UPDATED, (event) => {
    handler(event.payload);
  });
}

/** Fetches progressive intervention policy settings. */
export async function getInterventionSettings(): Promise<InterventionSettings> {
  if (!isTauriRuntime()) {
    return { ...previewInterventionSettings };
  }
  return invoke<InterventionSettings>("get_intervention_settings");
}

/** Updates progressive intervention policy settings and syncs browsers. */
export async function updateInterventionSettings(
  settings: InterventionSettings
): Promise<InterventionSettings> {
  if (!isTauriRuntime()) {
    previewInterventionSettings = { ...settings };
    return { ...previewInterventionSettings };
  }
  return invoke<InterventionSettings>("update_intervention_settings", {
    settings,
  });
}

/** Lists active website interventions (approaching, grace, enforcement, overrides). */
export async function listActiveInterventions(): Promise<
  InterventionStatusEntry[]
> {
  if (!isTauriRuntime()) {
    return previewActiveInterventions.map((i) => ({ ...i }));
  }
  return invoke<InterventionStatusEntry[]>("list_active_interventions");
}

/** Lists recent intervention audit log entries. */
export async function listInterventionEvents(
  limit = 30
): Promise<InterventionEventRecord[]> {
  if (!isTauriRuntime()) {
    return previewInterventionEvents.map((e) => ({ ...e }));
  }
  return invoke<InterventionEventRecord[]>("list_intervention_events", {
    limit,
  });
}

/** Grants a temporary emergency override for a blocked or limited domain. */
export async function grantEmergencyOverride(
  domain: string
): Promise<InterventionStatusEntry> {
  if (!isTauriRuntime()) {
    const expiresAt = new Date(
      Date.now() + previewInterventionSettings.overrideDurationMinutes * 60_000
    ).toISOString();
    const entry: InterventionStatusEntry = {
      domain,
      stage: "normal",
      actionTaken: "none",
      graceRemainingSeconds: null,
      overrideExpiresAt: expiresAt,
      reason: `Emergency override active for ${previewInterventionSettings.overrideDurationMinutes} minutes.`,
    };
    previewActiveInterventions = [
      entry,
      ...previewActiveInterventions.filter((i) => i.domain !== domain),
    ];
    previewInterventionEvents = [
      {
        id: Date.now(),
        targetType: "website",
        targetName: domain,
        stage: "normal",
        actionTaken: "emergency_override",
        overridden: true,
        occurredAt: new Date().toISOString(),
      },
      ...previewInterventionEvents,
    ];
    return entry;
  }
  return invoke<InterventionStatusEntry>("grant_emergency_override", { domain });
}

/** Clears an active intervention state for a domain. */
export async function clearIntervention(domain: string): Promise<void> {
  if (!isTauriRuntime()) {
    previewActiveInterventions = previewActiveInterventions.filter(
      (i) => i.domain !== domain
    );
    return;
  }
  return invoke<void>("clear_intervention", { domain });
}

/** Subscribes to intervention state and audit log changes. */
export async function listenInterventionUpdated(
  handler: () => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen(EVENT_INTERVENTION_UPDATED, () => {
    handler();
  });
}

/** Subscribes to browser extension connection status broadcasts. */
export async function listenBrowserStatus(
  handler: (status: BrowserExtensionStatus) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<BrowserExtensionStatus>(
    EVENT_BROWSER_STATUS_CHANGED,
    (event) => {
      handler(event.payload);
    }
  );
}

/** Subscribes to backend character state change broadcasts. */
export async function listenCharacterState(
  handler: (snapshot: CharacterSnapshot) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<CharacterSnapshot>(EVENT_CHARACTER_STATE_CHANGED, (event) => {
    handler(event.payload);
  });
}

/** Subscribes to backend companion window settings broadcasts. */
export async function listenCompanionSettings(
  handler: (settings: CompanionSettings) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<CompanionSettings>(
    EVENT_COMPANION_SETTINGS_CHANGED,
    (event) => {
      handler(event.payload);
    }
  );
}

/** Subscribes to activity log & usage updates from the background monitor. */
export async function listenActivityUpdated(
  handler: () => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen(EVENT_ACTIVITY_UPDATED, () => {
    handler();
  });
}
