//! Catálogo base de opções do settings.ini. Opções experimentais específicas de LarpCity
//! são filtradas por port em settings_page.rs antes de serem exibidas ou exportadas.
//! `section` é a seção onde o jogo grava a opção. O valor `default` é sempre aceito (usa o padrão do título).

pub struct GameSetting {
    pub key: &'static str,
    pub section: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub choices: &'static [&'static str],
}

impl GameSetting {
    pub(crate) fn for_project(&self, project: crate::ProjectKind) -> &'static [&'static str] {
        if self.key == "frame_generator" && crate::xess::supported(crate::port_manager::native_card(project)) {
            &["dlss", "fsr", "xess"]
        } else { self.choices }
    }
}

pub static GAME_SETTINGS: &[GameSetting] = &[
    // Display/HUD options confirmed against the current LarpCity settings catalog.
    GameSetting { key: "hud_placement", section: "picture", label: "HUD placement", about: "Experimental radar placement on native ultrawide output.", choices: &["centered", "screen edges"] },
    GameSetting { key: "hud_scale", section: "picture", label: "HUD scale", about: "Experimental radar size, anchored at the bottom left.", choices: &["50%", "75%", "100%", "125%", "150%"] },
    GameSetting { key: "hdr", section: "picture", label: "HDR10 output", about: "Uses the title's HDR10 output when Windows HDR is enabled. Takes effect on the next start.", choices: &["off", "on"] },
    GameSetting { key: "hdr_paper_white", section: "picture", label: "HDR paper white (nits)", about: "Brightness of SDR elements such as the HUD and menus on an HDR10 display. Applies immediately.", choices: &["80", "100", "120", "150", "203", "250", "300", "400", "500"] },
    GameSetting { key: "hdr_peak_nits", section: "picture", label: "HDR peak brightness (nits)", about: "Peak brightness reported to the title for HDR tone mapping. Uses the display's own value when default is selected; takes effect on next start.", choices: &["400", "600", "800", "1000", "1500", "2000", "4000"] },
    GameSetting { key: "nvapi_cvv", section: "picture", label: "NVAPI CPU-visible VRAM (CVV)", about: "Opt-in NVIDIA CPU-visible VRAM for supported GPUs with Resizable BAR. Off by default; takes effect on next start.", choices: &["off", "on"] },
    GameSetting { key: "fov_third_on_foot", section: "picture", label: "FOV: third person, on foot", about: "Horizontal field of view while on foot in third person. Supported game build 1.0.2.1; default keeps the title's own value.", choices: &["80", "85", "90", "95", "100", "105", "110", "115", "120"] },
    GameSetting { key: "fov_third_vehicle", section: "picture", label: "FOV: third person, vehicle", about: "Horizontal field of view in a vehicle in third person. Supported game build 1.0.2.1; default keeps the title's own value.", choices: &["80", "85", "90", "95", "100", "105", "110", "115", "120"] },
    GameSetting { key: "fov_first_on_foot", section: "picture", label: "FOV: first person, on foot", about: "Horizontal field of view while on foot in first person. Supported game build 1.0.2.1; default keeps the title's own value.", choices: &["80", "85", "90", "95", "100", "105", "110", "115", "120"] },
    GameSetting { key: "fov_first_vehicle", section: "picture", label: "FOV: first person, vehicle", about: "Horizontal field of view in a vehicle in first person. Supported game build 1.0.2.1; default keeps the title's own value.", choices: &["80", "85", "90", "95", "100", "105", "110", "115", "120"] },
    GameSetting { key: "language", section: "picture", label: "Language", about: "Display language for the menu, performance overlay and advisor. Takes effect immediately.", choices: &["en", "de", "fr", "pl", "tr", "zh-CN", "zh-TW"] },
    GameSetting { key: "resolution", section: "picture", label: "Resolution", about: "Output size the title renders at: its window, its back buffers and the targets sized from the output (the render size is a part of it).", choices: &["3840x2160", "5120x1440", "3840x1600", "3440x1440", "2560x1440", "2560x1080", "1920x1080", "1664x936", "1280x720"] },
    GameSetting { key: "frame_rate", section: "picture", label: "Frame-rate cap", about: "Frames a second the title aims for: the frame interval it asks for and the least step of its game clock.", choices: &["30", "40", "60", "120"] },
    GameSetting { key: "upscaler", section: "picture", label: "Upscaler", about: "What upscales the picture: NVIDIA DLSS, or AMD FSR (FSR 4 on the AMD cards that have it, else FSR 3.1), in place of the title's own, which renders at two thirds of the output size (off).", choices: &["off", "dlss", "fsr", "dittosr"] },
    GameSetting { key: "upscaler_mode", section: "picture", label: "Upscaler mode", about: "Render size while DLSS or FSR upscales, each side as a part of the output's: native 1 (the upscaler only smooths edges: FSR native AA, DLAA), quality 0.667, balanced 0.58, performance 0.5, ultra performance 0.333, to the nearest multiple of 16 pixels.", choices: &["native", "ultra quality", "quality", "balanced", "performance", "ultra performance"] },
    GameSetting { key: "upscaler_sharpening", section: "picture", label: "Upscaler sharpening", about: "Sharpening of the upscaled picture: FSR's own under FSR, NVIDIA Image Scaling's under DLSS, none with the title's own upscaler. The title's own sharpening never runs with an upscaler.", choices: &["off", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1"] },
    GameSetting { key: "exposure", section: "picture", label: "Exposure (EV)", about: "Live brightness offset in EV for the finished picture (-2.0 to +2.0 EV). Works immediately without restarting.", choices: &["-2.0", "-1.5", "-1.0", "-0.75", "-0.5", "-0.25", "0.0", "+0.25", "+0.5", "+0.75", "+1.0", "+1.5", "+2.0"] },
    GameSetting { key: "borderless", section: "picture", label: "Borderless fullscreen", about: "The window as a borderless one over its whole monitor (on), or a window with its frame (off). Alt+Enter switches too.", choices: &["off", "on"] },
    GameSetting { key: "frame_generation", section: "picture", label: "Frame generation", about: "Pictures generated between the title's frames (2x, 3x, 4x, 5x, 6x or 8x; FSR makes one). Needs DLSS or FSR upscaling. The project decides which values it runs.", choices: &["off", "2x", "3x", "4x", "5x", "6x", "8x"] },
    GameSetting { key: "frame_generator", section: "picture", label: "Frame generator", about: "What generates the pictures between the title's frames: NVIDIA DLSS frame generation, or AMD FSR's. Either works with either upscaler.", choices: &["dlss", "fsr", "mvfg", "ditto"] },
    GameSetting { key: "reflex", section: "picture", label: "NVIDIA Reflex", about: "The driver starts each frame's game tick as late as the card can take the frame, so what the pad does shows sooner. Boost also holds the card at its highest clock. NVIDIA cards.", choices: &["off", "on", "boost"] },
    GameSetting { key: "antilag2", section: "picture", label: "AMD Anti-Lag 2", about: "The driver starts each frame's game tick as late as the card can take the frame, so what the pad does shows sooner. AMD cards. Off by itself while frame generation runs.", choices: &["off", "on"] },
    GameSetting { key: "texture_detail", section: "picture", label: "Texture detail", about: "Streamed textures one or two levels coarser than the title asks for, at every distance: each level down takes about three quarters off the nearest textures' memory on the card. For a card whose memory fills (the VRAM row of the panel, F9).", choices: &["full", "1 level down", "2 levels down"] },
    GameSetting { key: "first_person", section: "picture", label: "First-person view", about: "The view from the character's eyes, on foot and driving (the title has it, no control of its reaches it). F7 switches it too. Game build 1.0.2.1 only.", choices: &["off", "on"] },
    GameSetting { key: "darner_mouse", section: "picture", label: "Mouse and keyboard (Darner)", about: "The mouse turns the camera 1:1 and keys come from bindings.ini (Darner's format). Click into the window to capture the mouse; F6 lets it go; [ and ] change the sensitivity. Off: the mouse turns the right stick as before.", choices: &["off", "on"] },
    GameSetting { key: "scaling_mode", section: "picture", label: "Render scale (title's)", about: "The title's own render size as a part of the output size; while DLSS or FSR upscales its size is used instead.", choices: &["1/1", "1/2", "2/3", "3/4", "4/5", "5/6", "7/8", "9/10", "11/12", "14/15", "29/30"] },
    GameSetting { key: "taa", section: "picture", label: "Temporal anti-aliasing", about: "The title's temporal anti-aliasing: 0 turns it off, above 0 on (1 is the title's default; automatically 0 when DLSS, FSR, or DittoSR is active unless overridden here or by LARP_KEEP_GAME_TAA=1).", choices: &["0", "1", "2"] },
    GameSetting { key: "motion_blur", section: "picture", label: "Motion blur", about: "The title's motion blur.", choices: &["off", "on"] },
    GameSetting { key: "motion_blur_limit", section: "picture", label: "Motion blur limit", about: "Longest blur, the limit of the motion blur's length (the title's default is 16).", choices: &["4", "8", "12", "16", "24", "32"] },
    GameSetting { key: "motion_blur_scale", section: "picture", label: "Motion blur scale", about: "Strength of the motion blur, a factor on its length (the title's default is 1).", choices: &["0.25", "0.5", "0.75", "1", "1.5", "2"] },
    GameSetting { key: "gamma", section: "picture", label: "Gamma", about: "The picture's gamma, 2.4 at the title's default of 15 (gamma x 0.0533 + 1.6).", choices: &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30"] },
    GameSetting { key: "sync_interval", section: "picture", label: "Sync interval", about: "Display refreshes a frame; it sets the frame rate only while the frame-rate cap is 0.", choices: &["1", "2", "3", "4"] },
    GameSetting { key: "desired_fps", section: "untested", label: "Desired frame rate", about: "A frame rate the title keeps beside the cap; no reader of it was found.", choices: &["30", "40", "60"] },
    GameSetting { key: "directional_shadow_quality", section: "untested", label: "Sun shadow quality", about: "Quality of the sun's shadows.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "global_illumination_quality", section: "untested", label: "Global illumination quality", about: "Quality of the global illumination.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "graphics_quality_preset", section: "untested", label: "Graphics quality preset", about: "The title's graphics preset number; no reader of it was found.", choices: &["0", "1", "2", "3"] },
    GameSetting { key: "lighting_quality", section: "untested", label: "Lighting quality", about: "Quality of the lighting.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "local_shadow_quality", section: "untested", label: "Local shadow quality", about: "Quality of the shadows of local lights.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "mirror_quality", section: "untested", label: "Mirror quality", about: "Quality of mirror reflections.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "particle_quality", section: "untested", label: "Particle quality", about: "Quality of particles.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "reflection_quality", section: "untested", label: "Reflection quality", about: "Quality of reflections.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "subsurface_scatter_quality", section: "untested", label: "Subsurface scattering", about: "Quality of subsurface scattering (skin and the like).", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "tessellation", section: "untested", label: "Tessellation", about: "Tessellation level.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "texture_quality", section: "untested", label: "Texture quality", about: "Texture quality; no reader of it was found.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "volumetrics_quality", section: "untested", label: "Volumetrics quality", about: "Quality of volumetric effects (fog, light shafts).", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "water_quality", section: "untested", label: "Water quality", about: "Quality of water.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "async_compute_enabled", section: "untested", label: "Asynchronous compute", about: "Lets the title run work on its asynchronous compute queue.", choices: &["off", "on"] },
    GameSetting { key: "alpha_transmission", section: "untested", label: "Light through thin surfaces", about: "Quality of light through thin surfaces (leaves, cloth).", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "bvh_quality", section: "untested", label: "Ray-tracing structure quality", about: "Quality of the ray-tracing structures.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "damage_models_enabled", section: "untested", label: "Damage models", about: "Damage models of vehicles and objects.", choices: &["off", "on"] },
    GameSetting { key: "decal_quality", section: "untested", label: "Decal quality", about: "Quality of decals.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "decoration_resolution_shift", section: "untested", label: "Decoration texture shift", about: "Resolution of decoration textures, as a power-of-two shift down.", choices: &["0", "1", "2", "3"] },
    GameSetting { key: "deepsurface_quality", section: "untested", label: "Deep surface quality", about: "Quality of deep surfaces (snow, mud, sand that deforms).", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "directional_screen_space_shadow_quality", section: "untested", label: "Sun screen-space shadows", about: "Quality of the sun's screen-space shadows.", choices: &["0", "1", "2", "3"] },
    GameSetting { key: "fur_display_quality", section: "untested", label: "Fur display quality", about: "Quality of fur.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "grass_lod", section: "untested", label: "Grass detail distance", about: "Distance scale of grass detail.", choices: &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"] },
    GameSetting { key: "hair_gpu_memory_budget", section: "untested", label: "Hair memory budget", about: "Memory budget of hair on the card.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "hair_simulation_quality", section: "untested", label: "Hair simulation quality", about: "Quality of the hair simulation.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "lod_scale", section: "untested", label: "Object detail distance", about: "Distance scale of object detail.", choices: &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"] },
    GameSetting { key: "tex_lod_scale_global", section: "untested", label: "Texture distance, all", about: "Texture detail distance scale, all textures.", choices: &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"] },
    GameSetting { key: "tex_lod_scale_mat_high", section: "untested", label: "Texture distance, high mat.", about: "Texture detail distance scale, high-detail materials.", choices: &["0.0625", "0.125", "0.1875", "0.25", "0.375", "0.5", "1"] },
    GameSetting { key: "tex_lod_scale_mat_med", section: "untested", label: "Texture distance, medium mat.", about: "Texture detail distance scale, medium-detail materials.", choices: &["0.125", "0.25", "0.375", "0.5", "0.75", "1", "2"] },
    GameSetting { key: "tex_lod_scale_mat_low", section: "untested", label: "Texture distance, low mat.", about: "Texture detail distance scale, low-detail materials.", choices: &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"] },
    GameSetting { key: "tex_lod_scale_buildings", section: "untested", label: "Texture distance, buildings", about: "Texture detail distance scale, buildings.", choices: &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"] },
    GameSetting { key: "tex_lod_scale_objects", section: "untested", label: "Texture distance, objects", about: "Texture detail distance scale, objects.", choices: &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"] },
    GameSetting { key: "tex_lod_scale_hd", section: "untested", label: "Texture distance, HD models", about: "Texture detail distance scale, high-detail models.", choices: &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"] },
    GameSetting { key: "tex_lod_scale_orphan_hd", section: "untested", label: "Texture distance, lone HD", about: "Texture detail distance scale, high-detail models without a parent.", choices: &["0.25", "0.5", "0.75", "1", "1.5", "2", "4"] },
    GameSetting { key: "tex_lod_scale_lod", section: "untested", label: "Texture distance, distant", about: "Texture detail distance scale, distant models.", choices: &["0.5", "1", "1.5", "2", "3", "4", "8"] },
    GameSetting { key: "tex_lod_scale_slod1", section: "untested", label: "Texture distance, far 1", about: "Texture detail distance scale, far models, level 1.", choices: &["1", "2", "3", "4", "6", "8", "16"] },
    GameSetting { key: "tex_lod_scale_slod2", section: "untested", label: "Texture distance, far 2", about: "Texture detail distance scale, far models, level 2.", choices: &["2", "4", "6", "8", "12", "16", "32"] },
    GameSetting { key: "tex_lod_scale_slod3", section: "untested", label: "Texture distance, far 3", about: "Texture detail distance scale, far models, level 3.", choices: &["4", "8", "12", "16", "24", "32", "64"] },
    GameSetting { key: "tex_lod_scale_slod4", section: "untested", label: "Texture distance, far 4", about: "Texture detail distance scale, far models, level 4.", choices: &["8", "16", "24", "32", "48", "64", "128"] },
    GameSetting { key: "small_cull_threshold", section: "untested", label: "Small object cull size", about: "Size under which small objects are not drawn.", choices: &["0", "0.5", "1", "2", "4"] },
    GameSetting { key: "max_tex_upgrades_per_frame", section: "untested", label: "Texture upgrades a frame", about: "Texture detail upgrades the streamer makes a frame at most.", choices: &["1", "2", "5", "10", "20", "40"] },
    GameSetting { key: "texture_streaming_quality", section: "untested", label: "Texture streaming quality", about: "Quality of texture streaming.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "lens_flares_screen_res_div_exponent", section: "untested", label: "Lens flare resolution shift", about: "Resolution of lens flares, as a power-of-two division of the screen.", choices: &["0", "1", "2", "3", "4"] },
    GameSetting { key: "ped_max_texture_quality", section: "untested", label: "People texture limit", about: "Highest texture quality of people.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "ped_prop_max_texture_quality", section: "untested", label: "People props texture limit", about: "Highest texture quality of people's props.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "pom_quality", section: "untested", label: "Parallax occlusion quality", about: "Quality of parallax occlusion mapping.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "rt_directional_shadows", section: "untested", label: "Ray-traced sun shadows", about: "Ray-traced shadows of the sun.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "rt_local_shadows", section: "untested", label: "Ray-traced local shadows", about: "Ray-traced shadows of local lights.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "rt_lod_light_shadows", section: "untested", label: "Ray-traced distant lights", about: "Ray-traced shadows of distant lights.", choices: &["off", "on"] },
    GameSetting { key: "rt_dynamic_shadows", section: "untested", label: "Ray-traced moving shadows", about: "Ray-traced shadows of moving objects.", choices: &["off", "on"] },
    GameSetting { key: "shadow_alpha_shadow_quality", section: "untested", label: "See-through shadow quality", about: "Quality of shadows of see-through surfaces.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "shadow_alpha_tinted_shadows", section: "untested", label: "Tinted see-through shadows", about: "Tinted shadows of see-through surfaces.", choices: &["off", "on"] },
    GameSetting { key: "shadow_grass_shadows", section: "untested", label: "Grass shadows", about: "Quality of grass shadows.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "shadow_long_shadows", section: "untested", label: "Long shadows", about: "Long shadows.", choices: &["off", "on"] },
    GameSetting { key: "shadow_particle_shadows", section: "untested", label: "Particle shadows", about: "Shadows of particles.", choices: &["off", "on"] },
    GameSetting { key: "shadow_soft_shadows", section: "untested", label: "Soft shadows", about: "Soft shadows.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "sharpen_intensity", section: "untested", label: "Sharpening strength (adv.)", about: "A second sharpening strength, of the advanced part; no reader of it was found.", choices: &["0", "0.25", "0.5", "0.75", "1", "1.25", "1.5", "2"] },
    GameSetting { key: "ssro_sample_count", section: "untested", label: "Screen-space samples", about: "Samples of the screen-space reflection and occlusion.", choices: &["1", "2", "4", "8"] },
    GameSetting { key: "transfer_queues_enabled", section: "untested", label: "Transfer queues", about: "Lets the title use its transfer queues.", choices: &["off", "on"] },
    GameSetting { key: "tree_quality", section: "untested", label: "Tree quality", about: "Quality of trees.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "tree_tessellation_enabled", section: "untested", label: "Tree tessellation", about: "Tessellation of trees.", choices: &["off", "on"] },
    GameSetting { key: "imposter_quality", section: "untested", label: "Imposter quality", about: "Quality of imposters (flat stand-ins for distant objects).", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "vehicle_lod_bias", section: "untested", label: "Vehicle detail bias", about: "Detail bias of vehicles.", choices: &["-1", "-0.5", "0", "0.5", "1"] },
    GameSetting { key: "vehicle_max_texture_quality", section: "untested", label: "Vehicle texture limit", about: "Highest texture quality of vehicles.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "vehicle_hd_count", section: "untested", label: "High-detail vehicles", about: "Vehicles in high detail at once.", choices: &["0", "1", "2", "3", "4", "6", "8"] },
    GameSetting { key: "volumetrics_lighting_quality", section: "untested", label: "Volumetric lighting quality", about: "Quality of the lighting of volumetric effects.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "volumetrics_raymarch_resolution_unclamped", section: "untested", label: "Volumetric full resolution", about: "Ray marching of volumetric effects at an unclamped resolution.", choices: &["off", "on"] },
    GameSetting { key: "water_lighting_quality", section: "untested", label: "Water lighting quality", about: "Quality of the lighting of water.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "water_reflection_res_x", section: "untested", label: "Water reflection width", about: "Width of the water reflection.", choices: &["256", "512", "1024", "2048"] },
    GameSetting { key: "water_reflection_res_y", section: "untested", label: "Water reflection height", about: "Height of the water reflection.", choices: &["128", "256", "512", "1024"] },
    GameSetting { key: "water_reflection_ssr", section: "untested", label: "Water screen-space reflection", about: "Screen-space reflections on water.", choices: &["off", "on"] },
    GameSetting { key: "water_simulation_quality", section: "untested", label: "Water simulation quality", about: "Quality of the water simulation.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "water_surface_wave_sim_quality", section: "untested", label: "Water wave simulation", about: "Quality of the water surface wave simulation.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "water_tessellation_quality", section: "untested", label: "Water tessellation", about: "Tessellation of water.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "weapon_max_texture_quality", section: "untested", label: "Weapon texture limit", about: "Highest texture quality of weapons.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "world_height_shadow_quality", section: "untested", label: "Height-map shadow quality", about: "Quality of the world height-map shadows.", choices: &["0", "1", "2", "3"] },
    GameSetting { key: "map_msaa", section: "untested", label: "Map multisampling", about: "Multisampling of the map.", choices: &["off", "on"] },
    GameSetting { key: "vrs_enabled", section: "untested", label: "Variable-rate shading", about: "Variable-rate shading.", choices: &["off", "on"] },
    GameSetting { key: "timecycle_quality", section: "untested", label: "Time-of-day quality", about: "Quality of the time-of-day effects.", choices: &["low", "medium", "high", "ultra"] },
    GameSetting { key: "manual_mip_bias", section: "untested", label: "Texture level bias", about: "Texture level bias added by hand (below 0 sharper, above 0 blurrier).", choices: &["-2", "-1", "-0.5", "0", "0.5", "1"] },
    GameSetting { key: "keep_graphics_pipelines", section: "layer", label: "Keep graphics pipelines", about: "Keeps warmed graphics pipelines in system RAM to reduce first-use hitches. Enable only with 64 GB or more of RAM. Restart to apply. The LARP_KEEP_GRAPHICS_PIPELINES variable wins over this file.", choices: &["off", "on"] },
    GameSetting { key: "pipeline_cache_dir", section: "layer", label: "Pipeline cache folder", about: "Folder for the compiled pipeline cache only, for example on another drive. Leave empty for the default (pipelines under the cache folder). Moving it does not move existing files.", choices: &[] },
];

pub fn lookup(key: &str) -> Option<&'static GameSetting> {
    GAME_SETTINGS.iter().find(|s| s.key == key)
}


#[cfg(test)]
mod documented_larp_setting_tests {
    use super::lookup;

    #[test]
    fn missing_screenshot_settings_are_typed_as_known_choices() {
        for key in [
            "hdr", "hdr_paper_white", "hdr_peak_nits", "nvapi_cvv",
            "hud_placement", "hud_scale", "fov_third_on_foot",
            "fov_third_vehicle", "fov_first_on_foot", "fov_first_vehicle",
        ] {
            let setting = lookup(key).unwrap_or_else(|| panic!("missing catalog entry: {key}"));
            assert!(!setting.choices.is_empty(), "{key} must use a select control");
        }
    }

    #[test]
    fn hud_hdr_and_fov_options_match_larp_documentation() {
        assert_eq!(lookup("hud_placement").unwrap().choices, &["centered", "screen edges"]);
        assert_eq!(lookup("hud_scale").unwrap().choices, &["50%", "75%", "100%", "125%", "150%"]);
        assert_eq!(lookup("hdr").unwrap().choices, &["off", "on"]);
        assert_eq!(lookup("hdr_paper_white").unwrap().choices, &["80", "100", "120", "150", "203", "250", "300", "400", "500"]);
        assert_eq!(lookup("hdr_peak_nits").unwrap().choices, &["400", "600", "800", "1000", "1500", "2000", "4000"]);
        assert_eq!(lookup("nvapi_cvv").unwrap().choices, &["off", "on"]);
        let expected_fov = &["80", "85", "90", "95", "100", "105", "110", "115", "120"][..];
        for key in ["fov_third_on_foot", "fov_third_vehicle", "fov_first_on_foot", "fov_first_vehicle"] {
            assert_eq!(lookup(key).unwrap().choices, expected_fov, "{key}");
        }
    }
}
