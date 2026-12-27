import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { applyAppearance, readableOn, type Settings } from "./api";
import { translator } from "./i18n";
import { INNER_RATIO, Linear, Radial, slicePath } from "./menu";
import { Bar } from "./overlay";
import { ShortcutField } from "./settings";
import { display, fromEvent } from "./shortcut";

const listeners = new Map<string, (event: { payload: unknown }) => void>();
vi.mock("@tauri-apps/api/event", () => ({
  listen: (name: string, handler: (event: { payload: unknown }) => void) => {
    listeners.set(name, handler);
    return Promise.resolve(() => undefined);
  },
}));

afterEach(cleanup);
const t = translator("en");
const look = {
  theme: "system", accent: "#3f7d6e", font_family: "", font_size: 15, overlay_width: 560, overlay_position: "bottom",
  overlay_opacity: 1, show_overlay: true, show_waveform: true, show_timer: true, reduced_motion: false,
} as const;
const menu: Settings["menu"] = {
  enabled: true, style: "radial", placement: "beside", actions: ["copy", "translate", "google_translate", "edit"],
  timeout_ms: 3000, pause_on_hover: true, size: 208,
};
const bar = (state: Parameters<typeof Bar>[0]["state"], language = "en") =>
  render(<Bar state={state} levels={[0, 0.5, 1, 0, 0]} look={look} language={language} />);

describe("bar", () => {
  it("shows partial text, and a placeholder before the first word", () => {
    const { rerender, container } = bar({ status: "listening", text: "", started_ms: 65_000 });
    expect(screen.getByText("Listening")).toBeTruthy();
    expect(screen.getByText("1:05")).toBeTruthy();
    rerender(<Bar state={{ status: "listening", text: "สวัสดีครับ" }} levels={[]} look={look} language="en" />);
    expect(container.textContent).toContain("สวัสดีครับ");
  });
  it("says where to return when focus moved", () => {
    bar({ status: "listening", text: "ignored", waiting_for: "Notes" });
    expect(screen.getByText("Return to Notes to continue typing")).toBeTruthy();
  });
  it("translates notices", () => {
    bar({ status: "notice", text: "Copied" }, "th");
    expect(screen.getByText("คัดลอกแล้ว")).toBeTruthy();
  });
  it("renders nothing when hidden", () => {
    expect(bar({ status: "hidden", text: "" }).container.innerHTML).toBe("");
  });
});

describe("menu", () => {
  it("marks the selected action in both styles", () => {
    for (const Style of [Radial, Linear]) {
      const { container } = render(<Style menu={menu} view={{ visible: true, selected: 1, center: false }} t={t} />);
      expect(screen.getAllByRole("menuitem")).toHaveLength(4);
      expect(container.querySelectorAll(".fill-accent, .bg-accent")).toHaveLength(1);
      cleanup();
    }
  });
  it("draws slice 0 around 12 o'clock", () => {
    const [x, y] = slicePath(0, 4, 100, 34).slice(1).split("A")[0]?.split(" ").map(Number) ?? [];
    expect(x).toBeLessThan(0);
    expect(y).toBeLessThan(0);
  });
  it("uses the same geometry as the hit test in Rust", () => {
    const rust = readFileSync("src-tauri/src/geometry.rs", "utf8");
    expect(rust).toContain(`INNER_RATIO: f64 = ${INNER_RATIO};`);
  });
});

describe("shortcuts", () => {
  const key = (over: object) => ({ key: "a", code: "KeyA", ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...over });
  it("uses physical keys so the Thai layout works", () => {
    expect(fromEvent(key({ key: "ฟ", ctrlKey: true, altKey: true }))).toBe("Control+Alt+A");
    expect(fromEvent(key({ key: "Alt", code: "AltLeft", altKey: true }))).toBeNull();
  });
  it("displays per platform", () => {
    expect(display("Control+Alt+Space", "macos")).toBe("⌃ ⌥ Space");
    expect(display("Control+Alt+Space", "windows")).toBe("Ctrl + Alt + Space");
    expect(display("Control+Mouse4", "windows")).toBe("Ctrl + Mouse back");
    expect(display("Mouse7", "macos")).toBe("Mouse 7");
  });
  it("records and cancels", async () => {
    const onChange = vi.fn();
    render(<ShortcutField id="x" value="F9" platform="macos" t={t} onChange={onChange} />);
    const button = screen.getByText("F9");
    fireEvent.click(button);
    fireEvent.keyDown(button, { key: "Escape", code: "Escape" });
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.click(button);
    fireEvent.keyDown(button, { key: "Control", code: "ControlLeft", ctrlKey: true });
    expect(button.textContent).toBe("⌃ …");
    fireEvent.keyDown(button, { key: "d", code: "KeyD", ctrlKey: true });
    await waitFor(() => expect(onChange).toHaveBeenCalledWith("Control+D"));
  });
  it("records a mouse button only while recording", async () => {
    const onChange = vi.fn();
    render(<ShortcutField id="x" value="F9" platform="windows" t={t} onChange={onChange} />);
    const press = () => act(() => listeners.get("mouse_shortcut")?.({ payload: "Mouse4" }));
    press();
    fireEvent.click(screen.getByText("F9"));
    press();
    await waitFor(() => expect(onChange).toHaveBeenCalledWith("Mouse4"));
    expect(onChange).toHaveBeenCalledTimes(1);
  });
});

describe("appearance", () => {
  const settings = (over: object) => ({ general: { language: "th" }, appearance: { ...look, ...over } }) as unknown as Settings;
  it("follows the system unless a theme is chosen", () => {
    applyAppearance(settings({}), true);
    expect(document.documentElement.dataset.theme).toBe("dark");
    applyAppearance(settings({ theme: "light", reduced_motion: true }), true);
    expect(document.documentElement.dataset).toMatchObject({ theme: "light", motion: "reduced" });
  });
  it("keeps text on the accent readable", () => {
    expect(readableOn("#ffee88")).toBe("#000000");
    expect(readableOn("#3f7d6e")).toBe("#ffffff");
  });
});
