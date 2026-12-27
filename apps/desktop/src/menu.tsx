import { ClipboardPaste, Copy, Languages, Pencil, SquareArrowOutUpRight, X, type LucideIcon } from "lucide-react";
import { useState } from "react";
import { call, useEvent, useSettings, type MenuAction, type Settings } from "./api";
import { translator } from "./i18n";
import { mount } from "./mount";

export const ACTIONS: Record<MenuAction, { label: string; icon: LucideIcon }> = {
  copy: { label: "Copy", icon: Copy },
  translate: { label: "To English", icon: Languages },
  google_translate: { label: "Google", icon: SquareArrowOutUpRight },
  edit: { label: "Edit", icon: Pencil },
  paste_again: { label: "Insert again", icon: ClipboardPaste },
};

/** Must equal INNER_RATIO in src-tauri/src/geometry.rs, which does the hit testing. */
export const INNER_RATIO = 0.34;

export function slicePath(index: number, count: number, outer: number, inner: number, gap = 1.5) {
  const slice = (Math.PI * 2) / count;
  const middle = index * slice;
  const point = (radius: number, side: -1 | 1) => {
    const angle = middle + side * (slice / 2 - gap / radius);
    return `${(Math.sin(angle) * radius).toFixed(3)} ${(-Math.cos(angle) * radius).toFixed(3)}`;
  };
  const large = slice > Math.PI ? 1 : 0;
  return (
    `M${point(outer, -1)}A${outer} ${outer} 0 ${large} 1 ${point(outer, 1)}` +
    `L${point(inner, 1)}A${inner} ${inner} 0 ${large} 0 ${point(inner, -1)}Z`
  );
}

interface View {
  visible: boolean;
  selected: number | null;
  center: boolean;
}

export function Radial({ menu, view, t }: { menu: Settings["menu"]; view: View; t: (s: string) => string }) {
  const outer = menu.size / 2 - 6;
  const inner = (menu.size / 2) * INNER_RATIO;
  const count = menu.actions.length;
  const middle = (outer + inner) / 2 + 2;
  return (
    <div role="menu" className="unfold relative" style={{ width: menu.size, height: menu.size }}>
      <svg
        viewBox={`${-menu.size / 2} ${-menu.size / 2} ${menu.size} ${menu.size}`}
        className="absolute inset-0 drop-shadow-md"
      >
        {menu.actions.map((action, i) => (
          <path
            key={action}
            d={slicePath(i, count, outer, inner)}
            className={`stroke-line transition-colors duration-100 ${view.selected === i ? "fill-accent" : "fill-raised"}`}
            onClick={() => void call("choose_menu_item", { index: i })}
          />
        ))}
        <circle
          r={inner - 4}
          className={`stroke-line ${view.center ? "fill-line" : "fill-raised"}`}
          onClick={() => void call("choose_menu_item", { index: null })}
        />
      </svg>
      {menu.actions.map((action, i) => {
        const { label, icon: Icon } = ACTIONS[action];
        const angle = (i / count) * Math.PI * 2;
        return (
          <div
            key={action}
            role="menuitem"
            aria-current={view.selected === i}
            className={`pointer-events-none absolute flex -translate-x-1/2 -translate-y-1/2 flex-col items-center gap-0.5 text-[11px] leading-tight ${view.selected === i ? "text-on-accent" : ""}`}
            style={{
              left: menu.size / 2 + Math.sin(angle) * middle,
              top: menu.size / 2 - Math.cos(angle) * middle,
            }}
          >
            <Icon size={17} strokeWidth={1.75} />
            <span className="max-w-16 text-center">{t(label)}</span>
          </div>
        );
      })}
      <X size={14} className="pointer-events-none absolute top-1/2 left-1/2 -translate-1/2 text-muted" />
    </div>
  );
}

export function Linear({ menu, view, t }: { menu: Settings["menu"]; view: View; t: (s: string) => string }) {
  return (
    <div role="menu" className="unfold h-screen overflow-hidden rounded-lg border border-line bg-raised">
      {menu.actions.map((action, i) => {
        const { label, icon: Icon } = ACTIONS[action];
        return (
          <button
            key={action}
            role="menuitem"
            className={`flex w-full items-center gap-2.5 px-3 text-left ${view.selected === i ? "bg-accent text-on-accent" : ""}`}
            style={{ height: `${100 / menu.actions.length}%` }}
            onClick={() => void call("choose_menu_item", { index: i })}
          >
            <Icon size={16} strokeWidth={1.75} />
            {t(label)}
          </button>
        );
      })}
    </div>
  );
}

function Menu() {
  const [settings] = useSettings();
  const [view, setView] = useState<View>({ visible: false, selected: null, center: false });
  useEvent<View>("menu", setView);
  if (!settings || !view.visible) return null;
  const t = translator(settings.general.language);
  const Style = settings.menu.style === "radial" ? Radial : Linear;
  return <Style menu={settings.menu} view={view} t={t} />;
}

if (document.body.dataset.window === "menu") mount(<Menu />);
