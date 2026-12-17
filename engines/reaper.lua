-- reaper.lua : joué par REAPER. Il donne au script ses fonctions, l'exécute, note ce qu'il a rendu puis
-- ferme REAPER. Pourquoi : une boîte de dialogue ou un échec silencieux bloquerait le programme sans fin ou
-- ferait dire réussi un montage muet.
local OUT, SHARED, SCRIPT = os.getenv("LMM_OUT"), os.getenv("LMM_SHARED_DIR"), os.getenv("LMM_SCRIPT")

local function append(name, text)
  local handle = assert(io.open(OUT .. "/" .. name, "a"))
  handle:write(text)
  handle:close()
end

local function encode(value, seen)
  local kind = type(value)
  if value == nil then
    return "null"
  elseif kind == "boolean" then
    return tostring(value)
  elseif kind == "number" then
    if value ~= value or value == math.huge or value == -math.huge then
      return "null"
    end
    return math.type(value) == "integer" and tostring(value) or string.format("%.14g", value)
  elseif kind == "string" then
    return '"' .. value:gsub('[%c"\\]', function(c)
      return string.format("\\u%04x", c:byte())
    end) .. '"'
  elseif kind ~= "table" then
    error("result holds a " .. kind .. ", which JSON cannot represent", 0)
  end
  seen = seen or {}
  if seen[value] then
    error("result refers to itself", 0)
  end
  seen[value] = true
  local parts = {}
  if #value > 0 or next(value) == nil then
    for i = 1, #value do
      parts[#parts + 1] = encode(value[i], seen)
    end
    seen[value] = nil
    return "[" .. table.concat(parts, ",") .. "]"
  end
  for key, item in pairs(value) do
    parts[#parts + 1] = encode(tostring(key)) .. ":" .. encode(item, seen)
  end
  seen[value] = nil
  table.sort(parts)
  return "{" .. table.concat(parts, ",") .. "}"
end

json = encode

function print(...)
  local words = {}
  for i = 1, select("#", ...) do
    words[i] = tostring((select(i, ...)))
  end
  append("stdout", table.concat(words, "\t") .. "\n")
end

reaper.ShowConsoleMsg = function(text) append("stdout", tostring(text)) end

local function no_dialog()
  error("a dialog cannot be shown: no operator is there to answer it", 2)
end
for _, name in ipairs({ "ShowMessageBox", "MB", "GetUserInputs", "GetUserFileNameForRead" }) do
  reaper[name] = no_dialog
end

function shared(name)
  if type(name) ~= "string" or name == "" then
    error("shared takes the name of a file", 2)
  end
  return name:sub(1, 1) == "/" and name or SHARED .. "/" .. name
end

local function readable(path)
  local handle = io.open(path, "rb")
  if handle then
    handle:close()
  end
  return handle ~= nil
end

function track(name)
  for i = 0, reaper.CountTracks(0) - 1 do
    local found = reaper.GetTrack(0, i)
    local _, known = reaper.GetSetMediaTrackInfo_String(found, "P_NAME", "", false)
    if known == name then
      return found
    end
  end
  local index = reaper.CountTracks(0)
  reaper.InsertTrackAtIndex(index, true)
  local made = reaper.GetTrack(0, index)
  reaper.GetSetMediaTrackInfo_String(made, "P_NAME", tostring(name), true)
  return made
end

function add_audio(spec)
  local path = shared(spec.file)
  if not readable(path) then
    error("no such file, or not readable: " .. path, 2)
  end
  local source = reaper.PCM_Source_CreateFromFile(path)
  if not source or reaper.GetMediaSourceSampleRate(source) <= 0 then
    error("not an audio file REAPER can read: " .. path, 2)
  end
  local whole = reaper.GetMediaSourceLength(source)
  local offset = spec.offset or 0
  local length = spec.length or (whole - offset)
  if offset < 0 or offset >= whole or length <= 0 then
    error(string.format("offset %s and length %s do not fit the %.3f s of %s", offset, length, whole, path), 2)
  end
  local where = spec.track or "audio"
  if type(where) ~= "userdata" then
    where = track(where)
  end
  local item = reaper.AddMediaItemToTrack(where)
  local take = reaper.AddTakeToMediaItem(item)
  reaper.SetMediaItemTake_Source(take, source)
  reaper.GetSetMediaItemTakeInfo_String(take, "P_NAME", path:match("[^/]*$"), true)
  reaper.SetMediaItemTakeInfo_Value(take, "D_STARTOFFS", offset)
  reaper.SetMediaItemInfo_Value(item, "D_POSITION", spec.position or 0)
  reaper.SetMediaItemInfo_Value(item, "D_LENGTH", length)
  reaper.SetMediaItemInfo_Value(item, "D_VOL", 10 ^ ((spec.volume_db or 0) / 20))
  reaper.SetMediaItemInfo_Value(item, "D_FADEINLEN", spec.fade_in or 0)
  reaper.SetMediaItemInfo_Value(item, "D_FADEOUTLEN", spec.fade_out or 0)
  reaper.UpdateItemInProject(item)
  return item
end

function fx(where, name)
  if type(where) ~= "userdata" then
    where = track(where)
  end
  local index = reaper.TrackFX_AddByName(where, name, false, -1)
  if index < 0 then
    error("no effect is named " .. tostring(name) .. ": the effects shipped with REAPER are ReaEQ, ReaComp, "
      .. "ReaDelay, ReaVerbate, ReaGate, ReaLimit, ReaPitch, ReaXcomp and the JS effects", 2)
  end
  return index
end

local function items()
  local list = {}
  for i = 0, reaper.CountMediaItems(0) - 1 do
    local item = reaper.GetMediaItem(0, i)
    local take = reaper.GetActiveTake(item)
    local entry = { item = item }
    if take and not reaper.TakeIsMIDI(take) then
      local source = reaper.GetMediaItemTake_Source(take)
      -- Un extrait inversé ou découpé porte son fichier dans la source mère.
      while reaper.GetMediaSourceParent(source) do
        source = reaper.GetMediaSourceParent(source)
      end
      entry.file = reaper.GetMediaSourceFileName(source)
      entry.offline = reaper.GetMediaSourceSampleRate(source) <= 0
    end
    list[#list + 1] = entry
  end
  return list
end

local rendered = {}

function render(name, options)
  options = options or {}
  if type(name) ~= "string" or not name:match("%.wav$") or name:find("$", 1, true) then
    error("render takes the name of a .wav file, without $", 2)
  end
  local path = shared(name)
  local folder, file = path:match("^(.*)/([^/]*)$")
  local stem = file:sub(1, -5)
  if rendered[path] then
    error(name .. " is already rendered by this script", 2)
  end
  for _, entry in ipairs(items()) do
    if entry.offline then
      error("a media file of the project is missing or unreadable: " .. tostring(entry.file), 2)
    end
  end
  -- Sans rien à rendre, REAPER ouvre une boîte et attend.
  if reaper.GetProjectLength(0) <= 0 then
    error("nothing to render: the project has no item", 2)
  end
  local hidden = folder .. "/.lmm-" .. stem .. ".wav"
  -- Un dossier absent ou fermé à l'écriture ouvre de même une boîte.
  local probe = io.open(hidden, "wb")
  if not probe then
    error("the directory of " .. name .. " does not exist or cannot be written", 2)
  end
  probe:close()
  os.remove(hidden)
  local first, last = options.start, options.stop
  local set = function(key, value) reaper.GetSetProjectInfo(0, key, value, true) end
  local text = function(key, value) reaper.GetSetProjectInfo_String(0, key, value, true) end
  set("RENDER_SETTINGS", 0)
  if first or last then
    first, last = first or 0, last or reaper.GetProjectLength(0)
    if first < 0 or last <= first then
      error("start and stop are seconds, with stop after start", 2)
    end
    set("RENDER_BOUNDSFLAG", 0)
    set("RENDER_STARTPOS", first)
    set("RENDER_ENDPOS", last)
  else
    set("RENDER_BOUNDSFLAG", 1)
  end
  set("RENDER_TAILFLAG", (options.tail or 0) > 0 and 0xFF or 0)
  set("RENDER_TAILMS", math.floor((options.tail or 0) * 1000))
  set("RENDER_SRATE", options.sample_rate or 48000)
  set("RENDER_CHANNELS", options.channels or 2)
  set("RENDER_ADDTOPROJ", 0)
  text("RENDER_FILE", folder)
  text("RENDER_PATTERN", ".lmm-" .. stem)
  text("RENDER_FORMAT", "evaw")
  reaper.Main_OnCommand(42230, 0)
  if not readable(hidden) then
    error("REAPER wrote no file for " .. name, 2)
  end
  rendered[path] = true
  append("renders", path .. "\n")
  return path
end

function save(name)
  local path = shared(name)
  if not path:lower():match("%.rpp$") then
    error("save takes the name of a .rpp file", 2)
  end
  reaper.Main_SaveProjectEx(0, path, 0)
  if not readable(path) then
    error("REAPER could not save " .. path, 2)
  end
  return path
end

function open(name)
  local path = shared(name)
  if not readable(path) then
    error("no such project, or not readable: " .. path, 2)
  end
  reaper.Main_openProject("noprompt:" .. path)
end

local function summary()
  local tracks = {}
  for i = 0, reaper.CountTracks(0) - 1 do
    local found = reaper.GetTrack(0, i)
    local _, name = reaper.GetSetMediaTrackInfo_String(found, "P_NAME", "", false)
    local effects, held = {}, {}
    for j = 0, reaper.TrackFX_GetCount(found) - 1 do
      local _, effect = reaper.TrackFX_GetFXName(found, j)
      effects[#effects + 1] = effect
    end
    for j = 0, reaper.CountTrackMediaItems(found) - 1 do
      local item = reaper.GetTrackMediaItem(found, j)
      local take = reaper.GetActiveTake(item)
      held[#held + 1] = {
        name = take and reaper.GetTakeName(take) or "",
        position = reaper.GetMediaItemInfo_Value(item, "D_POSITION"),
        length = reaper.GetMediaItemInfo_Value(item, "D_LENGTH"),
      }
    end
    tracks[#tracks + 1] = { name = name, fx = effects, items = held }
  end
  return { length_s = reaper.GetProjectLength(0), tracks = tracks }
end

local ok, failure = xpcall(function()
  local chunk = assert(loadfile(SCRIPT, "t"))
  chunk()
  local missing = {}
  for _, entry in ipairs(items()) do
    if entry.offline then
      missing[#missing + 1] = tostring(entry.file)
    end
  end
  append("answer", encode({ value = result, missing = missing, project = summary() }))
end, function(message)
  -- Les cadres de cette amorce ne disent rien au script.
  return (debug.traceback(tostring(message), 2):gsub("\n\t%[C%]: in function 'xpcall'.*$", ""))
end)
if not ok then
  append("error", failure)
end
append("done", "")

-- Un projet vide et propre : REAPER se ferme sans rien demander et enregistre ses réglages.
local empty = assert(io.open(OUT .. "/empty.rpp", "w"))
empty:write('<REAPER_PROJECT 0.1 "7.0" 0\n>\n')
empty:close()
reaper.Main_openProject("noprompt:" .. OUT .. "/empty.rpp")
reaper.Main_OnCommand(40004, 0)
