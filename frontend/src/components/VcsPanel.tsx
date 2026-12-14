import {
  GitBranch,
  GitCommitHorizontal,
  RefreshCw,
  RotateCcw,
  Undo2,
} from "lucide-react";
import { useAppStore } from "../store";

function statusLetter(status: string): string {
  switch (status) {
    case "modified":
      return "M";
    case "added":
      return "A";
    case "deleted":
      return "D";
    case "renamed":
      return "R";
    case "untracked":
      return "U";
    case "conflicted":
      return "C";
    default:
      return "•";
  }
}

function timeAgo(timestamp: number): string {
  const ms = timestamp < 1_000_000_000_000 ? timestamp * 1000 : timestamp;
  const seconds = Math.max(1, Math.floor((Date.now() - ms) / 1000));
  if (seconds < 60) return `${seconds}s ago`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  const days = Math.floor(hours / 24);
  return `${days}d ago`;
}

export default function VcsPanel() {
  const vcs = useAppStore((s) => s.vcs);
  const refreshVcs = useAppStore((s) => s.refreshVcs);
  const commit = useAppStore((s) => s.commit);
  const setVcsMessage = useAppStore((s) => s.setVcsMessage);
  const showFileDiff = useAppStore((s) => s.showFileDiff);
  const showCommitDiff = useAppStore((s) => s.showCommitDiff);
  const restore = useAppStore((s) => s.restore);
  const openFile = useAppStore((s) => s.openFile);

  const info = vcs.info;
  const status = vcs.status;
  const entries = status?.entries ?? [];

  return (
    <div className="side-view">
      <div className="side-header">
        <span>Version Control</span>
        <div className="side-actions">
          <button title="Refresh" onClick={() => void refreshVcs()}>
            <RefreshCw size={14} />
          </button>
        </div>
      </div>
      <div className="vcs-meta">
        <span className={`vcs-badge ${info?.backend ?? "builtin"}`}>
          {info?.backend === "git" ? "Git" : "Built-in VCS"}
        </span>
        {info?.branch && (
          <span className="vcs-branch">
            <GitBranch size={12} /> {info.branch}
          </span>
        )}
        {info?.head && <span className="vcs-head">{info.head.slice(0, 8)}</span>}
      </div>
      {info?.backend === "builtin" && (
        <div className="vcs-note">
          git is not available on this machine — snapshots are stored in the IDE
          database.
        </div>
      )}

      <div className="side-content">
        <div className="vcs-section-title">
          Changes <span>{entries.length}</span>
        </div>
        {entries.length === 0 && (
          <div className="side-empty">Working tree clean.</div>
        )}
        {entries.map((entry) => (
          <div key={entry.path + entry.status} className="vcs-entry">
            <button
              className={`vcs-status s-${entry.status}`}
              title={entry.status}
              onClick={() => void showFileDiff(entry.path)}
            >
              {statusLetter(entry.status)}
            </button>
            <button
              className="vcs-path"
              title={`${entry.path} — click to view diff`}
              onClick={() => void showFileDiff(entry.path)}
              onDoubleClick={() => void openFile(entry.path)}
            >
              {entry.path}
            </button>
            <button
              className="vcs-row-action"
              title="Restore this file from HEAD"
              onClick={() => {
                if (window.confirm(`Restore ${entry.path} from HEAD?`)) {
                  void restore({ path: entry.path });
                }
              }}
            >
              <Undo2 size={13} />
            </button>
          </div>
        ))}

        <div className="commit-box">
          <textarea
            placeholder="Commit message"
            value={vcs.message}
            rows={2}
            onChange={(event) => setVcsMessage(event.target.value)}
            onKeyDown={(event) => {
              if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
                void commit();
              }
            }}
          />
          <button className="commit-button" onClick={() => void commit()}>
            <GitCommitHorizontal size={14} /> Commit All
          </button>
        </div>

        <div className="vcs-section-title history-title">
          History <span>{vcs.log.length}</span>
        </div>
        {vcs.log.map((entry) => (
          <div key={entry.id} className="history-entry">
            <button
              className="history-main"
              title="Show commit diff"
              onClick={() => void showCommitDiff(entry.id)}
            >
              <span className="history-message">{entry.message}</span>
              <span className="history-meta">
                {entry.id.slice(0, 8)} · {timeAgo(entry.timestamp)}
                {entry.files ? ` · ${entry.files} files` : ""}
              </span>
            </button>
            <button
              className="vcs-row-action"
              title="Restore entire commit"
              onClick={() => {
                if (window.confirm(`Restore all files from ${entry.id.slice(0, 8)}?`)) {
                  void restore({ rev: entry.id });
                }
              }}
            >
              <RotateCcw size={13} />
            </button>
          </div>
        ))}
        {vcs.log.length === 0 && (
          <div className="side-empty">No commits yet. Write a message and commit.</div>
        )}
      </div>
    </div>
  );
}
