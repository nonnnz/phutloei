const MODIFIERS = ["Control", "Alt", "Shift", "Meta", "AltGraph", "CapsLock", "Fn"];

/** Turns a key press into Tauri's shortcut syntax, or null while only modifiers are held. */
export function fromEvent(e: Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">) {
  if (MODIFIERS.includes(e.key) || !e.code) return null;
  const parts = [];
  if (e.ctrlKey) parts.push("Control");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Super");
  // `code` is the physical key, so shortcuts also work while the Thai layout is active.
  return [...parts, e.code.replace(/^(Key|Digit)/, "")].join("+");
}

const MAC: Record<string, string> = { Control: "⌃", Alt: "⌥", Shift: "⇧", Super: "⌘" };

export function display(shortcut: string, platform: string) {
  if (!shortcut) return "";
  const parts = shortcut.split("+").map((p) => p.replace(/^Arrow/, ""));
  if (platform === "macos") return parts.map((p) => MAC[p] ?? p).join(" ");
  return parts.map((p) => (p === "Control" ? "Ctrl" : p === "Super" ? "Win" : p)).join(" + ");
}
