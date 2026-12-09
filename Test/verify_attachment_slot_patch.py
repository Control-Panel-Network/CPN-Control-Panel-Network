#!/usr/bin/env python3
"""Validate messageView.attachment insert markers (mirrors CPN Rust heal)."""

SLOT = (
    "\t\t\t\t\t\t\t\t\t<!-- ko foreach: $root.pluginSlot('messageView.attachment') -->\n"
    "\t\t\t\t\t\t\t\t\t<!-- ko template: { name: template, data: { attachment: $parent, model: data } } --><!-- /ko -->\n"
    "\t\t\t\t\t\t\t\t\t<!-- /ko -->\n"
)
marker1 = (
    "\t\t\t\t\t\t\t\t\t</div>\n"
    '\t\t\t\t\t\t\t\t\t<div class="attachmentCalendar icon-calendar-arrow-down"'
)
repl1 = (
    "\t\t\t\t\t\t\t\t\t</div>\n"
    + SLOT
    + '\t\t\t\t\t\t\t\t\t<div class="attachmentCalendar icon-calendar-arrow-down"'
)
marker2 = (
    '\t\t\t\t\t\t\t\t\t<span class="attachmentName" data-bind="text: fileName"></span>\n'
    '\t\t\t\t\t\t\t\t\t<i class="attachmentCalendar icon-calendar-arrow-down"'
)
repl2 = (
    '\t\t\t\t\t\t\t\t\t<span class="attachmentName" data-bind="text: fileName"></span>\n'
    + SLOT
    + '\t\t\t\t\t\t\t\t\t<i class="attachmentCalendar icon-calendar-arrow-down"'
)

# Minimal Tachyon 4.8.0-shaped fixture (exact markers used by install_tachyon_attachment_slot).
bak = f"header\n{marker1}\nmiddle\n{marker2}\nfooter\n"
assert "messageView.attachment" not in bak
assert marker1 in bak and marker2 in bak
out = bak.replace(marker1, repl1, 1).replace(marker2, repl2, 1)
assert out.count("messageView.attachment") == 2
assert "attachment: $parent" in out
# Idempotent skip condition
assert "pluginSlot('messageView.attachment')" in out
print("PASS synthetic markers patch to 2 slots")
