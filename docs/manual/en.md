# SyncPlayer Manual (by situation)

[日本語](ja.md) | [English](en.md)

Covers the Mac app v0.4.0 and later changes on main. Details and all keys: [guide](../sync-player-guide.md); feature map: [map.md](../map.md). Names are written as they appear on screen (headings and tabs are English even in the Japanese UI).

## 0. What SyncPlayer is

A free player for exhibitions and live shows that plays video on several Macs, Windows PCs, iOS devices and Pi boxes within about one frame of each other. Each device plays its own local copy; only the clock is shared over the LAN. No internet needed.

**The one promise: make one device the master, press space, and all of them move together.**

| Term | Meaning |
|---|---|
| Footage | The store of every movie and mask in the show. Import, info and distribution only |
| Layer | A picture stacked in a Screen. Pick it in Layers; position, size, rotation, corners, mesh, crop, mask, Slice and opacity are set in Properties |
| Screen | One output window (one display). Edge Blend is a Screen setting |
| Seat | One Mac and its projector. Example: the Mac that lights the sofa is Seat "Sofa". Each Seat has its own Screens, Layers and sound |
| Slice | Use part of one movie as if it were another movie (formerly Cut): a rectangle or a drawn shape (polygon / Bezier) |
| Master / Follower | The master decides play, stop and position; followers follow. Control playback on the master Mac |
| Show | Everything saved in one `.syncshow` file; opens by double-click |

Three kinds of readers: makers read chapters 1–2, installers 3–5, custodians only chapter 8.

## 1. Run it in 5 minutes (one Mac)

1. Get SyncPlayer from [Releases](https://github.com/akiranakayasu-eng/SyncPlayer/releases/latest) (unzip, move the `.app` to Applications). If macOS blocks it: on macOS 15+ System Settings → Privacy & Security → Open Anyway; on 13/14 right-click → Open. Answer "Allow" to the local network question.
2. On first launch choose "Start with practice footage" or "Choose my own footage…". Practice is fine.
3. Check that the "Master" switch in the top bar is on, then press space.
4. Add your movie: left **Footage** tab → "+". Go back to the **Screens** tab and put the movie on a layer.
5. Drag the picture in the preview. Use **Properties** on the right for corners, crop and mask. ⌘Z undoes.
6. "Save As…" (⌘S) to a `.syncshow`. Changes are written to the open show automatically. Next time double-click that file.

You know it works when: the status badge at the top is green (playing).

## 2. Stack, warp, and cut out a shape (Layer, Properties, Slice)

- **Stacking:** the number in Layers (1 is in front). Drag rows to reorder. The eye shows or hides.
- **Replacing a movie:** "this layer only" is the layer row's right-click. "Every layer that uses this footage" is "Replace Footage…" in the Footage row's right-click. Layer settings (position, corners…) stay.
- **Fitting the picture:** drag the frame in the preview (move), outside a corner (rotate). E for corner pin, W for mesh (curved); B does the same as W.
- **Make a Slice:** select the layer in Layers → the **Slice** section of Properties → "+". A rectangle (X, Y, W, H) or a drawn shape. One Slice per layer; Duplicate copies it.
- **Fit the mesh to the Slice shape:** when the Slice has a shape, right-click in the preview. The outer points line up with the outline. "Release the Fit" (or ⌘Z) undoes it.
- Numbers are click-to-type (blue). ↺ next to a slider or a double-click on its name restores the default.

## 3. Setting up an exhibition (5–10 Macs)

1. Carry the show made on the main Mac to every Mac. Choose how in the table in chapter 4.
2. On each Mac open the show → "Which Seat is this Mac?" → choose its Seat (the Mac remembers it). To change later use the Seat badge in the top bar or the Seat Map (⇧⌘M).
3. On each Mac turn on "Fullscreen (F)". Adjust corners and so on on the Mac of that Seat.
4. **Setup** tab, per Mac: turn on "Open SyncPlayer at login" everywhere. On the one Mac that should lead the exhibition turn on "Start as master" (two of them make everyone restart from the beginning).
5. macOS settings (once): automatic login (not available with FileVault), restart after power failure, turn off automatic updates, turn off notifications.
6. Finally press "Check" in **Setup** on every Mac. Read the "→" fix on any red line.
7. Make sure the overlay text from N and I (names and numbers, check text) is off.

You know it works when: the master's badge shows every follower and all badges are green.

## 4. Carrying the show and footage to another Mac

| You want | Use |
|---|---|
| Changes on the master reach all Macs on the same LAN | **Automatic distribution.** While the master is open, followers receive the show and any missing footage by themselves (TCP 47802) |
| Carry, hand over or archive without a LAN | **Collect Files** (⇧⌘E, the box icon). Copies the show, movies and masks into one folder or zip. On the other Mac open the `.syncshow` and choose a Seat |
| Replace one movie | On the master right-click the Footage row → "Replace Footage…". Followers get the file automatically |

Note: keep every device on the **same version**. A different version turns the badge orange and breaks sync.

## 5. Running the exhibition

- **Replace footage:** do it on the master, then check that every Mac received it in "Connected Macs" in Setup.
- **Fix one Mac:** press Q on it, reopen from the Dock. It rejoins in seconds.
- **Spare machine:** open the show on the spare Mac and choose the broken Mac's Seat (Seat Map, "Make this Mac this Seat").
- **Temporary master:** for setup or checks press M on another Mac. The exhibition master becomes master again the next time it opens.
- **Editing another Seat:** you can view and edit another Seat's Screens while staying master. Always check that the Seat shown is the Seat you mean (Seat badge and the Screens heading).

## 6. For the person who looks after it

- Power on: the app opens by itself and takes a few seconds to sync. A green badge means normal.
- Orange: the "→" under the detail line says what to do.
- If the app quits, double-click SyncPlayer in the Dock. It returns to its previous state. If "Reopen After a Crash" is on in Setup, it reopens by itself within about 20 seconds (the installer turns it on for every Mac; ⌘Q, Q and a restart do not reopen it).
- Do not: move or rename footage files, run macOS updates, or make two masters.

## 7. Other platforms

| | Role | Screen | Notes |
|---|---|---|---|
| Mac | master / follower | everything | reference version |
| Windows | follower, anonymous master | same screens and features as the Mac (goal) | unsigned: SmartScreen "More info → Run anyway", allow the firewall for private networks, watch for antivirus false positives |
| iOS (0.3.0, TestFlight) | follower (can lead other iPhones and iPads) | choose your Seat; Mac-like GPU drawing (display only) | fetches footage from the master; one sound only; external distribution and App Store in preparation |
| Pi 4 box (SyncBox 0.2.0) | follower (the box can also lead) | no screen; plays one Screen full screen in a loop | newest `syncbox-v` release; no authentication or encryption, use a closed exhibition LAN; Pi 5 not tried |

Version numbers differ per platform; install the version that matches the master Mac.

## 8. Troubleshooting (one page)

| When | Do |
|---|---|
| Blocked on first open | Chapter 1, step 1 |
| Not in sync, not green | Same LAN and version on every device? Local-network permission granted? |
| One Mac off or blank | Q on that Mac, reopen |
| Everything stopped | Q on the master, reopen (all restart from the beginning) |
| App frozen | ⌥⌘esc, force quit, reopen |
| Text or numbers on screen | Press I and N |
| Control window appeared | Press S |
| Movie will not open | Did you move it? Keep it next to the show |
| A Screen shows on the wrong display | Happens when the connection order changes. Choose its "Display" again |
| Mistake | ⌘Z |
| Still stuck | Restart the Mac; then contact whoever built the exhibition |

## 9. Appendix

- Keys: ⌘/ in the app (Help ▸ Key list) or [guide chapter 9](../sync-player-guide.md).
- Remote control (Max, TouchDesigner, Claude): Settings (⌘,) ▸ Control from other software; HTTP commands in [guide chapter 12](../sync-player-guide.md).
- There is no authentication or encryption. Use **only on a closed, dedicated LAN**.
