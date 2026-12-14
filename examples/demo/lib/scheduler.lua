local M = {}

M.max_jobs = 8

--- Create a named coroutine task.
-- @param name string task name
-- @param fn function job body
function M.spawn(name, fn)
  assert(type(name) == "string", "name must be a string")
  assert(type(fn) == "function", "body must be a function")
  return {
    name = name,
    co = coroutine.create(fn),
  }
end

--- Print a summary for all tasks.
function M.report(tasks)
  local finished = 0
  for _, task in ipairs(tasks) do
    if coroutine.status(task.co) == "dead" then
      finished = finished + 1
    end
  end
  print(string.format("%d/%d tasks finished", finished, #tasks))
end
function M.add(a,b)
  return a+b
end

return M
