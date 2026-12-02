// "Compact": a dense single column for long careers. Small margins, tight
// spacing, dates in a narrow left gutter and skills/languages inline, so a lot
// of experience still fits on one page.

#import "/lib.typ": *

#let scale = data.font_scale
#let ink = rgb("#1b1f24")
#let muted = rgb("#6b7280")
#let gutter = 78pt

#set document(title: data.name + " - Resume", author: data.name)
#set page(paper: data.page, margin: (x: 32pt, top: 28pt, bottom: 28pt))
#set text(font: ("Source Sans 3", "Libertinus Serif"), size: 9pt * scale, fill: ink)
#set par(leading: 0.5em, spacing: 0.6em)
#set list(indent: 0pt, body-indent: 0.45em, spacing: 0.38em, marker: text(fill: accent, [•]))
#set enum(indent: 0pt, body-indent: 0.45em, spacing: 0.38em)
#show strong: set text(weight: "semibold")
#show list: set block(above: 0.45em, below: 0.55em)
#show enum: set block(above: 0.45em, below: 0.55em)

// ── Header: name and title on the left, contact on the right ───────────

#let contact = ()
#if non-empty(data.email) { contact.push(link("mailto:" + data.email, data.email)) }
#if non-empty(data.phone) { contact.push(data.phone) }
#if non-empty(data.location) { contact.push(data.location) }
#for l in data.links {
  contact.push(if non-empty(l.url) { link(l.url, l.label) } else { l.label })
}

#grid(
  columns: (1fr, ..if data.photo != none { (auto,) }),
  column-gutter: 12pt,
  align: (left + bottom, right + bottom),
  {
    text(size: 19pt * scale, weight: "bold", data.name)
    if non-empty(data.job_title) {
      h(8pt)
      text(size: 11pt * scale, fill: accent, data.job_title)
    }
    if contact.len() > 0 {
      block(above: 7pt, below: 0pt, text(size: 8.5pt * scale, fill: muted, contact.join([ #text(fill: accent)[|] ])))
    }
  },
  ..if data.photo != none {
    (box(clip: true, radius: 3pt, image(data.photo, width: 42pt, height: 42pt, fit: "cover")),)
  },
)
#v(1pt)
#line(length: 100%, stroke: 1.2pt + accent)

// ── Sections ────────────────────────────────────────────────────────────

#let section-title(title) = block(sticky: true, above: 11pt, below: 6pt,
  text(size: 9.5pt * scale, weight: "bold", tracking: 0.07em, fill: accent, upper(title)))

// A row with a label in the left gutter and content on the right.
#let gutter-row(label, body) = grid(
  columns: (gutter, 1fr),
  column-gutter: 10pt,
  text(size: 0.9em, fill: muted, label),
  body,
)

// "May 2020 — Present" is shown as two lines, start above end, so long
// localized dates never wrap mid-range in the narrow gutter.
#let stacked-date(date) = date.split(" — ").join(linebreak() + [— ])

#let item-block(item) = block(breakable: true, above: 8pt, below: 0pt, gutter-row(stacked-date(item.date), {
  block(sticky: true, spacing: 0pt, below: 2.5pt, {
    text(weight: "semibold", item.title)
    if non-empty(item.organization) {
      if non-empty(item.title) { [, ] }
      item.organization
    }
    if non-empty(item.city) { text(fill: muted)[ · #item.city] }
  })
  render-blocks(item.blocks)
}))

#for section in data.sections {
  section-title(section.title)
  if section.key == "profile" {
    render-blocks(section.blocks)
  } else {
    for item in section.items { item-block(item) }
  }
}

// Skills, languages and details share one block of labelled rows.
#let rows = ()
#if data.skills.len() > 0 {
  rows.push((
    data.titles.skills,
    data
      .skills
      .map(s => if data.show_skill_levels and s.level != none [#s.name #text(fill: muted, size: 0.9em)[#s.level/5]] else [#s.name])
      .join([ #text(fill: accent)[·] ]),
  ))
}
#if data.languages.len() > 0 {
  rows.push((
    data.titles.languages,
    data
      .languages
      .map(l => if non-empty(l.level) [#l.name #text(fill: muted)[(#l.level)]] else [#l.name])
      .join([ #text(fill: accent)[·] ]),
  ))
}
#for e in data.details.extra { rows.push((e.label, e.value)) }

// Each row carries its own label, so a rule separates them instead of a heading
// that would mislabel skills as "details".
#if rows.len() > 0 {
  block(sticky: true, above: 12pt, below: 2pt, line(length: 100%, stroke: 0.6pt + accent.lighten(55%)))
  for (label, body) in rows {
    block(above: 5pt, below: 0pt, gutter-row(label, body))
  }
}
