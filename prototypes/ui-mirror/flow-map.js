// The index and the reviewer use the same public buttons as the local game example.
let replaying = false;
let currentFlow = null;

function screenMatches(id, query) {
  const screen = screens[id];
  return [
    id,
    screen.group,
    screen.title,
    screen.source,
    ...(screen.bindings || []),
    ...Object.keys(screen.controls || {}),
  ]
    .join(" ")
    .toLowerCase()
    .includes(query);
}

function stepLabel(flow, number) {
  const id = flow.steps[number - 1][0];
  return flow.labels?.[number] ?? screens[id].title;
}

function flowMap(query) {
  const paths = Object.entries(flows).filter(
    ([id, flow]) =>
      (id + " " + flow.title).toLowerCase().includes(query) ||
      flow.steps.some(
        ([target], i) =>
          screenMatches(target, query) ||
          stepLabel(flow, i + 1)
            .toLowerCase()
            .includes(query),
      ),
  );
  if (!paths.length) return "<p>No matching flows. Search all screens for individual states.</p>";
  return (
    '<p class="flow-hint">Choose any step to replay the path with fresh sample data. Your loaded screenshots stay available.</p>' +
    paths
      .map(([id, flow]) => {
        const steps = flow.steps
          .map(([target, ...actions], i) => {
            const n = i + 1;
            const title = stepLabel(flow, n);
            const active = currentFlow
              ? currentFlow.id === id && currentFlow.number === n
              : target === state.page;
            return btn(
              "replay/" + id + "@" + n,
              esc(flow.title + " · " + n + " · " + title),
              `<b>${n}</b><span>${esc(title)}<code>#${target}</code></span>`,
              active ? "active" : "",
              `title="${esc(actions.join(" → ") || "Start here")}"`,
            );
          })
          .join("");
        return `<section class="journey"><h3>${esc(flow.title)}</h3><div style="--columns:${flow.steps.length > 6 ? Math.ceil(flow.steps.length / 2) : flow.steps.length}">${steps}</div></section>`;
      })
      .join("")
  );
}

function screenHash() {
  return currentFlow ? `#flow/${currentFlow.id}/${currentFlow.number}` : "#" + state.page;
}

function flowCaption() {
  const { id, number } = currentFlow;
  const flow = flows[id];
  const previous =
    number > 1 ? hit("replay/" + id + "@" + (number - 1), "back", "Previous flow step") : "";
  const next =
    number < flow.steps.length
      ? hit("replay/" + id + "@" + (number + 1), "next", "Next flow step")
      : hit("replay/" + id + "@1", "reset", "Restart flow");
  return `<span><button data-do="flowMap">Flow map</button>　${esc(flow.title)}　·　<b>${esc(stepLabel(flow, number))}</b></span>
    <div class="stepper">${previous}<span>${number} / ${flow.steps.length}</span>${next}${hit("leaveFlow", "x", "Explore this screen")}</div>`;
}

function leaveFlow() {
  if (!currentFlow) return;
  currentFlow = null;
  location.hash = state.page;
  toolbar();
}

// Rebuild a step from its entry state. Opening the last screen directly would
// lose its selected hero, mode, purchase or Back destination.
function replayFlow(id, number) {
  if (
    !Object.hasOwn(flows, id) ||
    !Number.isInteger(number) ||
    number < 1 ||
    number > flows[id].steps.length
  )
    return false;
  $("#index").close();
  const original = state;
  const previousComparison = comparison;
  replaying = true;
  try {
    game.inert = false;
    state = initial();
    for (const [index, [expected, ...actions]] of flows[id].steps.slice(0, number).entries()) {
      if (index === 0) navigate(expected, false, true);
      for (const action of actions) {
        const control = [...game.querySelectorAll("button[data-do]:enabled")].find(
          (b) => b.dataset.do === action && !b.closest("[inert],[hidden]"),
        );
        if (!control)
          throw new Error(`${id} step ${index + 1} has no available ${action} on ${state.page}`);
        act(control.dataset.do);
      }
      if (state.page !== expected)
        throw new Error(`${id} step ${index + 1} reached ${state.page} instead of ${expected}`);
    }
    currentFlow = { id, number };
  } catch (error) {
    state = original;
    comparison = previousComparison;
    draw();
    toolbar();
    throw error;
  } finally {
    replaying = false;
  }
  if (location.hash !== screenHash()) location.hash = screenHash();
  toolbar();
  return true;
}
