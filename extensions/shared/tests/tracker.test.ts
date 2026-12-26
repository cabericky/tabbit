import { describe, expect, it, vi } from "vitest";
import {
  extractTrackableDomain,
  findBlockingRule,
  matchesException,
} from "../src/domain";
import {
  ExtensionTracker,
  type BrowserAdapter,
  type NativePortLike,
} from "../src/tracker";

describe("extension domain helpers", () => {
  it("extracts hostnames and ignores internal browser schemes", () => {
    expect(
      extractTrackableDomain("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
    ).toBe("youtube.com");
    expect(extractTrackableDomain("http://docs.github.com/en")).toBe(
      "docs.github.com"
    );
    expect(extractTrackableDomain("chrome://extensions")).toBeNull();
    expect(extractTrackableDomain("about:blank")).toBeNull();
  });

  it("matches domain exceptions and blocks distracting sites", () => {
    const rules = [
      {
        domain: "youtube.com",
        exceptionPattern: "music.youtube.com, /playlist",
        category: "video_entertainment" as const,
        dailyLimitSeconds: 900,
        isBlocked: true,
        isEnabled: true,
      },
    ];

    expect(
      findBlockingRule("https://www.youtube.com/watch?v=123", rules)?.domain
    ).toBe("youtube.com");
    expect(
      findBlockingRule("https://www.youtube.com/playlist?list=1", rules)
    ).toBeNull();
    expect(matchesException("https://music.youtube.com/", "music.youtube.com")).toBe(
      true
    );
  });
});

describe("ExtensionTracker", () => {
  it("sends HELLO, tracks active tabs, handles idle, and blocks synced sites", async () => {
    const posted: unknown[] = [];
    let messageHandler: ((msg: unknown) => void) | null = null;
    const redirectTab = vi.fn().mockResolvedValue(undefined);

    const mockPort: NativePortLike = {
      postMessage: (m) => posted.push(m),
      onMessage: {
        addListener: (cb) => {
          messageHandler = cb;
        },
      },
      onDisconnect: { addListener: () => {} },
      disconnect: () => {},
    };

    const adapter: BrowserAdapter = {
      browserName: "chrome",
      extensionVersion: "0.1.0",
      connectNative: () => mockPort,
      getActiveTab: async () => ({
        id: 10,
        url: "https://www.reddit.com/r/rust",
      }),
      redirectTab,
      closeTab: async () => {},
      getBlockedPageUrl: (d, r) => `chrome-extension://abc/blocked.html?domain=${d}&reason=${r}`,
    };

    const tracker = new ExtensionTracker(adapter);
    await tracker.handleTabActivated(10);

    expect(posted.length).toBe(2); // HELLO + TAB_ACTIVE
    expect((posted[1] as { payload: { domain: string } }).payload.domain).toBe(
      "reddit.com"
    );

    // Push RULES_SYNC blocking reddit.com
    messageHandler?.({
      version: 1,
      id: "sync-1",
      timestamp: "2026-12-24T00:00:00Z",
      type: "RULES_SYNC",
      payload: {
        websites: [
          {
            domain: "reddit.com",
            exceptionPattern: null,
            category: "communication",
            dailyLimitSeconds: 600,
            isBlocked: true,
            isEnabled: true,
          },
        ],
        closeTabEnabled: false,
        graceSeconds: 60,
      },
    });

    await tracker.handleTabNavigated(10, "https://www.reddit.com/r/programming");
    expect(redirectTab).toHaveBeenCalledTimes(1);

    // Push INTERVENTION_COMMAND enforcement while active on another domain
    await tracker.handleTabNavigated(10, "https://news.ycombinator.com");
    messageHandler?.({
      version: 1,
      id: "int-1",
      timestamp: "2026-12-24T00:01:00Z",
      type: "INTERVENTION_COMMAND",
      payload: {
        domain: "news.ycombinator.com",
        stage: "enforcement",
        action: "block_page",
        reason: "Daily limit reached",
      },
    });
    expect(redirectTab).toHaveBeenCalledTimes(2);

    tracker.handleIdleStateChanged("idle");
    expect(
      (posted[posted.length - 1] as { type: string }).type
    ).toBe("BROWSER_IDLE");
  });
});
