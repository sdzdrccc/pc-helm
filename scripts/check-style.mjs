import { readdirSync, readFileSync, statSync } from "node:fs";
import { extname, join, relative, sep } from "node:path";

/**
 * 样式守护：把 README「反面清单」变成硬检查。
 *
 * 豁免：src/assets/tokens.css 是令牌唯一来源，功能性斜纹（repeating-linear-gradient）
 * 只允许在那里定义。其余文件一律不得出现这些写法。
 */

const ROOT = process.cwd();
const SCAN_DIRS = ["src"];
const SCAN_EXT = new Set([".css", ".vue", ".ts", ".html"]);
const SKIP_DIRS = new Set(["node_modules", "dist", "target", ".git"]);
const SKIP_FILES = new Set(["tokens.css"]);

const HEX = /#(?:[0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})\b/g;
const RGB = /rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/g;
const NAMED_COLOR =
  /\b(red|blue|green|orange|yellow|purple|pink|cyan|magenta|teal|indigo|amber|lime|emerald|rose|violet|sky|fuchsia)\b/gi;
const EMOJI = /[\p{Extended_Pictographic}\u{1F000}-\u{1FAFF}]/gu;

function isGray(hex) {
  let h = hex.slice(1);
  if (h.length === 3 || h.length === 4) h = h.slice(0, 3).split("").map((c) => c + c).join("");
  if (h.length === 8) h = h.slice(0, 6);
  const r = parseInt(h.slice(0, 2), 16);
  const g = parseInt(h.slice(2, 4), 16);
  const b = parseInt(h.slice(4, 6), 16);
  return r === g && g === b;
}

function collectFiles(dir, out = []) {
  for (const name of readdirSync(dir)) {
    if (SKIP_DIRS.has(name)) continue;
    const full = join(dir, name);
    if (statSync(full).isDirectory()) {
      collectFiles(full, out);
    } else if (SCAN_EXT.has(extname(name)) && !SKIP_FILES.has(name)) {
      out.push(full);
    }
  }
  return out;
}

function checkLine(line, lineNo) {
  const issues = [];
  const add = (rule, detail) =>
    issues.push({ line: lineNo, rule, detail: detail.trim() });

  for (const m of line.matchAll(/border-radius\s*:\s*([^;]+)/gi)) {
    const value = m[1].trim();
    if (!/^(0|0px|1px|2px|var\(--radius(?:-max)?\))$/.test(value)) {
      add("圆角 > 2px", m[0]);
    }
  }
  for (const m of line.matchAll(/\brounded-(?!none\b)[a-z0-9-]*/g)) {
    add("圆角 > 2px", m[0]);
  }

  for (const m of line.matchAll(/\b(?:box-shadow|text-shadow)\s*:/gi)) add("阴影", m[0]);
  for (const m of line.matchAll(/\bbackdrop-(?:filter|blur)\b/g)) add("毛玻璃", m[0]);
  for (const m of line.matchAll(/\bshadow(?:-[a-z0-9]+)*\b/g)) add("阴影", m[0]);

  for (const m of line.matchAll(/\b(?:linear|radial|conic)-gradient\s*\(/gi)) {
    add("渐变", m[0]);
  }

  for (const m of line.matchAll(HEX)) {
    if (!isGray(m[0])) add("彩色", m[0]);
  }
  for (const m of line.matchAll(RGB)) {
    if (!(m[1] === m[2] && m[2] === m[3])) add("彩色", m[0]);
  }
  for (const m of line.matchAll(NAMED_COLOR)) add("彩色", m[0]);

  for (const m of line.matchAll(EMOJI)) add("emoji", m[0]);

  for (const m of line.matchAll(/\banimate-(?:bounce|ping|pulse|wiggle|shake|float)\b/g)) {
    add("装饰动画", m[0]);
  }
  for (const m of line.matchAll(/\banimation\s*:\s*[^;]*(?:bounce|elastic|spring|infinite|wiggle|shake|float)/gi)) {
    add("装饰动画", m[0]);
  }
  for (const m of line.matchAll(/\bduration-(\d+)/g)) {
    if (Number(m[1]) > 120) add("过渡 > 120ms", m[0]);
  }

  for (const m of line.matchAll(/\stitle\s*=/g)) add("原生 title 提示", m[0]);

  return issues;
}

const files = SCAN_DIRS.flatMap((dir) => collectFiles(join(ROOT, dir)));
const failures = [];

for (const file of files) {
  const text = readFileSync(file, "utf8");
  const rel = relative(ROOT, file).split(sep).join("/");
  text.split(/\r?\n/).forEach((line, index) => {
    for (const issue of checkLine(line, index + 1)) {
      failures.push({ file: rel, ...issue });
    }
  });
}

if (failures.length === 0) {
  console.log(`样式守护通过：${files.length} 个文件无违规。`);
  process.exit(0);
}

console.error(`样式守护失败：${failures.length} 处违规。`);
for (const f of failures) {
  console.error(`  ${f.file}:${f.line}  [${f.rule}]  ${f.detail}`);
}
process.exit(1);
