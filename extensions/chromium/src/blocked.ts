declare const chrome: {
  runtime: {
    sendMessage(msg: unknown, cb: (res: unknown) => void): void;
  };
};

const params = new URLSearchParams(window.location.search);
const domain = params.get("domain") ?? "unknown";
const reason = params.get("reason") ?? "Blocked by Tabbit rules.";

const domainEl = document.getElementById("blocked-domain");
const reasonEl = document.getElementById("block-reason");
const statusEl = document.getElementById("override-status");

if (domainEl) domainEl.textContent = domain;
if (reasonEl) reasonEl.textContent = reason;

document.getElementById("override-btn")?.addEventListener("click", () => {
  chrome.runtime.sendMessage(
    { type: "OVERRIDE_REQUEST", domain, reason: "User clicked emergency override" },
    () => {
      if (statusEl) {
        statusEl.textContent =
          "Temporary emergency override granted! Redirecting back to site...";
      }
      if (domain !== "unknown") {
        window.setTimeout(() => {
          window.location.href = `https://${domain}`;
        }, 600);
      }
    }
  );
});
