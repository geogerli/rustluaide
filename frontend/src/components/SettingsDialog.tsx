import { useEffect, useState } from "react";
import { ArrowUp, Folder, FolderOpen, X } from "lucide-react";
import { api } from "../api";
import { useAppStore } from "../store";
import type { BrowseResult } from "../types";

export default function SettingsDialog() {
  const open = useAppStore((s) => s.settingsOpen);
  const settings = useAppStore((s) => s.settings);
  const setSettingsOpen = useAppStore((s) => s.setSettingsOpen);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const toast = useAppStore((s) => s.toast);
  const debugMode = useAppStore((s) => s.debugMode);
  const setDebugMode = useAppStore((s) => s.setDebugMode);

  const [form, setForm] = useState({
    workspace: "",
    interpreterLua: "lua",
    interpreterLuajit: "luajit",
    stopOnEntry: false,
    fontSize: 14,
  });
  const [browse, setBrowse] = useState<BrowseResult | null>(null);
  const [browseLoading, setBrowseLoading] = useState(false);

  useEffect(() => {
    if (!open || !settings) return;
    setForm({
      workspace: settings.workspace,
      interpreterLua: settings.interpreterLua,
      interpreterLuajit: settings.interpreterLuajit,
      stopOnEntry: settings.stopOnEntry,
      fontSize: settings.fontSize,
    });
    setBrowse(null);
  }, [open, settings]);

  if (!open) return null;

  const openBrowser = async (path?: string) => {
    setBrowseLoading(true);
    try {
      setBrowse(await api.browse(path));
    } catch (error) {
      toast("error", error instanceof Error ? error.message : String(error));
    } finally {
      setBrowseLoading(false);
    }
  };

  const save = async () => {
    await updateSettings({
      workspace: form.workspace.trim(),
      interpreterLua: form.interpreterLua.trim(),
      interpreterLuajit: form.interpreterLuajit.trim(),
      stopOnEntry: form.stopOnEntry,
      fontSize: form.fontSize,
    });
    setSettingsOpen(false);
  };

  return (
    <div className="modal-overlay" onMouseDown={() => setSettingsOpen(false)}>
      <div className="settings-dialog" onMouseDown={(event) => event.stopPropagation()}>
        <div className="dialog-header">
          <span className="dialog-title">Settings</span>
          <button className="dialog-close" onClick={() => setSettingsOpen(false)}>
            <X size={16} />
          </button>
        </div>

        <div className="settings-body">
          <section className="settings-section">
            <h3>General</h3>
            <label className="field">
              <span>Workspace</span>
              <div className="field-row">
                <input
                  value={form.workspace}
                  onChange={(event) => setForm({ ...form, workspace: event.target.value })}
                  placeholder="/path/to/lua/project"
                />
                <button className="secondary" onClick={() => void openBrowser(form.workspace)}>
                  Browse…
                </button>
              </div>
            </label>

            {browse && (
              <div className="browser">
                <div className="browser-head">
                  <button
                    className="icon-button"
                    title="Up"
                    disabled={!browse.parent}
                    onClick={() => browse.parent && void openBrowser(browse.parent)}
                  >
                    <ArrowUp size={14} />
                  </button>
                  <span className="browser-path" title={browse.path}>
                    {browse.path}
                  </span>
                  <button className="icon-button" onClick={() => setBrowse(null)}>
                    <X size={14} />
                  </button>
                </div>
                <div className="browser-list">
                  {browse.dirs.map((dir) => (
                    <button
                      key={dir.path}
                      className="browser-item"
                      onDoubleClick={() => void openBrowser(dir.path)}
                      onClick={() => void openBrowser(dir.path)}
                    >
                      <Folder size={14} /> {dir.name}
                    </button>
                  ))}
                  {browse.dirs.length === 0 && (
                    <div className="browser-empty">No subfolders</div>
                  )}
                </div>
                <div className="browser-footer">
                  <button
                    className="primary"
                    onClick={() => {
                      setForm({ ...form, workspace: browse.path });
                      setBrowse(null);
                    }}
                  >
                    <FolderOpen size={13} /> Use this folder
                  </button>
                </div>
              </div>
            )}

            <div className="field-grid">
              <label className="field">
                <span>Debug engine</span>
                <select value={debugMode} onChange={(event) => setDebugMode(event.target.value)}>
                  <option value="luajit">LuaJIT</option>
                  <option value="lua">Lua 5.4 / 5.3 / 5.1</option>
                </select>
              </label>
              <label className="field">
                <span>Editor font size</span>
                <input
                  type="number"
                  min={10}
                  max={28}
                  value={form.fontSize}
                  onChange={(event) =>
                    setForm({ ...form, fontSize: Number(event.target.value) || 14 })
                  }
                />
              </label>
            </div>

            <label className="checkbox">
              <input
                type="checkbox"
                checked={form.stopOnEntry}
                onChange={(event) => setForm({ ...form, stopOnEntry: event.target.checked })}
              />
              Stop on the first line when a debug session starts
            </label>
          </section>

          <section className="settings-section">
            <h3>Runtime</h3>
            <div className="info-grid">
              <span>Config file</span>
              <strong className="config-path" title={settings?.configPath}>
                {settings?.configPath ?? "built-in luaide.toml"}
              </strong>
              <span>Frontend</span>
              <strong>
                {settings?.embedFrontend ? "embedded in this binary" : "served from disk"}
              </strong>
              <span>Active VCS</span>
              <strong>{settings?.vcsBackend ?? "auto"}</strong>
              <span>Default debug engine</span>
              <strong>{settings?.debugMode ?? "luajit"}</strong>
            </div>
            <p className="settings-note">
              Values come from <code>luaide.toml</code>, then environment variables,
              then the settings saved here.
            </p>
          </section>

          <section className="settings-section">
            <h3>Interpreters on the target</h3>
            <label className="field">
              <span>Lua executable</span>
              <input
                value={form.interpreterLua}
                onChange={(event) => setForm({ ...form, interpreterLua: event.target.value })}
                placeholder="lua"
              />
              <small>
                Used for plain Lua debugging. The agent uses LuaSocket when available.
              </small>
            </label>
            <label className="field">
              <span>LuaJIT executable</span>
              <input
                value={form.interpreterLuajit}
                onChange={(event) => setForm({ ...form, interpreterLuajit: event.target.value })}
                placeholder="luajit"
              />
              <small>
                LuaJIT uses its FFI for the debug transport, so no external Lua modules are
                required. Coroutines are exposed as threads.
              </small>
            </label>
          </section>

          <section className="settings-section">
            <h3>Version control</h3>
            <div className="info-grid">
              <span>Active backend</span>
              <strong>{settings?.vcsBackend === "git" ? "Git" : "Built-in snapshot VCS"}</strong>
              <span>git on target</span>
              <strong>{settings?.gitAvailable ? "available" : "not found"}</strong>
            </div>
            <p className="settings-note">
              When git is missing, commits are stored as content-addressed snapshots in the IDE
              database (redb) and can be diffed and restored from the Version Control panel.
            </p>
          </section>

          <section className="settings-section">
            <h3>Keyboard shortcuts</h3>
            <div className="shortcuts-grid">
              {[
                ["Quick open", "Ctrl+P"],
                ["Command palette", "Ctrl+Shift+P"],
                ["Save", "Ctrl+S"],
                ["Toggle terminal", "Ctrl+`"],
                ["Toggle sidebar", "Ctrl+B"],
                ["Version control", "Ctrl+Shift+G"],
                ["Debug", "F5"],
                ["Stop debugger", "Shift+F5"],
                ["Toggle breakpoint", "F9"],
                ["Step over", "F10"],
                ["Step into", "F11"],
                ["Step out", "Shift+F11"],
                ["Go to definition", "F12"],
                ["Find references", "Alt+F7"],
                ["Open folder", "Ctrl+Shift+O"],
                ["New project", "Ctrl+Shift+N"],
              ].map(([label, shortcut]) => (
                <div key={label} className="shortcut-row">
                  <span>{label}</span>
                  <kbd>{shortcut}</kbd>
                </div>
              ))}
            </div>
          </section>

          <section className="settings-section about-section">
            <h3>About</h3>
            <p>
              LuaIDE 0.1.0 — Rust backend (axum + mlua + redb) and React/CodeMirror frontend.
              Designed to be cross-compiled with <code>cargo zigbuild</code> for ARM target
              boards.
            </p>
          </section>
        </div>

        <div className="dialog-footer">
          <button className="secondary" onClick={() => setSettingsOpen(false)}>
            Cancel
          </button>
          <button className="primary" onClick={() => void save()} disabled={browseLoading}>
            Save
          </button>
        </div>
      </div>
    </div>
  );
}
