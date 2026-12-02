// "Modern": a full-width accent band with the name, title, contact and photo,
// then two columns: experience on the left, skills (as chips), languages and
// details in a narrow column on the right.

#import "/lib.typ": *

#let scale = data.font_scale
#let ink = rgb("#1f2430")
#let muted = rgb("#6b7280")
#let margin-x = 38pt
#let margin-top = 36pt

#set document(title: data.name + " - Resume", author: data.name)
#set page(paper: data.page, margin: (x: margin-x, top: margin-top, bottom: 36pt))
#set text(font: ("Source Sans 3", "Libertinus Serif"), size: 9.8pt * scale, fill: ink)
#set par(leading: 0.58em, spacing: 0.8em)
#set list(indent: 0.4em, body-indent: 0.5em, spacing: 0.5em)
#set enum(indent: 0.4em, body-indent: 0.5em, spacing: 0.5em)
#show strong: set text(weight: "semibold")
#show list: set block(above: 0.6em, below: 0.8em)

// ── Header band ─────────────────────────────────────────────────────────

#let on-band = white
#let contact = ()
#if non-empty(data.email) { contact.push([#icon("mail", size: 8pt, color: on-band) #link("mailto:" + data.email, data.email)]) }
#if non-empty(data.phone) { contact.push([#icon("phone", size: 8pt, color: on-band) #data.phone]) }
#if non-empty(data.location) { contact.push([#icon("pin", size: 8pt, color: on-band) #data.location]) }
#for l in data.links {
  contact.push([#icon("link", size: 8pt, color: on-band) #if non-empty(l.url) { link(l.url, l.label) } else { l.label }])
}

// The band is the header's own background: `outset` bleeds the fill to the page
// edges and top without moving the content, and its height follows the content,
// so long names, many links or a large font scale never spill out of it.
#block(
  width: 100%,
  fill: accent,
  outset: (x: margin-x, top: margin-top),
  inset: (top: 2pt, bottom: 22pt),
  below: 26pt,
{
  set text(fill: on-band)
  grid(
    columns: if data.photo != none { (auto, 1fr) } else { (1fr,) },
    column-gutter: 18pt,
    align: horizon,
    ..if data.photo != none {
      (box(
        clip: true,
        radius: 50%,
        stroke: 2pt + white,
        image(data.photo, width: 74pt, height: 74pt, fit: "cover"),
      ),)
    },
    {
      text(size: 25pt * scale, weight: "bold", data.name)
      if non-empty(data.job_title) {
        v(7pt, weak: true)
        text(size: 12.5pt * scale, weight: "regular", fill: on-band.transparentize(10%), upper(data.job_title))
      }
      if contact.len() > 0 {
        v(11pt, weak: true)
        text(size: 8.8pt * scale, contact.join(h(12pt)))
      }
    },
  )
})

// ── Building blocks ─────────────────────────────────────────────────────

#let section-title(title) = block(sticky: true, above: 17pt, below: 9pt, {
  text(size: 11pt * scale, weight: "bold", fill: accent, upper(title))
  h(6pt)
  box(width: 1fr, baseline: -0.3em, line(length: 100%, stroke: 0.7pt + accent.lighten(65%)))
})

#let side-title(title) = block(sticky: true, above: 17pt, below: 8pt,
  text(size: 9.5pt * scale, weight: "bold", tracking: 0.06em, fill: accent, upper(title)))

#let chip(body) = box(
  inset: (x: 6pt, y: 3pt),
  outset: (y: 1pt),
  radius: 3pt,
  fill: accent.lighten(86%),
  text(size: 8.6pt * scale, fill: accent.darken(35%), body),
)

#let item-block(item) = block(breakable: true, above: 13pt, below: 0pt, {
  block(sticky: true, spacing: 0pt, below: 4pt, {
    text(weight: "semibold", size: 1.05em, item.title)
    if non-empty(item.organization) {
      if non-empty(item.title) { text(fill: muted)[ · ] }
      text(fill: accent.darken(15%), weight: "semibold", item.organization)
    }
    let meta = (item.date, item.city).filter(non-empty)
    if meta.len() > 0 {
      linebreak()
      text(size: 0.88em, fill: muted, meta.join(" · "))
    }
  })
  render-blocks(item.blocks)
})

// ── Columns ─────────────────────────────────────────────────────────────

#let main-column = {
  for section in data.sections {
    section-title(section.title)
    if section.key == "profile" {
      render-blocks(section.blocks)
    } else {
      for item in section.items { item-block(item) }
    }
  }
}

#let side-column = {
  set text(size: 9.2pt * scale)
  if data.skills.len() > 0 {
    side-title(data.titles.skills)
    if data.show_skill_levels {
      for s in data.skills {
        block(spacing: 7pt, {
          s.name
          if s.level != none {
            v(-5pt)
            box(width: 100%, grid(
              columns: (1fr,) * 5,
              column-gutter: 2pt,
              ..range(5).map(i => rect(
                width: 100%,
                height: 3pt,
                radius: 1.5pt,
                fill: if i < s.level { accent } else { accent.lighten(82%) },
              ))
            ))
          }
        })
      }
    } else {
      par(leading: 0.95em, data.skills.map(s => chip(s.name)).join(h(3pt)))
    }
  }
  if data.languages.len() > 0 {
    side-title(data.titles.languages)
    for l in data.languages {
      block(spacing: 6pt, {
        text(weight: "semibold", l.name)
        if non-empty(l.level) { linebreak(); text(fill: muted, size: 0.92em, l.level) }
      })
    }
  }
  let d = data.details
  if d.extra.len() > 0 {
    side-title(data.titles.details)
    for e in d.extra {
      block(spacing: 6pt, {
        text(fill: muted, size: 0.9em, e.label)
        linebreak()
        e.value
      })
    }
  }
}

#let has-side = data.skills.len() > 0 or data.languages.len() > 0 or data.details.extra.len() > 0

#if has-side {
  grid(columns: (1fr, 31%), column-gutter: 24pt, main-column, side-column)
} else {
  main-column
}
