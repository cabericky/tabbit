import { ExtensionTracker, type BrowserAdapter } from "../../shared/src";

declare const browser: {
  runtime: {
    getManifest(): { version: string };
    getURL(path: string): string;
    connectNative(hostName: string): {
      postMessage(msg: unknown): void;
      onMessage: { addListener(cb: (msg: unknown) => void): void };
      onDisconnect: { addListener(cb: () => void): void };
      disconnect(): void;
    };
    onMessage: {
      addListener(cb: (msg: unknown) => Promise<unknown> | void): void;
    };
  };
  tabs: {
    query(queryInfo: { active: boolean; currentWindow: boolean }): Promise<Array<{ id?: number; url?: string }>>;
    update(tabId: number, updateProperties: { url: string }): Promise<unknown>;
    remove(tabId: number): Promise<void>;
    onActivated: { addListener(cb: (info: { tabId: number }) => void): void };
    onUpdated: {
      addListener(cb: (tabId: number, info: { url?: string }) => void): void;
    };
  };
  windows: {
    WINDOW_ID_NONE: number;
    onFocusChanged: { addListener(cb: (windowId: number) => void): void };
  };
  idle: {
    setDetectionInterval(intervalInSeconds: number): void;
    onStateChanged: {
      addListener(cb: (state: "active" | "idle" | "locked") => void): void;
    };
  };
  alarms: {
    create(name: string, alarmInfo: { periodInMinutes: number }): void;
    onAlarm: { addListener(cb: (alarm: { name: string }) => void): void };
  };
};

const adapter: BrowserAdapter = {
  browserName: "firefox",
  extensionVersion: browser.runtime.getManifest().version,
  connectNative: (hostName) => browser.runtime.connectNative(hostName),
  getActiveTab: async () => {
    const tabs = await browser.tabs.query({ active: true, currentWindow: true });
    const tab = tabs[0];
    if (!tab || typeof tab.id !== "number") return null;
    return { id: tab.id, url: tab.url };
  },
  redirectTab: async (tabId, targetUrl) => {
    await browser.tabs.update(tabId, { url: targetUrl });
  },
  closeTab: async (tabId) => {
    await browser.tabs.remove(tabId);
  },
  getBlockedPageUrl: (domain, reason) =>
    `${browser.runtime.getURL("blocked.html")}?domain=${encodeURIComponent(domain)}&reason=${encodeURIComponent(reason)}`,
};

const tracker = new ExtensionTracker(adapter);
tracker.ensureConnected();

browser.idle.setDetectionInterval(60);
browser.alarms.create("tabbit-heartbeat", { periodInMinutes: 0.25 });

browser.tabs.onActivated.addListener((info) => {
  tracker.handleTabActivated(info.tabId).catch(() => {});
});

browser.tabs.onUpdated.addListener((tabId, changeInfo) => {
  if (changeInfo.url) {
    tracker.handleTabNavigated(tabId, changeInfo.url).catch(() => {});
  }
});

browser.windows.onFocusChanged.addListener((windowId) => {
  tracker
    .handleWindowFocusChanged(windowId !== browser.windows.WINDOW_ID_NONE)
    .catch(() => {});
});

browser.idle.onStateChanged.addListener((state) => {
  tracker.handleIdleStateChanged(state);
});

browser.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === "tabbit-heartbeat") {
    tracker.handleHeartbeat(15).catch(() => {});
  }
});

browser.runtime.onMessage.addListener((msg) => {
  if (!msg || typeof msg !== "object") return undefined;
  const typed = msg as { type?: string; domain?: string; reason?: string };
  if (typed.type === "GET_STATUS") {
    return Promise.resolve(tracker.getStatus());
  }
  if (typed.type === "RECONNECT") {
    const ok = tracker.ensureConnected();
    return Promise.resolve({ ok, status: tracker.getStatus() });
  }
  if (typed.type === "OVERRIDE_REQUEST" && typed.domain) {
    tracker.send("OVERRIDE_REQUEST", {
      domain: typed.domain,
      reason: typed.reason ?? "User requested override",
    });
    return Promise.resolve({ ok: true });
  }
  return undefined;
});
