const usersManual = [
  { label: "はじめに", translations: { en: "Introduction" }, link: "/" },
  {
    label: "Getting Started",
    items: [
      {
        label: "セットアップ",
        translations: { en: "Setup" },
        items: [
          { label: "概要", translations: { en: "Overview" }, link: "/getting-started/setup/" },
          { label: "ハードウェア", translations: { en: "Hardware" }, link: "/getting-started/setup/hardware/" },
          { label: "ファームウェア", translations: { en: "Firmware" }, link: "/getting-started/setup/firmware/" },
          { label: "ホストのネットワーク設定", translations: { en: "Host Network Setup" }, link: "/getting-started/setup/network/" },
          { label: "ソフトウェア", translations: { en: "Software" }, link: "/getting-started/setup/software/" },
        ],
      },
      {
        label: "チュートリアル",
        translations: { en: "Tutorial" },
        items: [{ autogenerate: { directory: "getting-started/tutorial" } }],
      },
    ],
  },
  {
    label: "ガイド",
    translations: { en: "Guide" },
    items: [
      { autogenerate: { directory: "guide" } },
      {
        label: "ハードウェア",
        translations: { en: "Hardware" },
        items: [{ autogenerate: { directory: "hardware" } }],
      },
    ],
  },
  {
    label: "API リファレンス",
    translations: { en: "API Reference" },
    items: [
      {
        label: "基礎",
        translations: { en: "Basics" },
        items: [{ autogenerate: { directory: "api/basics" } }],
      },
      {
        label: "コマンド",
        translations: { en: "Commands" },
        items: [{ autogenerate: { directory: "api/command" } }],
      },
      {
        label: "計算ヘルパ",
        translations: { en: "Compute Helpers" },
        items: [{ autogenerate: { directory: "api/compute" } }],
      },
    ],
  },
  {
    label: "その他",
    translations: { en: "Misc" },
    items: [
      { autogenerate: { directory: "misc" } },
      {
        label: "リリースノート",
        translations: { en: "Release Notes" },
        link: "https://github.com/tixel-co-ltd/tixel-sdk/blob/main/CHANGELOG.md",
        attrs: { target: "_blank", rel: "noopener" },
      },
    ],
  },
];

export const sidebar = usersManual;
