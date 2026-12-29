-- ChronoLoch Xournal++ bridge plugin.
-- Non-conflicting shortcuts (checked against ToolShortcuts/NoteTweaks/PenPresets/ColorBrackets):
--   Ctrl+Alt+Return -> save & notify ChronoLoch submit
--   Ctrl+Alt+H      -> request Hint Scroll
--   Ctrl+Alt+R      -> tactical retreat (send room to Nemesis)

local IPC_BASE = "http://127.0.0.1:47321/api/xopp"

local function currentDocInfo()
  local ok, doc = pcall(app.getDocumentStructure)
  if not ok or type(doc) ~= "table" then
    return "", 1
  end
  local file = doc["xoppFilename"] or ""
  local page = doc["currentPage"] or 1
  return file, page
end

local function jsonEscape(s)
  return s:gsub("\\", "\\\\"):gsub('"', '\\"'):gsub("\n", "\\n")
end

local function postEvent(endpoint)
  local file, page = currentDocInfo()
  local payload = string.format('{"file":"%s","page":%d}', jsonEscape(file), page)
  local cmd = string.format(
    "curl -s -m 2 -X POST -H 'Content-Type: application/json' -d '%s' '%s/%s' >/dev/null 2>&1 &",
    payload:gsub("'", "'\\''"),
    IPC_BASE,
    endpoint
  )
  os.execute(cmd)
end

function chronoSubmit()
  pcall(app.activateAction, "save")
  postEvent("submit")
end

function chronoHint()
  postEvent("hint")
end

function chronoRetreat()
  postEvent("retreat")
end

function initUi()
  app.registerUi({
    ["menu"] = "ChronoLoch: Save & Check Room (Ctrl+Alt+Return)",
    ["callback"] = "chronoSubmit",
    ["accelerator"] = "<Control><Alt>Return"
  })
  app.registerUi({
    ["menu"] = "ChronoLoch: Hint Scroll (Ctrl+Alt+H)",
    ["callback"] = "chronoHint",
    ["accelerator"] = "<Control><Alt>h"
  })
  app.registerUi({
    ["menu"] = "ChronoLoch: Retreat -> Nemesis (Ctrl+Alt+R)",
    ["callback"] = "chronoRetreat",
    ["accelerator"] = "<Control><Alt>r"
  })
end
