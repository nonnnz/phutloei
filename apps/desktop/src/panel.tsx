import { useCallback, useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { call, useEvent, useSettings, type LastSession } from "./api";
import { translator } from "./i18n";
import { mount } from "./mount";
import { Button } from "./ui";

type Mode = "edit" | "translate" | "google";
const close = () => void getCurrentWindow().close();

function Panel() {
  const [settings] = useSettings();
  const [mode, setMode] = useState(() => (location.hash.slice(1) || "edit") as Mode);
  const [last, setLast] = useState<LastSession>();
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const run = useCallback((work: Promise<string>) => {
    setBusy(true);
    setError("");
    work.then(setText, (e) => setError(String(e))).finally(() => setBusy(false));
  }, []);
  const load = useCallback(
    (next: Mode) => {
      setMode(next);
      setText("");
      void call<LastSession | null>("last_session").then((session) => {
        setLast(session ?? undefined);
        if (next === "edit") setText(session?.transcript ?? "");
        if (next === "translate") run(call<string>("translate"));
      });
    },
    [run],
  );
  useEffect(() => load((location.hash.slice(1) || "edit") as Mode), [load]);
  useEvent<Mode>("view", load);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && close();
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  }, []);

  if (!settings) return null;
  const t = translator(settings.general.language);
  const remote = settings.engine.translation === "openai_compatible";

  if (mode === "google") {
    const go = (remember: boolean) => void call("confirm_google", { remember }).then(close, (e) => setError(String(e)));
    return (
      <main className="flex h-screen flex-col gap-3 p-5">
        <h1 className="text-base font-medium">{t("Send this text to Google?")}</h1>
        <p className="text-muted">
          {t("Your browser opens Google Translate with the transcript in the address. Google receives the text.")}
        </p>
        <p className="min-h-0 flex-1 overflow-auto rounded-md border border-line bg-raised p-3">{last?.transcript}</p>
        {error && <p role="alert" className="text-danger">{error}</p>}
        <footer className="flex justify-end gap-2">
          <Button variant="quiet" onClick={close}>{t("Cancel")}</Button>
          <Button onClick={() => go(true)}>{t("Always allow")}</Button>
          <Button variant="primary" onClick={() => go(false)}>{t("Open once")}</Button>
        </footer>
      </main>
    );
  }

  const change = (value: string) => {
    setText(value);
    if (mode === "edit") void call("edit_last", { transcript: value });
  };
  return (
    <main className="flex h-screen flex-col gap-3 p-5">
      {mode === "translate" && (
        <p className="max-h-24 shrink-0 overflow-auto text-muted select-text">{last?.transcript}</p>
      )}
      <textarea
        aria-label={t(mode === "edit" ? "Transcript" : "Translation")}
        autoFocus
        className="min-h-0 flex-1 resize-none rounded-md border border-line bg-raised p-3 text-[15px] leading-relaxed"
        value={busy ? "" : text}
        placeholder={busy ? t("Working") : ""}
        onChange={(e) => change(e.target.value)}
      />
      {error && <p role="alert" className="text-danger">{t(error)}</p>}
      {mode === "translate" && remote && (
        <p className="text-[12.5px] text-muted">
          {t("Translated by")} {settings.engine.remote_url}
        </p>
      )}
      <footer className="flex justify-end gap-2">
        {mode === "edit" && settings.text.enhancement && (
          <Button className="mr-auto" disabled={busy || !text} onClick={() => run(call<string>("enhance", { value: text }))}>
            {t("Improve grammar")}
          </Button>
        )}
        <Button variant="quiet" onClick={close}>{t("Dismiss")}</Button>
        <Button disabled={busy || !text} onClick={() => void call("copy_text", { value: text }).then(close)}>{t("Copy")}</Button>
        <Button variant="primary" disabled={busy || !text} onClick={() => void call("paste_text", { value: text })}>
          {last?.app ? t("Insert into {app}").replace("{app}", last.app) : t("Insert")}
        </Button>
      </footer>
    </main>
  );
}

mount(<Panel />);
