# Asset Provenance (`native/crates/scenes/assets/`)

All textures in this folder are derived from NASA / NOAA satellite datasets with permissive open licenses. No Sony firmware, RPCS3, or PPSSPP assets are used.

- `gaia_day.jpg` (4096x2048): NASA Visible Earth *Blue Marble Next Generation + Topography + Bathymetry* (`Blue_Marble_Next_Generation_+_topography_+_bathymetry.jpg`, NASA Public Domain via Wikimedia Commons, resampled to 4096x2048).
- `gaia_masks.jpg` (4096x2048): Channel-packed 4:4:4 utility map:
  - **R**: Global MODIS cloud cover (`Solarsystemscope_texture_8k_earth_clouds.jpg` via Wikimedia Commons, Solar System Scope / NASA Visible Earth, CC BY 4.0 — https://www.solarsystemscope.com/textures/, downsampled from 8192x4096 to 4096x2048).
  - **G**: Ocean/water specular mask (`mrdoob/three.js` `earth_specular_2048.jpg`, Public Domain / MIT, resampled to 4096x2048).
  - **B**: NOAA DMSP global city lights (`Earth's City Lights by DMSP, 1994-1995`, 4800x2400 NASA/NOAA Public Domain via Wikimedia Commons, resampled to 4096x2048).
