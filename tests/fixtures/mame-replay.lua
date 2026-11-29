-- Values at the top are generated from the build symbols and the replay JSON.
local machine = manager.machine
local space = machine.devices[":maincpu"].spaces["program"]
local ports = machine.ioport.ports
local joy = ports[":edge:joy:JOY1"] or ports[":ctrl1:joy:JOY"]
local start = ports[":edge:joy:START"] or ports[":ctrl1:joy:START"]
local controls = {"Up", "Down", "Left", "Right", "A", "B", "C", "D"}
local count = 0
emu.register_frame_done(function()
    count = count + 1
    if samples[count] then
        local words = {}
        for i, address in ipairs(addresses) do
            words[i] = space:read_u16(address)
        end
        print("PIXELRONIN", count, table.concat(words, ","))
    end
    if snapshots[count] then machine.video:snapshot() end
    local mask = inputs[count + 1]
    if mask then
        for i, name in ipairs(controls) do
            joy.fields["P1 " .. name]:set_value((mask >> (i - 1)) & 1)
        end
        if start then start.fields["1 Player Start"]:set_value((mask >> 8) & 1) end
    end
    if count == last_frame then machine:exit() end
end, "frame")
