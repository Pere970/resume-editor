// "Timeline": centered header, sidebar on the left and a main column whose
// sections hang from a vertical rail with ring markers.

#import "/lib.typ": *

#let scale = data.font_scale
#let ink = rgb("#1e2532")
#let muted = rgb("#828ba2")
#let rail-x = 16pt // distance from the rail to the main column text

#let heading-font = ("Oswald", "Source Sans 3")
#let body-font = ("Source Sans 3", "Libertinus Serif")

#set document(title: data.name + " - Resume", author: data.name)
#set page(
  paper: data.page,
  margin: (left: 30pt, right: 40pt, top: 32pt, bottom: 38pt),
)
#set text(font: body-font, size: 9.5pt * scale, fill: ink, lang: "en")
// Vertical rhythm measured from the reference design: 13.3pt line pitch and
// ~12.5pt between paragraphs/lists (Typst measures cap height → baseline).
#set par(leading: 0.74em, spacing: 1.32em, justify: false)
#set list(tight: false, indent: 1.5em, body-indent: 0.6em, spacing: 0.74em, marker: text(size: 0.8em, baseline: -0.05em)[•])
#set enum(tight: false, indent: 1.5em, body-indent: 0.6em, spacing: 0.74em)
#show list: set block(above: 1.32em, below: 1.32em)
#show enum: set block(above: 1.32em, below: 1.32em)
#show strong: set text(weight: "semibold")
#show link: set text(fill: ink)

#let ring(size: 4.2pt, stroke: 0.9pt + accent) = box(
  baseline: -0.15em,
  circle(radius: size / 2, stroke: stroke, fill: white),
)

// ── Header ──────────────────────────────────────────────────────────────

#let header() = {
  set align(center)
  if data.photo != none {
    box(
      clip: true,
      radius: 4pt,
      image(data.photo, width: 50pt, height: 50pt, fit: "cover"),
    )
    v(17pt, weak: true)
  }
  text(font: heading-font, size: 22pt * scale, weight: "regular", tracking: 0.04em, fill: accent, upper(data.name))
  v(14pt, weak: true)

  let meta = ()
  if non-empty(data.job_title) { meta.push(upper(data.job_title)) }
  if non-empty(data.location) {
    meta.push([#icon("pin", size: 7pt) #h(1pt) #upper(data.location)])
  }
  if non-empty(data.phone) {
    meta.push([#icon("phone", size: 7pt) #h(1pt) #data.phone])
  }
  text(size: 8pt * scale, tracking: 0.02em, meta.join(h(12pt)))
}

// ── Sidebar ─────────────────────────────────────────────────────────────

#let side-heading(title) = {
  v(19pt, weak: true)
  text(font: heading-font, size: 11pt * scale, tracking: 0.05em, fill: accent)[
    #ring(size: 4pt) #h(3pt) #upper(title) #h(3pt) #ring(size: 4pt)
  ]
  v(12.5pt, weak: true)
}

#let sidebar() = {
  set align(center)
  set par(leading: 0.74em, spacing: 0.74em)

  let d = data.details
  if d.address.len() > 0 or non-empty(d.phone) or non-empty(d.email) or d.extra.len() > 0 {
    side-heading(data.titles.details)
    for line in d.address { par(line) }
    if non-empty(d.phone) {
      par(link("tel:" + d.phone.replace(" ", ""), underline(d.phone)))
    }
    if non-empty(d.email) {
      par(link("mailto:" + d.email, underline(d.email)))
    }
    for item in d.extra {
      v(4pt, weak: true)
      par(text(fill: muted, size: 0.9em, item.label))
      par(item.value)
    }
  }

  if data.links.len() > 0 {
    side-heading(data.titles.links)
    set par(spacing: 1.36em)
    for l in data.links {
      par(if non-empty(l.url) { link(l.url, underline(l.label)) } else { l.label })
    }
  }

  if data.skills.len() > 0 {
    side-heading(data.titles.skills)
    set par(spacing: 1.34em)
    for s in data.skills {
      if data.show_skill_levels and s.level != none {
        block(spacing: 0.75em, {
          par(s.name)
          v(-3pt)
          box(width: 70pt, {
            grid(
              columns: (1fr,) * 5,
              column-gutter: 2pt,
              ..range(5).map(i => rect(
                width: 100%,
                height: 2.6pt,
                radius: 1pt,
                fill: if i < s.level { accent } else { accent.lighten(80%) },
              ))
            )
          })
        })
      } else {
        par(s.name)
      }
    }
  }

  if data.languages.len() > 0 {
    side-heading(data.titles.languages)
    set par(spacing: 1.34em)
    for l in data.languages {
      if non-empty(l.level) {
        par([#l.name #text(fill: muted, size: 0.9em)[(#l.level)]])
      } else {
        par(l.name)
      }
    }
  }
}

// ── Main column ─────────────────────────────────────────────────────────

#let section-icons = (
  profile: "user",
  employment: "briefcase",
  education: "cap",
  courses: "badge",
  custom: "list",
)

#let section-heading(section) = block(sticky: true, spacing: 0pt, below: if section.key == "profile" { 11pt } else { 14pt }, inset: (left: rail-x), {
  place(dx: -rail-x - 5.5pt, dy: 0.5pt, icon(section-icons.at(section.key, default: "list"), size: 11pt))
  text(font: heading-font, size: 12pt * scale, tracking: 0.03em, fill: accent, upper(section.title))
})

// A block whose left border is the rail. The stroke is repeated on every page
// the block breaks onto, so the timeline continues across pages.
#let railed(body) = block(
  width: 100%,
  breakable: true,
  inset: (left: rail-x),
  outset: (left: -0.45pt),
  stroke: (left: 0.9pt + accent),
  spacing: 0pt,
  body,
)

#let node() = place(dx: -rail-x - 2.6pt, dy: 1.4pt, circle(radius: 2.1pt, stroke: 0.9pt + accent, fill: white))

#let entry(item) = block(breakable: true, width: 100%, spacing: 0pt, {
  // The node lives inside the sticky heading so both move to the next page
  // together instead of leaving an orphan ring behind.
  block(sticky: true, spacing: 0pt, below: 10.5pt, {
    node()
    text(weight: "semibold", item.heading)
    if non-empty(item.date) {
      linebreak()
      text(fill: muted, size: 0.95em, item.date)
    }
  })
  if item.blocks.len() > 0 {
    render-blocks(item.blocks)
  }
})

#let main-section(section) = block(width: 100%, breakable: true, above: 0pt, below: 21pt, {
  section-heading(section)
  if section.key == "profile" {
    railed({
      node()
      render-blocks(section.blocks)
    })
  } else if section.key == "courses" {
    // Courses are short one-liners: ring bullets instead of a rail.
    for item in section.items {
      block(spacing: 12.5pt, inset: (left: rail-x), {
        place(dx: -rail-x - 2.6pt, dy: 1.4pt, circle(radius: 2.1pt, stroke: 0.9pt + accent, fill: white))
        text(weight: "semibold", item.heading)
        if non-empty(item.date) {
          linebreak()
          text(fill: muted, size: 0.95em, item.date)
        }
      })
    }
  } else {
    railed({
      for (i, item) in section.items.enumerate() {
        if i > 0 { v(25.5pt, weak: true) }
        entry(item)
      }
    })
  }
})

// ── Page ────────────────────────────────────────────────────────────────

#header()
#v(22pt)

#grid(
  columns: (150pt, 1fr),
  column-gutter: 11pt,
  sidebar(),
  {
    for section in data.sections { main-section(section) }
  },
)
