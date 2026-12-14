--[[
  rustluaide debug agent
  ----------------------
  Pure Lua 5.1 / 5.2 / 5.3 / 5.4 / LuaJIT compatible. The agent is started by
  the IDE backend as:

      lua agent.lua /path/to/user/script.lua [script args...]

  It connects back to the backend over TCP (LUAIDE_HOST / LUAIDE_PORT) and
  speaks newline delimited JSON. It is intentionally dependency free: it uses
  LuaSocket when available and falls back to LuaJIT's FFI for a non blocking
  socket. Coroutines (LuaJIT "threads") are tracked and get their own hooks,
  which makes multi-threaded LuaJIT debugging possible.
]]

local unpack = table.unpack or unpack

local HOST = os.getenv("LUAIDE_HOST") or "127.0.0.1"
local PORT = tonumber(os.getenv("LUAIDE_PORT") or "0")

local COUNT_HOOK = tonumber(os.getenv("LUAIDE_COUNT") or "50000")

local script_path = arg and arg[1] or nil
if not script_path or script_path == "" then
  io.stderr:write("luaide agent: missing script path\n")
  os.exit(2)
end

if not PORT or PORT == 0 then
  io.stderr:write("luaide agent: missing LUAIDE_PORT\n")
  os.exit(2)
end

local is_luajit = type(jit) == "table"

----------------------------------------------------------------------------
-- JSON
----------------------------------------------------------------------------

local escape_map = {
  ['"'] = '\\"',
  ["\\"] = "\\\\",
  ["\n"] = "\\n",
  ["\r"] = "\\r",
  ["\t"] = "\\t",
  ["\b"] = "\\b",
  ["\f"] = "\\f",
}

local function json_quote(s)
  s = s:gsub('[%z\1-\31\\"]', function(c)
    return escape_map[c] or string.format("\\u%04x", string.byte(c))
  end)
  return '"' .. s .. '"'
end

local function json_encode(value, depth)
  depth = depth or 0
  local t = type(value)
  if value == nil then
    return "null"
  elseif t == "boolean" then
    return value and "true" or "false"
  elseif t == "number" then
    if value ~= value or value == math.huge or value == -math.huge then
      return "null"
    end
    if value % 1 == 0 and math.abs(value) < 1e15 then
      return string.format("%d", value)
    end
    return string.format("%.14g", value)
  elseif t == "string" then
    return json_quote(value)
  elseif t ~= "table" then
    return json_quote(tostring(value))
  end

  if depth > 16 then
    return '"<max depth>"'
  end

  local n = 0
  local is_array = true
  for k in pairs(value) do
    n = n + 1
    if type(k) ~= "number" or k < 1 or k % 1 ~= 0 then
      is_array = false
      break
    end
  end
  if is_array and n > 0 then
    for i = 1, n do
      if value[i] == nil then
        is_array = false
        break
      end
    end
  end

  local parts = {}
  if is_array then
    for i = 1, n do
      parts[#parts + 1] = json_encode(value[i], depth + 1)
    end
    return "[" .. table.concat(parts, ",") .. "]"
  end

  for k, v in pairs(value) do
    local kt = type(k)
    if kt == "string" or kt == "number" or kt == "boolean" then
      parts[#parts + 1] = json_quote(tostring(k)) .. ":" .. json_encode(v, depth + 1)
    end
  end
  return "{" .. table.concat(parts, ",") .. "}"
end

local function utf8_char(cp)
  if cp < 0x80 then
    return string.char(cp)
  elseif cp < 0x800 then
    return string.char(0xC0 + math.floor(cp / 0x40), 0x80 + cp % 0x40)
  elseif cp < 0x10000 then
    return string.char(
      0xE0 + math.floor(cp / 0x1000),
      0x80 + math.floor(cp / 0x40) % 0x40,
      0x80 + cp % 0x40
    )
  end
  return string.char(
    0xF0 + math.floor(cp / 0x40000),
    0x80 + math.floor(cp / 0x1000) % 0x40,
    0x80 + math.floor(cp / 0x40) % 0x40,
    0x80 + cp % 0x40
  )
end

local function json_decode(text)
  local i = 1
  local len = #text

  local function skip()
    while i <= len do
      local c = text:sub(i, i)
      if c == " " or c == "\t" or c == "\r" or c == "\n" then
        i = i + 1
      else
        return
      end
    end
  end

  local parse_value

  local function parse_string()
    i = i + 1
    local out = {}
    while i <= len do
      local c = text:sub(i, i)
      if c == '"' then
        i = i + 1
        return table.concat(out)
      elseif c == "\\" then
        local e = text:sub(i + 1, i + 1)
        local simple = {
          ['"'] = '"', ["\\"] = "\\", ["/"] = "/",
          b = "\b", f = "\f", n = "\n", r = "\r", t = "\t",
        }
        if simple[e] then
          out[#out + 1] = simple[e]
          i = i + 2
        elseif e == "u" then
          local hexs = text:sub(i + 2, i + 5)
          local cp = tonumber(hexs, 16) or 0
          out[#out + 1] = utf8_char(cp)
          i = i + 6
        else
          out[#out + 1] = e
          i = i + 2
        end
      else
        out[#out + 1] = c
        i = i + 1
      end
    end
    error("unterminated JSON string")
  end

  local function parse_number()
    local start = i
    while i <= len and text:sub(i, i):match("[-%+%.eE0-9]") do
      i = i + 1
    end
    return tonumber(text:sub(start, i - 1)) or 0
  end

  local function parse_array()
    i = i + 1
    local out = {}
    skip()
    if text:sub(i, i) == "]" then
      i = i + 1
      return out
    end
    while true do
      out[#out + 1] = parse_value()
      skip()
      local c = text:sub(i, i)
      if c == "," then
        i = i + 1
      elseif c == "]" then
        i = i + 1
        return out
      else
        error("malformed JSON array")
      end
    end
  end

  local function parse_object()
    i = i + 1
    local out = {}
    skip()
    if text:sub(i, i) == "}" then
      i = i + 1
      return out
    end
    while true do
      skip()
      if text:sub(i, i) ~= '"' then
        error("malformed JSON object key")
      end
      local key = parse_string()
      skip()
      if text:sub(i, i) ~= ":" then
        error("malformed JSON object")
      end
      i = i + 1
      out[key] = parse_value()
      skip()
      local c = text:sub(i, i)
      if c == "," then
        i = i + 1
      elseif c == "}" then
        i = i + 1
        return out
      else
        error("malformed JSON object")
      end
    end
  end

  parse_value = function()
    skip()
    local c = text:sub(i, i)
    if c == "{" then
      return parse_object()
    elseif c == "[" then
      return parse_array()
    elseif c == '"' then
      return parse_string()
    elseif c == "t" and text:sub(i, i + 3) == "true" then
      i = i + 4
      return true
    elseif c == "f" and text:sub(i, i + 4) == "false" then
      i = i + 5
      return false
    elseif c == "n" and text:sub(i, i + 3) == "null" then
      i = i + 4
      return nil
    else
      return parse_number()
    end
  end

  local ok, value = pcall(parse_value)
  if not ok then
    return nil
  end
  return value
end

----------------------------------------------------------------------------
-- Transport: LuaSocket preferred, LuaJIT FFI fallback
----------------------------------------------------------------------------

local transport_send
local transport_read -- (timeout_ms) -> string|nil
local transport_close
local transport_pollable = true
local socket_closed = false

do
  local ok_socket, socket = pcall(require, "socket")
  if ok_socket and socket then
    local sock = socket.tcp()
    sock:settimeout(5)
    local ok, err = sock:connect(HOST, PORT)
    if not ok then
      io.stderr:write("luaide agent: connect failed: " .. tostring(err) .. "\n")
      os.exit(2)
    end
    sock:settimeout(0)
    local rx = {}
    local buffer = ""

    local function read_available()
      local parts = {}
      while true do
        local data, err, partial = sock:receive(1)
        if data then
          parts[#parts + 1] = data
        elseif partial and #partial > 0 then
          parts[#parts + 1] = partial
        elseif err == "timeout" then
          break
        else
          socket_closed = true
          break
        end
      end
      return table.concat(parts)
    end

    transport_read = function(timeout_ms)
      if socket_closed then
        return nil
      end
      if timeout_ms and timeout_ms > 0 then
        socket.select({ sock }, nil, timeout_ms / 1000)
      end
      return read_available()
    end

    transport_send = function(data)
      sock:settimeout(5)
      local ok2, err2, last = sock:send(data)
      sock:settimeout(0)
      if not ok2 and last == nil then
        socket_closed = true
        return false, err2
      end
      return true
    end

    transport_close = function()
      pcall(function()
        sock:close()
      end)
    end
  else
    -- Resolve LuaJIT's built-in FFI library without require(): a same-named
    -- ffi.lua stub (e.g. a language-server declaration file) in package.path
    -- would be loaded instead and recursively require itself (C stack overflow).
    local ffi
    if package.loaded and package.loaded["ffi"] then
      ffi = package.loaded["ffi"]
    elseif type(package.preload) == "table" and package.preload["ffi"] then
      local ok, lib = pcall(package.preload["ffi"])
      if ok then
        ffi = lib
        package.loaded["ffi"] = lib
      end
    end
    if not ffi then
      -- Zero-dependency fallback: speak the JSON protocol over stdin/stdout.
      -- Breakpoints, stepping, stack traces and coroutine threads all work;
      -- pausing a running script is not possible without asynchronous I/O.
      transport_pollable = false
      transport_send = function(data)
        local ok, err = io.stdout:write(data)
        if ok then
          io.stdout:flush()
          return true
        end
        socket_closed = true
        return false, err
      end
      transport_read = function(_timeout_ms)
        if socket_closed then
          return nil
        end
        local line = io.stdin:read("*l")
        if not line then
          socket_closed = true
          return nil
        end
        return line .. "\n"
      end
      transport_close = function() end
      goto transport_ready
    end

    ffi.cdef([[
      typedef unsigned int luaide_socklen_t;
      struct luaide_sockaddr_in {
        unsigned short sin_family;
        unsigned short sin_port;
        unsigned int sin_addr;
        unsigned char sin_zero[8];
      };
      int socket(int domain, int type, int protocol);
      int connect(int sockfd, const struct luaide_sockaddr_in *addr, luaide_socklen_t addrlen);
      long recv(int sockfd, void *buf, unsigned long len, int flags);
      long send(int sockfd, const void *buf, unsigned long len, int flags);
      int close(int fd);
      unsigned int inet_addr(const char *cp);
      int poll(void *fds, unsigned long nfds, int timeout);
    ]])

    local MSG_DONTWAIT = 0x40
    local MSG_NOSIGNAL = 0x4000

    local fd = ffi.C.socket(2, 1, 0)
    if fd < 0 then
      io.stderr:write("luaide agent: socket() failed\n")
      os.exit(2)
    end

    local addr = ffi.new("struct luaide_sockaddr_in")
    addr.sin_family = 2
    local port_hi = math.floor(PORT / 256)
    local port_lo = PORT % 256
    addr.sin_port = port_lo * 256 + port_hi
    addr.sin_addr = ffi.C.inet_addr(HOST)
    if addr.sin_addr == 0xFFFFFFFF then
      addr.sin_addr = 0x0100007F -- 127.0.0.1
    end
    if ffi.C.connect(fd, addr, ffi.sizeof(addr)) ~= 0 then
      io.stderr:write("luaide agent: connect() failed\n")
      os.exit(2)
    end

    local buf = ffi.new("char[8192]")
    local pfd = ffi.new("char[16]")

    local function read_available()
      local parts = {}
      while true do
        local n = ffi.C.recv(fd, buf, 8192, MSG_DONTWAIT)
        if n > 0 then
          parts[#parts + 1] = ffi.string(buf, tonumber(n))
        elseif n == 0 then
          socket_closed = true
          break
        else
          local errno = ffi.errno()
          if errno == 11 or errno == 4 then
            break
          end
          socket_closed = true
          break
        end
      end
      return table.concat(parts)
    end

    transport_read = function(timeout_ms)
      if socket_closed then
        return nil
      end
      if timeout_ms and timeout_ms > 0 then
        local p = ffi.cast("int*", pfd)
        p[0] = fd
        p[1] = 1 -- POLLIN
        p[2] = 0
        ffi.C.poll(pfd, 1, timeout_ms)
      end
      return read_available()
    end

    transport_send = function(data)
      local len = #data
      local ptr = ffi.cast("const char*", data)
      local sent = 0
      while sent < len do
        local n = ffi.C.send(fd, ptr + sent, len - sent, MSG_NOSIGNAL)
        if n <= 0 then
          socket_closed = true
          return false
        end
        sent = sent + tonumber(n)
      end
      return true
    end

    transport_close = function()
      pcall(function()
        ffi.C.close(fd)
      end)
    end
  end
  ::transport_ready::
end

----------------------------------------------------------------------------
-- Line framing
----------------------------------------------------------------------------

local inbox = {}
local buffer = ""

local function push_chunk(chunk)
  if not chunk or #chunk == 0 then
    return
  end
  buffer = buffer .. chunk
  while true do
    local idx = buffer:find("\n", 1, true)
    if not idx then
      break
    end
    local line = buffer:sub(1, idx - 1)
    buffer = buffer:sub(idx + 1)
    if #line > 0 and line:sub(-1) == "\r" then
      line = line:sub(1, -2)
    end
    if #line > 0 then
      inbox[#inbox + 1] = line
    end
  end
end

local function pop_line()
  if #inbox == 0 then
    return nil
  end
  return table.remove(inbox, 1)
end

local function read_line(timeout_ms)
  local line = pop_line()
  if line then
    return line
  end
  local chunk = transport_read(timeout_ms or 200)
  if chunk and #chunk > 0 then
    push_chunk(chunk)
  end
  return pop_line()
end

local function read_line_blocking()
  while true do
    local line = pop_line()
    if line then
      return line
    end
    if socket_closed then
      return nil
    end
    local chunk = transport_read(200)
    if chunk and #chunk > 0 then
      push_chunk(chunk)
    end
  end
end

local function send_obj(obj)
  local ok = pcall(function()
    local payload = json_encode(obj) .. "\n"
    transport_send(payload)
  end)
  if not ok then
    socket_closed = true
  end
end

local function send_event(name, extra)
  local ev = { event = name }
  if extra then
    for k, v in pairs(extra) do
      ev[k] = v
    end
  end
  send_obj(ev)
end

local next_reply_id = 0
local function reply(req, result, err)
  local msg = { id = req and req.id or next_reply_id, cmd = req and req.cmd }
  if err then
    msg.ok = false
    msg.error = tostring(err)
  else
    msg.ok = true
    if result then
      for k, v in pairs(result) do
        msg[k] = v
      end
    end
  end
  send_obj(msg)
end

----------------------------------------------------------------------------
-- Source helpers
----------------------------------------------------------------------------

local AGENT_SOURCE = "@" .. (arg and arg[0] or "agent.lua")

local function normalize_path(p)
  if not p then
    return ""
  end
  p = p:gsub("\\", "/")
  while p:sub(1, 2) == "./" do
    p = p:sub(3)
  end
  return p
end

local function source_path(source)
  if type(source) ~= "string" then
    return nil
  end
  if source:sub(1, 1) == "@" then
    return normalize_path(source:sub(2))
  end
  return nil
end

local function path_matches(a, b)
  if a == b then
    return true
  end
  if #a > #b then
    a, b = b, a
  end
  -- a is shorter: it must be a full path suffix, starting after a "/"
  local offset = #b - #a
  if offset <= 0 then
    return false
  end
  return b:sub(offset + 1) == a and b:sub(offset, offset) == "/"
end

----------------------------------------------------------------------------
-- Debugger state
----------------------------------------------------------------------------

local breakpoints = {} -- normalized path -> { [line] = true }
local step_mode = nil -- "into" | "over" | "out"
local step_depth = 0
local last_stop_source = nil
local last_stop_line = -1
local stop_depth = 0
local stop_call_depth = 0
local stop_frames = nil
local stop_thread = 0
local stop_reason = nil
local entry_pending = false
local running = false
local current_thread_id = 0
local current_user_depth = 0
local thread_registry = setmetatable({}, { __mode = "k" })
local thread_meta = {}
local thread_counter = 0
local refs = {}
local next_ref = 0

-- Forward declarations used by the coroutine wrappers below.
local hook_ref
local enter_stopped

----------------------------------------------------------------------------
-- Value formatting / references
----------------------------------------------------------------------------

local function reset_refs()
  refs = {}
  next_ref = 0
end

local function new_ref(value)
  next_ref = next_ref + 1
  refs[next_ref] = value
  return next_ref
end

local function fmt_value(value)
  local t = type(value)
  if t == "string" then
    if #value > 240 then
      return string.format("%q..", value:sub(1, 240))
    end
    return string.format("%q", value)
  elseif t == "table" then
    local mt = getmetatable(value)
    local kind = "table"
    if type(mt) == "table" and mt.__name then
      kind = tostring(mt.__name)
    end
    return kind .. " " .. tostring(value)
  elseif t == "function" then
    local info = debug.getinfo(value, "S")
    if info and info.short_src then
      return "function " .. tostring(value) .. " (" .. info.short_src .. ":" .. tostring(info.linedefined) .. ")"
    end
    return "function " .. tostring(value)
  end
  return tostring(value)
end

local function make_node(name, value)
  local t = type(value)
  local ref = 0
  if t == "table" then
    ref = new_ref(value)
  end
  return {
    name = tostring(name),
    value = fmt_value(value),
    type = t,
    variablesReference = ref,
  }
end

----------------------------------------------------------------------------
-- Threads
----------------------------------------------------------------------------

local function register_thread(co, name)
  local existing = thread_registry[co]
  if existing then
    return existing
  end
  thread_counter = thread_counter + 1
  local id = thread_counter
  thread_registry[co] = id
  thread_meta[id] = { id = id, name = name or ("thread-" .. id), status = "suspended" }
  return id
end

local function current_thread()
  local a, b = coroutine.running()
  if a == nil then
    return 0, nil
  end
  -- Lua 5.4 returns the main thread plus an ismain flag.
  if b == true then
    return 0, a
  end
  local id = thread_registry[a]
  if not id then
    id = register_thread(a)
  end
  return id, a
end

local function hook_mask()
  return transport_pollable and "lc" or "l"
end

local function setup_thread_hook(co)
  if co then
    pcall(function()
      debug.sethook(co, hook_ref, hook_mask(), COUNT_HOOK)
    end)
  end
end

local function thread_list()
  local list = {}
  local main_status = "running"
  if stop_frames and stop_thread == 0 then
    main_status = "paused"
  end
  list[#list + 1] = {
    id = 0,
    name = "main",
    status = main_status,
    current = (stop_thread == 0),
    luajit = is_luajit,
  }
  for id, meta in pairs(thread_meta) do
    list[#list + 1] = {
      id = id,
      name = meta.name,
      status = (stop_thread == id and stop_frames) and "paused" or meta.status,
      current = (stop_thread == id),
    }
  end
  table.sort(list, function(a, b)
    return a.id < b.id
  end)
  return list
end

----------------------------------------------------------------------------
-- Stack / variable inspection
----------------------------------------------------------------------------

local function call_depth()
  local n = 0
  while debug.getinfo(n + 1, "S") do
    n = n + 1
  end
  return n
end

local AGENT_PATH = normalize_path(arg and arg[0] or "")

local function is_agent_source(source)
  return source ~= nil and AGENT_PATH ~= "" and normalize_path(source) == AGENT_PATH
end

local function collect_frames()
  local frames = {}
  local level = 1
  while true do
    local info = debug.getinfo(level, "Sln")
    if not info then
      break
    end
    local source = source_path(info.source)
    if not is_agent_source(source) and info.what ~= "C" then
      local name = info.name or ("[" .. tostring(info.what) .. "]")
      frames[#frames + 1] = {
        id = #frames,
        name = tostring(name),
        source = source or tostring(info.short_src or "?"),
        line = info.currentline or 0,
        what = tostring(info.what),
        level = level,
      }
    end
    level = level + 1
    if level > 220 then
      break
    end
  end
  return frames
end

-- Convert a frame index captured at stop time into a live debug level for the
-- command loop. The command loop adds a constant number of frames on top of
-- the stopped stack, so a single delta correction is enough.
local function live_level(frame)
  local data = stop_frames and stop_frames[(frame or 0) + 1]
  if not data then
    return nil
  end
  return data.level + (call_depth() - stop_call_depth)
end

local function locals_at(level)
  local out = {}
  local i = 1
  while true do
    local ok, name, value = pcall(debug.getlocal, level, i)
    if not ok or not name then
      break
    end
    if name:sub(1, 1) ~= "(" then
      out[#out + 1] = make_node(name, value)
    end
    i = i + 1
    if i > 200 then
      break
    end
  end
  return out
end

local function upvalues_at(level)
  local out = {}
  local ok, info = pcall(debug.getinfo, level, "f")
  if not ok or not info or not info.func then
    return out
  end
  local i = 1
  while true do
    local ok2, name, value = pcall(debug.getupvalue, info.func, i)
    if not ok2 or not name then
      break
    end
    if name ~= "_ENV" then
      out[#out + 1] = make_node(name, value)
    end
    i = i + 1
    if i > 200 then
      break
    end
  end
  return out
end

local function get_env(func)
  if type(func) ~= "function" then
    return _G
  end
  local i = 1
  while true do
    local ok, name, value = pcall(debug.getupvalue, func, i)
    if not ok or not name then
      break
    end
    if name == "_ENV" then
      return value
    end
    i = i + 1
  end
  if getfenv then
    local ok, env = pcall(getfenv, func)
    if ok then
      return env
    end
  end
  return _G
end

local function frame_env(level)
  local ok, info = pcall(debug.getinfo, level, "f")
  local base = _G
  if ok and info and info.func then
    base = get_env(info.func)
  end
  local env = setmetatable({}, { __index = base, __newindex = base })
  local i = 1
  while true do
    local ok2, name, value = pcall(debug.getlocal, level, i)
    if not ok2 or not name then
      break
    end
    if name:sub(1, 1) ~= "(" then
      env[name] = value
    end
    i = i + 1
    if i > 200 then
      break
    end
  end
  if ok and info and info.func then
    local j = 1
    while true do
      local ok3, name, value = pcall(debug.getupvalue, info.func, j)
      if not ok3 or not name then
        break
      end
      if name ~= "_ENV" and env[name] == nil then
        env[name] = value
      end
      j = j + 1
      if j > 200 then
        break
      end
    end
  end
  return env
end

local function eval_expr(expr, frame)
  local level = live_level(frame)
  local env = frame_env(level)

  local chunk, err
  local loader = loadstring or load
  if loadstring then
    chunk, err = loadstring("return " .. expr, "=(luaide-eval)")
    if chunk then
      pcall(setfenv, chunk, env)
    end
  else
    chunk, err = load("return " .. expr, "=(luaide-eval)", "t", env)
  end

  if not chunk then
    if loadstring then
      chunk, err = loadstring(expr, "=(luaide-eval)")
      if chunk then
        pcall(setfenv, chunk, env)
      end
    else
      chunk, err = load(expr, "=(luaide-eval)", "t", env)
    end
  end

  if not chunk then
    return { ok = false, error = tostring(err) }
  end

  local ok2, result = pcall(chunk)
  if not ok2 then
    return { ok = false, error = tostring(result) }
  end
  return {
    ok = true,
    value = fmt_value(result),
    type = type(result),
    variablesReference = type(result) == "table" and new_ref(result) or 0,
  }
end

local function children_of(ref_id)
  local value = refs[ref_id]
  if type(value) ~= "table" then
    return {}
  end
  local keys = {}
  for k in pairs(value) do
    keys[#keys + 1] = k
  end
  table.sort(keys, function(a, b)
    return tostring(a) < tostring(b)
  end)
  local out = {}
  for i = 1, #keys do
    if i > 200 then
      out[#out + 1] = {
        name = "…",
        value = string.format("%d more entries", #keys - 200),
        type = "truncated",
        variablesReference = 0,
      }
      break
    end
    local k = keys[i]
    out[#out + 1] = make_node(tostring(k), value[k])
  end
  return out
end

----------------------------------------------------------------------------
-- Breakpoints
----------------------------------------------------------------------------

local function apply_breakpoints(list)
  breakpoints = {}
  if type(list) ~= "table" then
    return
  end
  for _, file in ipairs(list) do
    local lines = {}
    for _, line in ipairs(file.lines or {}) do
      lines[tonumber(line) or -1] = true
    end
    local path = normalize_path(file.path or file.source or "")
    if path ~= "" then
      breakpoints[path] = lines
    end
  end
end

local function breakpoint_for(source)
  if not source then
    return nil
  end
  source = normalize_path(source)
  local exact = breakpoints[source]
  if exact then
    return exact
  end
  for path, lines in pairs(breakpoints) do
    if path_matches(source, path) then
      return lines
    end
  end
  return nil
end

----------------------------------------------------------------------------
-- Stop / command loop
----------------------------------------------------------------------------

local function describe_stop(reason)
  reset_refs()
  stop_call_depth = call_depth()
  stop_frames = collect_frames()
  stop_reason = reason
  local top = stop_frames[1] or { source = script_path, line = 0, name = "main" }
  send_obj({
    event = "stopped",
    reason = reason,
    thread = stop_thread,
    source = top.source,
    line = top.line,
    name = top.name,
    frames = stop_frames,
    threads = thread_list(),
  })
end

local function handle_while_running(msg)
  local cmd = msg.cmd
  if cmd == "pause" then
    enter_stopped("pause", current_user_depth)
  elseif cmd == "setBreakpoints" then
    apply_breakpoints(msg.breakpoints)
    reply(msg, {})
  elseif cmd == "stop" then
    reply(msg, {})
    send_event("terminated", { code = 0, reason = "stopped by user" })
    transport_close()
    os.exit(0)
  elseif cmd == "threads" then
    reply(msg, { threads = thread_list() })
  else
    reply(msg, nil, "not paused")
  end
end

local function poll_control()
  local chunk = transport_read(0)
  if chunk and #chunk > 0 then
    push_chunk(chunk)
  end
  while true do
    local line = pop_line()
    if not line then
      break
    end
    local msg = json_decode(line)
    if msg then
      handle_while_running(msg)
    end
  end
end

local function command_loop()
  while true do
    local line = read_line_blocking()
    if not line then
      send_event("terminated", { code = 1, reason = "debugger connection lost" })
      os.exit(1)
    end
    local msg = json_decode(line)
    if not msg then
      -- ignore malformed input
    else
      local cmd = msg.cmd
      if cmd == "continue" then
        step_mode = nil
        reply(msg, {})
        return
      elseif cmd == "stepOver" then
        step_mode = "over"
        step_depth = stop_depth
        reply(msg, {})
        return
      elseif cmd == "stepIn" then
        step_mode = "into"
        step_depth = stop_depth
        reply(msg, {})
        return
      elseif cmd == "stepOut" then
        step_mode = "out"
        step_depth = stop_depth
        reply(msg, {})
        return
      elseif cmd == "stack" then
        reply(msg, { stack = stop_frames or {} })
      elseif cmd == "threads" then
        reply(msg, { threads = thread_list() })
      elseif cmd == "snapshot" then
        local frame = tonumber(msg.frame) or 0
        local level = live_level(frame)
        local locals = locals_at(level)
        local upvalues = upvalues_at(level)
        reply(msg, {
          stack = stop_frames or {},
          threads = thread_list(),
          scopes = {
            { name = "Locals", variables = locals },
            { name = "Upvalues", variables = upvalues },
            { name = "Globals", variables = {
              { name = "_G", value = "global environment", type = "table", variablesReference = new_ref(_G) },
            } },
          },
        })
      elseif cmd == "variables" then
        reply(msg, { variables = children_of(tonumber(msg.ref) or 0) })
      elseif cmd == "evaluate" then
        local expr = msg.expr or ""
        local frame = tonumber(msg.frame) or 0
        local result = eval_expr(expr, frame)
        reply(msg, result)
      elseif cmd == "setBreakpoints" then
        apply_breakpoints(msg.breakpoints)
        reply(msg, {})
      elseif cmd == "pause" then
        reply(msg, nil, "already paused")
      elseif cmd == "stop" then
        reply(msg, {})
        send_event("terminated", { code = 0, reason = "stopped by user" })
        transport_close()
        os.exit(0)
      else
        reply(msg, nil, "unknown command: " .. tostring(cmd))
      end
    end
  end
end

enter_stopped = function(reason, depth)
  stop_thread = current_thread_id
  stop_depth = depth or current_user_depth
  entry_pending = false
  step_mode = nil
  describe_stop(reason)
  command_loop()
  -- Clear the frame snapshot so a later "threads" call does not report stale
  -- paused threads. Stack snapshots were already delivered to the client.
  stop_frames = nil
end

----------------------------------------------------------------------------
-- Hook
----------------------------------------------------------------------------

local function hook(event, line)
  if not running then
    return
  end

  local tid = current_thread()
  current_thread_id = tid
  current_user_depth = call_depth() - 2

  if event == "count" then
    if transport_pollable then
      poll_control()
    end
    return
  end

  if event ~= "line" then
    return
  end

  local info = debug.getinfo(2, "Sl")
  if not info then
    return
  end

  if is_agent_source(source_path(info.source)) then
    return
  end

  local source = source_path(info.source)
  local line_no = info.currentline or line or 0
  if line_no <= 0 or not source then
    return
  end
  if source:find("^%(") or source:find("luaide%-eval") then
    return
  end

  local same_spot = (source == last_stop_source and line_no == last_stop_line)
  local reason = nil

  if step_mode == "into" then
    if not same_spot then
      reason = entry_pending and "entry" or "step"
    end
  elseif step_mode == "over" then
    if current_user_depth <= step_depth and not same_spot then
      reason = "step"
    end
  elseif step_mode == "out" then
    if current_user_depth < step_depth then
      reason = "step"
    end
  end

  if not reason then
    local lines = breakpoint_for(source)
    if lines and lines[line_no] then
      reason = "breakpoint"
    end
  end

  if reason then
    last_stop_source = source
    last_stop_line = line_no
    local saved_thread = current_thread_id
    enter_stopped(reason, current_user_depth)
    current_thread_id = saved_thread
  end
end
hook_ref = hook

----------------------------------------------------------------------------
-- Coroutine ("thread") instrumentation
----------------------------------------------------------------------------

do
  local raw_create = coroutine.create
  local raw_resume = coroutine.resume
  local raw_status = coroutine.status

  coroutine.create = function(f)
    local co = raw_create(f)
    local id = register_thread(co)
    thread_meta[id].status = "suspended"
    setup_thread_hook(co)
    return co
  end

  coroutine.resume = function(co, ...)
    local id = thread_registry[co]
    if not id then
      id = register_thread(co)
      setup_thread_hook(co)
    end
    thread_meta[id].status = "running"
    local results = table.pack and table.pack(raw_resume(co, ...)) or { raw_resume(co, ...) }
    thread_meta[id].status = "suspended"
    if results[1] == false then
      thread_meta[id].status = "dead"
    elseif raw_status(co) == "dead" then
      thread_meta[id].status = "dead"
    end
    return unpack(results, 1, results.n or #results)
  end

  coroutine.wrap = function(f)
    local co = coroutine.create(f)
    return function(...)
      local results = table.pack and table.pack(coroutine.resume(co, ...)) or { coroutine.resume(co, ...) }
      if results[1] ~= true then
        error(results[2], 0)
      end
      return unpack(results, 2, results.n or #results)
    end
  end
end

----------------------------------------------------------------------------
-- Output capture
----------------------------------------------------------------------------

local raw_print = print
local raw_io_write = io.write

print = function(...)
  local n = select("#", ...)
  local parts = {}
  for i = 1, n do
    parts[i] = tostring(select(i, ...))
  end
  local text = table.concat(parts, "\t") .. "\n"
  send_event("output", { stream = "stdout", text = text })
end

io.write = function(...)
  local n = select("#", ...)
  local parts = {}
  for i = 1, n do
    parts[i] = tostring(select(i, ...))
  end
  local text = table.concat(parts)
  send_event("output", { stream = "stdout", text = text })
  return io.stdout
end

----------------------------------------------------------------------------
-- Script execution
----------------------------------------------------------------------------

local function make_script_args()
  local args = { [0] = script_path }
  local total = arg and arg.n or #arg
  for i = 2, total do
    args[#args + 1] = arg[i]
  end
  return args
end

local function finish(code, reason)
  running = false
  send_event("terminated", { code = code, reason = reason })
  transport_close()
  os.exit(code)
end

-- Make native libraries discoverable for the debugged script. The backend
-- passes LUAIDE_LIB_DIRS (workspace + script dir + configured [paths].library).
local function configure_lib_paths()
  local dirs = {}
  for dir in (os.getenv("LUAIDE_LIB_DIRS") or ""):gmatch("[^:]+") do
    dirs[#dirs + 1] = dir
  end
  if #dirs == 0 then return end
  for i = #dirs, 1, -1 do
    package.cpath = dirs[i] .. "/?.so;" .. package.cpath
  end
  if not is_luajit then return end
  local ok, ffi = pcall(function()
    if package.loaded and package.loaded["ffi"] then return package.loaded["ffi"] end
    if package.preload and package.preload["ffi"] then return package.preload["ffi"]() end
  end)
  if not ok or type(ffi) ~= "table" or not ffi.load or ffi.luaide_lib_paths_ready then return end
  ffi.luaide_lib_paths_ready = true
  local raw_load = ffi.load
  local function exists(path)
    local f = io.open(path, "rb")
    if f then f:close(); return true end
    return false
  end
  ffi.load = function(name, ...)
    if type(name) == "string" and not name:find("/") then
      local candidates = { name, "lib" .. name .. ".so", name .. ".so",
                           "lib" .. name, name .. ".dylib" }
      for _, dir in ipairs(dirs) do
        for _, cand in ipairs(candidates) do
          local path = dir .. "/" .. cand
          if exists(path) then return raw_load(path, ...) end
        end
      end
    end
    return raw_load(name, ...)
  end
end

local function run_script()
  configure_lib_paths()
  running = true
  reset_refs()
  debug.sethook(hook_ref, hook_mask(), COUNT_HOOK)

  local chunk, err = loadfile(script_path)
  if not chunk then
    send_event("exception", { message = tostring(err), source = script_path, line = 0 })
    finish(1, "load error")
    return
  end

  local script_args = make_script_args()
  _G.arg = script_args

  if entry_pending then
    step_mode = "into"
    step_depth = 0
  end

  local function traceback(msg)
    return tostring(msg)
  end

  local ok, result = xpcall(function()
    return chunk(unpack(script_args, 1, #script_args))
  end, traceback)

  running = false
  debug.sethook()

  if not ok then
    local message = tostring(result)
    local line = tonumber(message:match(":(%d+):")) or 0
    send_event("exception", {
      message = message,
      source = script_path,
      line = line,
    })
    finish(1, "error")
    return
  end

  finish(0, "exited")
end

----------------------------------------------------------------------------
-- Main
----------------------------------------------------------------------------

send_event("ready", {
  version = _VERSION,
  luajit = is_luajit,
  jit = is_luajit and jit.version or nil,
  arch = is_luajit and jit.arch or nil,
})

while true do
  local line = read_line_blocking()
  if not line then
    break
  end
  local msg = json_decode(line)
  if not msg then
    -- ignore malformed input
  else
    local cmd = msg.cmd
    if cmd == "initialize" then
      apply_breakpoints(msg.breakpoints)
      entry_pending = msg.stopOnEntry and true or false
      reply(msg, {})
    elseif cmd == "setBreakpoints" then
      apply_breakpoints(msg.breakpoints)
      reply(msg, {})
    elseif cmd == "run" then
      reply(msg, {})
      run_script()
    elseif cmd == "stop" then
      reply(msg, {})
      send_event("terminated", { code = 0, reason = "stopped by user" })
      transport_close()
      os.exit(0)
    elseif cmd == "threads" then
      reply(msg, { threads = thread_list() })
    else
      reply(msg, nil, "agent not started")
    end
  end
end

transport_close()
os.exit(0)
