export type ProductivityCategory = "productive" | "neutral" | "distracting";

export type WebsiteCategory =
  | "productive"
  | "neutral"
  | "distracting"
  | "social_media"
  | "video_entertainment"
  | "communication"
  | "custom";

export interface WebsiteRecord {
  id: number;
  domain: string;
  exceptionPattern: string | null;
  category: WebsiteCategory;
  dailyLimitSeconds: number | null;
  isBlocked: boolean;
  isEnabled: boolean;
  todaySeconds: number;
}

export interface BrowserExtensionStatus {
  connected: boolean;
  browser: string | null;
  extensionVersion: string | null;
  activeDomain: string | null;
  lastSeenAt: string | null;
}

export interface NativeMessagingRegistrationStatus {
  hostName: string;
  hostBinaryPath: string;
  hostBinaryExists: boolean;
  chromiumRegistered: boolean;
  edgeRegistered: boolean;
  firefoxRegistered: boolean;
  message: string;
}

export interface WebsiteRuleEntry {
  domain: string;
  exceptionPattern: string | null;
  category: WebsiteCategory;
  dailyLimitSeconds: number | null;
  isBlocked: boolean;
  isEnabled: boolean;
}

export interface RulesSyncPayload {
  websites: WebsiteRuleEntry[];
  closeTabEnabled: boolean;
  graceSeconds: number;
}

export interface InterventionCommandPayload {
  domain: string;
  stage: InterventionStage;
  action: "none" | "block_page" | "close_tab";
  reason: string;
  resumeAt?: string | null;
}

export interface InterventionSettings {
  approachingThresholdPercent: number;
  gracePeriodSeconds: number;
  closeTabEnabled: boolean;
  requireBreakToRestore: boolean;
  overrideDurationMinutes: number;
  notificationsEnabled: boolean;
}

export interface InterventionStatusEntry {
  domain: string;
  stage: InterventionStage;
  actionTaken: "none" | "block_page" | "close_tab";
  graceRemainingSeconds: number | null;
  overrideExpiresAt: string | null;
  reason: string;
}

export interface InterventionEventRecord {
  id: number;
  targetType: "app" | "website";
  targetName: string;
  stage: InterventionStage;
  actionTaken: string;
  overridden: boolean;
  occurredAt: string;
}

export type CharacterState =
  | "IDLE"
  | "WALKING"
  | "HAPPY"
  | "CONCERNED"
  | "WARNING"
  | "RUNNING"
  | "BREAK"
  | "SLEEPING"
  | "CELEBRATING";

export type InterventionStage =
  | "normal"
  | "approaching"
  | "limit_reached"
  | "grace"
  | "enforcement"
  | "break_completed";

export interface FocusSettings {
  focusDurationMinutes: number;
  shortBreakMinutes: number;
  longBreakMinutes: number;
  longBreakInterval: number;
  autoStartBreaks: boolean;
  mandatoryBreaks: boolean;
}

export type TimerMode = "idle" | "focus" | "short_break" | "long_break";
export type TimerRunStatus = "idle" | "running" | "paused";

export interface FocusTimerSnapshot {
  mode: TimerMode;
  status: TimerRunStatus;
  activeSessionId: number | null;
  activeFocusSessionId: number | null;
  plannedSeconds: number;
  remainingSeconds: number;
  elapsedSeconds: number;
  completedFocusInCycle: number;
  mandatoryBreakActive: boolean;
  startedAt: string | null;
}

export interface FocusSessionRecord {
  id: number;
  plannedDurationSeconds: number;
  startedAt: string;
  endedAt: string | null;
  durationSeconds: number;
  completed: boolean;
  status: string;
}

export interface BreakSessionRecord {
  id: number;
  breakType: "short" | "long";
  focusSessionId: number | null;
  plannedDurationSeconds: number;
  startedAt: string;
  endedAt: string | null;
  durationSeconds: number;
  completed: boolean;
}

export interface FocusHistory {
  focusSessions: FocusSessionRecord[];
  breakSessions: BreakSessionRecord[];
}

export type CharacterType = "classic" | "mint" | "sunset" | "midnight";

export interface CharacterCustomization {
  accentColor: string;
}

export interface CharacterSnapshot {
  name: string;
  characterType: CharacterType;
  state: CharacterState;
  experience: number;
  level: number;
  message: string | null;
  customization: CharacterCustomization;
}

export interface DailyTrendPoint {
  date: string;
  appSeconds: number;
  websiteSeconds: number;
  distractingSeconds: number;
  focusMinutes: number;
  breaksCompleted: number;
}

export interface UsageBreakdownItem {
  name: string;
  identifier: string;
  category: string;
  totalSeconds: number;
}

export interface FocusStreakSummary {
  currentStreakDays: number;
  longestStreakDays: number;
  totalFocusMinutes: number;
  totalCompletedFocus: number;
  totalCompletedBreaks: number;
}

export interface AchievementItem {
  id: string;
  title: string;
  description: string;
  unlocked: boolean;
  progress: number;
  target: number;
}

export interface AnalyticsOverview {
  periodDays: number;
  dailyScreenTimeSeconds: number;
  weeklyScreenTimeSeconds: number;
  dailyDistractingSeconds: number;
  weeklyDistractingSeconds: number;
  dailyTrends: DailyTrendPoint[];
  topApplications: UsageBreakdownItem[];
  topDistractingWebsites: UsageBreakdownItem[];
  streaks: FocusStreakSummary;
  achievements: AchievementItem[];
}

export interface CompanionSettings {
  visible: boolean;
  alwaysOnTop: boolean;
  positionX: number | null;
  positionY: number | null;
  animationSpeed: number;
}

export interface ApplicationRecord {
  id: number;
  appName: string;
  executableIdentifier: string;
  category: ProductivityCategory;
  dailyLimitSeconds: number | null;
  isEnabled: boolean;
  todaySeconds: number;
}

export interface ActivityLogEntry {
  id: number;
  activityType: "app" | "website";
  targetName: string;
  executableIdentifier: string | null;
  category: ProductivityCategory;
  startedAt: string;
  endedAt: string;
  durationSeconds: number;
  isIdle: boolean;
}

export interface MonitoringSettings {
  enabled: boolean;
  idleThresholdSeconds: number;
}

export interface MonitoringPermissionStatus {
  platform: string;
  granted: boolean;
  canRequest: boolean;
  message: string;
}

export interface LiveActivityStatus {
  currentAppName: string | null;
  currentExecutable: string | null;
  isIdle: boolean;
  idleSeconds: number;
  monitoringEnabled: boolean;
}

export interface DashboardSummary {
  dailyScreenTimeSeconds: number;
  distractingAppSeconds: number;
  distractingWebsiteSeconds: number;
  focusCompletedToday: number;
  breaksCompletedToday: number;
  character: CharacterSnapshot;
}

export interface BrowserExtensionEnvelope<T = unknown> {
  version: 1;
  id: string;
  timestamp: string;
  type:
    | "HELLO"
    | "TAB_ACTIVE"
    | "NAVIGATION"
    | "BROWSER_IDLE"
    | "BROWSER_FOCUS_CHANGED"
    | "HEARTBEAT"
    | "OVERRIDE_REQUEST"
    | "RULES_SYNC"
    | "INTERVENTION_COMMAND"
    | "ACK"
    | "ERROR";
  payload: T;
}
