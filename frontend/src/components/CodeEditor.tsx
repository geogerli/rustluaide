import { useEffect, useRef, useState } from "react";
import { EditorState, type Extension } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { basicSetup } from "codemirror";
import { defaultKeymap, historyKeymap, indentWithTab } from "@codemirror/commands";
import { searchKeymap } from "@codemirror/search";
import { lintGutter } from "@codemirror/lint";
import { useAppStore } from "../store";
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

interface MenuState {
  x: number;
  y: number;
  line: number;
  column: number;
  word: string;
  hasSelection: boolean;
}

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
  const contextRef = useRef<(menu: MenuState) => void>(() => undefined);
  const [menu, setMenu] = useState<MenuState | null>(null);

  saveRef.current = onSave;
  toggleRef.current = onToggleBreakpoint;
  cursorRef.current = onCursor;
  changeRef.current = onChange;
  problemsRef.current = onProblems;
  contextRef.current = (value) => setMenu(value);

  useEffect(() => {
    if (!host.current) return;

    const isLua = tab.language === "lua";
    const extensions: Extension[] = [
      basicSetup,
      EditorState.readOnly.of(Boolean(tab.readonly)),
      EditorView.editable.of(!tab.readonly),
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
      EditorView.domEventHandlers({
        contextmenu: (event, target) => {
          event.preventDefault();
          const pos = target.posAtCoords({ x: event.clientX, y: event.clientY });
          const selection = target.state.selection.main;
          let line = target.state.doc.lineAt(pos ?? selection.head);
          let column = (pos ?? selection.head) - line.from;
          let word = "";
          if (pos !== null) {
            if (selection.empty) {
              target.dispatch({ selection: { anchor: pos } });
              cursorRef.current(line.number, column);
              useAppStore.getState().setCursor(line.number, column);
            }
            const col = pos - line.from;
            const text = line.text;
            const isWord = (ch: string) => /[A-Za-z0-9_]/.test(ch);
            let start = col;
            while (start > 0 && isWord(text[start - 1])) start -= 1;
            let end = col;
            while (end < text.length && isWord(text[end])) end += 1;
            word = text.slice(start, end);
            column = col;
          }
          contextRef.current({
            x: Math.min(event.clientX, window.innerWidth - 230),
            y: Math.min(event.clientY, window.innerHeight - 320),
            line: line.number,
            column,
            word,
            hasSelection: !selection.empty,
          });
          return true;
        },
      }),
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

  useEffect(() => {
    if (!menu) return;
    const close = () => setMenu(null);
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") close();
    };
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", onKey);
    window.addEventListener("resize", close);
    window.addEventListener("scroll", close, true);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("resize", close);
      window.removeEventListener("scroll", close, true);
    };
  }, [menu]);

  const clipboardError = (error: unknown) =>
    useAppStore.getState().toast("error", `Clipboard unavailable: ${String(error)}`);

  const copy = async () => {
    const target = view.current;
    if (!target) return;
    const { from, to } = target.state.selection.main;
    try {
      await navigator.clipboard.writeText(target.state.sliceDoc(from, to));
    } catch (error) {
      clipboardError(error);
    }
  };

  const cut = async () => {
    const target = view.current;
    if (!target) return;
    const { from, to } = target.state.selection.main;
    try {
      await navigator.clipboard.writeText(target.state.sliceDoc(from, to));
      target.dispatch({ changes: { from, to, insert: "" } });
    } catch (error) {
      clipboardError(error);
    }
  };

  const paste = async () => {
    const target = view.current;
    if (!target) return;
    try {
      const text = await navigator.clipboard.readText();
      const { from, to } = target.state.selection.main;
      target.dispatch({ changes: { from, to, insert: text }, selection: { anchor: from + text.length } });
      target.focus();
    } catch (error) {
      clipboardError(error);
    }
  };

  const selectAll = () => {
    const target = view.current;
    if (!target) return;
    target.dispatch({ selection: { anchor: 0, head: target.state.doc.length } });
    target.focus();
  };

  const run = (action: () => void) => {
    setMenu(null);
    action();
  };

  return (
    <>
      <div ref={host} className="editor-host" />
      {menu && (
        <div
          className="editor-context-menu"
          style={{ left: menu.x, top: menu.y }}
          onMouseDown={(event) => event.stopPropagation()}
        >
          <button onClick={() => run(() => void useAppStore.getState().goToDefinition())}>
            Go to Definition <kbd>F12</kbd>
          </button>
          <button onClick={() => run(() => void useAppStore.getState().findReferences())}>
            Find References <kbd>Alt+F7</kbd>
          </button>
          <button onClick={() => run(() => onToggleBreakpoint(menu.line))}>
            Toggle Breakpoint <kbd>F9</kbd>
          </button>
          <div className="menu-sep" />
          <button disabled={!menu.hasSelection} onClick={() => run(() => void copy())}>
            Copy <kbd>Ctrl+C</kbd>
          </button>
          <button disabled={!menu.hasSelection} onClick={() => run(() => void cut())}>
            Cut <kbd>Ctrl+X</kbd>
          </button>
          <button onClick={() => run(() => void paste())}>
            Paste <kbd>Ctrl+V</kbd>
          </button>
          <button onClick={() => run(selectAll)}>
            Select All <kbd>Ctrl+A</kbd>
          </button>
          <div className="menu-sep" />
          <button onClick={() => run(onSave)}>
            Save <kbd>Ctrl+S</kbd>
          </button>
          {menu.word && <div className="context-menu-symbol">{menu.word}</div>}
        </div>
      )}
    </>
  );
}
