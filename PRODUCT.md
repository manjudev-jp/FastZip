# Product
<!-- impeccable:product-schema 1 -->

## Platform
Windows desktop

## Stack
Windows x64。Rust の処理エンジンと C++17 の Win32 UI を単体 EXE にリンクする。

## Users
Windows のエクスプローラーからファイルを扱う日本語ユーザー。圧縮と展開を同じ頻度で使う。

## Product Purpose
ファイルをまとめて圧縮する。受け取った圧縮ファイルを展開前に確認し、必要な項目だけ取り出せる。

## Positioning
ローカルで使う軽量な圧縮・展開ツール。エクスプローラーからの操作にも対応する。

## Operating Context
起動直後からどちらの操作にもすぐ進めること。マウス、ドロップ、キーボードを併用する。

## Capabilities and Constraints
ZIP、7z、tar.gz。通常の起動で中身を表示し、右クリックから展開できる。Windows 連携は任意。圧縮と展開の設定は実行前だけ表示する。最小サイズは 800 × 540。

## Brand Commitments
FastZip。日本語表記は「圧縮ファイル」に統一する。

## Evidence on Hand
機能は README.md、操作例は scripts/test-native.ps1、アプリアイコンは icons/icon.ico を参照する。

## Product Principles
操作を待たせない。中身と展開対象を区別する。ユーザーが選んだ項目を保持する。

## Accessibility & Inclusion
明暗テーマ、動きを減らす設定、キーボード操作、フォーカス表示に対応する。
