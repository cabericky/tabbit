declare const browser: {
  runtime: {
    sendMessage(msg: unknown): Promise<unknown>;
  };
};

interface StatusResponse {
  connected: boolean;
  activeDomain: string | null;
  lastError: string | null;
}

function renderStatus(res?: StatusResponse) {
  const badge = document.getElementById("status-badge");
  const domainEl = document.getElementById("active-domain");
  const errorEl = document.getElementById("error-text");
  if (!badge || !domainEl || !errorEl || !res) return;

  badge.textContent = res.connected ? "Connected" : "Disconnected";
  badge.className = `badge ${res.connected ? "ok" : "err"}`;
  domainEl.textContent = res.activeDomain ?? "None";
  errorEl.textContent = res.lastError ?? "";
}

browser.runtime
  .sendMessage({ type: "GET_STATUS" })
  .then((res) => renderStatus(res as StatusResponse))
  .catch(() => {});

document.getElementById("reconnect-btn")?.addEventListener("click", () => {
  browser.runtime
    .sendMessage({ type: "RECONNECT" })
    .then((res) => {
      const typed = res as { status?: StatusResponse } | undefined;
      renderStatus(typed?.status);
    })
    .catch(() => {});
});
