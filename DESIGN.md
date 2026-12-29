---
name: FastZip
colors:
  surface: "#ffffff"
  text: "#18181a"
  muted: "#4c5460"
  border: "#ebebeb"
  subtle: "#f8f8f8"
  selection: "#d2e7ff"
  dark-surface: "#1c1c1e"
  dark-text: "#f0f0f2"
  dark-muted: "#c2c2c9"
  dark-selection: "#1d4776"
---

# FastZip の画面設計

[affectUI のデザインシステム](https://www.affectui.com/design-system) と [Agent Finder の Clean 表示](https://www.affectui.com/components/agent-finder) を基準にする。実装は Win32 の標準コントロール、DirectWrite、GDI+。寸法は 96 DPI を基準にする。

## 一覧とプレビュー

- 上の操作は一段。戻る、進む、上の階層、現在の場所、追加、圧縮、展開、表示切り替え、検索、プレビュー、その他の順に並べる。場所一覧は現在の場所から開く。
- 一覧が初期表示。アイコンと一覧を切り替えても、選択状態と場所を保つ。行は白と薄いグレーを交互に使い、選択範囲を青で示す。フォルダーは青、ファイルは種類によって色を変える。
- 右ペインは標準で幅 310。境界をドラッグして調整し、最小幅は 246、一覧には幅 440 以上を残す。小さいウィンドウでは種類、更新日時の順に列を省略する。
- 選択なしでは場所の概要、単一選択では内容または属性、複数選択では選んだ名前を出す。圧縮と展開の設定は実行ボタンを押したときだけ開く。

## 表示と動き

- [余白](https://www.affectui.com/design-system/spacing) は 2 px 単位、主な操作の高さは 32 px。[角丸](https://www.affectui.com/design-system/radius) は小さな部品に 5 px、操作に 7 px。ツールバーの線画は丸い端の 1.5 px。
- 書体は Windows にインストールされた Noto Sans JP を優先し、利用できなければ Yu Gothic UI、Meiryo UI の順で選ぶ。場所名は 17 px（幅 180 px 未満では 15 px）、一覧は 15 px、補足情報は 14 px。一覧の行高は 33 px。
- 一覧、ツールバー、設定画面のラベルは DirectWrite のグレースケールアンチエイリアスで描画する。本文と補足情報は標準、見出しと操作ボタンはセミボールド。文字幅と省略位置も DirectWrite で計算する。
- 検索欄と設定画面の入力欄は、編集中と横スクロール時に Windows 標準の描画を使う。TXT・Markdown のプレビューには画面と同じ書体、その他のテキストプレビューには Consolas を使う。
- 圧縮と展開は同じ青系の背景で示す。圧縮ファイル内では「すべて展開」「選択を展開」を切り替え、表示外の選択件数をステータスバーに出す。確認画面の実行ボタンにも展開範囲を示す。
- 設定画面の幅は 504 px。展開対象が選択されている場合だけ、ファイル名の下に「選択した項目」と「すべての項目」のラジオボタンを表示する。設定画面は親ウィンドウとは別に、表示先の DPI に合わせて各部の位置とフォントを調整する。
- [フォーカス](https://www.affectui.com/design-system/focus) はキーボード操作時に青い 2 px の輪郭を描く。検索欄は入力中だけ境界線を強める。
- [モーション](https://www.affectui.com/design-system/motion) のホバーは 120 ms、cubic-bezier(0.22, 1, 0.36, 1)。Windows のアニメーション設定に従う。処理の開始や結果の表示をアニメーションの完了まで待たせない。
- ファイル選択、コンテキストメニュー、ウィンドウ枠などは Windows の標準動作に従う。テーマは Windows 連動、ライト、ダークを選べる。

実装は `native/text.h`、`native/paint.h`、`native/ui.cpp`、`native/platform.h`、`native/option_layout.h`、`native/selection.h` を参照。
