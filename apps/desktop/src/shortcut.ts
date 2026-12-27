const MODIFIERS = ["Control", "Alt", "Shift", "Meta", "AltGraph", "CapsLock", "Fn"];

type Keys = Pick<KeyboardEvent, "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

function modifiers(e: Keys) {
  const parts = [];
  if (e.ctrlKey) parts.push("Control");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Super");
  return parts;
}

/** The modifiers held right now, shown while the user is still choosing a key. */
export const held = (e: Keys) => modifiers(e).join("+");

/** Turns a key press into Tauri's shortcut syntax, or null while only modifiers are held. */
export function fromEvent(e: Keys & Pick<KeyboardEvent, "key" | "code">) {
  if (MODIFIERS.includes(e.key) || !e.code) return null;
  // `code` is the physical key, so shortcuts also work while the Thai layout is active.
  return [...modifiers(e), e.code.replace(/^(Key|Digit)/, "")].join("+");
}

const MAC: Record<string, string> = { Control: "⌃", Alt: "⌥", Shift: "⇧", Super: "⌘" };

const BUTTONS: Record<string, string> = { Mouse3: "Mouse wheel", Mouse4: "Mouse back", Mouse5: "Mouse forward" };

export function display(shortcut: string, platform: string) {
  if (!shortcut) return "";
  const parts = shortcut.split("+").map((p) => BUTTONS[p] ?? p.replace(/^Arrow/, "").replace(/^Mouse(?=\d)/, "Mouse "));
  if (platform === "macos") return parts.map((p) => MAC[p] ?? p).join(" ");
  return parts.map((p) => (p === "Control" ? "Ctrl" : p === "Super" ? "Win" : p)).join(" + ");
}
