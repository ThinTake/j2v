// Helpers for the ui-card template.
fn card_shadow(elevated) {
    if elevated { "0 20px 40px rgba(0,0,0,0.45)" } else { "none" }
}

// Returns a subtitle node map, or () to omit it when empty.
fn subtitle_block(subtitle) {
    if subtitle == "" { () } else { #{ tag: "p", content: subtitle, style: #{ color: "#94a3b8", fontSize: "20px", marginBottom: "16px" } } }
}
