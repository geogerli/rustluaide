import { useEffect, useState } from "react";
import { ArrowUp, Folder, FolderOpen, X } from "lucide-react";
import { api } from "../api";
import { useAppStore } from "../store";
import type { BrowseResult } from "../types";

export default function OpenFolderDialog() {
  const open = useAppStore((s) => s.browseOpen);
  const setBrowseOpen = useAppStore((s) => s.setBrowseOpen);
  const settings = useAppStore((s) => s.settings);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const toast = useAppStore((s) => s.toast);
  const [browse, setBrowse] = useState<BrowseResult | null>(null);
  const [input, setInput] = useState("");
  const [selected, setSelected] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    setSelected(null);
    void load(settings?.workspace);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const load = async (path?: string) => {
    setBusy(true);
    try {
      const result = await api.browse(path);
      setBrowse(result);
      setInput(result.path);
      setSelected(null);
    } catch (error) {
      toast("error", error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  };

  if (!open) return null;

  const choose = async () => {
    const path = selected ?? input.trim();
    if (!path) return;
    setBusy(true);
    await updateSettings({ workspace: path });
    setBusy(false);
    setBrowseOpen(false);
  };

  return (
    <div className="modal-overlay" onMouseDown={() => setBrowseOpen(false)}>
      <div className="folder-dialog" onMouseDown={(event) => event.stopPropagation()}>
        <div className="dialog-header">
          <span className="dialog-title">Open Folder</span>
          <button className="dialog-close" onClick={() => setBrowseOpen(false)}>
            <X size={16} />
          </button>
        </div>
        <div className="folder-body">
          <div className="folder-path-row">
            <button
              className="icon-button"
              title="Parent folder"
              disabled={!browse?.parent}
              onClick={() => browse?.parent && void load(browse.parent)}
            >
              <ArrowUp size={14} />
            </button>
            <input
              value={input}
              placeholder="/absolute/path/to/project"
              onChange={(event) => setInput(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") void choose();
                if (event.key === "Escape") setBrowseOpen(false);
              }}
            />
          </div>
          <div className="folder-list">
            {browse?.dirs.map((dir) => (
              <button
                key={dir.path}
                className={`folder-item${selected === dir.path ? " active" : ""}`}
                onClick={() => {
                  setSelected(dir.path);
                  setInput(dir.path);
                }}
                onDoubleClick={() => void load(dir.path)}
                title={dir.path}
              >
                <Folder size={14} /> {dir.name}
              </button>
            ))}
            {browse && browse.dirs.length === 0 && (
              <div className="browser-empty">No subfolders</div>
            )}
            {busy && !browse && <div className="browser-empty">Loading…</div>}
          </div>
          <div className="folder-hint">
            Click a folder to select it, double-click to enter, or type an absolute path.
          </div>
        </div>
        <div className="dialog-footer">
          <button className="secondary" onClick={() => setBrowseOpen(false)}>
            Cancel
          </button>
          <button className="primary" onClick={() => void choose()} disabled={busy}>
            <FolderOpen size={13} /> Open
          </button>
        </div>
      </div>
    </div>
  );
}
