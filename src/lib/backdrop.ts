interface UserAgentData {
  getHighEntropyValues(hints: string[]): Promise<{ platformVersion?: string }>;
}

/** Ab dieser `platformVersion` ist es Windows 11, das als erstes Mica kennt. */
const WINDOWS_11 = 13;

/**
 * Lässt den Mica-Effekt des Fensters nur durchscheinen, wenn Windows ihn auch zeichnet.
 * Unter Windows 10 oder bei abgeschalteten Transparenzeffekten bleibt der Hintergrund deckend.
 */
export async function enableMica() {
  const { userAgentData } = navigator as Navigator & { userAgentData?: UserAgentData };
  const values = await userAgentData?.getHighEntropyValues(["platformVersion"]);
  if (Number.parseInt(values?.platformVersion ?? "0", 10) < WINDOWS_11) return;

  const reduced = window.matchMedia("(prefers-reduced-transparency: reduce)");
  const apply = () => document.documentElement.classList.toggle("mica", !reduced.matches);
  apply();
  reduced.addEventListener("change", apply);
}
