# Inventário de descrições longas ainda sem tradução integral

A varredura encontrou **257 ocorrências** e **158 descrições únicas** em metadados de opções. Elas são descrições técnicas completas (`about`/`description`) e não rótulos curtos.

No código atual, textos sem correspondência integral permanecem no idioma original, sem tradução palavra por palavra. Essas descrições ainda precisam de tradução editorial completa.

## 001. A frame rate the title keeps beside the cap; no reader of it was found.

Origem: `src/game_settings.rs:47`

## 002. A second sharpening strength, of the advanced part; no reader of it was found.

Origem: `src/game_settings.rs:104`

## 003. A window with its frame, or the picture over the whole monitor (borderless; fullscreen is the same borderless picture, as in the launcher). Switches at once; Alt+Enter too.

Origem: `src/jaxe_catalog.rs:441`

## 004. Adaptive triggers, R2 notch and haptics on a DualSense. Off releases them at once; rumble stays. Shared with the launcher.

Origem: `src/jaxe_catalog.rs:531`

## 005. Base horizontal field of view at 16:9. Zoom still works.

Origem: `src/kovak_catalog.rs:586`, `src/shadder_catalog.rs:586`, `src/sherex_catalog.rs:586`

## 006. Borderless: fills the whole monitor with Direct Flip and instant Alt+Tab (default). Windowed: standard movable window with a frame. Alt+Enter toggles while playing.

Origem: `src/kovak_catalog.rs:414`, `src/shadder_catalog.rs:414`, `src/sherex_catalog.rs:414`

## 007. Brightness of SDR elements such as the HUD and menus on an HDR10 display. Applies immediately.

Origem: `src/game_settings.rs:18`

## 008. Damage models of vehicles and objects.

Origem: `src/game_settings.rs:64`

## 009. Detail bias of vehicles.

Origem: `src/game_settings.rs:110`

## 010. Display language for the menu, performance overlay and advisor. Takes effect immediately.

Origem: `src/game_settings.rs:25`, `src/jaxe_catalog.rs:255`, `src/minixs_catalog.rs:248`

## 011. Display refreshes a frame; it sets the frame rate only while the frame-rate cap is 0.

Origem: `src/game_settings.rs:46`, `src/jaxe_catalog.rs:667`, `src/kovak_catalog.rs:758`, `src/minixs_catalog.rs:566`, `src/shadder_catalog.rs:758`, `src/sherex_catalog.rs:758`

## 012. Distance scale of grass detail.

Origem: `src/game_settings.rs:70`

## 013. Distance scale of object detail.

Origem: `src/game_settings.rs:73`

## 014. Experimental NVIDIA Reflex 2 Frame Warp (requires nvngx_latewarp.dll in dlss/ or streamline/). Warps each HUDless 3D frame to your latest camera aim right before display while keeping the HUD unwarped. Best in 1st-person at high FPS without Frame Gen. Off by default.

Origem: `src/kovak_catalog.rs:546`, `src/shadder_catalog.rs:546`, `src/sherex_catalog.rs:546`

## 015. Experimental radar placement on native ultrawide output.

Origem: `src/game_settings.rs:15`

## 016. Experimental radar size, anchored at the bottom left.

Origem: `src/game_settings.rs:16`

## 017. Experimental, game build 1.0.2.1 only. Off: no dark vignette when aiming or moving fast; the exposure then stays as it is too.

Origem: `src/kovak_catalog.rs:612`, `src/shadder_catalog.rs:612`, `src/sherex_catalog.rs:612`

## 018. Experimental, partial: if square blocks show, turn it back on. Off: the top, bottom and sides are not darkened.

Origem: `src/kovak_catalog.rs:622`, `src/shadder_catalog.rs:622`, `src/sherex_catalog.rs:622`

## 019. Experimental. Off: no depth-of-field blur, everything stays in focus.

Origem: `src/kovak_catalog.rs:566`, `src/shadder_catalog.rs:566`, `src/sherex_catalog.rs:566`

## 020. Experimental. Off: skips heat shimmer distortion while keeping sky and atmosphere intact.

Origem: `src/kovak_catalog.rs:632`, `src/shadder_catalog.rs:632`, `src/sherex_catalog.rs:632`

## 021. Experimental. Off: the corners of the picture are not darkened (the final pass runs a little slower).

Origem: `src/kovak_catalog.rs:602`, `src/shadder_catalog.rs:602`, `src/sherex_catalog.rs:602`

## 022. Folder for the compiled pipeline cache only, for example on another drive. Leave empty for the default (pipelines under the cache folder). Moving it does not move existing files.

Origem: `src/game_settings.rs:129`

## 023. Frames a second the title aims for: the frame interval it asks for and the least step of its game clock.

Origem: `src/game_settings.rs:27`, `src/jaxe_catalog.rs:320`, `src/kovak_catalog.rs:434`, `src/minixs_catalog.rs:302`, `src/shadder_catalog.rs:434`, `src/sherex_catalog.rs:434`

## 024. Game Default (TAAU) uses the game's upscaler. At 1920x1080 it renders at 1280x720. Select DLSS, FSR or XeSS to change the render scale.

Origem: `src/kovak_catalog.rs:447`, `src/shadder_catalog.rs:447`, `src/sherex_catalog.rs:447`

## 025. HDR10 output (BT.2020 PQ). Requires Windows HDR turned on for your display; falls back cleanly to SDR otherwise.

Origem: `src/kovak_catalog.rs:424`, `src/shadder_catalog.rs:424`, `src/sherex_catalog.rs:424`

## 026. Height of the water reflection.

Origem: `src/game_settings.rs:117`

## 027. Highest texture quality of people's props.

Origem: `src/game_settings.rs:92`

## 028. Highest texture quality of people.

Origem: `src/game_settings.rs:91`

## 029. Highest texture quality of vehicles.

Origem: `src/game_settings.rs:111`

## 030. Highest texture quality of weapons.

Origem: `src/game_settings.rs:122`

## 031. Horizontal field of view in a vehicle in first person. Supported game build 1.0.2.1; default keeps the title's own value.

Origem: `src/game_settings.rs:24`

## 032. Horizontal field of view in a vehicle in third person. Supported game build 1.0.2.1; default keeps the title's own value.

Origem: `src/game_settings.rs:22`

## 033. Horizontal field of view while on foot in first person. Supported game build 1.0.2.1; default keeps the title's own value.

Origem: `src/game_settings.rs:23`

## 034. Horizontal field of view while on foot in third person. Supported game build 1.0.2.1; default keeps the title's own value.

Origem: `src/game_settings.rs:21`

## 035. Keeps warmed graphics pipelines in system RAM to reduce first-use hitches. Enable only with 64 GB or more of RAM. Restart to apply. The LARP_KEEP_GRAPHICS_PIPELINES variable wins over this file.

Origem: `src/game_settings.rs:128`

## 036. Lets the title run work on its asynchronous compute queue.

Origem: `src/game_settings.rs:61`

## 037. Lets the title use its transfer queues.

Origem: `src/game_settings.rs:106`

## 038. Live brightness offset in EV for the finished picture (-2.0 to +2.0 EV). Works immediately without restarting.

Origem: `src/game_settings.rs:31`, `src/jaxe_catalog.rs:407`, `src/minixs_catalog.rs:372`

## 039. Long shadows.

Origem: `src/game_settings.rs:101`

## 040. Longest blur, the limit of the motion blur's length (the title's default is 16).

Origem: `src/game_settings.rs:43`, `src/jaxe_catalog.rs:586`, `src/kovak_catalog.rs:717`, `src/minixs_catalog.rs:525`, `src/shadder_catalog.rs:717`, `src/sherex_catalog.rs:717`

## 041. Memory budget of hair on the card.

Origem: `src/game_settings.rs:71`

## 042. Multisampling of the map.

Origem: `src/game_settings.rs:124`

## 043. Native uses DLAA with DLSS. Series S supports up to 2560x1440 (experimental). At 1920x1080, Quality renders at 1280x720.

Origem: `src/kovak_catalog.rs:457`, `src/shadder_catalog.rs:457`, `src/sherex_catalog.rs:457`

## 044. One picture generated between each two of the title's: Intel XeSS 2x or AMD FSR 3.1 2x, or off. Smoother motion from about 40 real fps. XeSS switches live when the launcher started it; FSR always does.

Origem: `src/jaxe_catalog.rs:487`

## 045. Opt-in NVIDIA CPU-visible VRAM for supported GPUs with Resizable BAR. Off by default; takes effect on next start.

Origem: `src/game_settings.rs:20`

## 046. Opt-in NVIDIA NVAPI CPU-visible VRAM for NVIDIA GPUs with Resizable BAR / expanded BAR1 (> 256 MiB) when D3D12 GPU_UPLOAD is unavailable (e.g. RTX 20 Turing or Windows 10 / pre-24H2 RTX 30/40/50). Off by default; takes effect on next start.

Origem: `src/minixs_catalog.rs:436`

## 047. Output size the title renders at: its window, its back buffers and the targets sized from the output (the render size is a part of it).

Origem: `src/game_settings.rs:26`, `src/jaxe_catalog.rs:273`, `src/kovak_catalog.rs:382`, `src/minixs_catalog.rs:268`, `src/shadder_catalog.rs:382`, `src/sherex_catalog.rs:382`

## 048. Peak brightness reported to the title for HDR tone mapping. Uses the display's own value when default is selected; takes effect on next start.

Origem: `src/game_settings.rs:19`

## 049. Pictures generated between the title's frames (2x, 3x, 4x, 5x, 6x or 8x; FSR makes one). Needs DLSS or FSR upscaling. The project decides which values it runs.

Origem: `src/game_settings.rs:33`

## 050. Pictures generated between the title's frames: one, two or three to each (2x to 4x; FSR and DittoSR make one). Needs DLSS, FSR or DittoSR upscaling.

Origem: `src/minixs_catalog.rs:396`

## 051. Pictures generated between the title's frames: one, two or three to each (2x to 4x; FSR is 2x; XeSS is 2x on NVIDIA/AMD and up to 4x on Intel Arc). Needs DLSS, FSR or XeSS upscaling.

Origem: `src/kovak_catalog.rs:516`, `src/shadder_catalog.rs:516`

## 052. Pictures generated between the title's frames: one, two or three to each (2x to 4x; FSR makes 2x, 3x and 4x with frames the layer makes from the motion vectors; XeSS is 2x on NVIDIA/AMD and up to 4x on Intel Arc). Needs DLSS, FSR or XeSS upscaling.

Origem: `src/sherex_catalog.rs:516`

## 053. Pictures generated between the title's frames: one, two or three to each (2x to 4x; FSR makes one). Needs DLSS or FSR upscaling.

Origem: `src/jaxe_catalog.rs:467`

## 054. Quality of decals.

Origem: `src/game_settings.rs:65`

## 055. Quality of deep surfaces (snow, mud, sand that deforms).

Origem: `src/game_settings.rs:67`

## 056. Quality of fur.

Origem: `src/game_settings.rs:69`

## 057. Quality of grass shadows.

Origem: `src/game_settings.rs:100`

## 058. Quality of imposters (flat stand-ins for distant objects).

Origem: `src/game_settings.rs:109`

## 059. Quality of light through thin surfaces (leaves, cloth).

Origem: `src/game_settings.rs:62`

## 060. Quality of mirror reflections.

Origem: `src/game_settings.rs:53`

## 061. Quality of parallax occlusion mapping.

Origem: `src/game_settings.rs:93`

## 062. Quality of particles.

Origem: `src/game_settings.rs:54`

## 063. Quality of reflections.

Origem: `src/game_settings.rs:55`

## 064. Quality of shadows of see-through surfaces.

Origem: `src/game_settings.rs:98`

## 065. Quality of subsurface scattering (skin and the like).

Origem: `src/game_settings.rs:56`

## 066. Quality of texture streaming.

Origem: `src/game_settings.rs:89`

## 067. Quality of the global illumination.

Origem: `src/game_settings.rs:49`

## 068. Quality of the hair simulation.

Origem: `src/game_settings.rs:72`

## 069. Quality of the lighting of volumetric effects.

Origem: `src/game_settings.rs:113`

## 070. Quality of the lighting of water.

Origem: `src/game_settings.rs:115`

## 071. Quality of the lighting.

Origem: `src/game_settings.rs:51`

## 072. Quality of the ray-tracing structures.

Origem: `src/game_settings.rs:63`

## 073. Quality of the shadows of local lights.

Origem: `src/game_settings.rs:52`

## 074. Quality of the sun's screen-space shadows.

Origem: `src/game_settings.rs:68`

## 075. Quality of the sun's shadows.

Origem: `src/game_settings.rs:48`

## 076. Quality of the time-of-day effects.

Origem: `src/game_settings.rs:126`

## 077. Quality of the water simulation.

Origem: `src/game_settings.rs:119`

## 078. Quality of the water surface wave simulation.

Origem: `src/game_settings.rs:120`

## 079. Quality of the world height-map shadows.

Origem: `src/game_settings.rs:123`

## 080. Quality of trees.

Origem: `src/game_settings.rs:107`

## 081. Quality of volumetric effects (fog, light shafts).

Origem: `src/game_settings.rs:59`

## 082. Quality of water.

Origem: `src/game_settings.rs:60`

## 083. Ray marching of volumetric effects at an unclamped resolution.

Origem: `src/game_settings.rs:114`

## 084. Ray-traced shadows of distant lights.

Origem: `src/game_settings.rs:96`

## 085. Ray-traced shadows of local lights.

Origem: `src/game_settings.rs:95`

## 086. Ray-traced shadows of moving objects.

Origem: `src/game_settings.rs:97`

## 087. Ray-traced shadows of the sun.

Origem: `src/game_settings.rs:94`

## 088. Render size while DLSS or FSR upscales, each side as a part of the output's: native 1 (the upscaler only smooths edges: FSR native AA, DLAA), quality 0.667, balanced 0.58, performance 0.5, ultra performance 0.333, to the nearest multiple of 16 pixels.

Origem: `src/game_settings.rs:29`

## 089. Render size while DLSS, FSR or DittoSR upscales, each side as a part of the output's: native 1 (anti-aliasing alone), ultra quality 0.77, quality 0.667, balanced 0.58, performance 0.5, ultra performance 0.333, to the nearest multiple of 16 pixels.

Origem: `src/minixs_catalog.rs:333`

## 090. Render size while the upscaler works, each side as a part of the output's: native 1.0 (anti-aliasing only), ultra quality 0.77, quality 0.667, balanced 0.58, performance 0.5, ultra performance 0.333, to the nearest multiple of 16 pixels.

Origem: `src/jaxe_catalog.rs:357`

## 091. Resize the F9 performance overlay and its text. Large sizes shrink to fit the screen.

Origem: `src/kovak_catalog.rs:769`, `src/shadder_catalog.rs:769`, `src/sherex_catalog.rs:769`

## 092. Resolution of decoration textures, as a power-of-two shift down.

Origem: `src/game_settings.rs:66`

## 093. Resolution of lens flares, as a power-of-two division of the screen.

Origem: `src/game_settings.rs:90`

## 094. Samples of the screen-space reflection and occlusion.

Origem: `src/game_settings.rs:105`

## 095. Scales ambient pedestrian and scenario spawn density live (0% to 150%) to cut CPU AI and draw load (1.0.2.1).

Origem: `src/kovak_catalog.rs:652`, `src/shadder_catalog.rs:652`, `src/sherex_catalog.rs:652`

## 096. Scales object and grass detail distances and raises small-object culling below 100% to cut CPU draw calls live.

Origem: `src/kovak_catalog.rs:642`, `src/shadder_catalog.rs:642`, `src/sherex_catalog.rs:642`

## 097. Scales road and parked vehicle spawn density live (0% to 150%) to cut CPU simulation and draw load (1.0.2.1).

Origem: `src/kovak_catalog.rs:662`, `src/shadder_catalog.rs:662`, `src/sherex_catalog.rs:662`

## 098. Screen-space reflections on water.

Origem: `src/game_settings.rs:118`

## 099. Shadows of particles.

Origem: `src/game_settings.rs:102`

## 100. Sharpening filter used with DLSS: AMD RCAS (anti-ringing + denoise, default) or AMD CAS (contrast-adaptive micro-contrast). Switches live.

Origem: `src/kovak_catalog.rs:496`, `src/shadder_catalog.rs:496`, `src/sherex_catalog.rs:496`

## 101. Sharpening of the upscaled picture: FSR's own under FSR, NVIDIA Image Scaling's under DLSS, none with the title's own upscaler. DittoSR sharpens by its own dittosr.ini (sharpness). The title's own sharpening never runs with an upscaler.

Origem: `src/minixs_catalog.rs:350`

## 102. Sharpening of the upscaled picture: FSR's own under FSR, NVIDIA Image Scaling's under DLSS, none with the title's own upscaler. The title's own sharpening never runs with an upscaler.

Origem: `src/game_settings.rs:30`, `src/jaxe_catalog.rs:385`

## 103. Sharpening strength for the upscaled picture (off to 1.0): runs AMD RCAS or CAS under DLSS, FSR's own RCAS under FSR, none with the title's own upscaler.

Origem: `src/kovak_catalog.rs:474`, `src/shadder_catalog.rs:474`, `src/sherex_catalog.rs:474`

## 104. Size under which small objects are not drawn.

Origem: `src/game_settings.rs:87`

## 105. Soft shadows.

Origem: `src/game_settings.rs:103`

## 106. Streamed textures one or two levels coarser than the title asks for, at every distance: each level down takes about three quarters off the nearest textures' memory on the card. For a card whose memory fills (the VRAM row of the F3 panel).

Origem: `src/jaxe_catalog.rs:507`

## 107. Streamed textures one or two levels coarser than the title asks for, at every distance: each level down takes about three quarters off the nearest textures' memory on the card. For a card whose memory fills (the VRAM row of the panel, F3).

Origem: `src/minixs_catalog.rs:426`

## 108. Streamed textures one or two levels coarser than the title asks for, at every distance: each level down takes about three quarters off the nearest textures' memory on the card. For a card whose memory fills (the VRAM row of the panel, F9).

Origem: `src/game_settings.rs:37`, `src/kovak_catalog.rs:556`, `src/shadder_catalog.rs:556`, `src/sherex_catalog.rs:556`

## 109. Strength of the motion blur, a factor on its length (the title's default is 1).

Origem: `src/game_settings.rs:44`, `src/jaxe_catalog.rs:605`, `src/kovak_catalog.rs:729`, `src/minixs_catalog.rs:537`, `src/shadder_catalog.rs:729`, `src/sherex_catalog.rs:729`

## 110. Switches to the character's view on foot and while driving. F7 also toggles it. Game build 1.0.2.1 only.

Origem: `src/kovak_catalog.rs:576`, `src/shadder_catalog.rs:576`, `src/sherex_catalog.rs:576`

## 111. Tessellation level.

Origem: `src/game_settings.rs:57`

## 112. Tessellation of trees.

Origem: `src/game_settings.rs:108`

## 113. Tessellation of water.

Origem: `src/game_settings.rs:121`

## 114. Texture detail distance scale, all textures.

Origem: `src/game_settings.rs:74`

## 115. Texture detail distance scale, buildings.

Origem: `src/game_settings.rs:78`

## 116. Texture detail distance scale, distant models.

Origem: `src/game_settings.rs:82`

## 117. Texture detail distance scale, far models, level 1.

Origem: `src/game_settings.rs:83`

## 118. Texture detail distance scale, far models, level 2.

Origem: `src/game_settings.rs:84`

## 119. Texture detail distance scale, far models, level 3.

Origem: `src/game_settings.rs:85`

## 120. Texture detail distance scale, far models, level 4.

Origem: `src/game_settings.rs:86`

## 121. Texture detail distance scale, high-detail materials.

Origem: `src/game_settings.rs:75`

## 122. Texture detail distance scale, high-detail models without a parent.

Origem: `src/game_settings.rs:81`

## 123. Texture detail distance scale, high-detail models.

Origem: `src/game_settings.rs:80`

## 124. Texture detail distance scale, low-detail materials.

Origem: `src/game_settings.rs:77`

## 125. Texture detail distance scale, medium-detail materials.

Origem: `src/game_settings.rs:76`

## 126. Texture detail distance scale, objects.

Origem: `src/game_settings.rs:79`

## 127. Texture detail upgrades the streamer makes a frame at most.

Origem: `src/game_settings.rs:88`

## 128. Texture level bias added by hand (below 0 sharper, above 0 blurrier).

Origem: `src/game_settings.rs:127`

## 129. Texture quality; no reader of it was found.

Origem: `src/game_settings.rs:58`

## 130. The driver starts each frame as late as the card can take it, so the pad's moves show sooner. AMD cards; it pauses while XeSS frame generation runs.

Origem: `src/jaxe_catalog.rs:457`

## 131. The driver starts each frame's game tick as late as the card can take the frame, so what the pad does shows sooner. AMD cards. Off by itself while frame generation runs.

Origem: `src/game_settings.rs:36`

## 132. The driver starts each frame's game tick as late as the card can take the frame, so what the pad does shows sooner. Boost also holds the card at its highest clock. NVIDIA cards.

Origem: `src/game_settings.rs:35`, `src/jaxe_catalog.rs:497`, `src/kovak_catalog.rs:536`, `src/minixs_catalog.rs:416`, `src/shadder_catalog.rs:536`, `src/sherex_catalog.rs:536`

## 133. The mouse turns the camera 1:1 and keys come from bindings.ini (Darner's format). Click into the window to capture the mouse; F6 lets it go; [ and ] change the sensitivity. Off: the mouse turns the right stick as before.

Origem: `src/game_settings.rs:39`

## 134. The picture's gamma, 2.4 at the title's default of 15 (gamma x 0.0533 + 1.6).

Origem: `src/game_settings.rs:45`, `src/jaxe_catalog.rs:622`, `src/kovak_catalog.rs:739`, `src/minixs_catalog.rs:547`, `src/shadder_catalog.rs:739`, `src/sherex_catalog.rs:739`

## 135. The title's graphics preset number; no reader of it was found.

Origem: `src/game_settings.rs:50`

## 136. The title's motion blur.

Origem: `src/game_settings.rs:42`, `src/jaxe_catalog.rs:575`, `src/kovak_catalog.rs:706`, `src/minixs_catalog.rs:514`, `src/shadder_catalog.rs:706`, `src/sherex_catalog.rs:706`

## 137. The title's own render size as a part of the output size; while DLSS or FSR upscales its size is used instead.

Origem: `src/game_settings.rs:40`, `src/jaxe_catalog.rs:541`, `src/kovak_catalog.rs:672`, `src/minixs_catalog.rs:480`, `src/shadder_catalog.rs:672`, `src/sherex_catalog.rs:672`

## 138. The title's temporal anti-aliasing: 0 turns it off, above 0 on (1 is the title's default).

Origem: `src/jaxe_catalog.rs:564`, `src/kovak_catalog.rs:695`, `src/shadder_catalog.rs:695`, `src/sherex_catalog.rs:695`

## 139. The title's temporal anti-aliasing: 0 turns it off, above 0 on (1 is the title's default; automatically 0 when DLSS, FSR, or DittoSR is active unless overridden here or by LARP_KEEP_GAME_TAA=1).

Origem: `src/game_settings.rs:41`

## 140. The title's temporal anti-aliasing: 0 turns it off, above 0 on. Under DLSS, FSR and DittoSR the title already runs its FidelityFX path instead of its own TAA2 pass, so leave it at default (the title's own value).

Origem: `src/minixs_catalog.rs:503`

## 141. The view from the character's eyes, on foot and driving (the title has it, no control of its reaches it). F7 switches it too. Game build 1.0.2.1 only.

Origem: `src/game_settings.rs:38`, `src/jaxe_catalog.rs:521`

## 142. The view from the character's eyes, on foot and driving (the title has it, no control of its reaches it). F7 switches it too. Supported console build only.

Origem: `src/minixs_catalog.rs:446`

## 143. The window as a borderless one over its whole monitor (on), or a window with its frame (off). Alt+Enter switches too.

Origem: `src/game_settings.rs:32`, `src/jaxe_catalog.rs:431`

## 144. Tinted shadows of see-through surfaces.

Origem: `src/game_settings.rs:99`

## 145. Ultrawide output (wider picture with its field of view and HUD, VI-Ultrawide's patches built into jaxe): the monitor's, a size, or off for 16:9.

Origem: `src/jaxe_catalog.rs:301`

## 146. Use DLSS to denoise ray-traced reflections and shadows. Requires nvngx_dlssd.dll. The title's spatial filters are configured at startup.

Origem: `src/kovak_catalog.rs:506`, `src/shadder_catalog.rs:506`, `src/sherex_catalog.rs:506`

## 147. Uses the title's HDR10 output when Windows HDR is enabled. Takes effect on the next start.

Origem: `src/game_settings.rs:17`

## 148. Variable-rate shading.

Origem: `src/game_settings.rs:125`

## 149. Vehicles in high detail at once.

Origem: `src/game_settings.rs:112`

## 150. What generates the pictures between the title's frames: NVIDIA DLSS frame generation (Streamline; RTX 40/50 or MFG-Unlocker), AMD FSR (2x on any card), or Intel XeSS (2x on NVIDIA/AMD, 2x-4x on Intel Arc; libxess_fg.dll + libxell.dll in xess\ beside kovak.exe; takes effect on restart).

Origem: `src/kovak_catalog.rs:526`

## 151. What generates the pictures between the title's frames: NVIDIA DLSS frame generation (Streamline; RTX 40/50 or MFG-Unlocker), AMD FSR (2x on any card), or Intel XeSS (2x on NVIDIA/AMD, 2x-4x on Intel Arc; libxess_fg.dll + libxell.dll in xess\ beside vodka.exe; takes effect on restart).

Origem: `src/shadder_catalog.rs:526`

## 152. What generates the pictures between the title's frames: NVIDIA DLSS frame generation (Streamline; RTX 40/50 or MFG-Unlocker), AMD FSR (2x on any card; 3x and 4x with frames the layer makes), or Intel XeSS (2x on NVIDIA/AMD, 2x-4x on Intel Arc; libxess_fg.dll + libxell.dll in xess\ beside vodka.exe; takes effect on restart).

Origem: `src/sherex_catalog.rs:526`

## 153. What generates the pictures between the title's frames: NVIDIA DLSS frame generation, AMD FSR's, MVFG, the layer's own (any card, up to 4x), or DittoSR's (its ini's frame_gen=1). Each works with each upscaler.

Origem: `src/minixs_catalog.rs:406`

## 154. What generates the pictures between the title's frames: NVIDIA DLSS frame generation, or AMD FSR's. Either works with either upscaler.

Origem: `src/game_settings.rs:34`, `src/jaxe_catalog.rs:477`

## 155. What upscales the picture: NVIDIA DLSS, AMD FSR (FSR 4 on the AMD cards that have it, else FSR 3.1) or DittoSR (its folder dittosr beside larp.exe, or LARP_DITTOSR_PATH), in place of the title's own, which renders at two thirds of the output size (off).

Origem: `src/minixs_catalog.rs:323`

## 156. What upscales the picture: NVIDIA DLSS, or AMD FSR (FSR 4 on the AMD cards that have it, else FSR 3.1), in place of the title's own, which renders at two thirds of the output size (off).

Origem: `src/game_settings.rs:28`, `src/jaxe_catalog.rs:347`

## 157. Which AMD FSR upscales: FSR 3.1 (analytical, any card) or FSR 4.1 (machine learning), or off (the game's own upscaler). Default: as the launcher started it, the newest FSR the driver offers.

Origem: `src/jaxe_catalog.rs:374`

## 158. Width of the water reflection.

Origem: `src/game_settings.rs:116`
