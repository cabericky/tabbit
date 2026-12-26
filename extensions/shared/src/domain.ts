import type { WebsiteRuleEntry } from "@tabbit/types";

const IGNORED_PROTOCOLS = new Set([
  "chrome:",
  "chrome-extension:",
  "edge:",
  "about:",
  "moz-extension:",
  "file:",
  "devtools:",
]);

/** Extracts a normalized hostname (without `www.` or port) from a browser tab URL. */
export function extractTrackableDomain(rawUrl?: string | null): string | null {
  if (!rawUrl || typeof rawUrl !== "string") return null;
  try {
    const parsed = new URL(rawUrl);
    if (IGNORED_PROTOCOLS.has(parsed.protocol)) {
      return null;
    }
    if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
      return null;
    }
    const host = parsed.hostname.toLowerCase().replace(/^www\./, "");
    if (!host || !host.includes(".")) {
      return null;
    }
    return host;
  } catch {
    return null;
  }
}

/** Checks whether a URL matches a comma-separated exception pattern list. */
export function matchesException(
  rawUrl: string,
  exceptionPattern?: string | null
): boolean {
  if (!exceptionPattern || !exceptionPattern.trim()) return false;
  let parsed: URL;
  try {
    parsed = new URL(rawUrl);
  } catch {
    return false;
  }
  const host = parsed.hostname.toLowerCase().replace(/^www\./, "");
  const hostAndPath = `${host}${parsed.pathname}${parsed.search}`.toLowerCase();

  const patterns = exceptionPattern
    .split(",")
    .map((p) => p.trim().toLowerCase())
    .filter(Boolean);

  return patterns.some((pattern) => {
    if (pattern.startsWith("/")) {
      return parsed.pathname.toLowerCase().startsWith(pattern);
    }
    return host === pattern || hostAndPath.includes(pattern);
  });
}

/** Evaluates synced backend website rules to see if a navigation URL is currently blocked. */
export function findBlockingRule(
  rawUrl: string,
  rules: WebsiteRuleEntry[]
): WebsiteRuleEntry | null {
  const domain = extractTrackableDomain(rawUrl);
  if (!domain) return null;

  for (const rule of rules) {
    if (!rule.isEnabled || !rule.isBlocked) continue;
    const ruleDomain = rule.domain.toLowerCase().replace(/^www\./, "");
    const domainMatch =
      domain === ruleDomain || domain.endsWith(`.${ruleDomain}`);
    if (!domainMatch) continue;
    if (matchesException(rawUrl, rule.exceptionPattern)) {
      return null;
    }
    return rule;
  }

  return null;
}
