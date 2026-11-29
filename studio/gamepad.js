"use strict";
// Read standard controllers in the top-level player or Studio window.
function pixelroninGamepadMask() {
  let mask = 0;
  let pads = [];
  try {
    pads = navigator.getGamepads?.() || [];
  } catch {}
  for (const g of pads) {
    if (!g || g.mapping !== "standard") continue;
    for (const [i, bit] of [
      [12, 1],
      [13, 2],
      [14, 4],
      [15, 8],
      [0, 16],
      [1, 32],
      [2, 64],
      [3, 128],
      [9, 256],
    ])
      if (g.buttons[i]?.pressed) mask |= bit;
    if (g.axes[0] < -0.4) mask |= 4;
    if (g.axes[0] > 0.4) mask |= 8;
    if (g.axes[1] < -0.4) mask |= 1;
    if (g.axes[1] > 0.4) mask |= 2;
  }
  return mask;
}
