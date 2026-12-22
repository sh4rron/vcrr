import { keybindGroups, launchFields, settingsTabs } from '../../controls'
import type { Definition, SettingsTab } from '../../types'

export type Section = { id: SettingsTab; label: string; keys: string[] }

export const parents: Partial<Record<SettingsTab, SettingsTab>> = {
  keybinds: 'controls', experimental: 'advanced', version: 'launcher',
}

export type Group = [string, string[]]
export const groups: Partial<Record<SettingsTab, Group[]>> = {
  graphics: [
    ['Preset', ['preset', 'console']],
    ['Image quality', ['upscaler', 'upscaler_mode', 'upscaler_sharpener', 'upscaler_sharpening', 'texture_bias', 'rr_raw_reflections', 'rr_fidelity', 'rr_responsivity', 'rr_mode', 'rr_preset']],
    ['Frame generation', ['frame_generation', 'frame_generator', 'fg_backend', 'useMfgUnlocker']],
    ['Input delay', ['reflex', 'frame_warp']],
    ['Detail', ['texture_detail', 'draw_scale', 'crowd_density', 'traffic_density']],
    ['Quality & Lighting', ['global_illumination_quality', 'lighting_quality', 'reflection_quality', 'subsurface_scatter_quality', 'particle_quality', 'tessellation', 'tree_tessellation_enabled', 'decal_quality', 'hair_simulation_quality', 'fur_display_quality']],
    ['Shadows & Ray Tracing', ['directional_shadow_quality', 'local_shadow_quality', 'rt_directional_shadows', 'rt_local_shadows', 'bvh_quality', 'shadow_long_shadows', 'shadow_particle_shadows', 'shadow_grass_shadows']],
    ['Textures', ['texture_quality', 'texture_streaming_quality', 'ped_max_texture_quality', 'vehicle_max_texture_quality', 'weapon_max_texture_quality', 'pom_quality']],
    ['Water & Volumetrics', ['water_quality', 'water_lighting_quality', 'water_simulation_quality', 'water_tessellation_quality', 'volumetrics_quality', 'volumetrics_lighting_quality']],
    ['Effects', ['post_fx', 'exposure', 'film_grain', 'lens_flares', 'motion_blur', 'depth_of_field', 'vignette', 'aim_vignette', 'dark_edges', 'heat_haze']],
    ['Memory (VCRR)', ['vram_cutoff_mode', 'vram_limit']],
    ['Experimental', ['neural_rendering', 'neural_rendering_scale', 'nvapi_cvv']],
  ],
  display: [
    ['Screen', ['display_mode', 'resolution', 'ultrawide', 'stretch', 'vsync', 'frame_rate']],
    ['Brightness and HDR', ['gamma', 'hdr', 'hdr_peak_brightness', 'hdr_paper_white', 'hdr_black_level', 'hdr_brightness']],
    ['Overlays & HUD', ['perf_overlay', 'overlay_style', 'advisor', 'panel_color', 'panel_corner', 'panel_opacity', 'panel_small_detail', 'panel_scale', 'perf_alerts', 'hud_placement', 'hud_scale', 'hidePipelineBanner']],
  ],
  controls: [
    ['Mouse', ['nativeAim', 'sensitivity', 'invert_y', 'menuMouse', 'wheel_invert']],
    ['Keyboard', ['keybinds', 'controls', 'prompts', 'mixed_input', 'nativeActions', 'autoPadLayout', 'keyboardDriving', 'vehicle_auto_center', 'sprintMode']],
    ['Controller', ['dsInput', 'ds_triggers', 'ds_trigger_strength', 'ds_haptics', 'haptics_gain', 'ds_lightbar', 'left_stick_sensitivity', 'left_stick_curve', 'right_stick_sensitivity', 'right_stick_curve']],
  ],
  game: [
    ['General', ['gameLanguage', 'skipIntro']],
    ['Camera', ['first_person', 'first_person_fov', 'fov_third_on_foot', 'fov_third_vehicle', 'fov_first_on_foot', 'fov_first_vehicle']],
    ['Flashlight', ['flashlight_range', 'flashlight_cone', 'flashlight_brightness']],
    ['Fixes', ['weather_fix', 'rainFix']],
    ['Owned content', ['ultimateEdition', 'viceCityPack']],
  ],
  launcher: [
    ['Appearance', ['language', 'uiScale', 'theme', 'palette']],
    ['Behavior', ['autoMinimize', 'autoRuntimes', 'rememberWindowState', 'desktopShortcut', 'version']],
    ['Folders', ['gameDir', 'larpExe', 'dataDir', 'cacheDir', 'bindings']],
  ],
  advanced: [
    ['Rendering', ['dlssPreset', 'dlssInt8', 'frame_warp_reach', 'scaling_mode', 'taa', 'motion_blur_scale', 'motion_blur_limit']],
    ['Performance', ['asyncCompute', 'subrenderWorkers', 'prepareMode', 'lazyPipelines', 'gpuCrashDiagnostics', 'perfOverlay']],
    ['Memory', ['cardBudget', 'streamBudget', 'keptMipsMb', 'mipBias', 'dstorageCacheGb']],
    ['Presentation', ['allowTearing', 'sync_interval']],
    ['Overrides', ['experimental', 'mfgUnlocker', 'shaderReplace', 'driverProfile']],
  ],
}

export function settingsSections(definitions: Iterable<Definition>, overrides: readonly string[] = []): Section[] {
  const sections = settingsTabs.map(tab => {
    const keys = groups[tab.id]!.flatMap(([, keys]) => keys)
    if (tab.id === 'launcher') keys.push(...overrides.map(id => 'runner-' + id))
    return { ...tab, keys }
  })
  const promoted = new Set(sections.flatMap(section => section.keys))
  return [...sections,
    { id: 'keybinds', label: 'Key bindings', keys: keybindGroups.flatMap(group => group.actions.map(action => action.key)) },
    { id: 'experimental', label: 'Engine overrides', keys: [...new Set([
      ...[...definitions].map(def => def.key), ...launchFields.map(field => field.key),
    ])].filter(key => !promoted.has(key)) },
    { id: 'version', label: 'Version', keys: [] },
  ]
}

