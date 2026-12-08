-- WhatsTauri — add to ~/.config/hypr/user.lua (yours; loads last, so it wins).
-- Or add the shortcut from HyprSettings → Keyboard Shortcuts instead.

-- Start hidden at login so notifications arrive from the first minute.
hl.on("hyprland.start", function()
  hl.exec_cmd("whatstauri --hidden")
end)

-- Super+W shows it, or hides it if it's already in front.
hl.bind("SUPER + W", hl.dsp.exec_cmd("whatstauri --toggle"))

-- Optional: open it floating, like a scratchpad. Leave this out to keep it tiled;
-- the layout adapts to any tile size (one pane below 720px wide).
-- hl.window_rule({
--   name   = "whatstauri",
--   match  = { class = "^(io\\.github\\.omarmaarouf18\\.WhatsTauri)$" },
--   float  = true,
--   size   = { "(monitor_w*0.7)", "(monitor_h*0.8)" },
--   center = true,
-- })
