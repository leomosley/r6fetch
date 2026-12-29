import { type AnsiRun, type AnsiStyle, parseAnsi } from "./ansi";

const BRAILLE = /[⠀-⣿]/;
const BOLD_WEIGHT = "600";
const DIM_OPACITY = "0.6";

function styledSpan(text: string, style: AnsiStyle): HTMLSpanElement {
  const span = document.createElement("span");
  span.textContent = text;
  span.style.color = style.color ?? "";
  span.style.fontWeight = style.bold ? BOLD_WEIGHT : "";
  span.style.opacity = style.dim ? DIM_OPACITY : "";
  return span;
}

function artCell(character: string, style: AnsiStyle): HTMLSpanElement {
  const cell = styledSpan(character, style);
  cell.className = "cell";
  cell.ariaHidden = "true";
  return cell;
}

function runNodes({ text, style }: AnsiRun): readonly HTMLSpanElement[] {
  if (BRAILLE.test(text)) {
    return Array.from(text, (character) => artCell(character, style));
  }
  return [styledSpan(text, style)];
}

export function outputBlock(body: string): HTMLPreElement {
  const block = document.createElement("pre");
  block.className = "output";
  block.append(...parseAnsi(body.replace(/^\n+/, "").trimEnd()).flatMap(runNodes));
  return block;
}

export function commandLine(command: string): HTMLParagraphElement {
  const line = document.createElement("p");
  line.className = "command";
  const sign = document.createElement("span");
  sign.className = "sign";
  sign.textContent = "$ ";
  line.append(sign, command);
  return line;
}
