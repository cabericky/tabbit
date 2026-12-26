import type {
  BrowserExtensionEnvelope,
  InterventionCommandPayload,
  RulesSyncPayload,
  WebsiteRuleEntry,
} from "@tabbit/types";
import { NATIVE_MESSAGING_HOST_NAME } from "@tabbit/constants";
import { extractTrackableDomain, findBlockingRule } from "./domain";

export interface NativePortLike {
  postMessage(message: unknown): void;
  onMessage: { addListener(cb: (msg: unknown) => void): void };
  onDisconnect: { addListener(cb: () => void): void };
  disconnect(): void;
}

export interface BrowserTabInfo {
  id: number;
  url?: string;
}

export interface BrowserAdapter {
  browserName: "chrome" | "firefox" | "edge";
  extensionVersion: string;
  connectNative(hostName: string): NativePortLike;
  getActiveTab(): Promise<BrowserTabInfo | null>;
  redirectTab(tabId: number, targetUrl: string): Promise<void>;
  closeTab(tabId: number): Promise<void>;
  getBlockedPageUrl(domain: string, reason: string): string;
  nowIso?: () => string;
}

export interface ExtensionStatusSnapshot {
  connected: boolean;
  activeDomain: string | null;
  lastError: string | null;
  rulesCount: number;
}

function makeMessageId(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  return `msg-${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

/** Shared WebExtension tracker coordinating Native Messaging and domain telemetry. */
export class ExtensionTracker {
  private port: NativePortLike | null = null;
  private rules: WebsiteRuleEntry[] = [];
  private closeTabEnabled = false;
  private activeDomain: string | null = null;
  private activeTabId: number | null = null;
  private lastError: string | null = null;
  private isIdle = false;
  private isFocused = true;

  constructor(private readonly adapter: BrowserAdapter) {}

  private timestamp(): string {
    return this.adapter.nowIso ? this.adapter.nowIso() : new Date().toISOString();
  }

  public getStatus(): ExtensionStatusSnapshot {
    return {
      connected: this.port !== null,
      activeDomain: this.activeDomain,
      lastError: this.lastError,
      rulesCount: this.rules.length,
    };
  }

  public ensureConnected(): boolean {
    if (this.port) return true;
    try {
      const port = this.adapter.connectNative(NATIVE_MESSAGING_HOST_NAME);
      port.onMessage.addListener((msg) => this.handleIncomingMessage(msg));
      port.onDisconnect.addListener(() => {
        this.port = null;
      });
      this.port = port;
      this.lastError = null;
      this.send("HELLO", {
        browser: this.adapter.browserName,
        extensionVersion: this.adapter.extensionVersion,
        capabilities: ["tab_active", "navigation", "idle", "block_page"],
      });
      return true;
    } catch (err) {
      this.port = null;
      this.lastError =
        err instanceof Error ? err.message : "Failed to connect to Tabbit host";
      return false;
    }
  }

  public send<T>(
    type: BrowserExtensionEnvelope<T>["type"],
    payload: T
  ): boolean {
    if (!this.port && !this.ensureConnected()) {
      return false;
    }
    try {
      const envelope: BrowserExtensionEnvelope<T> = {
        version: 1,
        id: makeMessageId(),
        timestamp: this.timestamp(),
        type,
        payload,
      };
      this.port?.postMessage(envelope);
      return true;
    } catch (err) {
      this.port = null;
      this.lastError =
        err instanceof Error ? err.message : "Native Messaging send error";
      return false;
    }
  }

  public handleIncomingMessage(raw: unknown): void {
    if (!raw || typeof raw !== "object") return;
    const envelope = raw as Partial<BrowserExtensionEnvelope>;

    if (envelope.type === "RULES_SYNC" && envelope.payload) {
      const payload = envelope.payload as RulesSyncPayload;
      if (Array.isArray(payload.websites)) {
        this.rules = payload.websites;
      }
      this.closeTabEnabled = Boolean(payload.closeTabEnabled);
      return;
    }

    if (envelope.type === "INTERVENTION_COMMAND" && envelope.payload) {
      const cmd = envelope.payload as InterventionCommandPayload;
      if (cmd.stage === "grace") {
        this.lastError = cmd.reason;
        return;
      }
      if (cmd.stage === "break_completed" || cmd.stage === "normal") {
        this.lastError = null;
        return;
      }
      if (
        cmd.stage === "enforcement" &&
        this.activeTabId !== null &&
        this.activeDomain === cmd.domain
      ) {
        if (cmd.action === "close_tab" && this.closeTabEnabled) {
          this.adapter.closeTab(this.activeTabId).catch(() => {});
          this.activeDomain = null;
        } else if (cmd.action === "block_page") {
          const url = this.adapter.getBlockedPageUrl(cmd.domain, cmd.reason);
          this.adapter.redirectTab(this.activeTabId, url).catch(() => {});
          this.activeDomain = null;
        }
      }
      return;
    }

    if (envelope.type === "ERROR" && envelope.payload) {
      const payload = envelope.payload as { message?: string };
      if (payload.message) {
        this.lastError = payload.message;
      }
    }
  }

  public async handleTabActivated(tabId: number): Promise<void> {
    this.activeTabId = tabId;
    const tab = await this.adapter.getActiveTab();
    if (!tab || tab.id !== tabId) return;
    await this.processTabUrl(tab.id, tab.url, "TAB_ACTIVE");
  }

  public async handleTabNavigated(tabId: number, url?: string): Promise<void> {
    if (this.activeTabId !== null && this.activeTabId !== tabId) {
      // Check blocking on navigation even for non-focused tabs.
      if (url) {
        const rule = findBlockingRule(url, this.rules);
        if (rule) {
          await this.enforceBlock(tabId, rule.domain, "Blocked by Tabbit rules");
        }
      }
      return;
    }
    await this.processTabUrl(tabId, url, "NAVIGATION");
  }

  public async handleWindowFocusChanged(focused: boolean): Promise<void> {
    this.isFocused = focused;
    this.send("BROWSER_FOCUS_CHANGED", {
      state: focused ? "active" : "unfocused",
    });
    if (focused) {
      const tab = await this.adapter.getActiveTab();
      if (tab) {
        this.activeTabId = tab.id;
        await this.processTabUrl(tab.id, tab.url, "TAB_ACTIVE");
      }
    }
  }

  public handleIdleStateChanged(state: "active" | "idle" | "locked"): void {
    this.isIdle = state !== "active";
    this.send("BROWSER_IDLE", { state });
  }

  public async handleHeartbeat(elapsedSeconds = 15): Promise<void> {
    if (this.isIdle || !this.isFocused || !this.activeDomain) return;
    this.send("HEARTBEAT", {
      activeDomain: this.activeDomain,
      elapsedSeconds,
    });
  }

  private async processTabUrl(
    tabId: number,
    url: string | undefined,
    eventType: "TAB_ACTIVE" | "NAVIGATION"
  ): Promise<void> {
    if (url) {
      const rule = findBlockingRule(url, this.rules);
      if (rule) {
        await this.enforceBlock(tabId, rule.domain, "Blocked by your Tabbit settings");
        this.activeDomain = null;
        return;
      }
    }

    const domain = extractTrackableDomain(url);
    this.activeDomain = domain;
    this.send(eventType, {
      tabId,
      domain,
    });
  }

  private async enforceBlock(
    tabId: number,
    domain: string,
    reason: string
  ): Promise<void> {
    if (this.closeTabEnabled) {
      await this.adapter.closeTab(tabId);
    } else {
      const target = this.adapter.getBlockedPageUrl(domain, reason);
      await this.adapter.redirectTab(tabId, target);
    }
  }
}
