export type AnsiStyle = {
  readonly color: string | null;
  readonly bold: boolean;
  readonly dim: boolean;
};

export type AnsiRun = {
  readonly text: string;
  readonly style: AnsiStyle;
};

type ParserState = {
  readonly runs: readonly AnsiRun[];
  readonly style: AnsiStyle;
};

const SGR_SEQUENCE = /\u001b\[([\d;]*)m/;
const RGB_CODE = /^38;2;(\d+);(\d+);(\d+)$/;
const PLAIN: AnsiStyle = { color: null, bold: false, dim: false };

function applyCode(style: AnsiStyle, code: string): AnsiStyle {
  if (code === "" || code === "0") {
    return PLAIN;
  }
  if (code === "1") {
    return { ...style, bold: true };
  }
  if (code === "2") {
    return { ...style, dim: true };
  }
  const rgb = RGB_CODE.exec(code);
  if (rgb === null) {
    return style;
  }
  return { ...style, color: `rgb(${rgb.slice(1).join(",")})` };
}

export function parseAnsi(input: string): readonly AnsiRun[] {
  const initial: ParserState = { runs: [], style: PLAIN };
  return input.split(SGR_SEQUENCE).reduce<ParserState>((state, part, index) => {
    const isCode = index % 2 === 1;
    if (isCode) {
      return { ...state, style: applyCode(state.style, part) };
    }
    if (part === "") {
      return state;
    }
    return { ...state, runs: state.runs.concat({ text: part, style: state.style }) };
  }, initial).runs;
}
