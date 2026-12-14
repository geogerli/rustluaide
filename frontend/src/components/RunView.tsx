import { Play } from "lucide-react";
import { useAppStore } from "../store";

export default function RunView() {
  const run = useAppStore((s) => s.run);
  const runActive = useAppStore((s) => s.runActive);

  if (!run) {
    return (
      <div className="run-empty">
        <Play size={16} />
        <span>Press Ctrl+F5 or click Run to execute the active Lua file.</span>
      </div>
    );
  }

  return (
    <div className="run-view">
      <div className="run-meta">
        <span className={run.ok ? "ok" : "failed"}>{run.ok ? "Completed" : "Failed"}</span>
        <span>{run.engine}</span>
        <span>{run.durationMs} ms</span>
        <button onClick={() => void runActive()}>Run again</button>
      </div>
      <div className="run-body">
        {run.error && <pre className="run-error">{run.error}</pre>}
        <pre className="run-output">{run.output || "(no output)"}</pre>
      </div>
    </div>
  );
}
