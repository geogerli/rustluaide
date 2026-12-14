-- LuaIDE demo: coroutine scheduler that can be debugged with LuaJIT.
local scheduler = require("lib.scheduler")

local function sum_job(name, count)
  local total = 0
  for i = 1, count do
    total = total + i
    -- Put a breakpoint on the next line and press F5 to inspect each thread.
    coroutine.yield(total)
  end
  return total
end

local tasks = {
  scheduler.spawn("alpha", function()
    return sum_job("alpha", 4)
  end),
  scheduler.spawn("beta", function()
    return sum_job("beta", 7)
  end),
}

local running = #tasks
while running > 0 do
  running = 0
  for _, task in ipairs(tasks) do
    if coroutine.status(task.co) ~= "dead" then
      local ok, value = coroutine.resume(task.co)
      if not ok then
        error(value)
      end
      if coroutine.status(task.co) == "dead" then
        print(string.format("%s finished: %s", task.name, tostring(value)))
      else
        print(string.format("%s tick: %s", task.name, tostring(value)))
        running = running + 1
      end
    end
  end
end

scheduler.report(tasks)
