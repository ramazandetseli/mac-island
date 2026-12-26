const { invoke } = window.__TAURI__.core
const { listen } = window.__TAURI__.event
const asked = new URLSearchParams(location.search)
const turkish = (asked.get("lang") ?? navigator.language).toLowerCase().startsWith("tr")
document.documentElement.lang = turkish ? "tr" : "en"
const L = (english, local) => turkish ? local : english
const $ = id => document.getElementById(id)
const percent = value => L(`${value}%`, `%${value}`)

function make(tag, about = {}, ...inside) {
  const node = document.createElement(tag)
  for (const [name, value] of Object.entries(about)) {
    if (name.startsWith("on")) node[name] = value
    else if (name === "class") node.className = value
    else if (value !== undefined) node.setAttribute(name, value)
  }
  node.append(...inside.filter(part => part != null))
  return node
}

const signs = {
  grid: "M5 5h.01M12 5h.01M19 5h.01M5 12h.01M12 12h.01M19 12h.01M5 19h.01M12 19h.01M19 19h.01",
  share: "M12 15V4M8 7.5 12 3.5l4 4M6 11H5v9h14v-9h-1",
  gear: "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5",
  play: "M8 5.5v13l10.500-6.500z", pause: "M8.500 5.500v13M15.500 5.500v13", next: "M6 6v12l8-6zM18 6v12", back: "M18 6v12l-8-6zM6 6v12",
  folder: "M4 7a1 1 0 0 1 1-1h4l2 2h8a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1z",
}
function sign(name) {
  const box = document.createElementNS("http://www.w3.org/2000/svg", "svg")
  box.setAttribute("viewBox", "0 0 24 24"); box.setAttribute("class", "sign"); box.setAttribute("aria-hidden", "true")
  const line = document.createElementNS("http://www.w3.org/2000/svg", "path")
  line.setAttribute("d", signs[name]); if (name === "grid") line.setAttribute("stroke-width", 3)
  box.append(line); return box
}

function short(number) {
  for (const [size, unit] of turkish ? [[1e9, "Mr"], [1e6, "M"], [1e3, "B"]] : [[1e9, "B"], [1e6, "M"], [1e3, "K"]]) {
    if (number < size * .9995) continue
    const value = number / size
    const text = value.toFixed(value < 9.95 ? 1 : 0)
    return (turkish ? text.replace(".", ",") : text) + " " + unit
  }
  return String(number)
}
