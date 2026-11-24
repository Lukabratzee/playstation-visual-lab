# Asset Provenance (`native/crates/scenes/assets/`)

All textures in this folder are derived from NASA / NOAA satellite datasets with permissive open licenses. No Sony firmware, RPCS3, or PPSSPP assets are used.

- `gaia_day.jpg` (2048x1024): NASA Visible Earth *Blue Marble* cloudless land/ocean surface (`mrdoob/three.js` `earth_atmos_2048.jpg`, Public Domain / MIT).
- `gaia_masks.jpg` (2048x1024): Channel-packed utility map:
  - **R**: Global MODIS cloud cover (`Solarsystemscope_texture_2k_earth_clouds.jpg` via Wikimedia Commons, Solar System Scope / NASA Visible Earth, CC BY 4.0 — https://www.solarsystemscope.com/textures/).
  - **G**: Ocean/water specular mask (`mrdoob/three.js` `earth_specular_2048.jpg`, Public Domain / MIT).
  - **B**: NOAA DMSP global city lights (`Earth's City Lights by DMSP, 1994-1995`, NASA/NOAA Public Domain via Wikimedia Commons).
