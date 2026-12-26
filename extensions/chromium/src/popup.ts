declare const chrome: {
  runtime: {
    sendMessage(msg: unknown, cb: (res: unknown) => void): void;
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

chrome.runtime.sendMessage({ type: "GET_STATUS" }, (res) => {
  renderStatus(res as StatusResponse);
});

document.getElementById("reconnect-btn")?.addEventListener("click", () => {
  chrome.runtime.sendMessage({ type: "RECONNECT" }, (res) => {
    const typed = res as { status?: StatusResponse } | undefined;
    renderStatus(typed?.status);
  });
});
