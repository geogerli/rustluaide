import {
  snippet,
  type Completion,
  type CompletionContext,
  type CompletionResult,
  type CompletionSource,
} from "@codemirror/autocomplete";
import {
  HighlightStyle,
  StreamLanguage,
  syntaxHighlighting,
} from "@codemirror/language";
import { lua } from "@codemirror/legacy-modes/mode/lua";
import { linter, type Diagnostic as CmDiagnostic } from "@codemirror/lint";
import {
  EditorView,
  GutterMarker,
  Decoration,
  gutter,
  hoverTooltip,
  type ViewUpdate,
} from "@codemirror/view";
import {
  RangeSet,
  StateEffect,
  StateField,
  type Extension,
} from "@codemirror/state";
import { tags } from "@lezer/highlight";
import { api } from "../api";
import type { Diagnostic } from "../types";

export const luaLanguage = StreamLanguage.define(lua);

export const luaTheme = EditorView.theme(
  {
    "&": {
      backgroundColor: "#1e1f22",
      color: "#bcbec4",
      height: "100%",
    },
    ".cm-scroller": {
      fontFamily:
        "'JetBrains Mono', 'Cascadia Code', 'Fira Code', 'SF Mono', Consolas, monospace",
      fontSize: "var(--editor-font-size, 14px)",
      lineHeight: "1.55",
    },
    ".cm-content": {
      caretColor: "#e8e9ed",
      padding: "8px 0 120px 0",
    },
    ".cm-line": { padding: "0 16px 0 10px" },
    "&.cm-focused": { outline: "none" },
    "&.cm-focused .cm-cursor": { borderLeftColor: "#e8e9ed" },
    "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection":
      { backgroundColor: "#214283" },
    ".cm-gutters": {
      backgroundColor: "#1e1f22",
      color: "#4b5059",
      border: "none",
      paddingLeft: "4px",
    },
    ".cm-activeLineGutter": {
      backgroundColor: "#26282e",
      color: "#a1a3ab",
    },
    ".cm-activeLine": { backgroundColor: "#26282e" },
    ".cm-lineNumbers .cm-gutterElement": { padding: "0 4px 0 8px" },
    ".cm-foldGutter": { width: "14px" },
    ".cm-tooltip": {
      backgroundColor: "#2b2d30",
      border: "1px solid #43454a",
      borderRadius: "6px",
      boxShadow: "0 8px 24px rgba(0,0,0,0.45)",
      color: "#dfe1e5",
      overflow: "hidden",
    },
    ".cm-tooltip-autocomplete ul li[aria-selected]": {
      backgroundColor: "#2e436e",
      color: "#ffffff",
    },
    ".cm-tooltip-autocomplete ul li": {
      padding: "3px 8px",
      fontSize: "12.5px",
    },
    ".cm-completionDetail": { color: "#8c9099", fontStyle: "normal" },
    ".cm-completionIcon": { width: "1.2em", opacity: "0.9" },
    ".cm-panels": { backgroundColor: "#2b2d30", color: "#dfe1e5" },
    ".cm-searchMatch": { backgroundColor: "#32593d", outline: "1px solid #4e875f" },
    ".cm-searchMatch.cm-searchMatch-selected": { backgroundColor: "#4b6f3f" },
    ".cm-selectionMatch": { backgroundColor: "#3a4a5f" },
    ".cm-matchingBracket": {
      backgroundColor: "#3d4f63",
      outline: "1px solid #6e8db3",
    },
    ".cm-nonmatchingBracket": { backgroundColor: "#5a2c2c" },
    ".cm-lintRange-error": {
      backgroundImage: "none",
      textDecoration: "underline wavy #f75464",
      textUnderlineOffset: "3px",
    },
    ".cm-lint-marker-error": { content: "none" },
  },
  { dark: true },
);

export const luaHighlight = syntaxHighlighting(
  HighlightStyle.define([
    { tag: tags.keyword, color: "#cf8e6d" },
    { tag: tags.controlKeyword, color: "#cf8e6d" },
    { tag: tags.operator, color: "#bcbec4" },
    { tag: tags.string, color: "#6aab73" },
    { tag: tags.special(tags.string), color: "#6aab73" },
    { tag: tags.number, color: "#2aacb8" },
    { tag: tags.bool, color: "#cf8e6d" },
    { tag: tags.null, color: "#cf8e6d" },
    { tag: tags.comment, color: "#7a7e85", fontStyle: "italic" },
    { tag: tags.lineComment, color: "#7a7e85", fontStyle: "italic" },
    { tag: tags.blockComment, color: "#7a7e85", fontStyle: "italic" },
    { tag: tags.function(tags.variableName), color: "#56a8f5" },
    { tag: tags.function(tags.propertyName), color: "#56a8f5" },
    { tag: tags.definition(tags.variableName), color: "#bcbec4" },
    { tag: tags.variableName, color: "#bcbec4" },
    { tag: tags.propertyName, color: "#c77dbb" },
    { tag: tags.self, color: "#cf8e6d", fontStyle: "italic" },
    { tag: tags.bracket, color: "#bcbec4" },
    { tag: tags.punctuation, color: "#bcbec4" },
    { tag: tags.typeName, color: "#56a8f5" },
    { tag: tags.invalid, color: "#f75464" },
  ]),
);

// ---------------------------------------------------------------------------
// Breakpoint gutter
// ---------------------------------------------------------------------------

export const setBreakpointsEffect = StateEffect.define<number[]>();

export const breakpointField = StateField.define<number[]>({
  create: () => [],
  update(value, tr) {
    for (const effect of tr.effects) {
      if (effect.is(setBreakpointsEffect)) return effect.value;
    }
    return value;
  },
});

class BreakpointMarker extends GutterMarker {
  toDOM() {
    const dot = document.createElement("div");
    dot.className = "cm-breakpoint-dot";
    return dot;
  }
}

const breakpointMarker = new BreakpointMarker();

export function breakpointGutter(onToggle: (line: number) => void): Extension {
  return [
    breakpointField,
    gutter({
      class: "cm-breakpoint-gutter",
      initialSpacer: () => breakpointMarker,
      markers: (view) => {
        const lines = view.state.field(breakpointField);
        const markers = lines
          .filter((line) => line >= 1 && line <= view.state.doc.lines)
          .map((line) => breakpointMarker.range(view.state.doc.line(line).from));
        return RangeSet.of(markers, true);
      },
      domEventHandlers: {
        mousedown: (view, line) => {
          onToggle(view.state.doc.lineAt(line.from).number);
          return true;
        },
      },
    }),
  ];
}

// ---------------------------------------------------------------------------
// Current debug line
// ---------------------------------------------------------------------------

export const setExecLineEffect = StateEffect.define<number | null>();

export const execLineField = StateField.define<number | null>({
  create: () => null,
  update(value, tr) {
    for (const effect of tr.effects) {
      if (effect.is(setExecLineEffect)) return effect.value;
    }
    return value;
  },
});

const execLineDecoration = Decoration.line({ class: "cm-exec-line" });

export const execLineHighlighter: Extension = [
  execLineField,
  EditorView.decorations.compute([execLineField], (state) => {
    const line = state.field(execLineField);
    if (!line || line < 1 || line > state.doc.lines) return Decoration.none;
    return Decoration.set([execLineDecoration.range(state.doc.line(line).from)]);
  }),
];

// ---------------------------------------------------------------------------
// Completion
// ---------------------------------------------------------------------------

function mapKind(kind: string): Completion["type"] {
  switch (kind) {
    case "function":
      return "function";
    case "method":
      return "method";
    case "field":
      return "property";
    case "variable":
      return "variable";
    case "keyword":
      return "keyword";
    case "module":
      return "namespace";
    case "snippet":
      return "text";
    default:
      return "text";
  }
}

function convertSnippet(body: string): string {
  return body
    .replace(/\$\{\d+:([^}]*)\}/g, (_m, name: string) =>
      name ? "${" + name + "}" : "${}",
    )
    .replace(/\$\{0\}/g, "${}");
}

export function luaCompletionSource(path: string): CompletionSource {
  return async (context: CompletionContext): Promise<CompletionResult | null> => {
    const state = context.state;
    const pos = context.pos;
    const line = state.doc.lineAt(pos);
    const lineText = line.text;
    const before = lineText.slice(0, pos - line.from);
    if (!context.explicit && !/[\w.:"']\s*$/.test(before)) return null;
    const content = state.doc.toString();
    try {
      const result = await api.complete({
        path,
        content,
        line: line.number,
        column: pos - line.from,
      });
      if (!result.items.length) return null;
      const options: Completion[] = result.items.map((item) => {
        const apply =
          item.kind === "snippet"
            ? snippet(convertSnippet(item.insertText))
            : item.insertText;
        return {
          label: item.label,
          type: mapKind(item.kind),
          detail: item.detail,
          info: item.documentation || undefined,
          apply,
          boost: item.kind === "variable" ? 2 : 0,
        };
      });
      return {
        from: Math.max(0, pos - result.prefix.length),
        options,
        validFor: /^[\w]*$/,
      };
    } catch {
      return null;
    }
  };
}

// ---------------------------------------------------------------------------
// Hover
// ---------------------------------------------------------------------------

function renderMarkdown(text: string): HTMLElement {
  const root = document.createElement("div");
  root.className = "lua-hover";
  const parts = text.split(/```(?:lua)?/);
  parts.forEach((part, index) => {
    if (!part) return;
    if (index % 2 === 1) {
      const pre = document.createElement("pre");
      pre.textContent = part.trim();
      root.appendChild(pre);
    } else {
      const lines = part.split("\n").filter((l) => l.trim().length > 0);
      for (const line of lines) {
        const p = document.createElement("p");
        p.textContent = line;
        root.appendChild(p);
      }
    }
  });
  return root;
}

export function luaHover(path: string): Extension {
  return hoverTooltip(async (view, pos) => {
    const line = view.state.doc.lineAt(pos);
    const column = pos - line.from;
    try {
      const result = await api.hover({
        path,
        content: view.state.doc.toString(),
        line: line.number,
        column,
      });
      if (!result) return null;
      return {
        pos,
        end: pos,
        above: true,
        create: () => ({ dom: renderMarkdown(result.contents) }),
      };
    } catch {
      return null;
    }
  });
}

// ---------------------------------------------------------------------------
// Lint / diagnostics
// ---------------------------------------------------------------------------

export function luaLinter(
  path: string,
  onProblems: (problems: Diagnostic[]) => void,
): Extension {
  return linter(
    async (view) => {
      try {
        const problems = await api.diagnostics(path, view.state.doc.toString());
        onProblems(problems);
        return problems.map((problem): CmDiagnostic => {
          const line = view.state.doc.line(
            Math.min(Math.max(problem.line, 1), view.state.doc.lines),
          );
          return {
            from: line.from,
            to: line.to,
            severity: problem.severity,
            message: problem.message,
            source: problem.source,
          };
        });
      } catch {
        return [];
      }
    },
    { delay: 900 },
  );
}

// ---------------------------------------------------------------------------
// Misc plugins
// ---------------------------------------------------------------------------

export const cursorTracker = (onCursor: (line: number, column: number) => void) =>
  EditorView.updateListener.of((update: ViewUpdate) => {
    if (!update.selectionSet && !update.docChanged) return;
    const head = update.state.selection.main.head;
    const line = update.state.doc.lineAt(head);
    onCursor(line.number, head - line.from);
  });

