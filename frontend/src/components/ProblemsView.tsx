import { AlertCircle, AlertTriangle, CheckCircle2, Info } from "lucide-react";
import { useAppStore } from "../store";

export default function ProblemsView() {
  const problems = useAppStore((s) => s.problems);
  const activePath = useAppStore((s) => s.activePath);
  const openFile = useAppStore((s) => s.openFile);

  if (problems.length === 0) {
    return (
      <div className="problems-empty">
        <CheckCircle2 size={18} />
        <span>No problems detected in the active file.</span>
      </div>
    );
  }

  return (
    <div className="problems-list">
      {problems.map((problem, index) => {
        const Icon =
          problem.severity === "error"
            ? AlertCircle
            : problem.severity === "warning"
              ? AlertTriangle
              : Info;
        return (
          <button
            key={`${problem.line}:${index}`}
            className={`problem-row ${problem.severity}`}
            onClick={() => activePath && void openFile(activePath, problem.line)}
          >
            <Icon size={14} />
            <span className="problem-message">{problem.message}</span>
            <span className="problem-location">
              {problem.source} {problem.line}:{problem.column + 1}
            </span>
          </button>
        );
      })}
    </div>
  );
}
