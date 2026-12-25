// The week as a city at night: one building for each day, and every lit window is a number of tokens.
const City = {
  colour(share) {
    const [a, b, c] = [[255, 179, 87], [237, 242, 250], [125, 186, 255]]
    const [from, to, part] = share < .5 ? [a, b, share * 2] : [b, c, share * 2 - 1]
    return `rgb(${from.map((value, at) => Math.round(value + (to[at] - value) * part))})`
  },
  window(days, most) {
    const top = Math.max(...days)
    for (let size = 100; size < 1e10; size *= 10) for (const step of [1, 1.5, 2, 2.5, 3, 4, 5, 7.5]) if (top / (size * step) <= most) return size * step
    return 1e10
  },
  draw(ink, days, { left, ground, width, columns, pane, tall, gap, rise, side, most, glow }) {
    const unit = City.window(days, most)
    const house = columns * (pane + gap) - gap + side * 2
    const step = (width - house) / 6
    days.forEach((tokens, day) => {
      const lit = tokens ? Math.max(1, Math.round(tokens / unit)) : 0
      const rows = Math.ceil(lit / columns), x = left + day * step
      if (!rows) return
      const height = rows * (tall + rise) + rise + side / 2
      ink.fillStyle = glow ? "#060910" : "#14171f"; ink.fillRect(x, ground - height, house, height)
      for (let at = 0; at < rows * columns; at++) {
        const on = at < lit
        ink.shadowBlur = on ? glow : 0; ink.shadowColor = ink.fillStyle = on ? City.colour(day / 6) : "rgb(255 255 255 / .07)"
        ink.fillRect(x + side + at % columns * (pane + gap), ground - (Math.floor(at / columns) + 1) * (tall + rise), pane, tall)
      }
      ink.shadowBlur = 0
    })
    return { house, step, unit }
  },
}

const Card = {
  days: L(["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"], ["Paz", "Pzt", "Sal", "Çar", "Per", "Cum", "Cmt"]),
  date(day) { const date = new Date(); date.setDate(date.getDate() + day - 6); return date },
  words(number) {
    for (const [size, unit] of [[1e9, L("billion", "milyar")], [1e6, L("million", "milyon")], [1e3, L("thousand", "bin")]]) {
      if (number < size * .9995) continue
      const value = number / size
      const text = value.toFixed(size > 1e3 && value < 99.95 || value < 9.95 ? 1 : 0).replace(/\.0$/, "")
      return (turkish ? text.replace(".", ",") : text) + "\u00a0" + unit
    }
    return String(number)
  },
  story({ days, projects }) {
    const total = days.reduce((a, b) => a + b), novels = Math.floor(total / 1e5), day = days.lastIndexOf(Math.max(...days))
    const name = L(["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"], ["pazardı", "pazartesiydi", "salıydı", "çarşambaydı", "perşembeydi", "cumaydı", "cumartesiydi"])[Card.date(day).getDay()]
    return (novels > 1 ? L(`About as long as ${novels} novels. `, `Yaklaşık ${novels} roman uzunluğunda. `) : "")
      + L(`My busiest day was ${name}`, `En yoğun günüm ${name}`) + (projects > 1 ? L(` and I worked on ${projects}\u00a0projects`, `, ${projects}\u00a0projede çalıştım`) : "") + "."
  },
  span() {
    const locale = turkish ? "tr" : "en", [from, to] = [Card.date(0), Card.date(6)]
    return new Intl.DateTimeFormat(locale, { day: "numeric", month: "long", year: "numeric" }).formatRange(from, to)
  },
  wrap(ink, text, x, y, width, line) {
    let row = ""
    for (const word of text.split(" ")) {
      if (row && ink.measureText(row + " " + word).width > width) { ink.fillText(row, x, y); y += line; row = word } else row += (row && " ") + word
    }
    ink.fillText(row, x, y); return y + line
  },
  async draw(snapshot, icons) {
    const box = make("canvas", { width: 1080, height: 1350 }), ink = box.getContext("2d")
    const face = '"Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif'
    const tools = snapshot.rows.filter(row => row.week).sort((a, b) => b.week - a.week).slice(0, 4), ground = 930 + (4 - tools.length) * 62
    ink.fillRect(0, 0, 1080, 1350)
    const sky = ink.createLinearGradient(0, 0, 0, ground)
    for (const [at, colour] of [[0, "#04060c"], [.45, "#0b1428"], [.72, "#1d2444"], [.88, "#4a3a55"], [.98, "#b9744a"], [1, "#ffb357"]]) sky.addColorStop(at, colour)
    ink.fillStyle = sky; ink.fillRect(0, 0, 1080, ground)
    const { house, step, unit } = City.draw(ink, snapshot.days, { left: 80, ground, width: 920, columns: 5, pane: 12, tall: 15, gap: 10, rise: 11, side: 14, most: 70, glow: 10 })
    ink.textAlign = "center"; ink.font = `500 26px ${face}`
    for (let day = 0; day < 7; day++) { ink.fillStyle = day === 6 ? "#edf2fa" : "#949eb0"; ink.fillText(Card.days[Card.date(day).getDay()], 80 + day * step + house / 2, ground + 43) }
    ink.fillStyle = "#000"; ink.beginPath(); ink.roundRect(390, -40, 300, 106, 26); ink.fill()
    ink.fillStyle = "#edf2fa"; ink.font = `600 27px ${face}`; ink.fillText("Kavra", 540, 41)
    ink.textAlign = "left"; ink.font = `600 76px ${face}`; ink.letterSpacing = "-1.6px"
    const total = Card.words(snapshot.days.reduce((a, b) => a + b))
    const end = Card.wrap(ink, L(`This week I used ${total} tokens of AI.`, `Bu hafta yapay zekaya ${total} token harcadım.`), 80, 222, 920, 91)
    ink.letterSpacing = "0px"; ink.fillStyle = "#b8c2d4"; ink.font = `400 32px ${face}`; Card.wrap(ink, Card.story(snapshot), 80, end - 22, 920, 45)
    ink.textBaseline = "middle"
    for (const [at, row] of tools.entries()) {
      const y = ground + 97 + at * 62
      if (icons[row.tool]) ink.drawImage(icons[row.tool], 80, y - 21, 42, 42)
      else { ink.fillStyle = "#23262d"; ink.beginPath(); ink.roundRect(80, y - 21, 42, 42, 9); ink.fill(); ink.fillStyle = "#edf2fa"; ink.textAlign = "center"; ink.font = `700 19px ${face}`; ink.fillText(row.title.slice(0, 2), 101, y + 1) }
      ink.fillStyle = "#edf2fa"; ink.textAlign = "left"; ink.font = `500 32px ${face}`; ink.fillText(row.title, 142, y)
      ink.textAlign = "right"; ink.font = `600 32px ${face}`; ink.fillText(short(row.week), 1000, y)
    }
    ink.fillStyle = "#949eb0"; ink.font = `400 26px ${face}`; ink.textAlign = "left"; ink.fillText(Card.span(), 80, 1285)
    ink.textAlign = "right"; ink.fillText(L(`Each lit window is ${Card.words(unit)} tokens`, `Yanan her pencere ${Card.words(unit)} token`), 1000, 1285)
    return box
  },
}
