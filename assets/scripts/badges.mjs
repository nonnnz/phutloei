// README badges and download buttons, committed so they never depend on a badge service.
// Run: node assets/scripts/badges.mjs
import { mkdirSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const out = fileURLToPath(new URL('../../docs/images/badges/', import.meta.url))
const ink = '#17211e'
const green = '#3f7d6e'
const paper = '#f7f6f2'
const font = "-apple-system,BlinkMacSystemFont,'Segoe UI',Helvetica,Arial,sans-serif"

const text = (x, y, size, weight, fill, length, value) =>
  `<text x="${x}" y="${y}" font-family="${font}" font-size="${size}" font-weight="${weight}" fill="${fill}" textLength="${length}" lengthAdjust="spacingAndGlyphs">${value}</text>`

const svg = (width, height, label, body) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" role="img" aria-label="${label}"><title>${label}</title>${body}</svg>\n`

function badge(name, key, keyWidth, value, valueWidth) {
  const left = keyWidth + 16
  const width = left + valueWidth + 16
  const body =
    `<clipPath id="r"><rect width="${width}" height="22" rx="6"/></clipPath><g clip-path="url(#r)">` +
    `<rect width="${left}" height="22" fill="${ink}"/><rect x="${left}" width="${valueWidth + 16}" height="22" fill="${green}"/></g>` +
    text(8, 15, 11, 400, paper, keyWidth, key) +
    text(left + 8, 15, 11, 600, '#fff', valueWidth, value)
  writeFileSync(`${out}${name}.svg`, svg(width, 22, `${key}: ${value}`, body))
}

function button(name, title, titleWidth, detail, detailWidth) {
  const body =
    `<rect x=".5" y=".5" width="231" height="55" rx="10" fill="${ink}" stroke="${green}"/>` +
    `<path d="M28 17v17m-7-7 7 7 7-7M19 40h18" fill="none" stroke="${paper}" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/>` +
    text(52, 25, 15, 600, paper, titleWidth, title) +
    text(52, 43, 12, 400, '#a9c4bc', detailWidth, detail)
  writeFileSync(`${out}${name}.svg`, svg(232, 56, `${title}, ${detail}`, body))
}

mkdirSync(out, { recursive: true })
badge('platform', 'platform', 45, 'Windows | macOS', 98)
badge('language', 'speech', 37, 'Thai + English', 80)
badge('privacy', 'voice', 28, 'stays on device', 82)
badge('licence', 'licence', 37, 'Apache-2.0', 62)
button('download-windows', 'Windows', 62, '10 or 11, 64-bit', 92)
button('download-mac-arm64', 'Mac, Apple Silicon', 132, 'macOS 14 or later, .dmg', 134)
button('download-mac-x64', 'Mac, Intel', 72, 'macOS 14 or later, .dmg', 134)
