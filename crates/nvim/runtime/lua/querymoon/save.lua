-- Saving modified buffers before the app closes Neovim (decision record 0024).
--
-- The app runs this over RPC when its window closes (or the editor restarts):
-- every modified buffer that `:qall` would refuse to abandon is written, then
-- Neovim quits cleanly (no swap files left). If a buffer cannot be written,
-- Neovim keeps running, shows that buffer and says why, and the app stays open.

local M = {}

-- Buffer types whose changes `:qall` refuses to abandon (others, like nofile,
-- prompt or terminal, are never written).
local written_types = { [""] = true, acwrite = true }

--- Loaded, modified buffers that are written to a file.
function M.pending()
  local bufs = {}
  for _, buf in ipairs(vim.api.nvim_list_bufs()) do
    if vim.api.nvim_buf_is_loaded(buf) and vim.bo[buf].modified and written_types[vim.bo[buf].buftype] then
      table.insert(bufs, buf)
    end
  end
  return bufs
end

--- The "E123: ..." part of an error raised by an Ex command, else the first line.
local function error_message(err)
  err = tostring(err)
  return err:match("(E%d+:[^\n]*)") or err:match("^[^\n]*")
end

--- Writes one buffer; returns why it could not be written, or nil.
function M.write(buf)
  if vim.api.nvim_buf_get_name(buf) == "" then
    return "has no file name"
  end
  if vim.bo[buf].readonly then
    return "is read-only"
  end
  local ok, err = pcall(vim.api.nvim_buf_call, buf, function()
    vim.cmd("silent write")
  end)
  if not ok then
    return error_message(err)
  end
  if vim.bo[buf].modified then
    return "is still modified after writing"
  end
  return nil
end

local function display_name(buf)
  local name = vim.api.nvim_buf_get_name(buf)
  if name == "" then
    return string.format("[No Name] (buffer %d)", buf)
  end
  return vim.fn.fnamemodify(name, ":~:.")
end

--- Shows the first failed buffer and an error listing all failures.
local function report(failed)
  local lines
  if #failed == 1 then
    -- One line, so no "Press ENTER" prompt.
    lines = { string.format("querymoon: not closing, %s %s", failed[1].name, failed[1].reason) }
  else
    lines = { "querymoon: not closing, unsaved changes:" }
    for _, f in ipairs(failed) do
      table.insert(lines, string.format("  %s %s", f.name, f.reason))
    end
    table.insert(lines, "Save them (:w {file}) or discard them (:bdelete!, :qa! for all), then close again.")
  end
  local first = failed[1].buf
  if first and vim.api.nvim_buf_is_valid(first) then
    pcall(vim.api.nvim_win_set_buf, 0, first)
  end
  vim.notify(table.concat(lines, "\n"), vim.log.levels.ERROR)
end

--- Writes all pending buffers and quits Neovim. Returns only if something could
--- not be saved (or Neovim refused to quit): a list of { name, reason }.
function M.save_and_quit()
  local failed = {}
  for _, buf in ipairs(M.pending()) do
    local reason = M.write(buf)
    if reason then
      table.insert(failed, { buf = buf, name = display_name(buf), reason = reason })
    end
  end
  if #failed == 0 then
    -- Does not return when Neovim exits.
    local ok, err = pcall(vim.cmd, "qall")
    if ok then
      return {}
    end
    table.insert(failed, { name = "Neovim", reason = error_message(err) })
  end
  -- After answering: a long message waits for "Press ENTER", which would hold
  -- back the answer.
  vim.schedule(function()
    report(failed)
  end)
  local answer = {}
  for _, f in ipairs(failed) do
    table.insert(answer, { name = f.name, reason = f.reason })
  end
  return answer
end

return M
