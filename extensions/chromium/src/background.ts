import { ExtensionTracker, type BrowserAdapter } from "../../shared/src";

declare const chrome: {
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
      addListener(
        cb: (
          msg: unknown,
          sender: unknown,
          sendResponse: (res: unknown) => void
        ) => boolean | void
      ): void;
    };
  };
  tabs: {
    query(queryInfo: { active: boolean; lastFocusedWindow: boolean }): Promise<Array<{ id?: number; url?: string }>>;
    update(tabId: number, updateProperties: { url: string }): Promise<unknown>;
    remove(tabId: number): Promise<void>;
    onActivated: { addListener(cb: (info: { tabId: number }) => void): void };
    onUpdated: {
      addListener(cb: (tabId: number, info: { url?: string; status?: string }) => void): void;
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
  browserName: "chrome",
  extensionVersion: chrome.runtime.getManifest().version,
  connectNative: (hostName) => chrome.runtime.connectNative(hostName),
  getActiveTab: async () => {
    const tabs = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
    const tab = tabs[0];
    if (!tab || typeof tab.id !== "number") return null;
    return { id: tab.id, url: tab.url };
  },
  redirectTab: async (tabId, targetUrl) => {
    await chrome.tabs.update(tabId, { url: targetUrl });
  },
  closeTab: async (tabId) => {
    await chrome.tabs.remove(tabId);
  },
  getBlockedPageUrl: (domain, reason) =>
    `${chrome.runtime.getURL("blocked.html")}?domain=${encodeURIComponent(domain)}&reason=${encodeURIComponent(reason)}`,
};

const tracker = new ExtensionTracker(adapter);
tracker.ensureConnected();

chrome.idle.setDetectionInterval(60);
chrome.alarms.create("tabbit-heartbeat", { periodInMinutes: 0.25 });

chrome.tabs.onActivated.addListener((info) => {
  tracker.handleTabActivated(info.tabId).catch(() => {});
});

chrome.tabs.onUpdated.addListener((tabId, changeInfo) => {
  if (changeInfo.url) {
    tracker.handleTabNavigated(tabId, changeInfo.url).catch(() => {});
  }
});

chrome.windows.onFocusChanged.addListener((windowId) => {
  tracker
    .handleWindowFocusChanged(windowId !== chrome.windows.WINDOW_ID_NONE)
    .catch(() => {});
});

chrome.idle.onStateChanged.addListener((state) => {
  tracker.handleIdleStateChanged(state);
});

chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === "tabbit-heartbeat") {
    tracker.handleHeartbeat(15).catch(() => {});
  }
});

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (!msg || typeof msg !== "object") return false;
  const typed = msg as { type?: string; domain?: string; reason?: string };
  if (typed.type === "GET_STATUS") {
    sendResponse(tracker.getStatus());
    return false;
  }
  if (typed.type === "RECONNECT") {
    const ok = tracker.ensureConnected();
    sendResponse({ ok, status: tracker.getStatus() });
    return false;
  }
  if (typed.type === "OVERRIDE_REQUEST" && typed.domain) {
    tracker.send("OVERRIDE_REQUEST", {
      domain: typed.domain,
      reason: typed.reason ?? "User requested override",
    });
    sendResponse({ ok: true });
    return false;
  }
  return false;
});
