use rune::Icon;

pub static PLAY: Icon = Icon {
    name: "j2v-play",
    view: 16.0,
    body: r#"<path d="M5 3.5L12.5 8L5 12.5V3.5Z" fill="currentColor"/>"#,
};

pub static PAUSE: Icon = Icon {
    name: "j2v-pause",
    view: 16.0,
    body: r#"<rect x="4" y="3.5" width="2.75" height="9" rx="0.75" fill="currentColor"/><rect x="9.25" y="3.5" width="2.75" height="9" rx="0.75" fill="currentColor"/>"#,
};

pub static PREV_FRAME: Icon = Icon {
    name: "j2v-prev-frame",
    view: 16.0,
    body: r#"<rect x="3.25" y="3.5" width="1.75" height="9" rx="0.5" fill="currentColor"/><path d="M12.25 3.75L6.5 8L12.25 12.25V3.75Z" fill="currentColor"/>"#,
};

pub static NEXT_FRAME: Icon = Icon {
    name: "j2v-next-frame",
    view: 16.0,
    body: r#"<rect x="11" y="3.5" width="1.75" height="9" rx="0.5" fill="currentColor"/><path d="M3.75 3.75L9.5 8L3.75 12.25V3.75Z" fill="currentColor"/>"#,
};

pub static VOLUME_ON: Icon = Icon {
    name: "j2v-volume-on",
    view: 16.0,
    body: r#"<path d="M3 6.25H5.5L8.75 3.5V12.5L5.5 9.75H3V6.25Z" fill="currentColor"/><path d="M11 5.25C12 6.5 12 9.5 11 10.75" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" fill="none"/><path d="M13 3.75C14.5 6 14.5 10 13 12.25" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" fill="none"/>"#,
};

pub static VOLUME_MUTED: Icon = Icon {
    name: "j2v-volume-muted",
    view: 16.0,
    body: r#"<path d="M3 6.25H5.5L8.75 3.5V12.5L5.5 9.75H3V6.25Z" fill="currentColor"/><path d="M10.75 5.75L14 10.25M14 5.75L10.75 10.25" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" fill="none"/>"#,
};
