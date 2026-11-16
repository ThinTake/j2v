import os, sys
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(ROOT, "scripts", "icons"))
import sync

rows = [
    ("lucide", "outline", "terminal", sync.STYLE_STROKE, "0 0 24 24",
     '<path d="M12 19h8"/><path d="m4 17 6-6-6-6"/>', None, []),
    ("lucide", "outline", "heart", sync.STYLE_STROKE, "0 0 24 24",
     '<path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z"/>', None, []),
    ("tabler", "outline", "brand-github", sync.STYLE_STROKE, "0 0 24 24",
     '<path d="M9 19c-4.3 1.4 -4.3 -2.5 -6 -3m12 5v-3.5c0 -1 .1 -1.4 -.5 -2c2.8 -.3 5.5 -1.4 5.5 -6a4.6 4.6 0 0 0 -1.3 -3.2a4.2 4.2 0 0 0 -.1 -3.2s-1.1 -.3 -3.5 1.3a12.3 12.3 0 0 0 -6.2 0c-2.4 -1.6 -3.5 -1.3 -3.5 -1.3a4.2 4.2 0 0 0 -.1 3.2a4.6 4.6 0 0 0 -1.3 3.2c0 4.6 2.7 5.7 5.5 6c-.6 .6 -.6 1.2 -.5 2v3.5"/>', None, []),
    ("simple", "brand", "github", sync.STYLE_FILL, "0 0 24 24",
     '<path d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385"/>', "#181717", []),
    ("material", "outlined", "terminal", sync.STYLE_FILL, "0 -960 960 960",
     '<path d="M160-160q-33 0-56.5-23.5T80-240v-480q0-33 23.5-56.5T160-800h640q33 0 56.5 23.5T880-720v480q0 33-23.5 56.5T800-160H160Z"/>', None, []),
    ("material", "rounded", "terminal", sync.STYLE_FILL, "0 -960 960 960",
     '<path d="M160-160q-33 0-56.5-23.5T80-240v-480q0-33 23.5-56.5T160-800h640q33 0 56.5 23.5T880-720v480q0 33-23.5 56.5T800-160H160Z"/>', None, []),
    ("material", "sharp", "terminal", sync.STYLE_FILL, "0 -960 960 960",
     '<path d="M160-160q-33 0-56.5-23.5T80-240v-480q0-33 23.5-56.5T160-800h640q33 0 56.5 23.5T880-720v480q0 33-23.5 56.5T800-160H160Z"/>', None, []),
]
pack, rows_out, aliases = sync.build_pack(rows, {})
sha, size = sync.write_outputs(pack, rows_out, aliases, "placeholder")
sync.write_license_texts()
print(f"placeholder {len(rows_out)} icons {size} bytes sha {sha[:12]}")
