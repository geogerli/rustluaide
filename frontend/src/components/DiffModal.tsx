import { X } from "lucide-react";
import { useAppStore } from "../store";

export default function DiffModal() {
  const diff = useAppStore((s) => s.diff);
  const setDiff = useAppStore((s) => s.setDiff);
  if (!diff) return null;

  const lines = diff.text.split("\n");

  return (
    <div className="modal-overlay" onMouseDown={() => setDiff(null)}>
      <div className="diff-dialog" onMouseDown={(event) => event.stopPropagation()}>
        <div className="dialog-header">
          <span className="dialog-title">Diff — {diff.title}</span>
          <button className="dialog-close" onClick={() => setDiff(null)}>
            <X size={16} />
          </button>
        </div>
        <div className="diff-body">
          {lines.map((line, index) => {
            let className = "diff-line";
            if (line.startsWith("+++") || line.startsWith("---") || line.startsWith("diff ")) {
              className += " meta";
            } else if (line.startsWith("@@")) {
              className += " hunk";
            } else if (line.startsWith("+")) {
              className += " add";
            } else if (line.startsWith("-")) {
              className += " del";
            }
            return (
              <div key={index} className={className}>
                <span className="diff-gutter">{index + 1}</span>
                <span className="diff-text">{line || " "}</span>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
