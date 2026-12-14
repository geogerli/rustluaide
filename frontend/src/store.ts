import { create } from "zustand";
import { api } from "./api";
import { debugSocket } from "./debug";
import type {
  BottomTab,
  BreakpointFile,
  DebugStatus,
  Diagnostic,
  EditorTab,
  Entry,
  Frame,
  LibraryGroup,
  LogEntry,
  LuxInfo,
  ReferenceHit,
  RunResult,
  Scope,
  SearchHit,
  Settings,
  SidebarView,
  StatusEntry,
  SymbolInfo,
  ThreadInfo,
  VcsInfo,
  VcsStatus,
} from "./types";

type ToastKind = "info" | "error" | "success";

interface Toast {
  id: number;
  kind: ToastKind;
  text: string;
}

interface Watch {
  expr: string;
  value?: string;
  error?: string;
}

interface DebugState {
  paused: boolean;
  frames: Frame[];
  threads: ThreadInfo[];
  scopes: Scope[];
  selectedFrame: number;
  selectedThread: number;
  console: string[];
  watches: Watch[];
  snapshotPending: boolean;
}

interface VcsState {
  info: VcsInfo | null;
  status: VcsStatus | null;
  log: LogEntry[];
  message: string;
}

interface AppStore {
  settings: Settings | null;
  booted: boolean;
  tabs: EditorTab[];
  activePath: string | null;
  cursor: { line: number; column: number };
  sidebar: SidebarView;
  sidebarVisible: boolean;
  bottomTab: BottomTab;
  bottomOpen: boolean;
  bottomHeight: number;
  palette: "files" | "commands" | null;
  settingsOpen: boolean;
  browseOpen: boolean;
  newProjectOpen: boolean;
  libraries: LibraryGroup[];
  externalExpanded: Record<string, boolean>;
  luxInfo: LuxInfo | null;
  diff: { title: string; text: string } | null;
  tree: Record<string, Entry[]>;
  expanded: Record<string, boolean>;
  breakpoints: Record<string, number[]>;
  problems: Diagnostic[];
  symbols: SymbolInfo[];
  searchQuery: string;
  searchHits: SearchHit[];
  references: ReferenceHit[];
  referencesSymbol: string;
  quickFiles: string[];
  debugMode: string;
  debugStatus: DebugStatus;
  debug: DebugState;
  run: RunResult | null;
  vcs: VcsState;
  toasts: Toast[];
  reveal: { path: string; line: number; nonce: number } | null;

  init: () => Promise<void>;
  toast: (kind: ToastKind, text: string) => void;
  dismissToast: (id: number) => void;
  openFile: (path: string, line?: number) => Promise<void>;
  closeTab: (path: string) => void;
  setActive: (path: string) => void;
  updateContent: (path: string, content: string) => void;
  saveActive: () => Promise<void>;
  refreshTree: (dir: string) => Promise<void>;
  refreshTreeCached: () => Promise<void>;
  toggleDir: (path: string) => Promise<void>;
  toggleBreakpoint: (path: string, line: number) => Promise<void>;
  setCursor: (line: number, column: number) => void;
  setSidebar: (view: SidebarView) => void;
  toggleSidebar: () => void;
  setBottomTab: (tab: BottomTab) => void;
  toggleBottom: (tab?: BottomTab) => void;
  setBottomHeight: (height: number) => void;
  setPalette: (mode: "files" | "commands" | null) => void;
  setSettingsOpen: (open: boolean) => void;
  setBrowseOpen: (open: boolean) => void;
  setNewProjectOpen: (open: boolean) => void;
  refreshLibraries: () => Promise<void>;
  toggleExternal: (id: string) => void;
  setDiff: (diff: { title: string; text: string } | null) => void;
  setProblems: (problems: Diagnostic[]) => void;
  refreshSymbols: () => Promise<void>;
  goToDefinition: () => Promise<void>;
  findReferences: () => Promise<void>;
  runDiagnosticsFor: (tab: EditorTab) => Promise<void>;
  refreshWatches: () => Promise<void>;
  search: (query: string) => Promise<void>;
  setSearchQuery: (query: string) => void;
  loadFiles: () => Promise<void>;
  createEntry: (dir: string, name: string, kind: "file" | "dir") => Promise<void>;
  renameEntry: (entry: Entry, name: string) => Promise<void>;
  deleteEntry: (entry: Entry) => Promise<void>;
  updateSettings: (patch: Partial<Settings>) => Promise<void>;
  setDebugMode: (mode: string) => void;
  runActive: () => Promise<void>;
  startDebug: () => Promise<void>;
  stopDebug: () => Promise<void>;
  resume: (kind: "continue" | "pause" | "stepOver" | "stepIn" | "stepOut") => Promise<void>;
  refreshSnapshot: (frame?: number) => Promise<void>;
  addWatch: (expr: string) => void;
  removeWatch: (index: number) => void;
  evaluate: (expr: string) => Promise<void>;
  appendConsole: (text: string) => void;
  refreshVcs: () => Promise<void>;
  commit: () => Promise<void>;
  showFileDiff: (path: string) => Promise<void>;
  showCommitDiff: (rev: string) => Promise<void>;
  restore: (payload: { rev?: string; path?: string }) => Promise<void>;
  reloadOpenTabs: () => Promise<void>;
  setReveal: (path: string, line: number) => void;
  setVcsMessage: (message: string) => void;
  handleDebugEvent: (message: Record<string, unknown>) => void;
}

const emptyDebug: DebugState = {
  paused: false,
  frames: [],
  threads: [],
  scopes: [],
  selectedFrame: 0,
  selectedThread: 0,
  console: [],
  watches: [],
  snapshotPending: false,
};

const emptyVcs: VcsState = { info: null, status: null, log: [], message: "" };

let toastSeq = 1;
let revealSeq = 1;

const baseName = (path: string) => path.split("/").filter(Boolean).pop() ?? path;
const dirName = (path: string) =>
  path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "";
const joinPath = (dir: string, name: string) => (dir ? `${dir}/${name}` : name);

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function sourceToRelative(source: string, workspace: string | undefined): string {
  const normalized = source.replace(/\\/g, "/");
  if (workspace) {
    const root = workspace.replace(/\\/g, "/").replace(/\/$/, "");
    if (normalized.startsWith(root + "/")) {
      return normalized.slice(root.length + 1);
    }
  }
  return normalized.replace(/^\.\//, "");
}

export const useAppStore = create<AppStore>((set, get) => ({
  settings: null,
  booted: false,
  tabs: [],
  activePath: null,
  cursor: { line: 1, column: 0 },
  sidebar: "project",
  sidebarVisible: true,
  bottomTab: "terminal",
  bottomOpen: false,
  bottomHeight: 240,
  palette: null,
  settingsOpen: false,
  browseOpen: false,
  newProjectOpen: false,
  libraries: [],
  externalExpanded: {},
  luxInfo: null,
  diff: null,
  tree: {},
  expanded: { "": true },
  breakpoints: {},
  problems: [],
  symbols: [],
  searchQuery: "",
  searchHits: [],
  references: [],
  referencesSymbol: "",
  quickFiles: [],
  debugMode: localStorage.getItem("luaide.debugMode") || "luajit",
  debugStatus: { state: "idle" },
  debug: emptyDebug,
  run: null,
  vcs: emptyVcs,
  toasts: [],
  reveal: null,

  async init() {
    try {
      const [settings, breakpoints, status, luxInfo] = await Promise.all([
        api.settings(),
        api.breakpoints(),
        api.debugStatus(),
        api.luxInfo().catch(() => null),
      ]);
      const map: Record<string, number[]> = {};
      for (const file of breakpoints) {
        map[file.path] = [...file.lines].sort((a, b) => a - b);
      }
      set({ settings, breakpoints: map, debugStatus: status, luxInfo });
      if (!localStorage.getItem("luaide.debugMode") && settings.debugMode) {
        set({ debugMode: settings.debugMode });
      }
      debugSocket.connect((message) => get().handleDebugEvent(message));
      await Promise.all([
        get().refreshTree(""),
        get().refreshVcs(),
        get().loadFiles(),
        get().refreshLibraries(),
      ]);
      if (status.state === "paused") {
        get().refreshSnapshot(0).catch(() => undefined);
      }
      set({ booted: true });
    } catch (error) {
      set({ booted: true });
      get().toast("error", `Cannot reach the LuaIDE backend: ${errorText(error)}`);
    }
  },

  toast(kind, text) {
    const id = toastSeq++;
    set((state) => ({ toasts: [...state.toasts, { id, kind, text }] }));
    window.setTimeout(() => get().dismissToast(id), 5200);
  },

  dismissToast(id) {
    set((state) => ({ toasts: state.toasts.filter((t) => t.id !== id) }));
  },

  async openFile(path, line) {
    const existing = get().tabs.find((tab) => tab.path === path);
    if (existing) {
      set({ activePath: path });
      if (line) get().setReveal(path, line);
      void get().refreshSymbols();
      return;
    }
    try {
      const file = await api.file(path);
      const tab: EditorTab = {
        path: file.path,
        name: baseName(file.path),
        content: file.content,
        saved: file.content,
        language: file.language,
        dirty: false,
        rev: 0,
        readonly: file.path.startsWith("ext://"),
      };
      set((state) => ({
        tabs: [...state.tabs, tab],
        activePath: tab.path,
        problems: [],
      }));
      if (line) get().setReveal(tab.path, line);
      void get().refreshSymbols();
      void get().runDiagnosticsFor(tab);
    } catch (error) {
      get().toast("error", `Cannot open ${path}: ${errorText(error)}`);
    }
  },

  closeTab(path) {
    const { tabs, activePath } = get();
    const index = tabs.findIndex((tab) => tab.path === path);
    const nextTabs = tabs.filter((tab) => tab.path !== path);
    let nextActive = activePath;
    if (activePath === path) {
      const fallback = nextTabs[Math.max(0, index - 1)] ?? nextTabs[0];
      nextActive = fallback ? fallback.path : null;
    }
    set({ tabs: nextTabs, activePath: nextActive });
    void get().refreshSymbols();
  },

  setActive(path) {
    set({ activePath: path });
    void get().refreshSymbols();
    const tab = get().tabs.find((t) => t.path === path);
    if (tab) void get().runDiagnosticsFor(tab);
  },

  updateContent(path, content) {
    if (get().tabs.find((tab) => tab.path === path)?.readonly) return;
    set((state) => ({
      tabs: state.tabs.map((tab) =>
        tab.path === path
          ? { ...tab, content, dirty: content !== tab.saved }
          : tab,
      ),
    }));
  },

  async saveActive() {
    const tab = get().tabs.find((t) => t.path === get().activePath);
    if (!tab) return;
    if (tab.readonly) {
      get().toast("info", "External library files are read-only");
      return;
    }
    try {
      await api.save(tab.path, tab.content);
      set((state) => ({
        tabs: state.tabs.map((item) =>
          item.path === tab.path
            ? { ...item, saved: item.content, dirty: false }
            : item,
        ),
      }));
      get().toast("success", `Saved ${tab.name}`);
      const dir = dirName(tab.path);
      await get().refreshTree(dir);
      await get().refreshTreeCached();
      void get().refreshSymbols();
      void get().runDiagnosticsFor({ ...tab, saved: tab.content, dirty: false });
      void get().refreshVcs();
    } catch (error) {
      get().toast("error", `Save failed: ${errorText(error)}`);
    }
  },

  async refreshTree(dir) {
    try {
      const entries = await api.tree(dir);
      set((state) => ({ tree: { ...state.tree, [dir]: entries } }));
    } catch (error) {
      get().toast("error", `Cannot read directory: ${errorText(error)}`);
    }
  },

  async refreshTreeCached() {
    const dirs = Object.keys(get().tree);
    await Promise.all(dirs.map((dir) => get().refreshTree(dir)));
  },

  async toggleDir(path) {
    const open = Boolean(get().expanded[path]);
    if (open) {
      set((state) => ({ expanded: { ...state.expanded, [path]: false } }));
      return;
    }
    set((state) => ({ expanded: { ...state.expanded, [path]: true } }));
    if (!get().tree[path]) {
      await get().refreshTree(path);
    }
  },

  async toggleBreakpoint(path, line) {
    const current = new Set(get().breakpoints[path] ?? []);
    if (current.has(line)) current.delete(line);
    else current.add(line);
    const lines = [...current].sort((a, b) => a - b);
    const next = { ...get().breakpoints };
    if (lines.length) next[path] = lines;
    else delete next[path];
    set({ breakpoints: next });
    const payload: BreakpointFile[] = Object.entries(next).map(
      ([bpPath, bpLines]) => ({ path: bpPath, lines: bpLines }),
    );
    try {
      await api.setBreakpoints(payload);
    } catch (error) {
      get().toast("error", `Cannot update breakpoints: ${errorText(error)}`);
    }
  },

  setCursor(line, column) {
    set({ cursor: { line, column } });
  },

  setSidebar(view) {
    set({ sidebar: view, sidebarVisible: true });
  },

  toggleSidebar() {
    set((state) => ({ sidebarVisible: !state.sidebarVisible }));
  },

  setBottomTab(tab) {
    set({ bottomTab: tab, bottomOpen: true });
  },

  toggleBottom(tab) {
    const state = get();
    if (!state.bottomOpen) {
      set({ bottomOpen: true, bottomTab: tab ?? state.bottomTab });
      return;
    }
    if (tab && tab !== state.bottomTab) {
      set({ bottomTab: tab });
      return;
    }
    set({ bottomOpen: false });
  },

  setBottomHeight(height) {
    set({ bottomHeight: Math.max(120, Math.min(window.innerHeight - 220, height)) });
  },

  setPalette(mode) {
    set({ palette: mode });
  },

  setSettingsOpen(open) {
    set({ settingsOpen: open });
  },

  setNewProjectOpen(open) {
    set({ newProjectOpen: open });
  },

  async refreshLibraries() {
    try {
      const response = await api.libraries();
      set({ libraries: response.groups });
    } catch {
      set({ libraries: [] });
    }
  },

  toggleExternal(id) {
    set((state) => ({
      externalExpanded: { ...state.externalExpanded, [id]: !state.externalExpanded[id] },
    }));
  },

  setBrowseOpen(open) {
    set({ browseOpen: open });
  },

  setDiff(diff) {
    set({ diff });
  },

  setProblems(problems) {
    set({ problems });
  },

  async goToDefinition() {
    const { tabs, activePath, cursor } = get();
    const tab = tabs.find((item) => item.path === activePath);
    if (!tab) return;
    try {
      const result = await api.definition({
        path: tab.path,
        content: tab.content,
        line: cursor.line,
        column: cursor.column,
      });
      if (!result) {
        get().toast("info", "No definition found at the caret");
        return;
      }
      if (result.file === tab.path) {
        get().setReveal(result.file, result.line);
      } else {
        await get().openFile(result.file, result.line);
      }
    } catch (error) {
      get().toast("error", `Go to definition failed: ${errorText(error)}`);
    }
  },

  async findReferences() {
    const { tabs, activePath, cursor } = get();
    const tab = tabs.find((item) => item.path === activePath);
    if (!tab) return;
    try {
      const result = await api.references({
        path: tab.path,
        content: tab.content,
        line: cursor.line,
        column: cursor.column,
      });
      set({
        references: result.hits,
        referencesSymbol: result.symbol,
        sidebar: "references",
        sidebarVisible: true,
      });
      if (result.hits.length === 0) {
        get().toast("info", `No references found for ${result.symbol || "this symbol"}`);
      }
    } catch (error) {
      get().toast("error", `Find references failed: ${errorText(error)}`);
    }
  },

  async refreshSymbols() {
    const tab = get().tabs.find((t) => t.path === get().activePath);
    if (!tab || tab.language !== "lua") {
      set({ symbols: [] });
      return;
    }
    try {
      const symbols = await api.symbols(tab.path, tab.content);
      if (get().activePath === tab.path) set({ symbols });
    } catch {
      set({ symbols: [] });
    }
  },

  async search(query) {
    set({ searchQuery: query });
    if (query.trim().length < 2) {
      set({ searchHits: [] });
      return;
    }
    try {
      const hits = await api.search(query.trim());
      set({ searchHits: hits });
    } catch (error) {
      get().toast("error", `Search failed: ${errorText(error)}`);
    }
  },

  setSearchQuery(query) {
    set({ searchQuery: query });
  },

  async loadFiles() {
    try {
      const result = await api.files();
      set({ quickFiles: result.files });
    } catch {
      /* ignore */
    }
  },

  async createEntry(dir, name, kind) {
    const path = joinPath(dir, name);
    try {
      await api.create(path, kind);
      await get().refreshTree(dir);
      get().toast("success", `${kind === "dir" ? "Folder" : "File"} created: ${path}`);
      if (kind === "file") await get().openFile(path);
      await get().loadFiles();
    } catch (error) {
      get().toast("error", `Create failed: ${errorText(error)}`);
    }
  },

  async renameEntry(entry, name) {
    const target = joinPath(dirName(entry.path), name);
    try {
      await api.rename(entry.path, target);
      const open = get().tabs.find((tab) => tab.path === entry.path);
      if (open) get().closeTab(entry.path);
      await get().refreshTree(dirName(entry.path));
      await get().refreshTreeCached();
      get().toast("success", `Renamed to ${target}`);
      await get().loadFiles();
    } catch (error) {
      get().toast("error", `Rename failed: ${errorText(error)}`);
    }
  },

  async deleteEntry(entry) {
    try {
      await api.remove(entry.path);
      for (const tab of [...get().tabs]) {
        if (tab.path === entry.path || tab.path.startsWith(entry.path + "/")) {
          get().closeTab(tab.path);
        }
      }
      await get().refreshTree(dirName(entry.path));
      await get().refreshTreeCached();
      get().toast("success", `Deleted ${entry.path}`);
      await get().refreshVcs();
      await get().loadFiles();
    } catch (error) {
      get().toast("error", `Delete failed: ${errorText(error)}`);
    }
  },

  async updateSettings(patch) {
    try {
      const before = get().settings?.workspace;
      const next = await api.updateSettings(patch);
      set({ settings: next });
      if (patch.workspace && patch.workspace !== before) {
        set({
          tabs: [],
          activePath: null,
          tree: {},
          expanded: { "": true },
          breakpoints: {},
          symbols: [],
          problems: [],
          searchHits: [],
          references: [],
          referencesSymbol: "",
          debug: emptyDebug,
          debugStatus: { state: "idle" },
          vcs: emptyVcs,
        });
        await Promise.all([
          get().refreshTree(""),
          get().refreshVcs(),
          get().loadFiles(),
          get().refreshLibraries(),
          api.luxInfo().then((info) => set({ luxInfo: info })).catch(() => undefined),
        ]);
        const files = await api.breakpoints();
        const map: Record<string, number[]> = {};
        for (const file of files) map[file.path] = file.lines;
        set({ breakpoints: map });
      }
      get().toast("success", "Settings saved");
    } catch (error) {
      get().toast("error", `Settings: ${errorText(error)}`);
    }
  },

  setDebugMode(mode) {
    localStorage.setItem("luaide.debugMode", mode);
    set({ debugMode: mode });
  },

  async runActive() {
    const tab = get().tabs.find((t) => t.path === get().activePath);
    if (!tab) {
      get().toast("info", "Open a Lua file first");
      return;
    }
    if (tab.dirty) await get().saveActive();
    set({ bottomOpen: true, bottomTab: "run" });
    try {
      const result = await api.run(tab.path);
      set({ run: result });
      if (result.ok) get().toast("success", `Finished in ${result.durationMs} ms`);
      else get().toast("error", "Script finished with an error");
    } catch (error) {
      set({
        run: {
          ok: false,
          output: "",
          error: errorText(error),
          durationMs: 0,
          engine: "",
        },
      });
      get().toast("error", `Run failed: ${errorText(error)}`);
    }
  },

  async startDebug() {
    const tab = get().tabs.find((t) => t.path === get().activePath);
    if (!tab) {
      get().toast("info", "Open a Lua file to debug");
      return;
    }
    if (tab.language !== "lua") {
      get().toast("error", "Only Lua files can be debugged");
      return;
    }
    if (tab.dirty) await get().saveActive();
    const settings = get().settings;
    const mode = get().debugMode;
    set({
      bottomOpen: true,
      bottomTab: "debugger",
      debugStatus: { state: "starting" },
      debug: {
        ...get().debug,
        paused: false,
        frames: [],
        scopes: [],
        threads: [],
        console: [...get().debug.console, `Starting ${mode} debug session for ${tab.path}...`],
      },
    });
    try {
      const status = await api.debugStart({
        script: tab.path,
        mode,
        interpreter:
          mode === "luajit" ? settings?.interpreterLuajit : settings?.interpreterLua,
        stopOnEntry: settings?.stopOnEntry ?? false,
      });
      set({ debugStatus: status });
    } catch (error) {
      set({ debugStatus: { state: "terminated", error: errorText(error) } });
      get().toast("error", `Debug start failed: ${errorText(error)}`);
    }
  },

  async stopDebug() {
    try {
      await api.debugStop();
      set({
        debugStatus: { state: "idle" },
        debug: { ...get().debug, paused: false, frames: [], scopes: [], threads: [] },
      });
      get().toast("info", "Debug session stopped");
    } catch (error) {
      get().toast("error", `Stop failed: ${errorText(error)}`);
    }
  },

  async resume(kind) {
    try {
      if (kind === "pause") {
        debugSocket.notify("pause");
        return;
      }
      const response = await debugSocket.request(kind);
      if (response.ok === false) {
        get().toast("error", String(response.error ?? "debug command failed"));
        return;
      }
      if (kind === "continue") {
        set({ debug: { ...get().debug, paused: false, scopes: [] } });
      }
    } catch (error) {
      get().toast("error", `Debug command failed: ${errorText(error)}`);
    }
  },

  async refreshSnapshot(frame = 0) {
    if (!get().debug.paused) return;
    set({ debug: { ...get().debug, snapshotPending: true } });
    try {
      const response = await debugSocket.request("snapshot", { frame });
      if (response.ok === false) throw new Error(String(response.error));
      const scopes = (response.scopes as Scope[]) ?? [];
      set({
        debug: {
          ...get().debug,
          frames: (response.stack as Frame[]) ?? [],
          threads: (response.threads as ThreadInfo[]) ?? [],
          scopes,
          selectedFrame: frame,
          snapshotPending: false,
        },
      });
      void get().refreshWatches();
    } catch (error) {
      set({ debug: { ...get().debug, snapshotPending: false } });
      get().toast("error", `Variable inspection failed: ${errorText(error)}`);
    }
  },

  addWatch(expr) {
    const trimmed = expr.trim();
    if (!trimmed) return;
    set({ debug: { ...get().debug, watches: [...get().debug.watches, { expr: trimmed }] } });
    if (get().debug.paused) void get().refreshWatches();
  },

  removeWatch(index) {
    const watches = get().debug.watches.filter((_, i) => i !== index);
    set({ debug: { ...get().debug, watches } });
  },

  async evaluate(expr) {
    if (!expr.trim()) return;
    try {
      const response = await debugSocket.request("evaluate", {
        expr,
        frame: get().debug.selectedFrame,
      });
      if (response.ok) {
        get().appendConsole(`> ${expr}\n${String(response.value)}`);
      } else {
        get().appendConsole(`> ${expr}\n${String(response.error)}`);
      }
    } catch (error) {
      get().toast("error", `Evaluate failed: ${errorText(error)}`);
    }
  },

  appendConsole(text) {
    const consoleLines = [...get().debug.console, text].slice(-800);
    set({ debug: { ...get().debug, console: consoleLines } });
  },

  async runDiagnosticsFor(tab) {
    if (tab.language !== "lua") return;
    try {
      const problems = await api.diagnostics(tab.path, tab.content);
      if (get().activePath === tab.path) {
        set({ problems });
      }
    } catch {
      /* compiler diagnostics are best effort */
    }
  },

  async refreshWatches() {
    const state = get();
    if (!state.debug.paused) return;
    const updated: Watch[] = [];
    for (const watch of state.debug.watches) {
      try {
        const response = await debugSocket.request("evaluate", {
          expr: watch.expr,
          frame: state.debug.selectedFrame,
        });
        updated.push(
          response.ok
            ? { expr: watch.expr, value: String(response.value) }
            : { expr: watch.expr, error: String(response.error) },
        );
      } catch (error) {
        updated.push({ expr: watch.expr, error: errorText(error) });
      }
    }
    if (updated.length) {
      set({ debug: { ...get().debug, watches: updated } });
    }
  },

  async refreshVcs() {
    try {
      const [info, status, log] = await Promise.all([
        api.vcsInfo(),
        api.vcsStatus(),
        api.vcsLog(),
      ]);
      set({ vcs: { ...get().vcs, info, status, log } });
    } catch (error) {
      /* backend may be booting */
    }
  },

  async commit() {
    const message = get().vcs.message;
    if (!message.trim()) {
      const changed = get().vcs.status?.entries.length ?? 0;
      if (!changed) {
        get().toast("info", "Nothing to commit");
        return;
      }
    }
    try {
      const result = await api.vcsCommit(message || "snapshot");
      set({ vcs: { ...get().vcs, message: "" } });
      get().toast("success", `Committed ${result.id?.slice(0, 12) ?? ""}`);
      await Promise.all([get().refreshVcs(), get().refreshTreeCached()]);
    } catch (error) {
      get().toast("error", `Commit failed: ${errorText(error)}`);
    }
  },

  async showFileDiff(path) {
    try {
      const diff = await api.vcsDiff({ path });
      set({ diff: { title: path, text: diff.diff || "(no changes)" } });
    } catch (error) {
      get().toast("error", `Diff failed: ${errorText(error)}`);
    }
  },

  async showCommitDiff(rev) {
    try {
      const diff = await api.vcsDiff({ rev });
      set({ diff: { title: rev.slice(0, 12), text: diff.diff || "(empty commit)" } });
    } catch (error) {
      get().toast("error", `Diff failed: ${errorText(error)}`);
    }
  },

  async restore(payload) {
    try {
      const result = await api.vcsRestore(payload);
      get().toast("success", `Restored ${result.restored ?? 1} file(s)`);
      await get().reloadOpenTabs();
      await Promise.all([get().refreshVcs(), get().refreshTreeCached()]);
    } catch (error) {
      get().toast("error", `Restore failed: ${errorText(error)}`);
    }
  },

  async reloadOpenTabs() {
    for (const tab of get().tabs) {
      try {
        const file = await api.file(tab.path);
        set((state) => ({
          tabs: state.tabs.map((item) =>
            item.path === tab.path
              ? {
                  ...item,
                  content: file.content,
                  saved: file.content,
                  dirty: false,
                  rev: item.rev + 1,
                }
              : item,
          ),
        }));
      } catch {
        /* file may have been deleted */
      }
    }
    void get().refreshSymbols();
  },

  setReveal(path, line) {
    set({ reveal: { path, line, nonce: revealSeq++ } });
  },

  setVcsMessage(message) {
    set({ vcs: { ...get().vcs, message } });
  },

  handleDebugEvent(message) {
    const event = message.event;
    if (event === "status") {
      const status: DebugStatus = {
        state: (message.state as DebugStatus["state"]) ?? "idle",
        sessionId: (message.sessionId as string) ?? null,
        interpreter: (message.interpreter as string) ?? null,
        script: (message.script as string) ?? null,
        mode: (message.mode as string) ?? null,
        error: (message.error as string) ?? null,
      };
      set({ debugStatus: status });
      if (status.state === "running" || status.state === "starting") {
        set({ debug: { ...get().debug, paused: false } });
      }
      if (status.state === "idle") {
        set({
          debug: { ...get().debug, paused: false, frames: [], scopes: [], threads: [] },
        });
      }
      return;
    }

    if (event === "stopped") {
      const reason = String(message.reason ?? "paused");
      const source = String(message.source ?? "");
      const line = Number(message.line ?? 0);
      const rel = sourceToRelative(source, get().settings?.workspace);
      set({
        debug: {
          ...get().debug,
          paused: true,
          frames: (message.frames as Frame[]) ?? [],
          threads: (message.threads as ThreadInfo[]) ?? [],
          selectedFrame: 0,
          selectedThread: Number(message.thread ?? 0),
        },
        bottomOpen: true,
        bottomTab: "debugger",
        sidebar: "debug",
        sidebarVisible: true,
        debugStatus: { ...get().debugStatus, state: "paused" },
      });
      get().appendConsole(`Paused (${reason}) at ${rel}:${line}`);
      if (rel && !rel.startsWith("/") && !rel.startsWith("=")) {
        void get().openFile(rel, line);
      }
      get().setReveal(rel, line);
      void get().refreshSnapshot(0);
      return;
    }

    if (event === "output") {
      const stream = String(message.stream ?? "stdout");
      const text = String(message.text ?? "");
      const prefix = stream === "stderr" ? "[stderr] " : "";
      get().appendConsole(prefix + text.replace(/\n$/, ""));
      return;
    }

    if (event === "exception") {
      const text = String(message.message ?? "Lua error");
      get().appendConsole(`Exception: ${text}`);
      get().toast("error", text.split("\n")[0]);
      return;
    }

    if (event === "terminated") {
      const reason = String(message.reason ?? "exited");
      get().appendConsole(`Debug session terminated (${reason})`);
      set({
        debug: {
          ...get().debug,
          paused: false,
          frames: [],
          scopes: [],
          threads: [],
        },
        debugStatus: { ...get().debugStatus, state: "terminated" },
      });
      get().toast("info", `Debug session ended (${reason})`);
      return;
    }

    if (event === "ready") {
      get().appendConsole(
        `Debug agent ready (${String(message.version ?? "Lua")}${message.luajit ? ", LuaJIT " + String(message.jit ?? "") : ""})`,
      );
    }
  },
}));
