-- :checkhealth querymoon
local M = {}

function M.check()
  vim.health.start("querymoon")
  if vim.g.querymoon then
    vim.health.ok("running inside querymoon (vim.g.querymoon = true)")
  else
    vim.health.warn("not running inside querymoon (vim.g.querymoon is not set)")
  end

  local state = require("querymoon")._state()
  if state.socket then
    vim.health.ok("language server socket: " .. state.socket)
  else
    vim.health.error("the app has not attached yet (no language server socket)")
  end
  if state.working_dir then
    vim.health.info("working directory: " .. state.working_dir)
  end

  local clients = vim.lsp.get_clients({ name = "querymoon" })
  if #clients > 0 then
    vim.health.ok(("language server client running (%d attached buffers)"):format(
      vim.tbl_count(clients[1].attached_buffers)
    ))
  else
    vim.health.info("no language server client yet (it starts with the first SQL buffer)")
  end

  local keymaps = {}
  for action, keys in pairs(state.keymaps or {}) do
    table.insert(keymaps, action .. " = " .. keys)
  end
  table.sort(keymaps)
  if #keymaps > 0 then
    vim.health.info("keymaps in SQL buffers (config.toml [keymaps]): " .. table.concat(keymaps, ", "))
  else
    vim.health.info("no keymaps in SQL buffers; use :QuerymoonRun, :QuerymoonRunFile, :QuerymoonCancel")
  end

  local connection = vim.b.querymoon_connection
  if connection then
    vim.health.info("current buffer belongs to connection " .. connection)
  end
end

return M
