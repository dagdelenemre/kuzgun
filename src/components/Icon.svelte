<script lang="ts" module>
  // 24x24, stroke tabanlı, elle çizilmiş basit ikon seti.
  export const ICONS: Record<string, string> = {
    plus: "M12 5v14M5 12h14",
    x: "M6 6l12 12M18 6L6 18",
    "arrow-left": "M19 12H5M11 6l-6 6 6 6",
    "arrow-right": "M5 12h14M13 6l6 6-6 6",
    refresh: "M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7",
    "rotate-ccw": "M4 13a8 8 0 1 0 2.3-5.7M4 4v5h5",
    search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4",
    command: "M9 6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3z",
    settings: "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM12 2v3M12 19v3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M2 12h3M19 12h3M4.9 19.1L7 17M17 7l2.1-2.1",
    pin: "M9 4h6l-1 6 3 3H7l3-3zM12 13v7",
    volume: "M4 9h4l5-4v14l-5-4H4zM16 9a4 4 0 0 1 0 6M18.5 6.5a8 8 0 0 1 0 11",
    "volume-x": "M4 9h4l5-4v14l-5-4H4zM17 9l5 6M22 9l-5 6",
    moon: "M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z",
    copy: "M9 9h11v11H9zM5 15H4V4h11v1",
    code: "M8 7l-5 5 5 5M16 7l5 5-5 5M14 4l-4 16",
    terminal: "M4 5h16v14H4zM7.5 9.5l3 2.5-3 2.5M12.5 15h4",
    "panel-bottom": "M4 4h16v16H4zM4 14h16",
    "panel-right": "M4 4h16v16H4zM14 4v16",
    target: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 11.5v1",
    "zoom-in": "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4M11 8v6M8 11h6",
    "zoom-out": "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4M8 11h6",
    sidebar: "M4 4h16v16H4zM9 4v16",
    columns: "M4 4h16v16H4zM12 4v16",
    globe: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c3 3.5 3 14.5 0 18M12 3c-3 3.5-3 14.5 0 18",
    "chevron-left": "M15 6l-6 6 6 6",
    "chevron-right": "M9 6l6 6-6 6",
    "chevron-up": "M6 15l6-6 6 6",
    "chevron-down": "M6 9l6 6 6-6",
    "chevrons-right": "M6 6l6 6-6 6M13 6l6 6-6 6",
    "folder-plus": "M3 6h6l2 2h10v11H3zM12 11v5M9.5 13.5h5",
    folder: "M3 6h6l2 2h10v11H3z",
    trash: "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13",
    layers: "M12 3l9 5-9 5-9-5zM3 13l9 5 9-5",
    palette: "M12 3a9 9 0 1 0 0 18c1.5 0 2-1 2-2s-1-1.5-1-2.5 1-1.5 2-1.5h2a4 4 0 0 0 4-4c0-4.5-4-8-9-8zM7.5 11h.01M10 7h.01M14.5 7h.01",
    lock: "M6 11h12v9H6zM8 11V8a4 4 0 0 1 8 0v3",
    shield: "M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z",
    home: "M4 11l8-7 8 7v9h-5v-6H9v6H4z",
    clock: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3 2",
    star: "M12 3l2.8 5.7 6.2.9-4.5 4.4 1 6.2L12 17.3 6.5 20.2l1-6.2L3 9.6l6.2-.9z",
    download: "M12 4v11M7 10l5 5 5-5M5 20h14",
    onion: "M12 3c0 3-5 5-5 11a5 5 0 0 0 10 0c0-6-5-8-5-11zM12 9c-1.5 2-2.5 3.5-2.5 5.5a2.5 2.5 0 0 0 5 0C14.5 12.5 13.5 11 12 9z",
    script: "M8 3h8l4 4v14H8zM16 3v4h4M4 7v14h4M11 12l-2 2 2 2M15 12l2 2-2 2",
    activity: "M3 12h4l3-8 4 16 3-8h4",
    repeat: "M17 2l4 4-4 4M3 11V9a3 3 0 0 1 3-3h15M7 22l-4-4 4-4M21 13v2a3 3 0 0 1-3 3H3",
    database: "M12 3c4.4 0 8 1.3 8 3s-3.6 3-8 3-8-1.3-8-3 3.6-3 8-3zM4 6v12c0 1.7 3.6 3 8 3s8-1.3 8-3V6M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3",
    sliders: "M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0M14 4v4M8 10v4M16 16v4",
    play: "M7 4l13 8-13 8z",
    pause: "M7 4h3v16H7zM14 4h3v16h-3z",
    plug: "M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4",
  };
</script>

<script lang="ts">
  let {
    name,
    size = 16,
    stroke = 1.8,
    filled = false,
  }: { name: string; size?: number; stroke?: number; filled?: boolean } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={filled ? "currentColor" : "none"}
  stroke="currentColor"
  stroke-width={stroke}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={ICONS[name] ?? ICONS.globe} />
</svg>
