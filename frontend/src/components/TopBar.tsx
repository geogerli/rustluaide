import { useEffect, useRef, useState } from "react";
import {
  Bug,
  ChevronDown,
  Play,
  Search,
  Settings as SettingsIcon,
  Square,
  Zap,
} from "lucide-react";
import { useAppStore } from "../store";

interface MenuItem {
  label: string;
  shortcut?: string;
  action: () => void;
  separator?: boolean;
  disabled?: boolean;
}

export default function TopBar() {
  const [open, setOpen] = useState<string | null>(null);
  const root = useRef<HTMLDivElement>(null);

  const saveActive = useAppStore((s) => s.saveActive);
  const setPalette = useAppStore((s) => s.setPalette);
  const setSettingsOpen = useAppStore((s) => s.setSettingsOpen);
  const setSidebar = useAppStore((s) => s.setSidebar);
  const toggleSidebar = useAppStore((s) => s.toggleSidebar);
  const toggleBottom = useAppStore((s) => s.toggleBottom);
  const runActive = useAppStore((s) => s.runActive);
  const startDebug = useAppStore((s) => s.startDebug);
  const stopDebug = useAppStore((s) => s.stopDebug);
  const resume = useAppStore((s) => s.resume);
  const closeTab = useAppStore((s) => s.closeTab);
  const activePath = useAppStore((s) => s.activePath);
  const paused = useAppStore((s) => s.debug.paused);
  const debugState = useAppStore((s) => s.debugStatus.state);
  const toast = useAppStore((s) => s.toast);
  const workspace = useAppStore((s) => s.settings?.workspace);

  useEffect(() => {
    if (!open) return;
    const close = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(null);
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);

  const menus: Record<string, MenuItem[]> = {
    File: [
      {
        label: "New Project…",
        shortcut: "Ctrl+Shift+N",
        action: () => useAppStore.getState().setNewProjectOpen(true),
      },
      {
        label: "Open Folder…",
        shortcut: "Ctrl+Shift+O",
        action: () => useAppStore.getState().setBrowseOpen(true),
      },
      {
        label: "New File…",
        action: () => {
          const name = window.prompt("New file name", "main.lua");
          if (name) void useAppStore.getState().createEntry("", name, "file");
        },
      },
      {
        label: "Quick Open…",
        shortcut: "Ctrl+P",
        action: () => setPalette("files"),
      },
      { label: "Save", shortcut: "Ctrl+S", action: () => void saveActive() },
      {
        label: "Close Editor",
        shortcut: "Ctrl+W",
        action: () => activePath && closeTab(activePath),
        disabled: !activePath,
      },
      {
        label: "Settings…",
        shortcut: "Ctrl+,",
        action: () => setSettingsOpen(true),
        separator: true,
      },
    ],
    Edit: [
      { label: "Command Palette…", shortcut: "Ctrl+Shift+P", action: () => setPalette("commands") },
      { label: "Save", shortcut: "Ctrl+S", action: () => void saveActive() },
    ],
    View: [
      { label: "Project", shortcut: "Ctrl+Shift+E", action: () => setSidebar("project") },
      { label: "Search", shortcut: "Ctrl+Shift+F", action: () => setSidebar("search") },
      { label: "Version Control", shortcut: "Ctrl+Shift+G", action: () => setSidebar("vcs") },
      { label: "Run and Debug", shortcut: "Ctrl+Shift+D", action: () => setSidebar("debug") },
      { label: "Structure", action: () => setSidebar("structure") },
      { label: "Toggle Sidebar", shortcut: "Ctrl+B", action: () => toggleSidebar(), separator: true },
      { label: "Terminal", shortcut: "Ctrl+`", action: () => toggleBottom("terminal") },
      { label: "Problems", action: () => toggleBottom("problems") },
    ],
    Run: [
      { label: "Run File", shortcut: "Ctrl+F5", action: () => void runActive() },
      { label: "Start Debugging", shortcut: "F5", action: () => void startDebug() },
      {
        label: paused ? "Continue" : "Pause",
        shortcut: "F5",
        action: () => void resume(paused ? "continue" : "pause"),
        disabled: debugState === "idle",
      },
      { label: "Step Over", shortcut: "F10", action: () => void resume("stepOver"), disabled: !paused },
      { label: "Step Into", shortcut: "F11", action: () => void resume("stepIn"), disabled: !paused },
      { label: "Step Out", shortcut: "Shift+F11", action: () => void resume("stepOut"), disabled: !paused },
      { label: "Stop", shortcut: "Shift+F5", action: () => void stopDebug(), separator: true },
    ],
    Go: [
      { label: "Go to File…", shortcut: "Ctrl+P", action: () => setPalette("files") },
      { label: "Go to Definition", shortcut: "F12", action: () => toast("info", "Place the caret on a symbol and press F12") },
    ],
    Help: [
      {
        label: "Keyboard Shortcuts",
        action: () => setSettingsOpen(true),
      },
      { label: "About LuaIDE", action: () => toast("info", "LuaIDE 0.1.0 — Rust + mlua + axum, React + CodeMirror") },
    ],
  };

  const projectName = workspace?.split("/").filter(Boolean).pop() ?? "LuaIDE";

  return (
    <header className="topbar" ref={root}>
      <div className="topbar-left">
        <div className="brand">
          <span className="brand-mark">
            <Zap size={15} />
          </span>
          <span className="brand-name">LuaIDE</span>
        </div>
        <nav className="main-menu">
          {Object.keys(menus).map((name) => (
            <div key={name} className={`menu-root${open === name ? " open" : ""}`}>
              <button
                onClick={() => setOpen(open === name ? null : name)}
                onMouseEnter={() => open && setOpen(name)}
              >
                {name}
              </button>
              {open === name && (
                <div className="dropdown">
                  {menus[name].map((item, index) => (
                    <div key={item.label}>
                      {item.separator && index > 0 && <div className="menu-sep" />}
                      <button
                        className="menu-item"
                        disabled={item.disabled}
                        onClick={() => {
                          setOpen(null);
                          item.action();
                        }}
                      >
                        <span>{item.label}</span>
                        {item.shortcut && <kbd>{item.shortcut}</kbd>}
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>
          ))}
        </nav>
      </div>

      <div className="topbar-center">
        <span className="project-chip" title={workspace}>
          {projectName}
          <ChevronDown size={12} />
        </span>
      </div>

      <div className="topbar-right">
        <button className="topbar-icon" title="Search (Ctrl+Shift+F)" onClick={() => setSidebar("search")}>
          <Search size={16} />
        </button>
        <button
          className="run-button"
          onClick={() => void runActive()}
          title="Run current file (Ctrl+F5)"
        >
          <Play size={13} /> Run
        </button>
        <button
          className="debug-button"
          onClick={() => (paused ? void resume("continue") : void startDebug())}
          title={paused ? "Continue (F5)" : "Debug current file (F5)"}
        >
          <Bug size={14} /> {paused ? "Continue" : "Debug"}
        </button>
        <button
          className="stop-button"
          onClick={() => void stopDebug()}
          disabled={debugState === "idle" || debugState === "terminated"}
          title="Stop debugger (Shift+F5)"
        >
          <Square size={13} />
        </button>
        <button className="topbar-icon" title="Settings (Ctrl+,)" onClick={() => setSettingsOpen(true)}>
          <SettingsIcon size={16} />
        </button>
      </div>
    </header>
  );
}
