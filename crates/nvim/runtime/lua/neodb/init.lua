-- neodb-connect's Neovim plugin. Loaded from the app's runtime directory.
--
-- Users may configure it in their init.lua:
--   if vim.g.neodb then
--     require("neodb").setup({ open = "tab drop" })  -- or open = function(path) ... end
--   end

local M = {}

local config = {
  -- Ex command (given the escaped path) or function(path) used to open files
  -- from the connection tree.
  open = "drop",
}

local state = {
  socket = nil,
  working_dir = nil,
  channel = nil,
}

--- User configuration; may be called before or after the app attaches.
function M.setup(opts)
  config = vim.tbl_extend("force", config, opts or {})
end

--- Sends an event to the app on its RPC channel.
local function notify_app(event, payload)
  if not state.channel then
    return
  end
  payload = payload or {}
  payload.event = event
  pcall(vim.rpcnotify, state.channel, "neodb", payload)
end

local function buffer_payload(buf)
  return {
    path = vim.api.nvim_buf_get_name(buf),
    buftype = vim.bo[buf].buftype,
    filetype = vim.bo[buf].filetype,
  }
end

--- Asks the server which connection a buffer belongs to (sets b:neodb_connection).
local function request_buffer_info(client, buf)
  client:request("neodb/bufferInfo", { uri = vim.uri_from_bufnr(buf) }, function(err, result)
    if err or not result or not vim.api.nvim_buf_is_valid(buf) then
      return
    end
    local id = result.connectionId
    if id == vim.NIL then
      id = nil
    end
    vim.b[buf].neodb_connection = id
    if buf == vim.api.nvim_get_current_buf() then
      notify_app("buf_enter", buffer_payload(buf))
    end
  end, buf)
end

--- Starts (or reuses) the neodb language server client for a buffer.
local function start_client(buf)
  if not state.socket or not vim.api.nvim_buf_is_valid(buf) then
    return
  end
  vim.lsp.start({
    name = "neodb",
    cmd = vim.lsp.rpc.connect(state.socket),
    root_dir = state.working_dir,
    on_attach = function(client, bufnr)
      request_buffer_info(client, bufnr)
    end,
  }, { bufnr = buf })
end

--- Called by the app after Neovim started (over RPC). Safe to call again.
function M._attach(opts)
  state.socket = opts.socket
  state.working_dir = opts.working_dir
  state.channel = opts.channel

  local group = vim.api.nvim_create_augroup("neodb", { clear = true })
  vim.api.nvim_create_autocmd("FileType", {
    group = group,
    pattern = "sql",
    callback = function(ev)
      start_client(ev.buf)
    end,
  })
  vim.api.nvim_create_autocmd("BufEnter", {
    group = group,
    callback = function(ev)
      notify_app("buf_enter", buffer_payload(ev.buf))
    end,
  })

  for _, buf in ipairs(vim.api.nvim_list_bufs()) do
    if vim.api.nvim_buf_is_loaded(buf) and vim.bo[buf].filetype == "sql" then
      start_client(buf)
    end
  end
  notify_app("buf_enter", buffer_payload(vim.api.nvim_get_current_buf()))
end

--- Opens a file using the configured command or function.
function M.open(path)
  local open = config.open
  if type(open) == "function" then
    open(path)
  else
    vim.cmd(open .. " " .. vim.fn.fnameescape(path))
  end
end

--- Internal state, for the health check and tests.
function M._state()
  return vim.deepcopy(state)
end

return M
