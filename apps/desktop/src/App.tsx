import { useCallback, useEffect, useState } from "react";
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
import { Sidebar, type NavSection } from "@/components/Sidebar";
import { ActivityPage } from "@/pages/ActivityPage";
import { ApplicationsPage } from "@/pages/ApplicationsPage";
import { CharacterPage } from "@/pages/CharacterPage";
import { DashboardPage } from "@/pages/DashboardPage";
import { FocusPage } from "@/pages/FocusPage";
import { SettingsPage } from "@/pages/SettingsPage";
import { WebsitesPage } from "@/pages/WebsitesPage";
import {
  clearActivityHistory,
  clearIntervention,
  deleteWebsite,
  endFocusSession,
  getAnalyticsOverview,
  getBackendHealth,
  getBrowserExtensionStatus,
  getCompanionSettings,
  getDashboardSummary,
  getFocusSettings,
  getFocusTimerStatus,
  getInterventionSettings,
  getLiveActivityStatus,
  getMonitoringPermissions,
  getMonitoringSettings,
  getNativeMessagingStatus,
  grantEmergencyOverride,
  listActiveInterventions,
  listApplications,
  listFocusHistory,
  listInterventionEvents,
  listRecentActivityLogs,
  listWebsites,
  listenActivityUpdated,
  listenBrowserStatus,
  listenCharacterState,
  listenCompanionSettings,
  listenFocusTimer,
  listenInterventionUpdated,
  pauseFocusSession,
  registerNativeMessagingHosts,
  renameCharacter,
  resumeFocusSession,
  setCharacterState,
  skipBreakSession,
  startBreakSession,
  startFocusSession,
  toggleCompanionVisibility,
  updateApplicationConfig,
  updateCharacterCustomization,
  updateCompanionSettings,
  updateFocusSettings,
  updateInterventionSettings,
  updateMonitoringSettings,
  upsertWebsiteConfig,
  type BackendHealth,
} from "@/services/tauriClient";

const DEFAULT_SNAPSHOT: CharacterSnapshot = {
  name: "Tabbit",
  characterType: "classic",
  state: "IDLE",
  experience: 0,
  level: 1,
  message: "Ready to help you focus today!",
  customization: { accentColor: "#38a885" },
};

const DEFAULT_COMPANION_SETTINGS: CompanionSettings = {
  visible: true,
  alwaysOnTop: true,
  positionX: null,
  positionY: null,
  animationSpeed: 1.0,
};

const DEFAULT_MONITORING_SETTINGS: MonitoringSettings = {
  enabled: true,
  idleThresholdSeconds: 120,
};

const DEFAULT_FOCUS_TIMER: FocusTimerSnapshot = {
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

const DEFAULT_INTERVENTION_SETTINGS: InterventionSettings = {
  approachingThresholdPercent: 80,
  gracePeriodSeconds: 60,
  closeTabEnabled: false,
  requireBreakToRestore: true,
  overrideDurationMinutes: 15,
  notificationsEnabled: true,
};

export function App() {
  const [activeSection, setActiveSection] = useState<NavSection>("dashboard");
  const [isDark, setIsDark] = useState(false);
  const [summary, setSummary] = useState<DashboardSummary | null>(null);
  const [health, setHealth] = useState<BackendHealth | null>(null);
  const [companionSettings, setCompanionSettings] = useState<CompanionSettings>(
    DEFAULT_COMPANION_SETTINGS
  );
  const [applications, setApplications] = useState<ApplicationRecord[]>([]);
  const [websites, setWebsites] = useState<WebsiteRecord[]>([]);
  const [activityLogs, setActivityLogs] = useState<ActivityLogEntry[]>([]);
  const [monitoringSettings, setMonitoringSettings] =
    useState<MonitoringSettings>(DEFAULT_MONITORING_SETTINGS);
  const [permissions, setPermissions] =
    useState<MonitoringPermissionStatus | null>(null);
  const [liveStatus, setLiveStatus] = useState<LiveActivityStatus | null>(null);
  const [browserStatus, setBrowserStatus] =
    useState<BrowserExtensionStatus | null>(null);
  const [nmStatus, setNmStatus] =
    useState<NativeMessagingRegistrationStatus | null>(null);
  const [focusSettings, setFocusSettings] = useState<FocusSettings>({
    ...DEFAULT_FOCUS_SETTINGS,
  });
  const [focusTimer, setFocusTimer] =
    useState<FocusTimerSnapshot>(DEFAULT_FOCUS_TIMER);
  const [focusHistory, setFocusHistory] = useState<FocusHistory>({
    focusSessions: [],
    breakSessions: [],
  });
  const [interventionSettings, setInterventionSettings] =
    useState<InterventionSettings>(DEFAULT_INTERVENTION_SETTINGS);
  const [activeInterventions, setActiveInterventions] = useState<
    InterventionStatusEntry[]
  >([]);
  const [interventionEvents, setInterventionEvents] = useState<
    InterventionEventRecord[]
  >([]);
  const [analyticsPeriod, setAnalyticsPeriod] = useState<1 | 7>(7);
  const [analytics, setAnalytics] = useState<AnalyticsOverview | null>(null);

  const refreshInterventions = useCallback(async () => {
    const [activeRes, eventsRes] = await Promise.all([
      listActiveInterventions(),
      listInterventionEvents(30),
    ]);
    setActiveInterventions(activeRes);
    setInterventionEvents(eventsRes);
  }, []);

  const refreshActivityData = useCallback(async () => {
    const [
      summaryRes,
      appsRes,
      sitesRes,
      logsRes,
      liveRes,
      browserRes,
      historyRes,
      activeIntRes,
      intEventsRes,
      analyticsRes,
    ] = await Promise.all([
      getDashboardSummary(),
      listApplications(),
      listWebsites(),
      listRecentActivityLogs(50),
      getLiveActivityStatus(),
      getBrowserExtensionStatus(),
      listFocusHistory(20),
      listActiveInterventions(),
      listInterventionEvents(30),
      getAnalyticsOverview(analyticsPeriod),
    ]);
    setSummary(summaryRes);
    setApplications(appsRes);
    setWebsites(sitesRes);
    setActivityLogs(logsRes);
    setLiveStatus(liveRes);
    setBrowserStatus(browserRes);
    setFocusHistory(historyRes);
    setActiveInterventions(activeIntRes);
    setInterventionEvents(intEventsRes);
    setAnalytics(analyticsRes);
  }, [analyticsPeriod]);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", isDark);
  }, [isDark]);

  useEffect(() => {
    let mounted = true;
    Promise.all([
      getBackendHealth(),
      getCompanionSettings(),
      getMonitoringSettings(),
      getMonitoringPermissions(),
      getNativeMessagingStatus(),
      getFocusSettings(),
      getFocusTimerStatus(),
      getInterventionSettings(),
      refreshActivityData(),
    ])
      .then(
        ([
          healthRes,
          compRes,
          monRes,
          permRes,
          nmRes,
          focusSetRes,
          focusTimerRes,
          intSetRes,
        ]) => {
          if (!mounted) return;
          setHealth(healthRes);
          setCompanionSettings(compRes);
          setMonitoringSettings(monRes);
          setPermissions(permRes);
          setNmStatus(nmRes);
          setFocusSettings(focusSetRes);
          setFocusTimer(focusTimerRes);
          setInterventionSettings(intSetRes);
        }
      )
      .catch(() => {});

    const unlistenStatePromise = listenCharacterState((snapshot) => {
      setSummary((prev) =>
        prev
          ? { ...prev, character: snapshot }
          : {
              dailyScreenTimeSeconds: 0,
              distractingAppSeconds: 0,
              distractingWebsiteSeconds: 0,
              focusCompletedToday: 0,
              breaksCompletedToday: 0,
              character: snapshot,
            }
      );
    });

    const unlistenSettingsPromise = listenCompanionSettings((next) => {
      setCompanionSettings(next);
    });

    const unlistenActivityPromise = listenActivityUpdated(() => {
      refreshActivityData().catch(() => {});
    });

    const unlistenBrowserPromise = listenBrowserStatus((status) => {
      setBrowserStatus(status);
    });

    const unlistenFocusPromise = listenFocusTimer((snapshot) => {
      setFocusTimer(snapshot);
    });

    const unlistenInterventionPromise = listenInterventionUpdated(() => {
      refreshInterventions().catch(() => {});
    });

    return () => {
      mounted = false;
      unlistenStatePromise.then((fn) => fn()).catch(() => {});
      unlistenSettingsPromise.then((fn) => fn()).catch(() => {});
      unlistenActivityPromise.then((fn) => fn()).catch(() => {});
      unlistenBrowserPromise.then((fn) => fn()).catch(() => {});
      unlistenFocusPromise.then((fn) => fn()).catch(() => {});
      unlistenInterventionPromise.then((fn) => fn()).catch(() => {});
    };
  }, [refreshActivityData, refreshInterventions]);

  const characterSnapshot = summary?.character ?? DEFAULT_SNAPSHOT;

  const handleStateChange = async (state: CharacterState, message?: string) => {
    const next = await setCharacterState(state, message);
    setSummary((prev) => (prev ? { ...prev, character: next } : prev));
  };

  const handleRename = async (name: string) => {
    const next = await renameCharacter(name);
    setSummary((prev) => (prev ? { ...prev, character: next } : prev));
  };

  const handleUpdateCompanionSettings = async (next: CompanionSettings) => {
    const saved = await updateCompanionSettings(next);
    setCompanionSettings(saved);
  };

  const handleToggleCompanion = async () => {
    const saved = await toggleCompanionVisibility();
    setCompanionSettings(saved);
  };

  const handleUpdateAppConfig = async (
    id: number,
    category: ProductivityCategory,
    dailyLimitSeconds: number | null,
    isEnabled: boolean
  ) => {
    await updateApplicationConfig(id, category, dailyLimitSeconds, isEnabled);
    await refreshActivityData();
  };

  const handleSaveWebsite = async (params: {
    domain: string;
    exceptionPattern: string | null;
    category: WebsiteCategory;
    dailyLimitSeconds: number | null;
    isBlocked: boolean;
    isEnabled: boolean;
  }) => {
    await upsertWebsiteConfig(params);
    await refreshActivityData();
  };

  const handleDeleteWebsite = async (id: number) => {
    await deleteWebsite(id);
    await refreshActivityData();
  };

  const handleRegisterNativeHost = async (chromiumExtensionId?: string) => {
    const status = await registerNativeMessagingHosts(chromiumExtensionId);
    setNmStatus(status);
  };

  const handleUpdateMonitoring = async (next: MonitoringSettings) => {
    const saved = await updateMonitoringSettings(next);
    setMonitoringSettings(saved);
    await refreshActivityData();
  };

  const handleClearHistory = async () => {
    await clearActivityHistory();
    await refreshActivityData();
  };

  const handleStartFocus = async () => {
    const snap = await startFocusSession();
    setFocusTimer(snap);
  };

  const handlePauseFocus = async () => {
    const snap = await pauseFocusSession();
    setFocusTimer(snap);
  };

  const handleResumeFocus = async () => {
    const snap = await resumeFocusSession();
    setFocusTimer(snap);
  };

  const handleEndFocus = async () => {
    const snap = await endFocusSession();
    setFocusTimer(snap);
    await refreshActivityData();
  };

  const handleStartBreak = async (breakType?: "short" | "long") => {
    const snap = await startBreakSession(breakType);
    setFocusTimer(snap);
  };

  const handleSkipBreak = async () => {
    const snap = await skipBreakSession();
    setFocusTimer(snap);
    await refreshActivityData();
  };

  const handleUpdateFocusSettings = async (next: FocusSettings) => {
    const saved = await updateFocusSettings(next);
    setFocusSettings(saved);
    const snap = await getFocusTimerStatus();
    setFocusTimer(snap);
  };

  const handleUpdateInterventionSettings = async (
    next: InterventionSettings
  ) => {
    const saved = await updateInterventionSettings(next);
    setInterventionSettings(saved);
    await refreshInterventions();
  };

  const handleGrantOverride = async (domain: string) => {
    await grantEmergencyOverride(domain);
    await refreshInterventions();
  };

  const handleClearIntervention = async (domain: string) => {
    await clearIntervention(domain);
    await refreshInterventions();
  };

  const handleUpdateCustomization = async (
    characterType: CharacterType,
    customization: CharacterCustomization
  ) => {
    const next = await updateCharacterCustomization(characterType, customization);
    setSummary((prev) => (prev ? { ...prev, character: next } : prev));
  };

  return (
    <div className="flex min-h-screen bg-background text-foreground">
      <Sidebar
        activeSection={activeSection}
        onSelectSection={setActiveSection}
        isDark={isDark}
        onToggleTheme={() => setIsDark((prev) => !prev)}
      />
      <main className="flex-1 overflow-y-auto p-6 lg:p-8">
        {activeSection === "dashboard" ? (
          <DashboardPage
            summary={summary}
            analytics={analytics}
            health={health}
            companionSettings={companionSettings}
            focusTimer={focusTimer}
            onToggleCompanion={handleToggleCompanion}
            onOpenCharacterPage={() => setActiveSection("character")}
            onOpenFocusPage={() => setActiveSection("focus")}
          />
        ) : activeSection === "activity" ? (
          <ActivityPage
            analytics={analytics}
            periodDays={analyticsPeriod}
            onChangePeriod={setAnalyticsPeriod}
            logs={activityLogs}
            liveStatus={liveStatus}
          />
        ) : activeSection === "focus" ? (
          <FocusPage
            timer={focusTimer}
            settings={focusSettings}
            history={focusHistory}
            onStartFocus={handleStartFocus}
            onPause={handlePauseFocus}
            onResume={handleResumeFocus}
            onEnd={handleEndFocus}
            onStartBreak={handleStartBreak}
            onSkipBreak={handleSkipBreak}
            onUpdateSettings={handleUpdateFocusSettings}
          />
        ) : activeSection === "websites" ? (
          <WebsitesPage
            websites={websites}
            browserStatus={browserStatus}
            nmStatus={nmStatus}
            interventionSettings={interventionSettings}
            activeInterventions={activeInterventions}
            interventionEvents={interventionEvents}
            onSaveWebsite={handleSaveWebsite}
            onDeleteWebsite={handleDeleteWebsite}
            onRegisterNativeHost={handleRegisterNativeHost}
            onUpdateInterventionSettings={handleUpdateInterventionSettings}
            onGrantOverride={handleGrantOverride}
            onClearIntervention={handleClearIntervention}
          />
        ) : activeSection === "applications" ? (
          <ApplicationsPage
            applications={applications}
            onUpdateApp={handleUpdateAppConfig}
          />
        ) : activeSection === "character" ? (
          <CharacterPage
            snapshot={characterSnapshot}
            settings={companionSettings}
            analytics={analytics}
            onChangeState={handleStateChange}
            onRename={handleRename}
            onUpdateCustomization={handleUpdateCustomization}
            onUpdateSettings={handleUpdateCompanionSettings}
          />
        ) : (
          <SettingsPage
            monitoringSettings={monitoringSettings}
            permissions={permissions}
            onUpdateMonitoring={handleUpdateMonitoring}
            onClearHistory={handleClearHistory}
          />
        )}
      </main>
    </div>
  );
}

export default App;
