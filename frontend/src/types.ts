export interface Entry {
  name: string;
  path: string;
  isDir: boolean;
  size: number;
  modified: number;
}

export interface FileContent {
  path: string;
  content: string;
  language: string;
  size: number;
  modified: number;
}

export interface Settings {
  workspace: string;
  interpreterLua: string;
  interpreterLuajit: string;
  stopOnEntry: boolean;
  theme: string;
  fontSize: number;
  tabSize: number;
  recent: string[];
  gitAvailable: boolean;
  vcsBackend: string;
  debugMode: string;
  configPath: string;
  embedFrontend: boolean;
}

export interface CompletionItem {
  label: string;
  kind: string;
  detail: string;
  documentation: string;
  insertText: string;
  sortText: string;
}

export interface CompletionResponse {
  items: CompletionItem[];
  prefix: string;
}

export interface HoverResult {
  contents: string;
  kind: string;
}

export interface DefinitionResult {
  file: string;
  line: number;
  name: string;
}

export interface SymbolInfo {
  name: string;
  kind: string;
  detail: string;
  file: string;
  line: number;
}

export interface Diagnostic {
  line: number;
  column: number;
  severity: "error" | "warning" | "info";
  message: string;
  source: string;
}

export interface BreakpointFile {
  path: string;
  lines: number[];
}

export interface DebugStatus {
  state: "idle" | "starting" | "running" | "paused" | "terminated";
  sessionId?: string | null;
  interpreter?: string | null;
  script?: string | null;
  mode?: string | null;
  error?: string | null;
  startedAt?: number | null;
}

export interface Frame {
  id: number;
  name: string;
  source: string;
  line: number;
  what: string;
}

export interface ThreadInfo {
  id: number;
  name: string;
  status: string;
  current: boolean;
}

export interface Variable {
  name: string;
  value: string;
  type: string;
  variablesReference: number;
  evaluateName?: string;
}

export interface Scope {
  name: string;
  variables: Variable[];
}

export interface LogEntry {
  id: string;
  message: string;
  author: string;
  timestamp: number;
  files: number;
}

export interface StatusEntry {
  path: string;
  status: string;
  staged: boolean;
}

export interface VcsInfo {
  backend: string;
  gitAvailable: boolean;
  isGit: boolean;
  branch?: string | null;
  head?: string | null;
  commitCount: number;
}

export interface VcsStatus {
  backend: string;
  branch?: string | null;
  head?: string | null;
  entries: StatusEntry[];
}

export interface DiffResponse {
  path?: string | null;
  rev?: string | null;
  diff: string;
}

export interface RunResult {
  ok: boolean;
  output: string;
  error?: string | null;
  durationMs: number;
  engine: string;
}

export interface SearchHit {
  path: string;
  line: number;
  preview: string;
}

export interface BrowseResult {
  path: string;
  parent?: string | null;
  dirs: { name: string; path: string }[];
}

export interface EditorTab {
  path: string;
  name: string;
  content: string;
  saved: string;
  language: string;
  dirty: boolean;
  rev: number;
  readonly?: boolean;
}

export interface ReferenceHit {
  path: string;
  line: number;
  column: number;
  preview: string;
}

export interface ReferencesResponse {
  symbol: string;
  hits: ReferenceHit[];
}

export interface LibraryFile {
  path: string;
  name: string;
  rel: string;
}

export interface LibraryGroup {
  id: string;
  name: string;
  root: string;
  files: LibraryFile[];
}

export interface LibrariesResponse {
  groups: LibraryGroup[];
}

export interface LuxInfo {
  available: boolean;
  version: string | null;
  isLuxProject: boolean;
  tree: string;
  cli: string;
}

export interface CreateProjectRequest {
  parent: string;
  name: string;
  description?: string;
  license?: string;
  maintainer?: string;
  labels?: string[];
  luaVersions?: string;
  main?: string;
}

export interface CreateProjectResult {
  ok: boolean;
  path: string;
  output: string;
}

export type SidebarView = "project" | "search" | "vcs" | "debug" | "structure" | "references";
export type BottomTab = "terminal" | "debugger" | "problems" | "run";
