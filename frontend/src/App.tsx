import { useEffect } from "react";
import { Bug, Zap } from "lucide-react";
import { api } from "./api";
import { useAppStore } from "./store";
import ActivityBar from "./components/ActivityBar";
import BottomPanel from "./components/BottomPanel";
import CommandPalette from "./components/CommandPalette";
import DiffModal from "./components/DiffModal";
import EditorArea from "./components/EditorArea";
import SettingsDialog from "./components/SettingsDialog";
import Sidebar from "./components/Sidebar";
import StatusBar from "./components/StatusBar";
import TopBar from "./components/TopBar";
import Toasts from "./components/Toasts";

export default function App() {
  const booted = useAppStore((s) => s.booted);
  const settings = useAppStore((s) => s.settings);
  const init = useAppStore((s) => s.init);

  useEffect(() => {
    void init();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const size = settings?.fontSize ?? 14;
    document.documentElement.style.setProperty("--editor-font-size", `${size}px`);
    document.documentElement.dataset.theme = settings?.theme ?? "dark";
  }, [settings?.fontSize, settings?.theme]);

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      const store = useAppStore.getState();
      const target = event.target as HTMLElement | null;
      const tag = target?.tagName ?? "";
      const typing = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT";
      const mod = event.ctrlKey || event.metaKey;
      const key = event.key;
      const lower = key.toLowerCase();

      if (typing && !["F5", "F9", "F10", "F11", "F12", "Escape"].includes(key)) {
        return;
      }

      if (key === "Escape") {
        if (store.palette) {
          store.setPalette(null);
          event.preventDefault();
        } else if (store.diff) {
          store.setDiff(null);
          event.preventDefault();
        } else if (store.settingsOpen) {
          store.setSettingsOpen(false);
          event.preventDefault();
        }
        return;
      }

      if (mod && event.shiftKey && lower === "p") {
        event.preventDefault();
        store.setPalette("commands");
        return;
      }
      if (mod && lower === "p") {
        event.preventDefault();
        store.setPalette("files");
        return;
      }
      if (mod && lower === "s") {
        event.preventDefault();
        void store.saveActive();
        return;
      }
      if (mod && lower === "b") {
        event.preventDefault();
        store.toggleSidebar();
        return;
      }
      if (mod && key === "`") {
        event.preventDefault();
        store.toggleBottom("terminal");
        return;
      }
      if (mod && event.shiftKey && lower === "e") {
        event.preventDefault();
        store.setSidebar("project");
        return;
      }
      if (mod && event.shiftKey && lower === "f") {
        event.preventDefault();
        store.setSidebar("search");
        return;
      }
      if (mod && event.shiftKey && lower === "g") {
        event.preventDefault();
        store.setSidebar("vcs");
        return;
      }
      if (mod && event.shiftKey && lower === "d") {
        event.preventDefault();
        store.setSidebar("debug");
        return;
      }
      if (mod && key === ",") {
        event.preventDefault();
        store.setSettingsOpen(true);
        return;
      }
      if (mod && lower === "w") {
        event.preventDefault();
        if (store.activePath) store.closeTab(store.activePath);
        return;
      }
      if (mod && key === "Tab") {
        event.preventDefault();
        const index = store.tabs.findIndex((tab) => tab.path === store.activePath);
        if (store.tabs.length > 1) {
          const next = store.tabs[(index + (event.shiftKey ? -1 : 1) + store.tabs.length) % store.tabs.length];
          store.setActive(next.path);
        }
        return;
      }

      if (key === "F5" && mod) {
        event.preventDefault();
        void store.runActive();
        return;
      }
      if (key === "F5") {
        event.preventDefault();
        if (event.shiftKey) void store.stopDebug();
        else if (store.debug.paused) void store.resume("continue");
        else void store.startDebug();
        return;
      }
      if (key === "F9") {
        if (store.activePath) {
          event.preventDefault();
          void store.toggleBreakpoint(store.activePath, store.cursor.line);
        }
        return;
      }
      if (key === "F10") {
        if (store.debug.paused) {
          event.preventDefault();
          void store.resume("stepOver");
        }
        return;
      }
      if (key === "F11") {
        if (store.debug.paused) {
          event.preventDefault();
          void store.resume(event.shiftKey ? "stepOut" : "stepIn");
        }
        return;
      }
      if (key === "F12") {
        void jumpToDefinition();
        return;
      }
    };

    const jumpToDefinition = async () => {
      const store = useAppStore.getState();
      const tab = store.tabs.find((item) => item.path === store.activePath);
      if (!tab) return;
      try {
        const result = await api.definition({
          path: tab.path,
          content: tab.content,
          line: store.cursor.line,
          column: store.cursor.column,
        });
        if (!result) {
          store.toast("info", "No definition found at the caret");
          return;
        }
        if (result.file === tab.path) {
          store.setReveal(result.file, result.line);
        } else {
          await store.openFile(result.file, result.line);
        }
      } catch (error) {
        store.toast("error", `Go to definition failed: ${String(error)}`);
      }
    };

    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, []);

  useEffect(() => {
    const warn = (event: BeforeUnloadEvent) => {
      const dirty = useAppStore.getState().tabs.some((tab) => tab.dirty);
      if (dirty) {
        event.preventDefault();
        event.returnValue = "";
      }
    };
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, []);

  if (!booted) {
    return (
      <div className="boot-screen">
        <div className="boot-logo">
          <Zap size={30} />
        </div>
        <div className="boot-title">
          Lua<span>IDE</span>
        </div>
        <div className="boot-sub">Connecting to the target board…</div>
        <div className="boot-spinner" />
      </div>
    );
  }

  return (
    <div className="app">
      <TopBar />
      <div className="app-body">
        <ActivityBar />
        <Sidebar />
        <main className="main-area">
          <EditorArea />
          <BottomPanel />
        </main>
      </div>
      <StatusBar />
      <CommandPalette />
      <SettingsDialog />
      <DiffModal />
      <Toasts />
      <div className="remote-badge" title="Backend serving this UI runs on the target">
        <Bug size={11} /> remote target
      </div>
    </div>
  );
}
