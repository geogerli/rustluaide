import { useEffect, useRef, useState } from "react";
import {
  ArrowDownToLine,
  ArrowUpFromLine,
  ChevronDown,
  ChevronRight,
  Pause,
  Play,
  Plus,
  Square,
  StepForward,
  X,
} from "lucide-react";
import { debugSocket } from "../debug";
import { useAppStore } from "../store";
import type { Variable } from "../types";

function VariableRow({ variable, depth }: { variable: Variable; depth: number }) {
  const [open, setOpen] = useState(false);
  const [children, setChildren] = useState<Variable[] | null>(null);
  const [loading, setLoading] = useState(false);
  const expandable = variable.variablesReference > 0;

  const toggle = async () => {
    if (!expandable) return;
    if (open) {
      setOpen(false);
      return;
    }
    setOpen(true);
    if (children) return;
    setLoading(true);
    try {
      const response = await debugSocket.request("variables", {
        ref: variable.variablesReference,
      });
      setChildren((response.variables as Variable[]) ?? []);
    } catch {
      setChildren([]);
    } finally {
      setLoading(false);
    }
  };

  return (
    <>
      <div
        className={`var-row${expandable ? " expandable" : ""}`}
        style={{ paddingLeft: 8 + depth * 14 }}
        onClick={() => void toggle()}
        title={variable.value}
      >
        <span className="var-chevron">
          {expandable ? (
            open ? (
              <ChevronDown size={12} />
            ) : (
              <ChevronRight size={12} />
            )
          ) : null}
        </span>
        <span className={`var-name type-${variable.type}`}>{variable.name}</span>
        <span className="var-sep">=</span>
        <span className={`var-value type-${variable.type}`}>{variable.value}</span>
      </div>
      {open && loading && (
        <div className="var-loading" style={{ paddingLeft: 24 + depth * 14 }}>
          loading…
        </div>
      )}
      {open &&
        children?.map((child, index) => (
          <VariableRow key={`${child.name}:${index}`} variable={child} depth={depth + 1} />
        ))}
    </>
  );
}

export default function DebugView() {
  const debug = useAppStore((s) => s.debug);
  const settings = useAppStore((s) => s.settings);
  const resume = useAppStore((s) => s.resume);
  const refreshSnapshot = useAppStore((s) => s.refreshSnapshot);
  const stopDebug = useAppStore((s) => s.stopDebug);
  const startDebug = useAppStore((s) => s.startDebug);
  const evaluate = useAppStore((s) => s.evaluate);
  const addWatch = useAppStore((s) => s.addWatch);
  const removeWatch = useAppStore((s) => s.removeWatch);
  const toast = useAppStore((s) => s.toast);
  const [expr, setExpr] = useState("");
  const [watch, setWatch] = useState("");
  const consoleRef = useRef<HTMLPreElement>(null);

  useEffect(() => {
    consoleRef.current?.scrollTo({ top: consoleRef.current.scrollHeight });
  }, [debug.console.length]);

  const paused = debug.paused;
  const currentThread = debug.threads.find((thread) => thread.current);

  return (
    <div className="debug-view">
      <div className="debug-view-toolbar">
        <button
          className="icon-button"
          title={paused ? "Continue (F5)" : "Pause"}
          onClick={() => void resume(paused ? "continue" : "pause")}
        >
          {paused ? <Play size={14} /> : <Pause size={14} />}
        </button>
        <button className="icon-button" title="Step over (F10)" disabled={!paused} onClick={() => void resume("stepOver")}>
          <StepForward size={14} />
        </button>
        <button className="icon-button" title="Step into (F11)" disabled={!paused} onClick={() => void resume("stepIn")}>
          <ArrowDownToLine size={14} />
        </button>
        <button className="icon-button" title="Step out (Shift+F11)" disabled={!paused} onClick={() => void resume("stepOut")}>
          <ArrowUpFromLine size={14} />
        </button>
        <button
          className="icon-button"
          title="Restart"
          onClick={() => {
            void stopDebug().then(() => startDebug());
          }}
        >
          <Play size={14} />
        </button>
        <button className="icon-button" title="Stop (Shift+F5)" onClick={() => void stopDebug()}>
          <Square size={13} />
        </button>
        <span className="debug-session-info">
          {currentThread ? `thread #${currentThread.id} · ${currentThread.status}` : "no session"}
          {settings?.interpreterLuajit && paused
            ? ""
            : ""}
        </span>
      </div>

      {!paused ? (
        <div className="debug-empty">
          <div className="debug-empty-icon">
            <Play size={22} />
          </div>
          <p>No paused debug session.</p>
          <span>Start debugging with F5 to inspect frames, variables and coroutines.</span>
        </div>
      ) : (
        <div className="debug-grid">
          <div className="debug-col frames-col">
            <div className="col-title">
              Threads
              <span>{debug.threads.length}</span>
            </div>
            {debug.threads.map((thread) => (
              <button
                key={thread.id}
                className={`thread-chip${thread.current ? " current" : ""}`}
                onClick={() => {
                  if (thread.current) void refreshSnapshot(debug.selectedFrame);
                  else toast("info", "Only the paused coroutine/lua_State can be inspected");
                }}
              >
                <span className={`thread-status ${thread.status}`} />
                {thread.name}
                <span className="thread-state">{thread.status}</span>
              </button>
            ))}
            <div className="col-title">
              Call Stack
              <span>{debug.frames.length}</span>
            </div>
            {debug.frames.map((frame, index) => (
              <button
                key={`${frame.id}:${index}`}
                className={`frame-row${index === debug.selectedFrame ? " active" : ""}`}
                onClick={() => void refreshSnapshot(index)}
                title={`${frame.source}:${frame.line}`}
              >
                <span className="frame-name">{frame.name}</span>
                <span className="frame-loc">
                  {frame.source.split("/").pop()}:{frame.line}
                </span>
              </button>
            ))}
          </div>

          <div className="debug-col vars-col">
            {debug.scopes.map((scope) => (
              <div key={scope.name} className="scope-block">
                <div className="col-title">
                  {scope.name}
                  <span>{scope.variables.length}</span>
                </div>
                {scope.variables.map((variable, index) => (
                  <VariableRow key={`${scope.name}:${variable.name}:${index}`} variable={variable} depth={0} />
                ))}
                {scope.variables.length === 0 && <div className="var-empty">(empty)</div>}
              </div>
            ))}
            <div className="evaluate-row">
              <input
                placeholder="Evaluate expression…"
                value={expr}
                onChange={(event) => setExpr(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === "Enter" && expr.trim()) {
                    void evaluate(expr);
                    setExpr("");
                  }
                }}
              />
              <button
                onClick={() => {
                  if (expr.trim()) {
                    void evaluate(expr);
                    setExpr("");
                  }
                }}
              >
                Evaluate
              </button>
            </div>
          </div>

          <div className="debug-col right-col">
            <div className="col-title">
              Watches
              <span>{debug.watches.length}</span>
            </div>
            <div className="watch-input">
              <Plus size={12} />
              <input
                placeholder="Add watch expression"
                value={watch}
                onChange={(event) => setWatch(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === "Enter" && watch.trim()) {
                    addWatch(watch);
                    setWatch("");
                  }
                }}
              />
            </div>
            {debug.watches.map((item, index) => (
              <div key={`${item.expr}:${index}`} className="watch-row">
                <span className="watch-expr">{item.expr}</span>
                <span className={`watch-value${item.error ? " error" : ""}`}>
                  {item.error ?? item.value ?? "—"}
                </span>
                <button className="row-x" onClick={() => removeWatch(index)}>
                  <X size={11} />
                </button>
              </div>
            ))}
            <div className="col-title">Debug Console</div>
            <pre className="debug-console" ref={consoleRef}>
              {debug.console.join("\n") || "Console output will appear here."}
            </pre>
          </div>
        </div>
      )}
    </div>
  );
}
