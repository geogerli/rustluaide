import { AlertCircle, Bug, GitBranch, Wifi, XCircle } from "lucide-react";
import { useAppStore } from "../store";

export default function StatusBar() {
  const settings = useAppStore((s) => s.settings);
  const cursor = useAppStore((s) => s.cursor);
  const activePath = useAppStore((s) => s.activePath);
  const vcs = useAppStore((s) => s.vcs.info);
  const debugStatus = useAppStore((s) => s.debugStatus);
  const problems = useAppStore((s) => s.problems);
  const debugMode = useAppStore((s) => s.debugMode);
  const setBottomTab = useAppStore((s) => s.setBottomTab);
  const setSidebar = useAppStore((s) => s.setSidebar);

  const errors = problems.filter((p) => p.severity === "error").length;
  const debugLabel =
    debugStatus.state === "paused"
      ? "Paused"
      : debugStatus.state === "running"
        ? "Debugging"
        : debugStatus.state === "starting"
          ? "Starting"
          : "Ready";

  return (
    <footer className="statusbar">
      <div className="status-left">
        <button className="status-item" onClick={() => setSidebar("vcs")} title="Version control">
          <GitBranch size={12} />
          {vcs?.backend === "git" ? vcs.branch ?? "git" : "built-in vcs"}
          {vcs?.head ? ` · ${vcs.head.slice(0, 7)}` : ""}
        </button>
        <span className="status-item muted">
          <Wifi size={12} /> target online
        </span>
        <button
          className={`status-item debug ${debugStatus.state}`}
          onClick={() => setSidebar("debug")}
          title="Run and Debug"
        >
          <Bug size={12} /> {debugLabel}
        </button>
      </div>
      <div className="status-right">
        {errors > 0 && (
          <button className="status-item error" onClick={() => setBottomTab("problems")}>
            <XCircle size={12} /> {errors}
          </button>
        )}
        {problems.length > errors && (
          <button className="status-item warning" onClick={() => setBottomTab("problems")}>
            <AlertCircle size={12} /> {problems.length - errors}
          </button>
        )}
        <span className="status-item">
          Ln {cursor.line}, Col {cursor.column + 1}
        </span>
        <span className="status-item">Spaces: {settings?.tabSize ?? 4}</span>
        <span className="status-item">UTF-8</span>
        <span className={`status-item engine ${debugMode}`}>
          {debugMode === "luajit" ? "LuaJIT" : "Lua 5.4"}
        </span>
        <span className="status-item muted">{activePath ? "Lua" : "—"}</span>
      </div>
    </footer>
  );
}
