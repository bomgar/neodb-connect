-- :checkhealth neodb
local M = {}

function M.check()
  vim.health.start("neodb-connect")
  if vim.g.neodb then
    vim.health.ok("running inside neodb-connect (vim.g.neodb = true)")
  else
    vim.health.warn("not running inside neodb-connect (vim.g.neodb is not set)")
  end

  local state = require("neodb")._state()
  if state.socket then
    vim.health.ok("language server socket: " .. state.socket)
  else
    vim.health.error("the app has not attached yet (no language server socket)")
  end
  if state.working_dir then
    vim.health.info("working directory: " .. state.working_dir)
  end

  local clients = vim.lsp.get_clients({ name = "neodb" })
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
    vim.health.info("no keymaps in SQL buffers; use :NeodbRun, :NeodbRunFile, :NeodbCancel")
  end

  local connection = vim.b.neodb_connection
  if connection then
    vim.health.info("current buffer belongs to connection " .. connection)
  end
end

return M
