const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const CUP_MS = 60 * 60 * 1000;
const el = (id) => document.getElementById(id);

let lastState = null;

function fmtMinutes(ms) {
  const total = Math.floor(ms / 60000);
  const h = Math.floor(total / 60);
  const m = total % 60;
  return h > 0 ? `${h}h${String(m).padStart(2, "0")}m` : `${m}m`;
}

function fmtCountdown(ms) {
  if (ms <= 0) return "现在";
  const total = Math.floor(ms / 1000);
  return `${Math.floor(total / 60)}m${String(total % 60).padStart(2, "0")}s`;
}

function render(state) {
  lastState = state;
  const { settings, day, runtime } = state;
  let phase = "未开机";
  if (runtime.offWork && !runtime.pcOn) phase = "已收工";
  else if (runtime.pcOn && runtime.away) phase = "暂离";
  else if (runtime.pcOn) phase = "工作中";
  if (runtime.pausedUntil && Date.now() < runtime.pausedUntil) phase += " · 已暂停";

  el("phase").textContent = phase;
  el("worked").textContent = `工时 ${fmtMinutes(day.workedMs)}`;
  el("cups").textContent = `${day.drinks} / ${settings.waterGoal}`;
  el("cup-progress").textContent =
    `${Math.min(100, Math.round((day.waterMs / CUP_MS) * 100))}%`;
  el("next").textContent =
    runtime.pcOn && runtime.nextDueAt ? fmtCountdown(runtime.nextDueAt - Date.now()) : "—";
  el("btn-power").textContent = runtime.pcOn ? "收工" : "开机";
  el("btn-away").textContent = runtime.away ? "回来" : "暂离";
}

async function call(command, args) {
  try {
    render(await invoke(command, args));
  } catch (err) {
    console.error(command, err);
  }
}

el("btn-power").onclick = () => call("power", { on: !(lastState && lastState.runtime.pcOn) });
el("btn-away").onclick = () => call(lastState && lastState.runtime.away ? "back" : "away");
el("btn-drink").onclick = () => call("drink");

listen("state-changed", (event) => render(event.payload));

setInterval(() => {
  if (lastState) render(lastState);
}, 1000);

invoke("get_state").then(render).catch((err) => console.error("get_state", err));
