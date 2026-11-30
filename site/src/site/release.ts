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
export const META: Record<string, { sha: string; size: string }> = {
  "Whirlpool-Setup.exe": { sha: "d432ab5b66c93fb97c85a5d79a2ca89f3d2bd95d582402e33aa3f4e3809134d8", size: "11.4 MB" },
  "Whirlpool-Setup-arm64.exe": { sha: "80d025684cc824d36a51c472e6838cbf30bb1c7f6467d1e47e47019d1ed4620c", size: "11.0 MB" },
  "Whirlpool-x64.zip": { sha: "0aabc0c1ad831c2880d348760294b7ac1a48c1f7189c8e7f27dd448866d8b231", size: "10.7 MB" },
  "Whirlpool-arm64.zip": { sha: "1e98fa4728b9f4c39b99b7d2c5c87ced62260ddd5f6466cf869f24c394bc2cf2", size: "10.2 MB" },
};
