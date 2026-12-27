import { useEffect, useRef, useState } from "react";
import { useEvent, useSettings, type Settings } from "./api";
import { translator } from "./i18n";
import { mount } from "./mount";

export interface OverlayState {
  status: "hidden" | "listening" | "finishing" | "notice";
  text: string;
  processing?: boolean;
  waiting_for?: string | null;
  started_ms?: number;
}

function Waveform({ levels }: { levels: number[] }) {
  return (
    <svg width="26" height="18" viewBox="0 0 26 18" aria-hidden className="shrink-0">
      {levels.map((level, i) => {
        const height = 3 + level * 14;
        return (
          <rect key={i} x={i * 5 + 1} y={9 - height / 2} width="3" height={height} rx="1.5" fill="currentColor" />
        );
      })}
    </svg>
  );
}

function Timer({ startedMs }: { startedMs: number }) {
  const [origin] = useState(() => Date.now() - startedMs);
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, []);
  const seconds = Math.max(0, Math.floor((now - origin) / 1000));
  return (
    <span className="shrink-0 text-muted tabular-nums">
      {Math.floor(seconds / 60)}:{String(seconds % 60).padStart(2, "0")}
    </span>
  );
}

export function Bar({ state, levels, look, language }: {
  state: OverlayState;
  levels: number[];
  look: Settings["appearance"];
  language: string;
}) {
  const t = translator(language);
  const text = useRef<HTMLDivElement>(null);
  // Long phrases keep their newest words visible.
  useEffect(() => {
    if (text.current) text.current.scrollTop = text.current.scrollHeight;
  }, [state.text]);
  if (state.status === "hidden") return null;

  const active = state.status === "listening";
  const waiting = state.waiting_for ? t("Return to {app} to continue typing").replace("{app}", state.waiting_for) : null;
  const placeholder = active ? t("Listening") : t("Finishing");
  return (
    <div
      role="status"
      className="appear flex max-w-full items-center gap-3 rounded-[10px] border border-line bg-raised px-3.5 py-2"
      style={{ fontSize: look.font_size, opacity: look.overlay_opacity, boxShadow: "var(--shadow)" }}
    >
      {state.status !== "notice" && (
        <span
          className={`size-2 shrink-0 rounded-full ${active ? "bg-danger" : "bg-muted"} ${state.processing || !active ? "breathe" : ""}`}
        />
      )}
      {active && look.show_waveform && <Waveform levels={levels} />}
      <div ref={text} className="max-h-[3.1em] min-w-0 overflow-hidden leading-[1.55] [overflow-wrap:anywhere]">
        {waiting ? (
          <span className="text-muted">{waiting}</span>
        ) : state.status === "notice" ? (
          t(state.text)
        ) : state.text ? (
          <Partial text={state.text} />
        ) : (
          <span className="text-muted">{placeholder}</span>
        )}
      </div>
      {active && look.show_timer && <Timer startedMs={state.started_ms ?? 0} />}
    </div>
  );
}

/** Words that just arrived settle into place; words already shown do not move. */
function Partial({ text }: { text: string }) {
  const [shown, setShown] = useState({ previous: "", text: "" });
  if (shown.text !== text) setShown({ previous: shown.text, text });
  let same = 0;
  while (same < shown.previous.length && shown.previous[same] === text[same]) same++;
  // Never cut a Thai cluster in two: the mark would lose its base letter.
  while (same > 0 && /[\u0e31\u0e33-\u0e3a\u0e47-\u0e4e]/.test(text[same] ?? "")) same--;
  return (
    <>
      {text.slice(0, same)}
      <span key={text.length} className="settle">
        {text.slice(same)}
      </span>
    </>
  );
}

const QUIET = [0, 0, 0, 0, 0];

function Overlay() {
  const [settings] = useSettings();
  const [state, setState] = useState<OverlayState>({ status: "hidden", text: "" });
  const [levels, setLevels] = useState(QUIET);
  useEvent<OverlayState>("overlay", (next) => {
    if (next.status === "hidden") setLevels(QUIET);
    setState(next);
  });
  useEvent<number>("level", (level) => setLevels((old) => [...old.slice(1), level]));
  if (!settings) return null;
  const top = settings.appearance.overlay_position === "top";
  return (
    <div className={`flex h-screen justify-center px-4 py-5 ${top ? "items-start" : "items-end"}`}>
      <Bar state={state} levels={levels} look={settings.appearance} language={settings.general.language} />
    </div>
  );
}

if (document.body.dataset.window === "overlay") mount(<Overlay />);
