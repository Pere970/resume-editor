// "Classic": a single, left-aligned column. Plain structure that parses well
// in applicant tracking systems.

#import "/lib.typ": *

#let scale = data.font_scale
#let ink = rgb("#1f2328")
#let muted = rgb("#6b7280")

#set document(title: data.name + " - Resume", author: data.name)
#set page(paper: data.page, margin: (x: 46pt, top: 40pt, bottom: 40pt))
#set text(font: ("Source Sans 3", "Libertinus Serif"), size: 10pt * scale, fill: ink)
#set par(leading: 0.55em, spacing: 0.75em)
#set list(indent: 0.6em, body-indent: 0.5em, spacing: 0.5em)
#set enum(indent: 0.6em, body-indent: 0.5em, spacing: 0.5em)
#show strong: set text(weight: "semibold")
#show list: set block(above: 0.6em, below: 0.8em)
#show list: it => { v(2pt); it }

#let section-title(title) = block(sticky: true, above: 18pt, below: 9pt, {
  text(size: 10.5pt * scale, weight: "bold", tracking: 0.08em, fill: accent, upper(title))
  v(-3pt)
  line(length: 100%, stroke: 0.6pt + accent.lighten(55%))
})

// ── Header ──────────────────────────────────────────────────────────────

#let contact = ()
#if non-empty(data.email) { contact.push([#icon("mail", size: 8pt) #link("mailto:" + data.email, data.email)]) }
#if non-empty(data.phone) { contact.push([#icon("phone", size: 8pt) #data.phone]) }
#if non-empty(data.location) { contact.push([#icon("pin", size: 8pt) #data.location]) }
#for l in data.links {
  contact.push([#icon("link", size: 8pt) #if non-empty(l.url) { link(l.url, l.label) } else { l.label }])
}

#grid(
  columns: if data.photo != none { (1fr, auto) } else { (1fr,) },
  column-gutter: 16pt,
  align: horizon,
  {
    text(size: 24pt * scale, weight: "bold", fill: ink, data.name)
    if non-empty(data.job_title) {
      v(9pt, weak: true)
      text(size: 12pt * scale, fill: accent, data.job_title)
    }
    v(10pt, weak: true)
    text(size: 9pt * scale, fill: muted, contact.join(h(12pt)))
  },
  ..if data.photo != none {
    (box(clip: true, radius: 50%, image(data.photo, width: 62pt, height: 62pt, fit: "cover")),)
  },
)

// ── Sections ────────────────────────────────────────────────────────────

#let item-block(item) = block(breakable: true, above: 14pt, below: 0pt, {
  block(sticky: true, spacing: 0pt, below: 4pt, grid(
    columns: (1fr, auto),
    column-gutter: 12pt,
    {
      text(weight: "semibold", item.title)
      if non-empty(item.organization) {
        if non-empty(item.title) { [, ] }
        item.organization
      }
      if non-empty(item.city) { text(fill: muted)[ · #item.city] }
    },
    text(fill: muted, size: 0.92em, item.date),
  ))
  v(2pt)
  render-blocks(item.blocks)
})

#for section in data.sections {
  section-title(section.title)
  if section.key == "profile" {
    render-blocks(section.blocks)
  } else {
    for item in section.items { item-block(item) }
  }
}

#if data.skills.len() > 0 {
  section-title(data.titles.skills)
  data.skills.map(s => s.name).join([ #text(fill: muted)[·] ])
}

#if data.languages.len() > 0 {
  section-title(data.titles.languages)
  data
    .languages
    .map(l => if non-empty(l.level) [#l.name #text(fill: muted)[(#l.level)]] else [#l.name])
    .join([ #text(fill: muted)[·] ])
}

#let d = data.details
#if d.extra.len() > 0 {
  section-title(data.titles.details)
  grid(
    columns: (auto, 1fr),
    column-gutter: 12pt,
    row-gutter: 6pt,
    ..d.extra.map(e => (text(fill: muted, e.label), e.value)).flatten(),
  )
}
