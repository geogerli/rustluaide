import {
  Bug,
  Files,
  GitBranch,
  ListTree,
  ScanSearch,
  Search,
  Settings as SettingsIcon,
} from "lucide-react";
import { useAppStore } from "../store";
import type { SidebarView } from "../types";

const items: { id: SidebarView; icon: typeof Files; label: string; shortcut: string }[] = [
  { id: "project", icon: Files, label: "Project", shortcut: "Ctrl+Shift+E" },
  { id: "search", icon: Search, label: "Search", shortcut: "Ctrl+Shift+F" },
  { id: "vcs", icon: GitBranch, label: "Version Control", shortcut: "Ctrl+Shift+G" },
  { id: "debug", icon: Bug, label: "Run and Debug", shortcut: "Ctrl+Shift+D" },
  { id: "structure", icon: ListTree, label: "Structure", shortcut: "" },
  { id: "references", icon: ScanSearch, label: "Find References", shortcut: "Alt+F7" },
];

export default function ActivityBar() {
  const sidebar = useAppStore((s) => s.sidebar);
  const visible = useAppStore((s) => s.sidebarVisible);
  const setSidebar = useAppStore((s) => s.setSidebar);
  const toggleSidebar = useAppStore((s) => s.toggleSidebar);
  const setSettingsOpen = useAppStore((s) => s.setSettingsOpen);
  const debugPaused = useAppStore((s) => s.debug.paused);

  return (
    <div className="activity-bar">
      <div className="activity-top">
        {items.map((item) => {
          const Icon = item.icon;
          const active = visible && sidebar === item.id;
          return (
            <button
              key={item.id}
              className={`activity-button${active ? " active" : ""}`}
              title={`${item.label}${item.shortcut ? ` (${item.shortcut})` : ""}`}
              onClick={() => {
                if (active) toggleSidebar();
                else setSidebar(item.id);
              }}
            >
              <Icon size={20} strokeWidth={1.7} />
              {item.id === "debug" && debugPaused && <span className="activity-dot" />}
            </button>
          );
        })}
      </div>
      <div className="activity-bottom">
        <button
          className="activity-button"
          title="Settings (Ctrl+,)"
          onClick={() => setSettingsOpen(true)}
        >
          <SettingsIcon size={20} strokeWidth={1.7} />
        </button>
      </div>
    </div>
  );
}
