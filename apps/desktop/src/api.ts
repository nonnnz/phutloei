import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";

export type Theme = "system" | "light" | "dark";
export type MenuAction = "copy" | "translate" | "google_translate" | "edit" | "paste_again";

/** Mirrors `src-tauri/src/settings.rs`. */
export interface Settings {
  version: number;
  general: {
    start_at_login: boolean;
    language: string;
    check_updates: boolean;
    onboarded: boolean;
  };
  shortcuts: Record<ShortcutName, string>;
  dictation: {
    activation: "toggle" | "push_to_talk";
    output: "insert" | "review" | "copy_only";
    insert_method: "type" | "paste";
    space_between_phrases: boolean;
  };
  audio: {
    device: string;
    silence_ms: number;
    min_speech_ms: number;
    max_segment_ms: number;
    vad_threshold: number;
    pre_roll_ms: number;
    post_roll_ms: number;
    sounds: boolean;
  };
  appearance: {
    theme: Theme;
    accent: string;
    font_family: string;
    font_size: number;
    overlay_width: number;
    overlay_position: "bottom" | "top";
    overlay_opacity: number;
    show_overlay: boolean;
    show_waveform: boolean;
    show_timer: boolean;
    reduced_motion: boolean;
  };
  menu: {
    enabled: boolean;
    style: "radial" | "linear";
    placement: "beside" | "centered";
    actions: MenuAction[];
    timeout_ms: number;
    pause_on_hover: boolean;
    size: number;
  };
  engine: {
    model: string;
    threads: number;
    device: string;
    retention_minutes: number;
    preload: boolean;
    translation: "local" | "openai_compatible";
    remote_url: string;
    remote_model: string;
  };
  text: {
    normalize: boolean;
    script_spacing: boolean;
    vocabulary: boolean;
    spelling: boolean;
    punctuation: boolean;
    numbers: boolean;
    fillers: boolean;
    enhancement: boolean;
    packs: string[];
    personal: Record<string, string>;
  };
  privacy: { history: boolean; allow_remote: boolean; google_translate_confirmed: boolean };
}

export type ShortcutName =
  | "dictate"
  | "push_to_talk"
  | "cancel"
  | "commit"
  | "copy_last"
  | "paste_last"
  | "translate_last"
  | "toggle_overlay"
  | "open_settings";

export interface Model {
  id: string;
  kind: "asr" | "translation";
  name: string;
  variant: string;
  summary: string;
  languages: string[];
  streaming: boolean;
  license: string;
  license_url: string;
  attribution: string;
  revision: string;
  size: number;
  ram_mb: number | null;
  installed: boolean;
  downloading: boolean;
  update_available: boolean;
}

export interface LastSession {
  transcript: string;
  raw: string;
  phrases: string[];
  app: string;
}

export interface System {
  platform: string;
  version: string;
  accessibility: boolean;
  data_dir: string;
}

export const call = invoke;
export const engine = <T>(request: string, args: { model?: string; path?: string } = {}) =>
  invoke<T>("engine", { request, ...args });

export function useEvent<T>(name: string, handler: (payload: T) => void) {
  const latest = useRef(handler);
  useEffect(() => {
    latest.current = handler;
  });
  useEffect(() => {
    const off = listen<T>(name, (e) => latest.current(e.payload));
    return () => void off.then((f) => f());
  }, [name]);
}

export function applyAppearance(settings: Settings, dark: boolean) {
  const { appearance, general } = settings;
  const root = document.documentElement;
  const theme = appearance.theme === "system" ? (dark ? "dark" : "light") : appearance.theme;
  root.dataset.theme = theme;
  root.dataset.motion = appearance.reduced_motion ? "reduced" : "";
  root.lang = general.language;
  root.style.setProperty("--accent", appearance.accent);
  root.style.setProperty("--on-accent", readableOn(appearance.accent));
  if (appearance.font_family) {
    root.style.setProperty("--font", `"${appearance.font_family.replace(/["\\]/g, "")}", system-ui`);
  } else {
    root.style.removeProperty("--font");
  }
}

/** Black or white, whichever has the higher WCAG contrast on the colour. */
export function readableOn(hex: string): string {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  const luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return 1.05 / (luminance + 0.05) >= (luminance + 0.05) / 0.05 ? "#ffffff" : "#000000";
}

/** Settings shared by every window, kept in sync with changes made in any of them. */
export function useSettings() {
  const [settings, setSettings] = useState<Settings>();
  useEffect(() => {
    void invoke<Settings>("get_settings").then(setSettings);
  }, []);
  useEvent<Settings>("settings", setSettings);
  useEffect(() => {
    if (!settings) return;
    const query = matchMedia("(prefers-color-scheme: dark)");
    const update = () => applyAppearance(settings, query.matches);
    update();
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, [settings]);
  return [settings, setSettings] as const;
}
