import {
  AudioLines, Box, CircleDot, Keyboard, Lock, Palette, Settings2, SlidersHorizontal, SpellCheck, Rocket, type LucideIcon,
} from "lucide-react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import {
  call, engine, useEvent, useSettings, type MenuAction, type Model, type Settings, type ShortcutName, type System,
} from "./api";
import { translator, type T } from "./i18n";
import { ACTIONS } from "./menu";
import { mount } from "./mount";
import { display, fromEvent, held } from "./shortcut";
import { Button, Group, Input, Row, Select, Slider, Toggle } from "./ui";

const SECTIONS = [
  ["setup", "Setup", Rocket],
  ["general", "General", Settings2],
  ["shortcuts", "Shortcuts", Keyboard],
  ["audio", "Audio", AudioLines],
  ["appearance", "Appearance", Palette],
  ["menu", "Action menu", CircleDot],
  ["models", "Models", Box],
  ["text", "Text", SpellCheck],
  ["privacy", "Privacy", Lock],
  ["advanced", "Advanced", SlidersHorizontal],
] as const satisfies readonly (readonly [string, string, LucideIcon])[];

type SectionId = (typeof SECTIONS)[number][0];
type Patch = <K extends keyof Settings>(section: K, value: Partial<Settings[K]>) => void;
interface Props {
  settings: Settings;
  patch: Patch;
  t: T;
  system: System;
  replace: (s: Settings) => void;
}

const seconds = (ms: number) => `${(ms / 1000).toFixed(1)} s`;
const milliseconds = (ms: number) => `${ms} ms`;
const megabytes = (bytes: number) => `${Math.round(bytes / 1e6)} MB`;
const JSON_FILES = [{ name: "JSON", extensions: ["json"] }];

export function ShortcutField({ id, value, platform, t, onChange }: {
  id: string;
  value: string;
  platform: string;
  t: T;
  onChange: (v: string) => void;
}) {
  const [recording, setRecording] = useState(false);
  const [keys, setKeys] = useState("");
  // Active shortcuts are paused meanwhile, or pressing one would run it instead of recording it.
  const record = async (on: boolean) => {
    setRecording(on);
    setKeys("");
    await call("record_shortcut", { on }).catch(() => undefined);
  };
  // Side buttons come from the system hook, because web views do not report all of them.
  useEvent<string>("mouse_shortcut", (shortcut) => {
    if (recording) void record(false).then(() => onChange(shortcut));
  });
  return (
    <>
      <button
        id={id}
        type="button"
        className={`h-8 min-w-36 rounded-md border bg-raised px-3 ${recording ? "border-accent" : "border-line"}`}
        onClick={() => void record(true)}
        onBlur={() => recording && void record(false)}
        onKeyUp={(e) => recording && setKeys(held(e.nativeEvent))}
        onKeyDown={(e) => {
          if (!recording) return;
          if (e.key === "Tab" && !e.ctrlKey && !e.altKey && !e.metaKey) return;
          e.preventDefault();
          if (e.key === "Escape" && !e.ctrlKey && !e.altKey && !e.metaKey) return void record(false);
          const shortcut = fromEvent(e.nativeEvent);
          if (!shortcut) return setKeys(held(e.nativeEvent));
          void record(false).then(() => onChange(shortcut));
        }}
      >
        {recording ? (keys ? `${display(keys, platform)} …` : t("Press keys")) : display(value, platform) || <span className="text-muted">{t("Not set")}</span>}
      </button>
      <Button variant="quiet" className="px-1" disabled={!value} onClick={() => onChange("")}>
        {t("Clear")}
      </Button>
    </>
  );
}

const without = <V,>(record: Record<string, V>, key: string) =>
  Object.fromEntries(Object.entries(record).filter(([k]) => k !== key));

function useModels() {
  const [models, setModels] = useState<Model[]>([]);
  const [progress, setProgress] = useState<Record<string, number>>({});
  const [errors, setErrors] = useState<Record<string, string>>({});
  const refresh = useCallback(() => {
    engine<{ models: Model[] }>("models.list").then((r) => setModels(r.models), (e) => setErrors({ list: String(e) }));
  }, []);
  useEffect(refresh, [refresh]);
  useEvent<{ kind: string; model: string; done: number; total: number }>("engine", (e) => {
    if (e.kind === "download") setProgress((p) => ({ ...p, [e.model]: e.done / e.total }));
  });
  const run = async (request: string, model: string) => {
    setErrors((x) => without(x, model));
    if (request === "models.download") setProgress((p) => ({ ...p, [model]: 0 }));
    let ok = true;
    try {
      await engine(request, { model });
    } catch (e) {
      ok = false;
      if (e !== "cancelled") setErrors((x) => ({ ...x, [model]: String(e) }));
    }
    if (request !== "models.cancel") setProgress((x) => without(x, model));
    refresh();
    return ok;
  };
  return { models, progress, errors, refresh, run };
}

function ModelRow({ model, manager, active, t, onUse }: {
  model: Model;
  manager: ReturnType<typeof useModels>;
  active: boolean;
  t: T;
  onUse?: () => void;
}) {
  const progress = manager.progress[model.id];
  const error = manager.errors[model.id];
  const facts = [
    model.languages.join(", ").toUpperCase(),
    megabytes(model.size),
    model.ram_mb && `${model.ram_mb} MB RAM`,
    model.kind === "asr" && t(model.streaming ? "Live" : "Phrase by phrase"),
  ].filter(Boolean);
  return (
    <div className="border-b border-line py-3">
      <div className="flex items-start justify-between gap-4">
        <div className="min-w-0">
          <p>
            <span className="font-medium">{model.name}</span> <span className="text-muted">{model.variant}</span>
          </p>
          <p>{t(model.summary)}</p>
          <p className="text-[12.5px] text-muted">{facts.join(" · ")}</p>
          <p className="text-[12.5px] text-muted select-text">
            {model.license} · {model.attribution}
          </p>
        </div>
        <div className="flex shrink-0 items-center gap-2">
          {progress !== undefined ? (
            <Button onClick={() => void manager.run("models.cancel", model.id)}>{t("Cancel")}</Button>
          ) : model.installed ? (
            <>
              <Button variant="quiet" onClick={() => void manager.run("models.remove", model.id)}>{t("Remove")}</Button>
              {onUse && (
                <Button variant={active ? "primary" : "outline"} aria-pressed={active} onClick={onUse}>
                  {t(active ? "In use" : "Use")}
                </Button>
              )}
            </>
          ) : (
            <Button onClick={() => void manager.run("models.download", model.id)}>
              {t(model.update_available ? "Update" : "Download")}
            </Button>
          )}
        </div>
      </div>
      {progress !== undefined && <progress className="mt-2 h-1 w-full accent-accent" value={progress} max={1} />}
      {error && <p role="alert" className="text-danger">{t(error)}</p>}
    </div>
  );
}

function Setup({ settings, patch, t, system }: Props) {
  const manager = useModels();
  const [trusted, setTrusted] = useState(system.accessibility);
  useEffect(() => {
    if (trusted) return;
    const id = setInterval(() => void call<System>("system").then((s) => setTrusted(s.accessibility)), 1000);
    return () => clearInterval(id);
  }, [trusted]);
  const speech = manager.models.filter((m) => m.kind === "asr");
  const chosen = speech.find((m) => m.id === settings.engine.model);
  const translation = manager.models.find((m) => m.kind === "translation");
  return (
    <>
      <p className="mb-6 max-w-prose">
        {t("Click any text field, press the shortcut, and speak. Each phrase is typed when you pause.")}
      </p>
      <Group title={t("Speech model")}>
        {speech.filter((m) => m.streaming).map((m) => (
          <ModelRow key={m.id} model={m} manager={manager} t={t} active={m.id === chosen?.id} onUse={() => patch("engine", { model: m.id })} />
        ))}
      </Group>
      {translation && (
        <Group title={t("Translation, optional")}>
          <ModelRow model={translation} manager={manager} t={t} active={false} />
        </Group>
      )}
      {system.platform === "macos" && (
        <Group title={t("Permissions")}>
          <Row label={t("Accessibility")} hint={t("Needed to type into other apps.")}>
            {(id) =>
              trusted ? (
                <span className="text-muted">{t("Allowed")}</span>
              ) : (
                <Button id={id} onClick={() => void call("request_permission", { kind: "accessibility" })}>{t("Allow")}</Button>
              )
            }
          </Row>
          <Row label={t("Microphone")} hint={t("macOS asks the first time you dictate.")}>
            {(id) => (
              <Button id={id} variant="quiet" onClick={() => void call("request_permission", { kind: "microphone" })}>{t("Open settings")}</Button>
            )}
          </Row>
        </Group>
      )}
      <Row label={t("Start or stop dictation")}>
        {() => <span className="font-medium">{display(settings.shortcuts.dictate, system.platform)}</span>}
      </Row>
      {!settings.general.onboarded && (
        <Button
          variant="primary"
          className="mt-4"
          disabled={!chosen?.installed}
          onClick={() => patch("general", { onboarded: true })}
        >
          {t("Finish setup")}
        </Button>
      )}
    </>
  );
}

function General({ settings, patch, t, system }: Props) {
  const { general, dictation } = settings;
  const [update, setUpdate] = useState("");
  const check = (install: boolean) =>
    void call<string | null>("update", { install }).then((v) => setUpdate(v ?? "none"), (e) => setUpdate(String(e)));
  const available = /^\d/.test(update);
  return (
    <>
      <Group>
        <Row label={t("Start at login")}>
          {(id) => <Toggle id={id} checked={general.start_at_login} onChange={(v) => patch("general", { start_at_login: v })} />}
        </Row>
        <Row label={t("Language")}>
          {(id) => (
            <Select id={id} value={general.language as "en" | "th"} options={[["en", "English"], ["th", "ไทย"]]} onChange={(v) => patch("general", { language: v })} />
          )}
        </Row>
      </Group>
      <Group title={t("Dictation")}>
        <Row label={t("When a phrase is ready")}>
          {(id) => (
            <Select
              id={id}
              value={dictation.output}
              options={[["insert", t("Type it into the app")], ["review", t("Review everything first")], ["copy_only", t("Copy to the clipboard")]]}
              onChange={(v) => patch("dictation", { output: v })}
            />
          )}
        </Row>
        <Row label={t("Typing method")} hint={t("Use pasting for apps that miss characters.")}>
          {(id) => (
            <Select id={id} value={dictation.insert_method} options={[["type", t("Type")], ["paste", t("Paste")]]} onChange={(v) => patch("dictation", { insert_method: v })} />
          )}
        </Row>
        <Row label={t("Space between phrases")}>
          {(id) => <Toggle id={id} checked={dictation.space_between_phrases} onChange={(v) => patch("dictation", { space_between_phrases: v })} />}
        </Row>
      </Group>
      <Group title={t("Updates")}>
        <Row label={t("Check when Phutloei starts")} hint={t("Contacts GitHub. Nothing about you is sent.")}>
          {(id) => <Toggle id={id} checked={general.check_updates} onChange={(v) => patch("general", { check_updates: v })} />}
        </Row>
        <Row label={`Phutloei ${system.version}`} hint={update && (available ? `${t("Available")}: ${update}` : t(update === "none" ? "Up to date" : update))}>
          {(id) => (
            <Button id={id} onClick={() => check(available)}>{t(available ? "Install and restart" : "Check now")}</Button>
          )}
        </Row>
      </Group>
    </>
  );
}

const SHORTCUTS: [ShortcutName, string][] = [
  ["dictate", "Start or stop dictation"],
  ["push_to_talk", "Push to talk"],
  ["commit", "Finish the current phrase"],
  ["cancel", "Cancel dictation"],
  ["copy_last", "Copy last transcript"],
  ["paste_last", "Insert last transcript"],
  ["translate_last", "Translate last transcript"],
  ["toggle_overlay", "Show or hide the bar"],
  ["open_settings", "Open settings"],
];

function Shortcuts({ settings, patch, t, system }: Props) {
  const [errors, setErrors] = useState<Record<string, string>>({});
  useEffect(() => {
    void call<Record<string, string>>("shortcut_errors").then(setErrors);
  }, [settings.shortcuts]);
  return (
    <>
      <Group>
        <Row label={t("Main shortcut")}>
          {(id) => (
            <Select
              id={id}
              value={settings.dictation.activation}
              options={[["toggle", t("Press to start, press to stop")], ["push_to_talk", t("Hold to talk")]]}
              onChange={(v) => patch("dictation", { activation: v })}
            />
          )}
        </Row>
      </Group>
      <Group>
        {SHORTCUTS.map(([name, label]) => (
          <Row key={name} label={t(label)} error={errors[name] && t(errors[name])}>
            {(id) => (
              <ShortcutField id={id} t={t} platform={system.platform} value={settings.shortcuts[name]} onChange={(v) => patch("shortcuts", { [name]: v })} />
            )}
          </Row>
        ))}
      </Group>
      <p className="mb-4 max-w-prose text-muted">
        {t("Click a box, then press keys or a side button on your mouse. A side button you use here no longer goes back or forward.")}
      </p>
      <Button
        onClick={() =>
          patch("shortcuts", {
            dictate: "Control+Alt+Space", push_to_talk: "", cancel: "Control+Alt+Escape", commit: "Control+Alt+Enter",
            copy_last: "", paste_last: "", translate_last: "", toggle_overlay: "", open_settings: "",
          })
        }
      >
        {t("Reset shortcuts")}
      </Button>
    </>
  );
}

function Audio({ settings, patch, t }: Props) {
  const { audio } = settings;
  const [devices, setDevices] = useState<{ id: string; name: string }[]>([]);
  const [testing, setTesting] = useState(false);
  const [level, setLevel] = useState(0);
  const [error, setError] = useState("");
  useEffect(() => void call<typeof devices>("microphones").then(setDevices), []);
  useEvent<number>("level", setLevel);
  useEffect(() => {
    if (!testing) return;
    call("monitor_microphone", { on: true }).catch((e) => setError(String(e)));
    return () => void call("monitor_microphone", { on: false });
  }, [testing, audio.device]);
  return (
    <>
      <Group title={t("Microphone")}>
        <Row label={t("Input")}>
          {(id) => (
            <Select id={id} value={audio.device} options={[["", t("System default")], ...devices.map((d) => [d.id, d.name] as const)]} onChange={(v) => patch("audio", { device: v })} />
          )}
        </Row>
        <Row label={t("Input level")} hint={t("The microphone is on only while testing.")} error={error}>
          {(id) => (
            <>
              {testing && <meter className="w-32" min={0} max={1} value={level} />}
              <Button id={id} onClick={() => { setError(""); setLevel(0); setTesting(!testing); }}>{t(testing ? "Stop" : "Test")}</Button>
            </>
          )}
        </Row>
      </Group>
      <Group title={t("Pauses")}>
        <Row label={t("Pause before a phrase is typed")}>
          {(id) => <Slider id={id} min={300} max={2000} step={50} value={audio.silence_ms} format={milliseconds} onChange={(v) => patch("audio", { silence_ms: v })} />}
        </Row>
        <Row label={t("Speech threshold")} hint={t("Raise it in noisy rooms. Lower it for quiet voices.")}>
          {(id) => <Slider id={id} min={0.1} max={0.9} step={0.05} value={audio.vad_threshold} format={(v) => v.toFixed(2)} onChange={(v) => patch("audio", { vad_threshold: v })} />}
        </Row>
        <Row label={t("Shortest phrase")}>
          {(id) => <Slider id={id} min={0} max={600} step={20} value={audio.min_speech_ms} format={milliseconds} onChange={(v) => patch("audio", { min_speech_ms: v })} />}
        </Row>
        <Row label={t("Longest phrase")}>
          {(id) => <Slider id={id} min={5000} max={60000} step={1000} value={audio.max_segment_ms} format={seconds} onChange={(v) => patch("audio", { max_segment_ms: v })} />}
        </Row>
        <Row label={t("Audio kept before speech")}>
          {(id) => <Slider id={id} min={0} max={1000} step={20} value={audio.pre_roll_ms} format={milliseconds} onChange={(v) => patch("audio", { pre_roll_ms: v })} />}
        </Row>
        <Row label={t("Audio kept after speech")}>
          {(id) => <Slider id={id} min={0} max={1000} step={20} value={audio.post_roll_ms} format={milliseconds} onChange={(v) => patch("audio", { post_roll_ms: v })} />}
        </Row>
      </Group>
      <Row label={t("Play a sound when dictation starts and stops")}>
        {(id) => <Toggle id={id} checked={audio.sounds} onChange={(v) => patch("audio", { sounds: v })} />}
      </Row>
    </>
  );
}

function Appearance({ settings, patch, t }: Props) {
  const look = settings.appearance;
  const set = (v: Partial<Settings["appearance"]>) => patch("appearance", v);
  return (
    <>
      <Group>
        <Row label={t("Theme")}>
          {(id) => <Select id={id} value={look.theme} options={[["system", t("System")], ["light", t("Light")], ["dark", t("Dark")]]} onChange={(theme) => set({ theme })} />}
        </Row>
        <Row label={t("Accent colour")}>
          {(id) => <input id={id} type="color" className="h-8 w-12" value={look.accent} onChange={(e) => set({ accent: e.target.value })} />}
        </Row>
        <Row label={t("Font")} hint={t("Leave empty for IBM Plex Sans Thai.")}>
          {(id) => <Input id={id} value={look.font_family} onChange={(e) => set({ font_family: e.target.value })} />}
        </Row>
        <Row label={t("Reduce motion")}>
          {(id) => <Toggle id={id} checked={look.reduced_motion} onChange={(v) => set({ reduced_motion: v })} />}
        </Row>
      </Group>
      <Group title={t("Dictation bar")}>
        <Row label={t("Show while dictating")}>
          {(id) => <Toggle id={id} checked={look.show_overlay} onChange={(v) => set({ show_overlay: v })} />}
        </Row>
        <Row label={t("Position")}>
          {(id) => <Select id={id} value={look.overlay_position} options={[["bottom", t("Bottom")], ["top", t("Top")]]} onChange={(v) => set({ overlay_position: v })} />}
        </Row>
        <Row label={t("Greatest width")}>
          {(id) => <Slider id={id} min={280} max={1000} step={20} value={look.overlay_width} format={(v) => `${v} px`} onChange={(v) => set({ overlay_width: v })} />}
        </Row>
        <Row label={t("Text size")}>
          {(id) => <Slider id={id} min={11} max={28} step={1} value={look.font_size} format={(v) => `${v} px`} onChange={(v) => set({ font_size: v })} />}
        </Row>
        <Row label={t("Opacity")}>
          {(id) => <Slider id={id} min={0.4} max={1} step={0.02} value={look.overlay_opacity} format={(v) => `${Math.round(v * 100)}%`} onChange={(v) => set({ overlay_opacity: v })} />}
        </Row>
        <Row label={t("Waveform")}>
          {(id) => <Toggle id={id} checked={look.show_waveform} onChange={(v) => set({ show_waveform: v })} />}
        </Row>
        <Row label={t("Timer")}>
          {(id) => <Toggle id={id} checked={look.show_timer} onChange={(v) => set({ show_timer: v })} />}
        </Row>
      </Group>
    </>
  );
}

function ActionMenu({ settings, patch, t }: Props) {
  const { menu } = settings;
  const set = (v: Partial<Settings["menu"]>) => patch("menu", v);
  const all = Object.keys(ACTIONS) as MenuAction[];
  const replace = (index: number, value: MenuAction | "") => {
    const next = [...menu.actions];
    if (value === "") next.splice(index, 1);
    else next[index] = value;
    set({ actions: next });
  };
  return (
    <>
      <Group>
        <Row label={t("Show after dictation")}>
          {(id) => <Toggle id={id} checked={menu.enabled} onChange={(v) => set({ enabled: v })} />}
        </Row>
        <Row label={t("Style")}>
          {(id) => <Select id={id} value={menu.style} options={[["radial", t("Wheel")], ["linear", t("List")]]} onChange={(v) => set({ style: v })} />}
        </Row>
        <Row label={t("Position")}>
          {(id) => <Select id={id} value={menu.placement} options={[["beside", t("Beside the pointer")], ["centered", t("Around the pointer")]]} onChange={(v) => set({ placement: v })} />}
        </Row>
        <Row label={t("Wheel size")}>
          {(id) => <Slider id={id} min={160} max={320} step={8} value={menu.size} format={(v) => `${v} px`} onChange={(v) => set({ size: v })} />}
        </Row>
        <Row label={t("Close after")}>
          {(id) => <Slider id={id} min={1000} max={10000} step={500} value={menu.timeout_ms} format={seconds} onChange={(v) => set({ timeout_ms: v })} />}
        </Row>
        <Row label={t("Stay open under the pointer")}>
          {(id) => <Toggle id={id} checked={menu.pause_on_hover} onChange={(v) => set({ pause_on_hover: v })} />}
        </Row>
      </Group>
      <Group title={t("Actions, clockwise from the top")}>
        {menu.actions.map((action, i) => (
          <Row key={action} label={String(i + 1)}>
            {(id) => (
              <Select
                id={id}
                value={action as MenuAction | ""}
                options={[...all.filter((a) => a === action || !menu.actions.includes(a)).map((a) => [a, t(ACTIONS[a].label)] as const), ["", t("Remove")] as const]}
                onChange={(v) => replace(i, v)}
              />
            )}
          </Row>
        ))}
        {menu.actions.length < all.length && (
          <Button className="mt-3" onClick={() => set({ actions: [...menu.actions, ...all.filter((a) => !menu.actions.includes(a)).slice(0, 1)] })}>
            {t("Add action")}
          </Button>
        )}
      </Group>
    </>
  );
}

function Models({ settings, patch, t }: Props) {
  const manager = useModels();
  const { engine: e } = settings;
  const [importError, setImportError] = useState("");
  const importFolder = async () => {
    const path = await open({ directory: true });
    if (!path) return;
    setImportError("");
    await engine("models.import", { path }).catch((x) => setImportError(String(x)));
    manager.refresh();
  };
  const list = (kind: Model["kind"]) => manager.models.filter((m) => m.kind === kind);
  return (
    <>
      <Group title={t("Speech")}>
        {list("asr").map((m) => (
          <ModelRow key={m.id} model={m} manager={manager} t={t} active={m.id === e.model} onUse={() => patch("engine", { model: m.id })} />
        ))}
      </Group>
      <Group title={t("Translation")}>
        {list("translation").map((m) => <ModelRow key={m.id} model={m} manager={manager} t={t} active={false} />)}
        <Row label={t("Translate with")}>
          {(id) => (
            <Select id={id} value={e.translation} options={[["local", t("This computer")], ["openai_compatible", t("Ollama or compatible server")]]} onChange={(v) => patch("engine", { translation: v })} />
          )}
        </Row>
      </Group>
      <Group title={t("Performance")}>
        <Row label={t("CPU threads")}>
          {(id) => <Slider id={id} min={0} max={16} step={1} value={e.threads} format={(v) => (v ? String(v) : t("Auto"))} onChange={(v) => patch("engine", { threads: v })} />}
        </Row>
        <Row label={t("Load the model when Phutloei starts")} hint={t("Dictation starts faster but uses memory.")}>
          {(id) => <Toggle id={id} checked={e.preload} onChange={(v) => patch("engine", { preload: v })} />}
        </Row>
        <Row label={t("Free memory when unused for")}>
          {(id) => <Slider id={id} min={0} max={120} step={5} value={e.retention_minutes} format={(v) => (v ? `${v} min` : t("Never"))} onChange={(v) => patch("engine", { retention_minutes: v })} />}
        </Row>
      </Group>
      <Button onClick={() => void importFolder()}>{t("Import model folder")}</Button>
      {(importError || manager.errors.list) && <p role="alert" className="mt-2 text-danger">{t(importError || manager.errors.list || "")}</p>}
    </>
  );
}

function Text({ settings, patch, t, replace }: Props) {
  const { text } = settings;
  const [packs, setPacks] = useState<{ id: string; name: string; entries: number }[]>([]);
  const [spoken, setSpoken] = useState("");
  const [written, setWritten] = useState("");
  const [error, setError] = useState("");
  useEffect(() => void call<typeof packs>("vocabulary_packs").then(setPacks), []);
  const stages = [
    ["normalize", "Clean up Thai characters", ""],
    ["script_spacing", "Space between Thai and English", ""],
    ["vocabulary", "Use vocabulary", ""],
    ["punctuation", "Keep punctuation from the model", ""],
    ["spelling", "Correct Thai spelling", "Changes only unknown words with one possible correction."],
    ["numbers", "Write large numbers as digits", ""],
    ["fillers", "Remove filler words", ""],
    ["enhancement", "Offer grammar improvement", "Adds a button to the transcript editor. Uses the server in Privacy."],
  ] as const;
  const add = () => {
    if (!spoken.trim() || !written.trim()) return;
    patch("text", { personal: { ...text.personal, [spoken.trim()]: written.trim() } });
    setSpoken("");
    setWritten("");
  };
  const importWords = async () => {
    const path = await open({ filters: JSON_FILES });
    if (path) await call<Settings>("import_vocabulary", { path }).then(replace, (e) => setError(String(e)));
  };
  const exportWords = async () => {
    const path = await save({ defaultPath: "phutloei-vocabulary.json", filters: JSON_FILES });
    if (path) await call("export_vocabulary", { path }).catch((e) => setError(String(e)));
  };
  return (
    <>
      <Group title={t("Processing")}>
        {stages.map(([key, label, hint]) => (
          <Row key={key} label={t(label)} hint={hint && t(hint)}>
            {(id) => <Toggle id={id} checked={text[key]} onChange={(v) => patch("text", { [key]: v })} />}
          </Row>
        ))}
      </Group>
      <Group title={t("Your words")}>
        {Object.entries(text.personal).map(([from, to]) => (
          <Row key={from} label={`${from} → ${to}`}>
            {(id) => (
              <Button id={id} variant="quiet" aria-label={`${t("Remove")} ${from}`} onClick={() => patch("text", { personal: Object.fromEntries(Object.entries(text.personal).filter(([k]) => k !== from)) })}>
                {t("Remove")}
              </Button>
            )}
          </Row>
        ))}
        <form className="flex gap-2 py-3" onSubmit={(e) => { e.preventDefault(); add(); }}>
          <Input className="flex-1" aria-label={t("Heard as")} placeholder={t("Heard as")} value={spoken} onChange={(e) => setSpoken(e.target.value)} />
          <Input className="flex-1" aria-label={t("Write as")} placeholder={t("Write as")} value={written} onChange={(e) => setWritten(e.target.value)} />
          <Button type="submit" disabled={!spoken.trim() || !written.trim()}>{t("Add")}</Button>
        </form>
        <div className="flex gap-2 pt-3">
          <Button onClick={() => void importWords()}>{t("Import")}</Button>
          <Button onClick={() => void exportWords()}>{t("Export")}</Button>
        </div>
        {error && <p role="alert" className="mt-2 text-danger">{t(error)}</p>}
      </Group>
      <Group title={t("Vocabulary packs")}>
        {packs.map((p) => (
          <Row key={p.id} label={p.name} hint={`${p.entries} ${t("terms")}`}>
            {(id) => (
              <Toggle id={id} checked={text.packs.includes(p.id)} onChange={(on) => patch("text", { packs: on ? [...text.packs, p.id] : text.packs.filter((x) => x !== p.id) })} />
            )}
          </Row>
        ))}
      </Group>
    </>
  );
}

function Privacy({ settings, patch, t }: Props) {
  const { privacy, engine: e } = settings;
  const [history, setHistory] = useState<{ id: number; created: string; app: string; transcript: string }[]>([]);
  const [key, setKey] = useState("");
  const [message, setMessage] = useState("");
  const [confirming, setConfirming] = useState(false);
  const refresh = useCallback(() => void call<typeof history>("history_list").then(setHistory), []);
  useEffect(refresh, [refresh]);
  const report = (work: Promise<unknown>, done: string) => void work.then(() => setMessage(done), (x) => setMessage(String(x))).then(refresh);
  return (
    <>
      <p className="mb-4 max-w-prose">
        {t("Speech is recognised on this computer. Audio is never saved. Phutloei has no telemetry.")}
      </p>
      <Group>
        <Row label={t("Keep transcript history")} hint={t("Stored unencrypted on this computer.")}>
          {(id) => <Toggle id={id} checked={privacy.history} onChange={(v) => patch("privacy", { history: v })} />}
        </Row>
        <Row label={t("Open Google Translate without asking")}>
          {(id) => <Toggle id={id} checked={privacy.google_translate_confirmed} onChange={(v) => patch("privacy", { google_translate_confirmed: v })} />}
        </Row>
      </Group>
      <Group title={t("Language server")}>
        <Row label={t("Allow servers outside this computer")} hint={t("Transcripts you translate or improve are sent there.")}>
          {(id) => <Toggle id={id} checked={privacy.allow_remote} onChange={(v) => patch("privacy", { allow_remote: v })} />}
        </Row>
        <Row label={t("Address")}>
          {(id) => <Input id={id} className="w-64" value={e.remote_url} onChange={(x) => patch("engine", { remote_url: x.target.value })} />}
        </Row>
        <Row label={t("Model name")}>
          {(id) => <Input id={id} className="w-64" value={e.remote_model} onChange={(x) => patch("engine", { remote_model: x.target.value })} />}
        </Row>
        <Row label={t("API key")} hint={t("Stored in the system keychain.")}>
          {(id) => (
            <>
              <Input id={id} type="password" autoComplete="off" value={key} onChange={(x) => setKey(x.target.value)} />
              <Button onClick={() => { report(call("set_api_key", { key: key || null }), t("Saved")); setKey(""); }}>{t("Save")}</Button>
            </>
          )}
        </Row>
      </Group>
      {history.length > 0 && (
        <Group title={t("History")}>
          <ul className="max-h-64 overflow-auto">
            {history.map((h) => (
              <li key={h.id} className="border-b border-line py-2 select-text">
                <p>{h.transcript}</p>
                <p className="text-[12.5px] text-muted">{new Date(h.created).toLocaleString()} {h.app}</p>
              </li>
            ))}
          </ul>
        </Group>
      )}
      <Button
        variant="danger"
        onBlur={() => setConfirming(false)}
        onClick={() => {
          if (!confirming) return setConfirming(true);
          setConfirming(false);
          report(call("delete_local_data"), t("Deleted"));
        }}
      >
        {t(confirming ? "Delete permanently?" : "Delete transcripts and API key")}
      </Button>
      {message && <p role="status" className="mt-2 text-muted">{message}</p>}
    </>
  );
}

function Advanced({ t, replace, system }: Props) {
  const [output, setOutput] = useState("");
  const report = (work: Promise<unknown>) =>
    void work.then((v) => setOutput(JSON.stringify(v, null, 2) ?? ""), (e) => setOutput(String(e)));
  const importAll = async () => {
    const path = await open({ filters: JSON_FILES });
    if (path) await call<Settings>("import_settings", { path }).then(replace, (e) => setOutput(String(e)));
  };
  const exportAll = async () => {
    const path = await save({ defaultPath: "phutloei-settings.json", filters: JSON_FILES });
    if (path) report(call("export_settings", { path }).then(() => t("Saved")));
  };
  return (
    <>
      <Group title={t("Settings file")}>
        <div className="flex gap-2 py-3">
          <Button onClick={() => void importAll()}>{t("Import")}</Button>
          <Button onClick={() => void exportAll()}>{t("Export")}</Button>
          <Button variant="danger" onClick={() => void call<Settings>("reset_settings").then(replace)}>{t("Reset all settings")}</Button>
        </div>
      </Group>
      <Group title={t("Speech engine")}>
        <div className="flex gap-2 py-3">
          <Button onClick={() => report(engine("diagnostics"))}>{t("Diagnostics")}</Button>
          <Button onClick={() => report(engine("load"))}>{t("Load model")}</Button>
          <Button onClick={() => report(engine("unload"))}>{t("Unload model")}</Button>
        </div>
        {output && <pre className="overflow-auto rounded-md border border-line bg-raised p-3 text-[12px] select-text">{output}</pre>}
      </Group>
      <p className="text-muted select-text">{system.data_dir}</p>
    </>
  );
}

const PAGES: Record<SectionId, (p: Props) => React.ReactNode> = {
  setup: Setup, general: General, shortcuts: Shortcuts, audio: Audio, appearance: Appearance,
  menu: ActionMenu, models: Models, text: Text, privacy: Privacy, advanced: Advanced,
};

const toSection = (value: string): SectionId => SECTIONS.find(([id]) => id === value)?.[0] ?? "general";

function App() {
  const [settings, setSettings] = useSettings();
  const [section, setSection] = useState(() => toSection(location.hash.slice(1)));
  const [system, setSystem] = useState<System>();
  const [error, setError] = useState("");
  useEffect(() => void call<System>("system").then(setSystem), []);
  useEvent<string>("view", (v) => setSection(toSection(v)));
  if (!settings || !system) return null;
  const t = translator(settings.general.language);
  const patch: Patch = (key, value) => {
    const next: Settings = { ...settings, [key]: Object.assign({}, settings[key], value) };
    setSettings(next);
    setError("");
    call<Settings>("set_settings", { settings: next }).catch((e) => setError(String(e)));
  };
  const Page = PAGES[section];
  return (
    <div className="flex h-screen">
      <nav className="w-44 shrink-0 overflow-auto border-r border-line p-2.5">
        {SECTIONS.map(([id, label, Icon]) => (
          <button
            key={id}
            type="button"
            aria-current={id === section ? "page" : undefined}
            className={`flex h-8 w-full items-center gap-2.5 rounded-md px-2.5 text-left ${id === section ? "bg-accent text-on-accent" : "hover:bg-line/60"}`}
            onClick={() => setSection(id)}
          >
            <Icon size={15} strokeWidth={1.75} />
            {t(label)}
          </button>
        ))}
      </nav>
      <main key={section} className="min-w-0 flex-1 overflow-auto px-7 py-6">
        <h1 className="mb-4 text-lg font-medium">{t(SECTIONS.find(([id]) => id === section)?.[1] ?? "")}</h1>
        {error && <p role="alert" className="mb-3 text-danger">{t(error)}</p>}
        <Page {...{ settings, patch, t, system, replace: setSettings }} />
      </main>
    </div>
  );
}

if (document.body.dataset.window === "settings") mount(<App />);
