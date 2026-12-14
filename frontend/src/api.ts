import type {
  BreakpointFile,
  BrowseResult,
  CompletionResponse,
  DebugStatus,
  DefinitionResult,
  Diagnostic,
  DiffResponse,
  Entry,
  CreateProjectRequest,
  CreateProjectResult,
  FileContent,
  HoverResult,
  LibrariesResponse,
  LuxInfo,
  LogEntry,
  ReferencesResponse,
  RunResult,
  SearchHit,
  Settings,
  SymbolInfo,
  VcsInfo,
  VcsStatus,
} from "./types";

async function request<T>(url: string, init?: RequestInit): Promise<T> {
  const response = await fetch(url, {
    ...init,
    headers: {
      "content-type": "application/json",
      ...(init?.headers ?? {}),
    },
  });
  const text = await response.text();
  let data: unknown = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = text;
  }
  if (!response.ok) {
    const message =
      data && typeof data === "object" && "error" in data
        ? String((data as { error: unknown }).error)
        : `HTTP ${response.status}`;
    throw new Error(message);
  }
  return data as T;
}

export const api = {
  settings: () => request<Settings>("/api/settings"),
  config: () => request<Record<string, unknown>>("/api/config"),
  libraries: () => request<LibrariesResponse>("/api/libraries"),
  luxInfo: () => request<LuxInfo>("/api/projects/lux"),
  createProject: (payload: CreateProjectRequest) =>
    request<CreateProjectResult>("/api/projects/create", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  updateSettings: (patch: Partial<Settings>) =>
    request<Settings>("/api/settings", {
      method: "PUT",
      body: JSON.stringify(patch),
    }),
  openWorkspace: (path: string) =>
    request<Settings>("/api/workspaces/open", {
      method: "POST",
      body: JSON.stringify({ path }),
    }),
  tree: (path = "") =>
    request<Entry[]>(`/api/tree?path=${encodeURIComponent(path)}`),
  file: (path: string) =>
    request<FileContent>(`/api/file?path=${encodeURIComponent(path)}`),
  save: (path: string, content: string) =>
    request<{ ok: boolean; path: string }>("/api/file", {
      method: "PUT",
      body: JSON.stringify({ path, content }),
    }),
  create: (path: string, kind: "file" | "dir") =>
    request<{ ok: boolean; path: string }>("/api/fs/create", {
      method: "POST",
      body: JSON.stringify({ path, kind }),
    }),
  rename: (from: string, to: string) =>
    request<{ ok: boolean; path: string }>("/api/fs/rename", {
      method: "POST",
      body: JSON.stringify({ from, to }),
    }),
  remove: (path: string) =>
    request<{ ok: boolean }>("/api/fs/delete", {
      method: "POST",
      body: JSON.stringify({ path }),
    }),
  browse: (path?: string) =>
    request<BrowseResult>(
      `/api/fs/browse${path ? `?path=${encodeURIComponent(path)}` : ""}`,
    ),
  files: () => request<{ files: string[] }>("/api/files"),
  search: (q: string) =>
    request<SearchHit[]>(`/api/search?q=${encodeURIComponent(q)}`),
  breakpoints: () => request<BreakpointFile[]>("/api/debug/breakpoints"),
  setBreakpoints: (files: BreakpointFile[]) =>
    request<BreakpointFile[]>("/api/debug/breakpoints", {
      method: "PUT",
      body: JSON.stringify(files),
    }),
  debugStart: (payload: {
    script: string;
    mode: string;
    interpreter?: string;
    stopOnEntry?: boolean;
    args?: string[];
  }) =>
    request<DebugStatus>("/api/debug/start", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  debugStop: () =>
    request<DebugStatus>("/api/debug/stop", { method: "POST" }),
  debugStatus: () => request<DebugStatus>("/api/debug/status"),
  debugCommand: (payload: Record<string, unknown>) =>
    request<{ ok: boolean }>("/api/debug/command", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  run: (script: string, args: string[] = []) =>
    request<RunResult>("/api/run", {
      method: "POST",
      body: JSON.stringify({ script, args }),
    }),
  complete: (payload: {
    path: string;
    content: string;
    line: number;
    column: number;
  }) =>
    request<CompletionResponse>("/api/intel/complete", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  hover: (payload: {
    path: string;
    content: string;
    line: number;
    column: number;
  }) =>
    request<HoverResult | null>("/api/intel/hover", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  definition: (payload: {
    path: string;
    content: string;
    line: number;
    column: number;
  }) =>
    request<DefinitionResult | null>("/api/intel/definition", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  symbols: (path: string, content: string) =>
    request<SymbolInfo[]>("/api/intel/symbols", {
      method: "POST",
      body: JSON.stringify({ path, content }),
    }),
  references: (payload: {
    path: string;
    content: string;
    line: number;
    column: number;
  }) =>
    request<ReferencesResponse>("/api/intel/references", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  diagnostics: (path: string, content: string) =>
    request<Diagnostic[]>("/api/intel/diagnostics", {
      method: "POST",
      body: JSON.stringify({ path, content }),
    }),
  vcsInfo: () => request<VcsInfo>("/api/vcs/info"),
  vcsStatus: () => request<VcsStatus>("/api/vcs/status"),
  vcsLog: () => request<LogEntry[]>("/api/vcs/log"),
  vcsDiff: (params: { path?: string; rev?: string }) => {
    const query = new URLSearchParams();
    if (params.path) query.set("path", params.path);
    if (params.rev) query.set("rev", params.rev);
    return request<DiffResponse>(`/api/vcs/diff?${query.toString()}`);
  },
  vcsCommit: (message: string) =>
    request<{ ok: boolean; id?: string; files?: number; backend?: string }>(
      "/api/vcs/commit",
      {
        method: "POST",
        body: JSON.stringify({ message }),
      },
    ),
  vcsRestore: (payload: { rev?: string; path?: string }) =>
    request<{ ok: boolean; restored?: number }>("/api/vcs/restore", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
};
