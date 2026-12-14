import { useState } from "react";
import {
  ArrowDownToLine,
  ArrowUpFromLine,
  Bug,
  CircleSlash,
  Pause,
  Play,
  Plus,
  Square,
  StepForward,
  X,
} from "lucide-react";
import { useAppStore } from "../store";

export default function DebugSidebar() {
  const debug = useAppStore((s) => s.debug);
  const status = useAppStore((s) => s.debugStatus);
  const breakpoints = useAppStore((s) => s.breakpoints);
  const debugMode = useAppStore((s) => s.debugMode);
  const setDebugMode = useAppStore((s) => s.setDebugMode);
  const startDebug = useAppStore((s) => s.startDebug);
  const stopDebug = useAppStore((s) => s.stopDebug);
  const resume = useAppStore((s) => s.resume);
  const runActive = useAppStore((s) => s.runActive);
  const openFile = useAppStore((s) => s.openFile);
  const toggleBreakpoint = useAppStore((s) => s.toggleBreakpoint);
  const addWatch = useAppStore((s) => s.addWatch);
  const removeWatch = useAppStore((s) => s.removeWatch);
  const [watch, setWatch] = useState("");

  const paused = debug.paused;
  const active = status.state === "running" || status.state === "paused" || status.state === "starting";

  const breakpointCount = Object.values(breakpoints).reduce((sum, lines) => sum + lines.length, 0);

  return (
    <div className="side-view">
      <div className="side-header">
        <span>Run and Debug</span>
      </div>

      <div className="debug-toolbar">
        <select
          className="mode-select"
          value={debugMode}
          onChange={(event) => setDebugMode(event.target.value)}
          title="Debug engine"
        >
          <option value="luajit">LuaJIT</option>
          <option value="lua">Lua</option>
        </select>
        <button className="icon-button" title="Run (Ctrl+F5)" onClick={() => void runActive()}>
          <Play size={14} />
        </button>
        <button
          className="icon-button primary"
          title="Debug (F5)"
          onClick={() => void startDebug()}
          disabled={active}
        >
          <Bug size={15} />
        </button>
        <button
          className="icon-button"
          title="Stop (Shift+F5)"
          onClick={() => void stopDebug()}
          disabled={!active}
        >
          <Square size={13} />
        </button>
      </div>

      {paused && (
        <div className="debug-toolbar steps">
          <button className="icon-button" title="Continue (F5)" onClick={() => void resume("continue")}>
            <Play size={14} />
          </button>
          <button className="icon-button" title="Pause" onClick={() => void resume("pause")}>
            <Pause size={14} />
          </button>
          <button className="icon-button" title="Step over (F10)" onClick={() => void resume("stepOver")}>
            <StepForward size={14} />
          </button>
          <button className="icon-button" title="Step into (F11)" onClick={() => void resume("stepIn")}>
            <ArrowDownToLine size={14} />
          </button>
          <button className="icon-button" title="Step out (Shift+F11)" onClick={() => void resume("stepOut")}>
            <ArrowUpFromLine size={14} />
          </button>
        </div>
      )}

      {!active && (
        <div className="debug-hint">
          Select a Lua file and press <kbd>F5</kbd> to start debugging with{" "}
          {debugMode === "luajit" ? "LuaJIT" : "Lua"}.
        </div>
      )}

      <div className="side-content">
        <div className="side-section-title">
          Breakpoints <span>{breakpointCount}</span>
        </div>
        {Object.entries(breakpoints).map(([path, lines]) =>
          lines.map((line) => (
            <div key={`${path}:${line}`} className="breakpoint-row">
              <span className="breakpoint-dot" />
              <button className="breakpoint-file" onClick={() => void openFile(path, line)}>
                <span className="bp-file">{path.split("/").pop()}</span>
                <span className="bp-line">:{line}</span>
              </button>
              <button
                className="row-x"
                title="Remove breakpoint"
                onClick={() => void toggleBreakpoint(path, line)}
              >
                <X size={12} />
              </button>
            </div>
          )),
        )}
        {breakpointCount === 0 && (
          <div className="side-empty">Click the editor gutter or press F9 to add a breakpoint.</div>
        )}

        <div className="side-section-title">
          Threads (coroutines) <span>{debug.threads.length}</span>
        </div>
        {debug.threads.length === 0 && (
          <div className="side-empty">No debug session. Coroutines appear here when paused.</div>
        )}
        {debug.threads.map((thread) => (
          <div
            key={thread.id}
            className={`thread-row${thread.current ? " current" : ""}`}
          >
            <span className={`thread-status ${thread.status}`} />
            <span className="thread-name">{thread.name}</span>
            <span className="thread-id">#{thread.id}</span>
            <span className="thread-state">{thread.status}</span>
          </div>
        ))}

        <div className="side-section-title">
          Watches <span>{debug.watches.length}</span>
        </div>
        <div className="watch-input">
          <Plus size={13} />
          <input
            placeholder="Add expression"
            value={watch}
            onChange={(event) => setWatch(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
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
            <button className="row-x" onClick={() => removeWatch(index)} title="Remove watch">
              <X size={12} />
            </button>
          </div>
        ))}
        {paused && (
          <div className="watch-note">
            <CircleSlash size={12} /> Watches are evaluated at the selected frame.
          </div>
        )}
      </div>
    </div>
  );
}
