import { useEffect, useMemo, useState } from "react";
import {
  ChevronDown,
  ChevronRight,
  FileCode2,
  FilePlus2,
  Folder,
  FolderOpen,
  FolderPlus,
  RefreshCw,
  Trash2,
  Pencil,
} from "lucide-react";
import { useAppStore } from "../store";
import type { Entry } from "../types";

function entryDir(entry: Entry | null): string {
  if (!entry) return "";
  if (entry.isDir) return entry.path;
  return entry.path.includes("/")
    ? entry.path.slice(0, entry.path.lastIndexOf("/"))
    : "";
}

function fileName(path: string): string {
  return path.split("/").filter(Boolean).pop() ?? path;
}

interface MenuState {
  x: number;
  y: number;
  entry: Entry | null;
}

export default function ProjectTree() {
  const tree = useAppStore((s) => s.tree);
  const expanded = useAppStore((s) => s.expanded);
  const settings = useAppStore((s) => s.settings);
  const vcsStatus = useAppStore((s) => s.vcs.status);
  const activePath = useAppStore((s) => s.activePath);
  const toggleDir = useAppStore((s) => s.toggleDir);
  const openFile = useAppStore((s) => s.openFile);
  const refreshTree = useAppStore((s) => s.refreshTree);
  const refreshVcs = useAppStore((s) => s.refreshVcs);
  const createEntry = useAppStore((s) => s.createEntry);
  const renameEntry = useAppStore((s) => s.renameEntry);
  const deleteEntry = useAppStore((s) => s.deleteEntry);
  const [menu, setMenu] = useState<MenuState | null>(null);

  useEffect(() => {
    if (!menu) return;
    const close = () => setMenu(null);
    window.addEventListener("mousedown", close);
    window.addEventListener("blur", close);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("blur", close);
    };
  }, [menu]);

  const changes = useMemo(() => {
    const map: Record<string, string> = {};
    for (const entry of vcsStatus?.entries ?? []) map[entry.path] = entry.status;
    return map;
  }, [vcsStatus]);

  const rootName = settings?.workspace.split("/").filter(Boolean).pop() ?? "workspace";

  const newEntry = (dir: string, kind: "file" | "dir") => {
    const name = window.prompt(
      kind === "dir" ? "New folder name" : "New file name",
      kind === "file" ? "script.lua" : "lib",
    );
    if (name) void createEntry(dir, name.trim(), kind);
  };

  const renderEntry = (entry: Entry, depth: number) => {
    const isOpen = Boolean(expanded[entry.path]);
    const children = tree[entry.path] ?? [];
    const change = changes[entry.path];
    const active = activePath === entry.path;
    return (
      <div key={entry.path}>
        <div
          className={`tree-row${active ? " active" : ""}`}
          style={{ paddingLeft: 6 + depth * 14 }}
          onClick={() => {
            if (entry.isDir) void toggleDir(entry.path);
            else void openFile(entry.path);
          }}
          onContextMenu={(event) => {
            event.preventDefault();
            event.stopPropagation();
            setMenu({ x: event.clientX, y: event.clientY, entry });
          }}
          title={entry.path}
        >
          <span className="tree-chevron">
            {entry.isDir ? (
              isOpen ? (
                <ChevronDown size={13} />
              ) : (
                <ChevronRight size={13} />
              )
            ) : null}
          </span>
          {entry.isDir ? (
            isOpen ? (
              <FolderOpen size={14} className="tree-icon folder" />
            ) : (
              <Folder size={14} className="tree-icon folder" />
            )
          ) : (
            <FileCode2 size={14} className="tree-icon file" />
          )}
          <span className={`tree-name${change ? ` change-${change}` : ""}`}>
            {entry.name}
          </span>
          {change && <span className={`tree-status s-${change}`}>{statusLetter(change)}</span>}
        </div>
        {entry.isDir && isOpen && children.map((child) => renderEntry(child, depth + 1))}
      </div>
    );
  };

  const rootEntries = tree[""] ?? [];

  return (
    <div className="side-view">
      <div className="side-header">
        <span>Project</span>
        <div className="side-actions">
          <button title="New file" onClick={() => newEntry("", "file")}>
            <FilePlus2 size={14} />
          </button>
          <button title="New folder" onClick={() => newEntry("", "dir")}>
            <FolderPlus size={14} />
          </button>
          <button
            title="Refresh"
            onClick={() => {
              void refreshTree("");
              void refreshVcs();
            }}
          >
            <RefreshCw size={14} />
          </button>
        </div>
      </div>
      <div className="side-content tree">
        <div
          className="tree-row root"
          onClick={() => void toggleDir("")}
          onContextMenu={(event) => {
            event.preventDefault();
            setMenu({ x: event.clientX, y: event.clientY, entry: null });
          }}
        >
          <span className="tree-chevron">
            {expanded[""] ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
          </span>
          <Folder size={14} className="tree-icon folder" />
          <span className="tree-name root-name">{rootName}</span>
        </div>
        {expanded[""] !== false && rootEntries.map((entry) => renderEntry(entry, 1))}
        {rootEntries.length === 0 && (
          <div className="side-empty">No files yet. Create one with the + button.</div>
        )}
      </div>

      {menu && (
        <div
          className="context-menu"
          style={{ left: menu.x, top: menu.y }}
          onMouseDown={(event) => event.stopPropagation()}
        >
          <button
            onClick={() => {
              newEntry(entryDir(menu.entry), "file");
              setMenu(null);
            }}
          >
            <FilePlus2 size={13} /> New File
          </button>
          <button
            onClick={() => {
              newEntry(entryDir(menu.entry), "dir");
              setMenu(null);
            }}
          >
            <FolderPlus size={13} /> New Folder
          </button>
          {menu.entry && (
            <>
              <div className="menu-sep" />
              <button
                onClick={() => {
                  const entry = menu.entry!;
                  const name = window.prompt("New name", entry.name);
                  if (name && name !== entry.name) void renameEntry(entry, name.trim());
                  setMenu(null);
                }}
              >
                <Pencil size={13} /> Rename
              </button>
              <button
                className="danger"
                onClick={() => {
                  const entry = menu.entry!;
                  if (window.confirm(`Delete ${entry.path}? This cannot be undone.`)) {
                    void deleteEntry(entry);
                  }
                  setMenu(null);
                }}
              >
                <Trash2 size={13} /> Delete
              </button>
            </>
          )}
        </div>
      )}
    </div>
  );
}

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

export { fileName };
