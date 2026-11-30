// Release facts. Every link names its tag because GitHub's "latest" skips pre-releases, and this
// version is published as a pre-release (see AGENTS.md, Rule 7).
export const VERSION = "4.2.0-rc11";
export const TAG = `v${VERSION}`;
const BASE = `https://github.com/prashantchataut/whirlpool/releases/download/${TAG}`;

export const REPO = "https://github.com/prashantchataut/whirlpool";
export const RELEASE_URL = `${REPO}/releases/tag/${TAG}`;
export const SUMS_URL = `${BASE}/SHA256SUMS.txt`;
export const CAPTURES_URL = `${REPO}/tree/main/docs/captures`;

/** Direct download of the x64 installer. */
export const EXE_URL = `${BASE}/Whirlpool-Setup.exe`;

export const FILES = [
  { arch: "x64", kind: "Installer", name: "Whirlpool-Setup.exe", url: `${BASE}/Whirlpool-Setup.exe` },
  { arch: "ARM64", kind: "Installer", name: "Whirlpool-Setup-arm64.exe", url: `${BASE}/Whirlpool-Setup-arm64.exe` },
  { arch: "x64", kind: "Portable", name: "Whirlpool-x64.zip", url: `${BASE}/Whirlpool-x64.zip` },
  { arch: "ARM64", kind: "Portable", name: "Whirlpool-arm64.zip", url: `${BASE}/Whirlpool-arm64.zip` },
] as const;

/** SHA-256 and size of each asset, copied from the published release's SHA256SUMS.txt and asset list. */
export const META: Record<string, { sha: string; size: string }> = {};
