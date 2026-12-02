// Helpers shared by every template.
//
// Templates receive the view model at `/data.json` (see `view.rs`). Rich text
// arrives as a list of blocks, each made of spans, so user input is never
// evaluated as Typst markup.

#let data = json("/data.json")

#let accent = rgb(data.accent)

// Inline SVG icon from `/icons`, recolored with `color`.
#let icon(name, size: 9pt, color: accent) = box(
  height: size,
  baseline: 15%,
  image(
    bytes(read("/icons/" + name + ".svg").replace("currentColor", color.to-hex())),
    format: "svg",
    height: size,
  ),
)

#let render-spans(spans) = {
  for s in spans {
    let body = [#s.text]
    if s.at("bold", default: false) { body = strong(body) }
    if s.at("italic", default: false) { body = emph(body) }
    let url = s.at("link", default: none)
    if url != none { body = link(url, underline(body)) }
    body
  }
}

#let render-blocks(blocks) = {
  for b in blocks {
    if b.kind == "paragraph" {
      par(render-spans(b.spans))
    } else if b.kind == "list" {
      let items = b.items.map(render-spans)
      if b.ordered { enum(..items) } else { list(..items) }
    }
  }
}

#let non-empty(s) = s != none and s != ""
