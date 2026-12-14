import { useEffect, useRef } from "react";
import { EditorState, type Extension } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { basicSetup } from "codemirror";
import { defaultKeymap, historyKeymap, indentWithTab } from "@codemirror/commands";
import { searchKeymap } from "@codemirror/search";
import { lintGutter } from "@codemirror/lint";
import type { EditorTab, Diagnostic } from "../types";
import {
  breakpointGutter,
  cursorTracker,
  execLineHighlighter,
  luaCompletionSource,
  luaHighlight,
  luaHover,
  luaLanguage,
  luaLinter,
  luaTheme,
  setBreakpointsEffect,
  setExecLineEffect,
} from "../editor/lua";

interface Props {
  tab: EditorTab;
  active: boolean;
  breakpoints: number[];
  execLine: number | null;
  reveal: { path: string; line: number; nonce: number } | null;
  onToggleBreakpoint: (line: number) => void;
  onSave: () => void;
  onCursor: (line: number, column: number) => void;
  onChange: (content: string) => void;
  onProblems: (problems: Diagnostic[]) => void;
}

export default function CodeEditor({
  tab,
  active,
  breakpoints,
  execLine,
  reveal,
  onToggleBreakpoint,
  onSave,
  onCursor,
  onChange,
  onProblems,
}: Props) {
  const host = useRef<HTMLDivElement | null>(null);
  const view = useRef<EditorView | null>(null);
  const saveRef = useRef(onSave);
  const toggleRef = useRef(onToggleBreakpoint);
  const cursorRef = useRef(onCursor);
  const changeRef = useRef(onChange);
  const problemsRef = useRef(onProblems);

  saveRef.current = onSave;
  toggleRef.current = onToggleBreakpoint;
  cursorRef.current = onCursor;
  changeRef.current = onChange;
  problemsRef.current = onProblems;

  useEffect(() => {
    if (!host.current) return;

    const isLua = tab.language === "lua";
    const extensions: Extension[] = [
      basicSetup,
      luaTheme,
      keymap.of([
        {
          key: "Mod-s",
          run: () => {
            saveRef.current();
            return true;
          },
        },
        {
          key: "F9",
          run: (target) => {
            const head = target.state.selection.main.head;
            toggleRef.current(target.state.doc.lineAt(head).number);
            return true;
          },
        },
        ...defaultKeymap,
        ...historyKeymap,
        ...searchKeymap,
        indentWithTab,
      ]),
      EditorView.updateListener.of((update) => {
        if (update.docChanged) {
          changeRef.current(update.state.doc.toString());
        }
        if (update.selectionSet || update.docChanged) {
          const head = update.state.selection.main.head;
          const line = update.state.doc.lineAt(head);
          cursorRef.current(line.number, head - line.from);
        }
      }),
    ];

    if (isLua) {
      extensions.push(
        luaLanguage,
        luaLanguage.data.of({ autocomplete: luaCompletionSource(tab.path) }),
        luaHighlight,
        luaHover(tab.path),
        luaLinter(tab.path, (problems) => problemsRef.current(problems)),
        lintGutter(),
        breakpointGutter((line) => toggleRef.current(line)),
        execLineHighlighter,
      );
    }

    const state = EditorState.create({
      doc: tab.content,
      extensions,
    });
    const instance = new EditorView({ state, parent: host.current });
    view.current = instance;
    if (isLua) {
      instance.dispatch({
        effects: setBreakpointsEffect.of(breakpoints),
      });
      instance.dispatch({ effects: setExecLineEffect.of(execLine) });
    }
    if (reveal && reveal.path === tab.path) {
      const line = instance.state.doc.line(
        Math.min(Math.max(reveal.line, 1), instance.state.doc.lines),
      );
      instance.dispatch({
        selection: { anchor: line.from },
        effects: EditorView.scrollIntoView(line.from, { y: "center" }),
      });
    }

    return () => {
      instance.destroy();
      view.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab.path, tab.rev]);

  useEffect(() => {
    const instance = view.current;
    if (!instance || tab.language !== "lua") return;
    instance.dispatch({ effects: setBreakpointsEffect.of(breakpoints) });
  }, [breakpoints.join(","), tab.language, tab.path]);

  useEffect(() => {
    const instance = view.current;
    if (!instance || tab.language !== "lua") return;
    instance.dispatch({ effects: setExecLineEffect.of(execLine) });
  }, [execLine, tab.language, tab.path]);

  useEffect(() => {
    const instance = view.current;
    if (!instance || !reveal || reveal.path !== tab.path) return;
    const line = instance.state.doc.line(
      Math.min(Math.max(reveal.line, 1), instance.state.doc.lines),
    );
    instance.dispatch({
      selection: { anchor: line.from },
      effects: EditorView.scrollIntoView(line.from, { y: "center" }),
    });
    instance.focus();
  }, [reveal?.nonce, reveal?.path, reveal?.line, tab.path]);

  useEffect(() => {
    if (!active) return;
    const instance = view.current;
    if (!instance) return;
    requestAnimationFrame(() => {
      instance.requestMeasure();
      instance.focus();
    });
  }, [active]);

  return <div ref={host} className="editor-host" />;
}
