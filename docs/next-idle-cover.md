# Next slice: PlayerView.qml `#idle` — the music cover, then PixelCat

Reference (qt/qml/player/PlayerView.qml:218-236):

    Item {   // #idle: the music's cover, or the pixel cat
      anchors.fill: parent
      visible: !root.showVideo && !root.ctl.sb.lyricsOn
      Rectangle {   // .np-cover
        visible: root.audio && root.art !== ""
        anchors.centerIn: parent
        width: Math.min(parent.width, parent.height) * (Settings.values.coverSize || 40) / 100; height: width; radius: 8; clip: true
        color: "transparent"
        Image { anchors.fill: parent; source: root.visible && root.audio ? root.art : ""; fillMode: Image.PreserveAspectCrop; asynchronous: true
                sourceSize.width: Math.min(4096, Math.ceil(width * Screen.devicePixelRatio)) }
      }
      PixelCat {
        id: pixelCat
        visible: !(root.audio && root.art !== "")
        clickable: true
        volume: root.ctl.pb.volume; muted: root.ctl.player.muted
        width: Math.min(parent.width * 0.32, 260)
        anchors { horizontalCenter: parent.horizontalCenter; verticalCenter: parent.verticalCenter; verticalCenterOffset: -height * 0.06 }
      }
    }

Facts to keep:
- `root.art` is the item's cover: the probe's own picture for a music file, otherwise its thumb.
- `root.audio` is the current item's type; the cover shows only for audio with art, otherwise the cat shows.
- The cover is a square of `min(width, height) * coverSize / 100` (coverSize default 40), centred, radius 8,
  clipped, the picture cropped to fill it (PreserveAspectCrop). Decoded at the shown size × devicePixelRatio.
- `#idle` is hidden while a video shows and while the lyrics screen is on.
- coverSize is the slider in Settings → Music player (`coverSize`, 40 by default).

Port plan:
1. `player_view::show` gains the idle state: `idle: Option<(&str art, bool audio)>` (art empty when the item has
   no cover), and `&mut Thumbs` so the cover can be drawn as a texture.
2. main_window fills it from `self.current`/`self.library` (the same `thumb` lookup the lyrics view already does)
   and the item's `Kind::Audio`, and hides it when `self.lyrics_on`.
3. Draw the cover with `crate::ui::thumbs::draw` inside a rounded, clipped square; `coverSize` from settings.
4. PixelCat as its own module `src/ui/pixel_cat.rs`: the 18×17 rows verbatim, the four layers, the six tricks
   (meow, blink, wag, jump, spin, hearts), the "Meow!" bubble and the hearts. The meow sound needs
   assets/meow.wav from the reference; without it the trick still animates and the bubble still shows, and that
   gap gets logged in docs/differences.md.
