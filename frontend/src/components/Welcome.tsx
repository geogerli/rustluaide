import {
  Bug,
  FolderOpen,
  FolderPlus,
  Play,
  Plus,
  Settings as SettingsIcon,
  Terminal,
  Zap,
} from "lucide-react";
import { useAppStore } from "../store";

export default function Welcome() {
  const settings = useAppStore((s) => s.settings);
  const setPalette = useAppStore((s) => s.setPalette);
  const setSettingsOpen = useAppStore((s) => s.setSettingsOpen);
  const toggleBottom = useAppStore((s) => s.toggleBottom);
  const runActive = useAppStore((s) => s.runActive);
  const startDebug = useAppStore((s) => s.startDebug);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const debugMode = useAppStore((s) => s.debugMode);

  return (
    <div className="welcome">
      <div className="welcome-inner">
        <div className="welcome-logo">
          <Zap size={34} />
        </div>
        <h1>
          Lua<span>IDE</span>
        </h1>
        <p className="welcome-sub">
          Lua &amp; LuaJIT debugging, language intelligence and version control —
          running directly on your target board.
        </p>

        <div className="welcome-grid">
          <button className="welcome-card" onClick={() => setPalette("files")}>
            <FolderOpen size={18} />
            <span>Open File</span>
            <kbd>Ctrl P</kbd>
          </button>
          <button className="welcome-card" onClick={() => useAppStore.getState().setNewProjectOpen(true)}>
            <FolderPlus size={18} />
            <span>New Project</span>
            <kbd>Ctrl Shift N</kbd>
          </button>
          <button
            className="welcome-card"
            onClick={() => useAppStore.getState().setBrowseOpen(true)}
          >
            <FolderOpen size={18} />
            <span>Open Folder</span>
            <kbd>Ctrl Shift O</kbd>
          </button>
          <button
            className="welcome-card"
            onClick={() => {
              const name = window.prompt("New file name", "main.lua");
              if (name) void useAppStore.getState().createEntry("", name, "file");
            }}
          >
            <Plus size={18} />
            <span>New File</span>
            <kbd></kbd>
          </button>
          <button className="welcome-card" onClick={() => void runActive()}>
            <Play size={18} />
            <span>Run</span>
            <kbd>Ctrl F5</kbd>
          </button>
          <button className="welcome-card" onClick={() => void startDebug()}>
            <Bug size={18} />
            <span>Debug</span>
            <kbd>F5</kbd>
          </button>
          <button className="welcome-card" onClick={() => toggleBottom("terminal")}>
            <Terminal size={18} />
            <span>Terminal</span>
            <kbd>Ctrl `</kbd>
          </button>
          <button className="welcome-card" onClick={() => setSettingsOpen(true)}>
            <SettingsIcon size={18} />
            <span>Settings</span>
            <kbd>Ctrl ,</kbd>
          </button>
        </div>

        <div className="welcome-meta">
          <div className="welcome-section">
            <h3>Workspace</h3>
            <div className="welcome-workspace" title={settings?.workspace}>
              {settings?.workspace ?? "—"}
            </div>
            <div className="welcome-engines">
              <span className={debugMode === "luajit" ? "on" : ""}>
                LuaJIT {settings?.interpreterLuajit}
              </span>
              <span className={debugMode === "lua" ? "on" : ""}>
                Lua {settings?.interpreterLua}
              </span>
            </div>
          </div>
          {settings && settings.recent.length > 0 && (
            <div className="welcome-section">
              <h3>Recent projects</h3>
              {settings.recent.slice(0, 3).map((path) => (
                <button
                  key={path}
                  className="recent-item"
                  title={path}
                  onClick={() => void updateSettings({ workspace: path })}
                >
                  {path.split("/").filter(Boolean).pop()}
                  <span>{path}</span>
                </button>
              ))}
            </div>
          )}
          <div className="welcome-section">
            <h3>Shortcuts</h3>
            <div className="shortcut-row">
              <span>Quick open</span>
              <kbd>Ctrl P</kbd>
            </div>
            <div className="shortcut-row">
              <span>Command palette</span>
              <kbd>Ctrl Shift P</kbd>
            </div>
            <div className="shortcut-row">
              <span>Toggle breakpoint</span>
              <kbd>F9</kbd>
            </div>
            <div className="shortcut-row">
              <span>Step over / in / out</span>
              <kbd>F10 / F11 / ⇧F11</kbd>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
