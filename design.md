# Wheel design

Wheel is a Windows launcher for people who want to learn eight directions and switch by feel. On the first use, the icons tell you where to go. After a week, the same movement should still reach the same app.

![Wheel with the Settings fan on the right](Wheel-live.png)

This is a capture of the Windows build. The black area in the capture represents desktop transparency. Never paint a black square behind the ring. The [Pie Menu example](https://www.pie-menu.com/v2/app-example-figma.webp) informed the geometry. Wheel uses its own drawing code and the user's installed icons.

## What stays on screen

**One ring, eight icons, one short caption.** The caption names the current page at rest and the target when selected. The pointer can move through the center without crossing a button bar. The gaps reveal the desktop. The only large change in color belongs to the active segment.

- Open on Home. Group Recent, Open and Most used at northwest, west and southwest. Reserve east for Settings. The remaining four slots show pins 1, 2, 3 and 6 clockwise from north. Preserve all eight positions in the full Pinned page.
- Three dots at the outer edge identify a branch. Hovering unfolds up to six floating icons without tiles or outlines from the parent over 190 ms. Center the icons on a radius of 253 with 13.5° spacing. Grow the hovered icon from 42 to 56 and lift it outward by 8. Shift immediate neighbors by 2.35° and reduce the shift with distance. Keep hit targets fixed. Keep the branch open across the gap. Never launch by hovering. Use the center caption for the child name or the empty state.
- Keep all open-window fan pages on the left. Click the parent, scroll over the branch or use Page Down to page by six. The Settings fan on the right opens Wi-Fi, Sound, Bluetooth, Display, Notifications and Personalize.
- Use real Windows icons from the app, shell shortcut or open window. Preserve alpha, colors and proportions. The fallback for a missing icon is a recognizable system glyph. Never substitute initials, emoji, a drawn approximation of a logo or an AI-generated asset.
- Leave app names off the segments. Use the compact center capsule for the selected name. Searching adds the query above the current result. Trim long titles with an ellipsis. Keep the name inside the center opening.
- Click the center or press Tab to swap in the controls ring. In clockwise order from north it contains Pinned, Recent, Most used, Open, Wi-Fi, Sound, Bluetooth and Display. Settings open the corresponding Windows pages. The center returns to the app ring.
- Keep setup, pin editing, history controls and Quit in the context or tray menu. Avoid permanent instructions on the wheel. Preserve keyboard access when adding actions.

## Drawing values

All sizes are device-independent pixels before monitor scaling. Values describe the current build. Change them together with hit testing and visual evidence when a deliberate redesign calls for it.

| Element | Value |
| --- | --- |
| Layout | 404 diameter ring within a 664 × 664 surface that reserves room for branches, centered on the pointer when space permits |
| Segments | Eight 45° slices, 202 outer radius, 76 inner radius, 5 gap |
| Rounded corners | 14 outer and 10 inner, tangent to the arcs and sides |
| App icons | 45 square on a radius of 139, growing to 48 on selection |
| Center caption | 32 tall, 56–132 wide. Search uses 130 × 52 |
| Type | Segoe UI Variable Text Semibold at 16. Regular at 14 for longer names and 13 for the query. Segoe UI fallback |
| Resting segment | Charcoal #22202D at 84% opacity, with a solid option |
| Selected segment | Lavender #B59AF2 with no border. Dark glyph ink #101214 |
| Empty segment | Charcoal #22202D at 46% opacity. No icon or action |
| Caption | #22202B at 89% opacity with #F6F7FA text |

The transparent area inside the circle uses alpha 1/255 so Windows still delivers pointer events. Keep drawing and input coordinates aligned. The rounded gaps are visual spacing within the directional targets.

## Motion and input

- Opening takes 160 ms. Scale from 96.5% to 100% and fade in with cubic ease-out. Input is live immediately.
- Move the selected tile and its icon outward together by 4. Ease from the displayed position toward the next one using the existing 35 ms smoothing constant. When the pointer reverses mid-motion, continue from that frame. Stay still at rest. Windows reduced motion skips the transition.
- Hold Space after Ctrl+Shift+Space to point. Arm after 32 of travel and cancel inside radius 22. The 4° angular margin prevents flicker near the next sector. A tap opens click mode. If keeping the wheel on screen shifts the center by 22 or more, require a click.
- Keep arrow keys, Tab, Enter, Escape, F2 and paging available. A wheel scroll changes the page. Clear the active selection on a page change. Never let a release activate a stale target.

## Reject visual drift

| If a proposal adds… | Use this instead |
| --- | --- |
| A title bar, dock, toolbar or floating settings strip | The center action and second ring |
| Eight caption badges or repeated usage counts | One caption for the current target |
| Borders, radial divider lines, a glowing rim or wedges that touch | Transparent gaps and rounded corners |
| A full-screen tint, gradient wash, decorative blur or fake reflections | The real desktop in the gaps and one flat translucent fill per segment |
| Pulsing, spinning, bounce, cursor trails or perpetual animation | One short response to the user's movement |
| Marketing copy, onboarding cards or decorative status dots | A short action name or a useful empty state |

## Visual acceptance

Inspect the compiled executable over a light document, a dark window and a busy wallpaper. Check a long window title, empty history, a missing icon, a corner launch and rapid movement between adjacent slots. At 100%, 150% and 200% scaling, icons should stay crisp, the caption should fit, and the target under the pointer should match the highlight. Test keyboard-only operation and reduced motion. Report any cases you did not run.

Use an actual window capture for comparisons. Keep private window titles and user content out of published examples. The baseline changes only with an intentional visual change. Older concepts and the pre-build audit describe earlier options.

Use assets/Arcis.ico for both executables and the notification area. The approved upright source is assets/Arcis.png.
