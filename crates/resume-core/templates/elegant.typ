// "Elegant": a serif, centered layout for traditional or senior roles.
// Spaced small-caps name, section titles set between thin rules, and dates in
// italics on the right.

#import "/lib.typ": *

#let scale = data.font_scale
#let ink = rgb("#22201c")
#let muted = rgb("#6f6a62")
#let rule-color = accent.lighten(45%)

#set document(title: data.name + " - Resume", author: data.name)
#set page(paper: data.page, margin: (x: 54pt, top: 46pt, bottom: 44pt))
#set text(font: ("Libertinus Serif", "Source Sans 3"), size: 10.6pt * scale, fill: ink)
#set par(leading: 0.6em, spacing: 0.8em, justify: true)
#set list(indent: 0.8em, body-indent: 0.5em, spacing: 0.5em, marker: text(fill: accent, [–]))
#set enum(indent: 0.8em, body-indent: 0.5em, spacing: 0.5em)
#show strong: set text(weight: "bold")
#show list: set block(above: 0.55em, below: 0.75em)
#show enum: set block(above: 0.55em, below: 0.75em)

// ── Header ──────────────────────────────────────────────────────────────

#let contact = ()
#if non-empty(data.email) { contact.push(link("mailto:" + data.email, data.email)) }
#if non-empty(data.phone) { contact.push(data.phone) }
#if non-empty(data.location) { contact.push(data.location) }
#for l in data.links {
  contact.push(if non-empty(l.url) { link(l.url, l.label) } else { l.label })
}

#align(center, {
  if data.photo != none {
    box(clip: true, radius: 50%, stroke: 0.8pt + rule-color, image(data.photo, width: 66pt, height: 66pt, fit: "cover"))
    v(10pt, weak: true)
  }
  text(size: 25pt * scale, tracking: 0.12em, smallcaps(data.name))
  if non-empty(data.job_title) {
    v(8pt, weak: true)
    text(size: 11.5pt * scale, style: "italic", fill: accent, data.job_title)
  }
  if contact.len() > 0 {
    v(10pt, weak: true)
    text(size: 9.4pt * scale, fill: muted, contact.join([ #h(4pt)#text(fill: accent, size: 0.6em, baseline: -0.15em)[◆]#h(4pt) ]))
  }
})

// ── Building blocks ─────────────────────────────────────────────────────

// The title sits centered on a rule that runs to both margins.
#let section-title(title) = block(sticky: true, above: 20pt, below: 11pt, grid(
  columns: (1fr, auto, 1fr),
  column-gutter: 10pt,
  align: horizon,
  line(length: 100%, stroke: 0.5pt + rule-color),
  text(size: 11.5pt * scale, tracking: 0.14em, fill: accent, smallcaps(lower(title))),
  line(length: 100%, stroke: 0.5pt + rule-color),
))

#let item-block(item) = block(breakable: true, above: 13pt, below: 0pt, {
  block(sticky: true, spacing: 0pt, below: 5pt, grid(
    columns: (1fr, auto),
    column-gutter: 14pt,
    {
      text(weight: "bold", item.title)
      if non-empty(item.organization) {
        if non-empty(item.title) { [, ] }
        text(style: "italic", item.organization)
      }
      if non-empty(item.city) { text(fill: muted)[, #item.city] }
    },
    text(style: "italic", fill: muted, size: 0.95em, item.date),
  ))
  render-blocks(item.blocks)
})

// ── Sections ────────────────────────────────────────────────────────────

#for section in data.sections {
  section-title(section.title)
  if section.key == "profile" {
    render-blocks(section.blocks)
  } else {
    for item in section.items { item-block(item) }
  }
}

#let inline-list(items) = par(justify: false, items.join([ #h(3pt)#text(fill: accent)[·]#h(3pt) ]))

#if data.skills.len() > 0 {
  section-title(data.titles.skills)
  align(center, inline-list(data.skills.map(s => {
    s.name
    if data.show_skill_levels and s.level != none {
      h(3pt)
      text(fill: accent, size: 0.75em, range(5).map(i => if i < s.level [●] else [○]).join())
    }
  })))
}

#if data.languages.len() > 0 {
  section-title(data.titles.languages)
  align(center, inline-list(data.languages.map(l => {
    l.name
    if non-empty(l.level) { text(style: "italic", fill: muted)[ (#l.level)] }
  })))
}

#let d = data.details
#if d.extra.len() > 0 {
  section-title(data.titles.details)
  align(center, grid(
    columns: (auto, auto),
    column-gutter: 14pt,
    row-gutter: 6pt,
    align: (right, left),
    ..d.extra.map(e => (text(style: "italic", fill: muted, e.label), e.value)).flatten(),
  ))
}
