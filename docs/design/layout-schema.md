# Layout tree / 配置の木

[日本語](#日本語) | [English](#english)

## 日本語

動かせる UI エリアの配置データ（段階 1。まだ画面には出ない）。Mac は `Sources/SyncPlayer/LayoutTree.swift`、Windows 用は `cross/proto/src/layout.rs`。同じ結果になることを `layout-vectors.json` で試験する。配置はこの Mac／PC の設定で、ショーファイル（`.syncshow`）には入れない。

### データ
```
Layout    = { "version": 1, "root": Node }
Node      = Split { "axis": "h"|"v", "ratio": 0.05…0.95, "a": Node, "b": Node }
          | Area  { "tabs": [PanelKind], "active": 整数, "collapsed": 真偽 }
PanelKind = preview | layers | screens | footage | properties | slice | seatMap | audio | debug | setup | guide
Workspace = { "id", "name", "icon", "layout": Layout, "locked" }
```
`h` は左右に分ける（`a` が左）、`v` は上下に分ける（`a` が上）。`ratio` は `a` の割合。Swift では SwiftUI の `Layout` と重なるため、型の名前は `PanelLayout`。

### 決まり
- `preview` は木の中にちょうど 1 つ。ほかのパネルは何か所にあってもよい
- Area はタブを 1 つ以上持つ。`active` は範囲の外なら範囲内に直す
- 分割の深さは 32 まで
- 読み込みで、JSON の形が違う、知らない版・パネル・軸、範囲外の `ratio`、`preview` が 1 つでない、などは既定の配置になる

### 操作
場所は根からの道で指す（`""` が根、分割ごとに `a` か `b`）。できない操作は `nil`／`None`。

| 操作 | 内容 |
|---|---|
| `split(area, axis, ratio, kind)` | Area を分割し、2 つめに `kind` の Area を足す。`preview` は足せない |
| `join(keep, remove)` | 同じ分割の 2 つの Area を 1 つにする。`remove` のタブは `keep` の後ろへ |
| `swap(a, b)` | 2 つの Area を入れ替える |
| `moveTab(from, tab, to, index)` | タブを移して表示する。同じ Area の中では、抜いたあとの位置を数える。空になった Area は消える |
| `resize(split, ratio)` | 割合を変える（0.05…0.95 に丸める） |
| `setCollapsed(area, collapsed)` | 畳む・開く |
| `close(area)` | Area を閉じ、隣が広がる。最後の Area と `preview` の Area は閉じられない |

### 既定の配置（いまの画面）
1180 × 760 の窓で、左 250 pt・右 380 pt・下 170 pt を目安にした割合。

```
h 0.21
├─ Area [layers, footage]
└─ h 0.59
   ├─ v 0.73
   │  ├─ Area [preview]
   │  └─ Area [screens, seatMap, audio, debug]
   └─ Area [properties, setup, guide]
```

## English

Data for the movable UI areas (stage 1; nothing on screen yet). Mac: `Sources/SyncPlayer/LayoutTree.swift`; for Windows: `cross/proto/src/layout.rs`. `layout-vectors.json` tests that both give the same results. The layout is a per-Mac/PC setting and is never put in a show file (`.syncshow`).

### Data
As in the block above. `h` splits left / right (`a` is left), `v` splits top / bottom (`a` is top); `ratio` is the share of `a`. In Swift the type is `PanelLayout`, because SwiftUI already has a `Layout`.

### Rules
- Exactly one `preview` in the tree; other panels may appear in several places
- An Area has at least one tab; an out-of-range `active` is brought back inside
- At most 32 splits deep
- Loading gives the default layout for a wrong shape, an unknown version, panel or axis, a `ratio` out of range, or a `preview` count other than one

### Operations
Nodes are addressed by the path from the root (`""` is the root, then `a` or `b` per split). An operation that is not allowed gives `nil` / `None`.

| Operation | What it does |
|---|---|
| `split(area, axis, ratio, kind)` | Splits an Area and adds an Area with `kind` as the second side. Cannot add `preview` |
| `join(keep, remove)` | Makes one of the two Areas of a split; `remove`'s tabs go after `keep`'s |
| `swap(a, b)` | Swaps two Areas |
| `moveTab(from, tab, to, index)` | Moves a tab and shows it. Within one Area the index counts after the tab is taken out. An emptied Area disappears |
| `resize(split, ratio)` | Changes the share (clamped to 0.05–0.95) |
| `setCollapsed(area, collapsed)` | Collapses or opens |
| `close(area)` | Closes an Area; its neighbour takes the room. The last Area and the `preview` Area cannot be closed |

### Default layout (today's window)
Shares based on a 1180 × 760 window with 250 pt at the left, 380 pt at the right and 170 pt at the bottom; see the tree above.
