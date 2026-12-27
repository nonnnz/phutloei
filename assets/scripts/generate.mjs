// Regenerates every raster asset from the SVG sources. Run with `pnpm assets`.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "../..");
const desktop = join(root, "apps/desktop");
const { Resvg } = createRequire(join(desktop, "package.json"))("@resvg/resvg-js");

const INK = "#14201d";
const PAPER = "#f4f1ea";
const RECORDING = "#d6452b";

const inner = (name) =>
  readFileSync(join(root, "assets/source", `${name}.svg`), "utf8")
    .replace(/<!--.*?-->/s, "")
    .replace(/^\s*<svg([^>]*)>/, (_, a) => `<g ${a.replace(/xmlns="[^"]*"|viewBox="[^"]*"/g, "")}>`)
    .replace(/<\/svg>\s*$/, "</g>");

const svg = (body, view = "0 0 32 32") =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${view}">${body}</svg>`;
const mark = (color, name = "logo") => svg(`<g color="${color}">${inner(name)}</g>`);
// 824/1024 content box, matching the macOS icon grid.
const appIcon = (name = "logo") =>
  svg(
    `<rect x="100" y="100" width="824" height="824" rx="186" fill="${INK}"/>` +
      `<g transform="translate(232 232) scale(17.5)" color="${PAPER}">${inner(name)}</g>`,
    "0 0 1024 1024",
  );
const png = (source, size) =>
  new Resvg(source, { fitTo: { mode: "width", value: size } }).render().asPng();

const out = join(root, "assets/generated");
const icons = join(desktop, "src-tauri/icons");
for (const dir of [out, icons, join(desktop, "public")]) mkdirSync(dir, { recursive: true });

writeFileSync(join(out, "logo-dark.svg"), mark(INK));
writeFileSync(join(out, "logo-light.svg"), mark(PAPER));
writeFileSync(join(out, "app-icon.svg"), appIcon());
writeFileSync(join(desktop, "public/favicon.svg"), mark(INK));
writeFileSync(join(icons, "tray-template.png"), png(mark("#000000"), 44));
writeFileSync(join(icons, "tray-color.png"), png(mark(PAPER).replace("<g ", `<rect width="32" height="32" rx="7" fill="${INK}"/><g transform="translate(3.2 3.2) scale(.8)" `), 32));
writeFileSync(join(icons, "tray-recording.png"), png(mark(RECORDING), 44));

const master = join(out, "app-icon.png");
writeFileSync(master, png(appIcon(), 1024));
execFileSync(process.execPath, [join(desktop, "node_modules/@tauri-apps/cli/tauri.js"), "icon", master, "-o", icons], { stdio: "ignore" });

// Contact sheet for reviewing the concepts at real sizes on both themes.
const concepts = ["logo", "concept-b", "concept-c"];
let sheet = `<rect width="560" height="380" fill="${PAPER}"/><rect x="280" width="280" height="380" fill="${INK}"/>`;
concepts.forEach((name, row) =>
  [PAPER, INK].forEach((_, side) => {
    let x = side * 280 + 20;
    for (const size of [96, 48, 32, 24, 16]) {
      sheet += `<g transform="translate(${x} ${row * 120 + 20 + (96 - size) / 2}) scale(${size / 32})" color="${side ? PAPER : INK}">${inner(name)}</g>`;
      x += size + 10;
    }
  }),
);
writeFileSync(join(out, "concepts.png"), png(svg(sheet, "0 0 560 380"), 1120));
