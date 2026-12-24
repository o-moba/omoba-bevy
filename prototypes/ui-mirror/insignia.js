// The eight-point star and the elongated lozenge come from the terrace and bridge.
// Keep the glyphs independent of their buttons and accessible names.
const emblems = {
  star: "M16 0l3.4 11.1L27 5l-6.1 7.6L32 16l-11.1 3.4L27 27l-7.6-6.1L16 32l-3.4-11.1L5 27l6.1-7.6L0 16l11.1-3.4L5 5l7.6 6.1Z",
  heroes:
    "M16 1 27 7l-2 5-2-4-7-3-7 3-2 4-2-5ZM12 7l4 2 4-2 6 7-1 10-6 5V19l4-5-6 3v13l-1 1-1-1V17l-6-3 4 5v10l-6-5-1-10ZM16 9l-2 3 2 3 2-3Z",
  wardrobe:
    "M13 3h6l2 4-5 4-5-4ZM9 6l5 7-5 13-8-6 4-2-2-6Zm14 0-5 7 5 13 8-6-4-2 2-6ZM16 15l5 12-5 3-5-3Z",
  book: "M2 8l12 4v17L2 25Zm28 0-12 4v17l12-4ZM6 3l10 4 10-4v3L16 10 6 6ZM7 15v2l4 1v-2Zm14 1v2l4-1v-2Z",
  party:
    "M16 2l5 4-1 6-4 3-4-3-1-6ZM5 8l4 2v4l-3 3-3-2-1-5Zm22 0 3 2-1 5-3 2-3-3v-4ZM9 19l4-3 3 4 3-4 4 3 1 7-8 4-8-4ZM1 20l4-2 2 1-1 6-5-1Zm30 0v4l-5 1-1-6 2-1Z",
  rank: "M16 2l6 10-6 11-6-11ZM0 8l7 2 6 12-9-6Zm32 0-7 2-6 12 9-6ZM5 20l11 6 11-6-4 6-7 4-7-4Z",
  arena: "M3 8l6-4 2 5H7v9l4 4V12l5-10 5 10v10l4-4V9h-4l2-5 6 4-2 14-11 8L5 22Zm13 5-2 4 2 6 2-6Z",
  swords:
    "M2 1l7 2 15 18-3 3L4 8ZM30 1l-2 7-8 9-3-4 7-10ZM12 16l3 4-4 4-4-4Zm-9 1 12 12-2 2-5-4-4 4-3-3 4-4-4-5Zm14 12 12-12 2 2-4 5 4 4-3 3-4-4-5 4Z",
  sword:
    "M31 1l-3 9-13 12-5-5L22 4Zm-27 13 5 1 8 8 1 5Zm4 7 3 3-5 6-4-4ZM5 1l1.5 4L11 7 6.5 8.5 5 13 3.5 8.5 0 7l3.5-2Z",
  dash: "M2 18 16 2h10L15 14h13L7 31l7-13Zm-2-4 6-9h4Z",
  haste:
    "M24 2a4 4 0 1 0 .01 8A4 4 0 0 0 24 2ZM18 8l-6-1-6 6 3 2 4-4 3 1-5 7 8 4-3 7h4l3-9-6-4 3-4 3 5h7v-3h-5l-3-5ZM1 22h6l2-3 4 2-4 5H1ZM1 6h8L6 9H1Z",
  tower: "M6 4h4v4h4V4h4v4h4V4h4v8l-4 4 2 9 3 3H5l3-3 2-9-4-4Zm10 8-3 5 3 4 3-4Z",
  minion: "M16 2 28 14l-3 12-9 4-9-4-3-12Zm0 8L7 17l4 8 10 0 4-8Zm-5 7 3 1v4l-3-1Zm10 0v4l-3 1v-4Z",
  recall:
    "M16 1l5 10-5 11-5-11ZM7 11l4 9-6-4-3-7Zm18 0-4 9 6-4 3-7ZM11 21C-6 24 12 32 26 25l-3-2c12 4-1 8-8 8C2 31-5 23 11 21Z",
  coin: "M4 10C4 2 28 2 28 10S4 18 4 10Zm4 0c0 4 16 4 16 0s-16-4-16 0Zm-4 5c4 6 20 6 24 0v4c-4 6-20 6-24 0Zm0 7c4 6 20 6 24 0v3c-4 6-20 6-24 0Z",
  gem: "M16 0 27 16 16 32 5 16Zm0 5-7 11 7 11 7-11Zm0 5 4 6-4 6-4-6Z",
  signal: "M2 25h5v5H2zm8-7h5v12h-5zm8-7h5v19h-5zm8-7h5v26h-5Z",
};
const emblem = (key) =>
  `<svg class="emblem" viewBox="0 0 32 32" aria-hidden="true"><path fill="currentColor" fill-rule="${key === "swords" ? "nonzero" : "evenodd"}" d="${emblems[key]}"/></svg>`;

// The review switch changes only the stage image. Match units always use the roster model.
let showModels = false;
function stageFigure(id, cls) {
  const illustration = !showModels && assets["lead_" + id];
  return `<img alt="${heroes[id].name}" class="${cls} ${illustration ? "illustration" : "maquette"}" data-hero="${id}"
    src="${illustration || assets["m_" + id]}">`;
}
function motes() {
  const lights = [
    [30, 56, 3],
    [33, 42, 5],
    [39, 70, 3],
    [34, 62, 2],
    [35, 66, 6],
    [31, 71, 2],
    [29, 68, 7],
    [36, 51, 2],
    [61, 59, 4],
    [58, 69, 3],
    [64, 49, 3],
    [67, 39, 5],
    [60, 21, 3],
    [43, 26, 3],
    [53, 66, 2],
    [63, 64, 7],
    [69, 57, 2],
    [70, 24, 6],
  ];
  return `<div class="motes" aria-hidden="true">${lights
    .map(
      ([x, y, r], i) =>
        `<i style="left:${x}%;top:${y}%;width:${r}px;animation-delay:-${i * 0.8}s"></i>`,
    )
    .join("")}</div>`;
}
