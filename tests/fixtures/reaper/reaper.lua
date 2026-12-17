#!/usr/bin/lua5.4
-- Le faux REAPER de `tests/reaper.rs` : il joue l'amorce reçue avec une fausse API qui se tait, attend ou pose
-- des fichiers comme le vrai.
local ini = arg[2]
local settings = assert(io.open(ini)):read("a")
assert(arg[5] == "-ignoreerrors", "a missing file would ask where it is")
assert(settings:find("verchk=0", 1, true) and settings:find("altpeakspath=", 1, true), "settings")

local tracks, info = {}, {}

local function frames_of(path)
  local handle = io.open(path, "rb")
  if not handle then
    return nil
  end
  local head = handle:read(44)
  handle:close()
  return head and head:sub(1, 4) == "RIFF" and string.unpack("<I4", head, 41) // 6 or nil
end

local function items()
  local list = {}
  for _, held in ipairs(tracks) do
    for _, item in ipairs(held.items) do
      list[#list + 1] = item
    end
  end
  return list
end

local function length()
  local most = 0
  for _, item in ipairs(items()) do
    most = math.max(most, item.D_POSITION + item.D_LENGTH)
  end
  return most
end

-- Devant une boîte, le vrai programme ne finit pas.
local function box()
  os.execute("sleep 60")
end

local function render()
  local first, last = 0, length()
  if info.RENDER_BOUNDSFLAG == 0 then
    first, last = info.RENDER_STARTPOS, info.RENDER_ENDPOS
  end
  local out = io.open(info.RENDER_FILE .. "/" .. info.RENDER_PATTERN .. ".wav", "wb")
  if length() <= 0 or not out then
    return box()
  end
  local frames = math.floor((last - first) * 48000)
  local volume = items()[1].D_VOL
  local sample = string.pack("<i3", volume < 1e-6 and 0 or volume > 10 and 8388607 or 2000000)
  out:write("RIFF", string.pack("<I4", 36 + frames * 6), "WAVEfmt ",
    string.pack("<I4I2I2I4I4I2I2", 16, 1, 2, 48000, 288000, 6, 24), "data", string.pack("<I4", frames * 6))
  out:write(sample:rep(frames * 2))
  out:close()
end

reaper = {
  CountTracks = function() return #tracks end,
  GetTrack = function(_, i) return tracks[i + 1] end,
  InsertTrackAtIndex = function(i)
    table.insert(tracks, i + 1, setmetatable({ name = "", items = {}, fx = {} }, { __name = "userdata" }))
  end,
  GetSetMediaTrackInfo_String = function(held, _, value, set)
    if set then
      held.name = value
    end
    return true, held.name
  end,
  PCM_Source_CreateFromFile = function(path) return { path = path, frames = frames_of(path) } end,
  GetMediaSourceSampleRate = function(source) return source.frames and 48000 or 0 end,
  GetMediaSourceLength = function(source) return (source.frames or 0) / 48000 end,
  GetMediaSourceParent = function() return nil end,
  GetMediaSourceFileName = function(source) return source.path end,
  AddMediaItemToTrack = function(held)
    local item = { D_POSITION = 0, D_LENGTH = 0, D_VOL = 1 }
    held.items[#held.items + 1] = item
    return item
  end,
  AddTakeToMediaItem = function(item)
    item.take = { name = "" }
    return item.take
  end,
  SetMediaItemTake_Source = function(take, source) take.source = source end,
  GetSetMediaItemTakeInfo_String = function(take, _, value) take.name = value end,
  SetMediaItemTakeInfo_Value = function() end,
  SetMediaItemInfo_Value = function(item, key, value) item[key] = value end,
  GetMediaItemInfo_Value = function(item, key) return item[key] end,
  UpdateItemInProject = function() end,
  TrackFX_AddByName = function(held, name)
    if not name:find("^Rea") then
      return -1
    end
    held.fx[#held.fx + 1] = name
    return #held.fx - 1
  end,
  TrackFX_GetCount = function(held) return #held.fx end,
  TrackFX_GetFXName = function(held, i) return true, held.fx[i + 1] end,
  CountMediaItems = function() return #items() end,
  GetMediaItem = function(_, i) return items()[i + 1] end,
  CountTrackMediaItems = function(held) return #held.items end,
  GetTrackMediaItem = function(held, i) return held.items[i + 1] end,
  GetActiveTake = function(item) return item.take end,
  GetTakeName = function(take) return take.name end,
  TakeIsMIDI = function() return false end,
  GetMediaItemTake_Source = function(take) return take.source end,
  GetProjectLength = length,
  GetSetProjectInfo = function(_, key, value) info[key] = value end,
  GetSetProjectInfo_String = function(_, key, value) info[key] = value end,
  Main_OnCommand = function(command)
    if command == 40004 then
      os.exit(0)
    end
    render()
  end,
  Main_SaveProjectEx = function(_, path)
    local out = io.open(path, "w")
    if not out then
      return
    end
    for _, held in ipairs(tracks) do
      out:write("track\t", held.name, "\n")
      for _, item in ipairs(held.items) do
        out:write("item\t", item.take.source.path, "\t", item.D_POSITION, "\t", item.D_LENGTH, "\t", item.D_VOL, "\n")
      end
    end
    out:close()
  end,
  Main_openProject = function(name)
    tracks = {}
    for line in io.lines((name:gsub("^noprompt:", ""))) do
      local kind, a, b, c, d = table.unpack((function()
        local words = {}
        for word in line:gmatch("[^\t]+") do
          words[#words + 1] = word
        end
        return words
      end)())
      if kind == "track" then
        reaper.InsertTrackAtIndex(#tracks)
        tracks[#tracks].name = a
      elseif kind == "item" then
        local item = reaper.AddMediaItemToTrack(tracks[#tracks])
        reaper.AddTakeToMediaItem(item).source = reaper.PCM_Source_CreateFromFile(a)
        item.D_POSITION, item.D_LENGTH, item.D_VOL = tonumber(b), tonumber(c), tonumber(d)
      end
    end
  end,
  fake_crash = function() os.exit(3) end,
}

-- Le vrai distingue une piste (`userdata`) d'un nom.
local plain = type
type = function(value)
  local meta = plain(value) == "table" and getmetatable(value)
  return meta and meta.__name == "userdata" and "userdata" or plain(value)
end
dofile(arg[6])
