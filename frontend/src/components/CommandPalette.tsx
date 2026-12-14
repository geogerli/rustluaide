import { useEffect, useMemo, useState } from "react";
import {
  Bug,
  Command,
  FileCode2,
  GitBranch,
  Package,
  Play,
  Save,
  Search,
  Settings as SettingsIcon,
  Square,
  Terminal,
} from "lucide-react";
import { useAppStore } from "../store";

interface CommandItem {
  label: string;
  shortcut?: string;
  icon: typeof FileCode2;
  run: () => void;
}

interface PaletteItem {
  key: string;
  label: string;
  detail?: string;
  shortcut?: string;
  icon: typeof FileCode2;
  path?: string;
  command?: CommandItem;
}

function fuzzyScore(text: string, query: string): number {
  if (!query) return 1;
  const lower = text.toLowerCase();
  const q = query.toLowerCase();
  if (lower.includes(q)) return 1000 - lower.indexOf(q) * 2 - lower.length;
  let index = 0;
  let score = 0;
  for (const char of q) {
    const found = lower.indexOf(char, index);
    if (found < 0) return -1;
    score += 20 - Math.min(10, found - index);
    index = found + 1;
  }
  return score - lower.length;
}

export default function CommandPalette() {
  const mode = useAppStore((s) => s.palette);
  const setPalette = useAppStore((s) => s.setPalette);
  const quickFiles = useAppStore((s) => s.quickFiles);
  const openFile = useAppStore((s) => s.openFile);
  const saveActive = useAppStore((s) => s.saveActive);
  const setSettingsOpen = useAppStore((s) => s.setSettingsOpen);
  const toggleBottom = useAppStore((s) => s.toggleBottom);
  const toggleSidebar = useAppStore((s) => s.toggleSidebar);
  const setSidebar = useAppStore((s) => s.setSidebar);
  const startDebug = useAppStore((s) => s.startDebug);
  const stopDebug = useAppStore((s) => s.stopDebug);
  const resume = useAppStore((s) => s.resume);
  const runActive = useAppStore((s) => s.runActive);
  const activePath = useAppStore((s) => s.activePath);
  const closeTab = useAppStore((s) => s.closeTab);
  const paused = useAppStore((s) => s.debug.paused);
  const refreshTree = useAppStore((s) => s.refreshTree);
  const refreshVcs = useAppStore((s) => s.refreshVcs);

  const [query, setQuery] = useState("");
  const [index, setIndex] = useState(0);

  useEffect(() => {
    setQuery("");
    setIndex(0);
  }, [mode]);

  const commands = useMemo<CommandItem[]>(
    () => [
      { label: "Go to Definition", shortcut: "F12", icon: FileCode2, run: () => void useAppStore.getState().goToDefinition() },
      { label: "Find References", shortcut: "Alt+F7", icon: Search, run: () => void useAppStore.getState().findReferences() },
      { label: "New Project (Lux)…", shortcut: "Ctrl+Shift+N", icon: Package, run: () => useAppStore.getState().setNewProjectOpen(true) },
      { label: "Open Folder…", shortcut: "Ctrl+Shift+O", icon: FileCode2, run: () => useAppStore.getState().setBrowseOpen(true) },
      { label: "Save File", shortcut: "Ctrl+S", icon: Save, run: () => void saveActive() },
      { label: "Run Current File", shortcut: "Ctrl+F5", icon: Play, run: () => void runActive() },
      { label: "Start Debugging", shortcut: "F5", icon: Bug, run: () => void startDebug() },
      { label: "Continue", shortcut: "F5", icon: Play, run: () => void resume("continue") },
      { label: "Pause", icon: Play, run: () => void resume("pause") },
      { label: "Step Over", shortcut: "F10", icon: Play, run: () => void resume("stepOver") },
      { label: "Step Into", shortcut: "F11", icon: Play, run: () => void resume("stepIn") },
      { label: "Step Out", shortcut: "Shift+F11", icon: Play, run: () => void resume("stepOut") },
      { label: "Stop Debugger", shortcut: "Shift+F5", icon: Square, run: () => void stopDebug() },
      {
        label: "Toggle Terminal",
        shortcut: "Ctrl+`",
        icon: Terminal,
        run: () => toggleBottom("terminal"),
      },
      { label: "Show Project", icon: FileCode2, run: () => setSidebar("project") },
      { label: "Show Search", icon: FileCode2, run: () => setSidebar("search") },
      { label: "Show Version Control", icon: GitBranch, run: () => setSidebar("vcs") },
      { label: "Show Run and Debug", icon: Bug, run: () => setSidebar("debug") },
      { label: "Show Structure", icon: FileCode2, run: () => setSidebar("structure") },
      { label: "Toggle Sidebar", shortcut: "Ctrl+B", icon: FileCode2, run: () => toggleSidebar() },
      { label: "Refresh Project", icon: FileCode2, run: () => void refreshTree("") },
      { label: "Refresh Version Control", icon: GitBranch, run: () => void refreshVcs() },
      {
        label: "Close Editor",
        shortcut: "Ctrl+W",
        icon: FileCode2,
        run: () => activePath && closeTab(activePath),
      },
      { label: "Open Settings", shortcut: "Ctrl+,", icon: SettingsIcon, run: () => setSettingsOpen(true) },
    ],
    [
      activePath,
      closeTab,
      refreshTree,
      refreshVcs,
      resume,
      runActive,
      saveActive,
      setSettingsOpen,
      setSidebar,
      startDebug,
      stopDebug,
      toggleBottom,
      toggleSidebar,
    ],
  );

  const effectiveMode = query.startsWith(">") || mode === "commands" ? "commands" : "files";
  const cleanQuery = query.replace(/^>\s*/, "");

  const items = useMemo<PaletteItem[]>(() => {
    if (effectiveMode === "files") {
      return quickFiles
        .map((path) => ({
          path,
          score: fuzzyScore(path, cleanQuery),
        }))
        .filter((item) => item.score >= 0)
        .sort((a, b) => b.score - a.score)
        .slice(0, 80)
        .map((item) => ({
          key: item.path,
          label: item.path.split("/").pop() ?? item.path,
          detail: item.path,
          icon: FileCode2,
          path: item.path,
        }));
    }
    return commands
      .map((command) => ({ command, score: fuzzyScore(command.label, cleanQuery) }))
      .filter((item) => item.score >= 0)
      .sort((a, b) => b.score - a.score)
      .slice(0, 50)
      .map(({ command }) => ({
        key: command.label,
        label: command.label,
        shortcut: command.shortcut,
        icon: command.icon,
        command,
      }));
  }, [cleanQuery, commands, effectiveMode, quickFiles]);

  if (!mode) return null;

  const activate = (current: number) => {
    const item = items[current];
    if (!item) return;
    setPalette(null);
    if (item.path) void openFile(item.path);
    else item.command?.run();
  };

  return (
    <div className="palette-overlay" onMouseDown={() => setPalette(null)}>
      <div className="palette" onMouseDown={(event) => event.stopPropagation()}>
        <div className="palette-input-row">
          {effectiveMode === "files" ? <FileCode2 size={16} /> : <Command size={16} />}
          <input
            autoFocus
            value={query}
            placeholder={
              effectiveMode === "files" ? "Go to file… (type > for commands)" : "Type a command…"
            }
            onChange={(event) => {
              setQuery(event.target.value);
              setIndex(0);
            }}
            onKeyDown={(event) => {
              if (event.key === "ArrowDown") {
                event.preventDefault();
                setIndex((value) => (items.length ? (value + 1) % items.length : 0));
              } else if (event.key === "ArrowUp") {
                event.preventDefault();
                setIndex((value) => (items.length ? (value - 1 + items.length) % items.length : 0));
              } else if (event.key === "Enter") {
                event.preventDefault();
                activate(index);
              } else if (event.key === "Escape") {
                event.preventDefault();
                setPalette(null);
              }
            }}
          />
          <span className="palette-mode">{effectiveMode === "files" ? "files" : "commands"}</span>
        </div>
        <div className="palette-results">
          {items.map((item, i) => {
            const Icon = item.icon;
            return (
              <button
                key={item.key}
                className={`palette-item${i === index ? " active" : ""}`}
                onMouseEnter={() => setIndex(i)}
                onClick={() => activate(i)}
              >
                <Icon size={14} />
                <span className="palette-label">{item.label}</span>
                {item.detail && <span className="palette-path">{item.detail}</span>}
                {item.shortcut && <kbd>{item.shortcut}</kbd>}
              </button>
            );
          })}
          {items.length === 0 && <div className="palette-empty">No matching results.</div>}
        </div>
        <div className="palette-footer">
          <span>
            <kbd>↑</kbd>
            <kbd>↓</kbd> navigate
          </span>
          <span>
            <kbd>Enter</kbd> open
          </span>
          <span>
            <kbd>Esc</kbd> close
          </span>
          {paused && <span className="palette-paused">paused</span>}
        </div>
      </div>
    </div>
  );
}
