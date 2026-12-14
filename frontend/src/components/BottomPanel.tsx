import { AlertCircle, Bug, Play, ScrollText, Terminal as TerminalIcon, X } from "lucide-react";
import { useAppStore } from "../store";
import Terminal from "./Terminal";
import DebugView from "./DebugView";
import ProblemsView from "./ProblemsView";
import RunView from "./RunView";

export default function BottomPanel() {
  const open = useAppStore((s) => s.bottomOpen);
  const tab = useAppStore((s) => s.bottomTab);
  const height = useAppStore((s) => s.bottomHeight);
  const setBottomTab = useAppStore((s) => s.setBottomTab);
  const toggleBottom = useAppStore((s) => s.toggleBottom);
  const setBottomHeight = useAppStore((s) => s.setBottomHeight);
  const problems = useAppStore((s) => s.problems);
  const paused = useAppStore((s) => s.debug.paused);
  const consoleLength = useAppStore((s) => s.debug.console.length);

  const startDrag = (event: React.MouseEvent) => {
    event.preventDefault();
    const startY = event.clientY;
    const startHeight = height;
    const move = (moveEvent: MouseEvent) => {
      setBottomHeight(startHeight + (startY - moveEvent.clientY));
    };
    const up = () => {
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", up);
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  };

  return (
    <section
      className={`bottom-panel${open ? "" : " closed"}`}
      style={{ height: open ? height : 0 }}
    >
      <div className="bottom-resizer" onMouseDown={startDrag} />
      <div className="bottom-header">
        <div className="bottom-tabs">
          <button
            className={`bottom-tab${tab === "terminal" ? " active" : ""}`}
            onClick={() => setBottomTab("terminal")}
          >
            <TerminalIcon size={13} /> Terminal
          </button>
          <button
            className={`bottom-tab${tab === "debugger" ? " active" : ""}`}
            onClick={() => setBottomTab("debugger")}
          >
            <Bug size={13} /> Debugger
            {paused && <span className="tab-dot" />}
          </button>
          <button
            className={`bottom-tab${tab === "problems" ? " active" : ""}`}
            onClick={() => setBottomTab("problems")}
          >
            <AlertCircle size={13} /> Problems
            {problems.length > 0 && <span className="tab-count">{problems.length}</span>}
          </button>
          <button
            className={`bottom-tab${tab === "run" ? " active" : ""}`}
            onClick={() => setBottomTab("run")}
          >
            <ScrollText size={13} /> Run
          </button>
        </div>
        <div className="bottom-actions">
          {tab === "terminal" && (
            <span className="bottom-hint">
              <Play size={11} /> shell on target
            </span>
          )}
          <button className="bottom-close" title="Hide panel (Ctrl+`)" onClick={() => toggleBottom()}>
            <X size={14} />
          </button>
        </div>
      </div>
      <div className="bottom-content">
        <div className={`bottom-view${tab === "terminal" ? " active" : ""}`}>
          <Terminal visible={open && tab === "terminal"} />
        </div>
        {tab === "debugger" && (
          <div className="bottom-view active">
            <DebugView />
          </div>
        )}
        {tab === "problems" && (
          <div className="bottom-view active">
            <ProblemsView />
          </div>
        )}
        {tab === "run" && (
          <div className="bottom-view active">
            <RunView />
          </div>
        )}
      </div>
    </section>
  );
}
