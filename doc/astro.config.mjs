// @ts-check
import { fileURLToPath } from "node:url";
import { defineConfig } from "astro/config";
import starlight from "@astrojs/starlight";
import starlightVersions from "starlight-versions";
import { sidebar } from "./src/sidebar.mjs";

/** @type {import("starlight-versions").StarlightVersionsUserConfig["versions"]} */
const versions = [{ slug: "0.0.x" }];

/** @type {import("vite").Plugin} */
const noVersionsConfig = {
  name: "no-versions-config",
  resolveId: (id) => (id === "virtual:starlight-versions-config" ? "\0" + id : undefined),
  load: (id) =>
    id === "\0virtual:starlight-versions-config"
      ? 'export default { current: { label: "git" }, versions: [], versionsBySlug: {} };'
      : undefined,
};

// https://astro.build/config
export default defineConfig({
  site: "https://tixel-co-ltd.github.io",
  base: "/tixel-sdk",
  vite: {
    plugins: versions.length === 0 ? [noVersionsConfig] : [],
    resolve: {
      alias: {
        "@codes": fileURLToPath(new URL("./codes", import.meta.url)),
        "@components": fileURLToPath(new URL("./src/components", import.meta.url)),
        "@lib": fileURLToPath(new URL("./src/lib", import.meta.url)),
      },
    },
  },
  integrations: [
    starlight({
      title: "Tixel SDK",
      expressiveCode: {
        defaultProps: {
          overridesByLang: {
            "bash,batch,bat,cmd,console,nu,nushell,powershell,ps,ps1,psd1,psm1,sh,shell,shellscript,shellsession,zsh":
              { frame: "none" },
          },
        },
        styleOverrides: {
          codeLineHeight: "1.3",
          codeFontFamily:
            'Menlo, Consolas, "Cascadia Mono", "DejaVu Sans Mono", "Noto Sans Mono", ui-monospace, monospace',
        },
      },
      components: {
        Sidebar: "./src/components/Sidebar.astro",
        PageTitle: "./src/components/PageTitle.astro",
        Banner: "./src/components/Banner.astro",
        ThemeSelect: "./src/components/ThemeSelect.astro",
        Head: "./src/components/Head.astro",
      },
      locales: {
        root: { label: "日本語", lang: "ja" },
        en: { label: "English", lang: "en" },
      },
      social: [
        {
          icon: "github",
          label: "GitHub",
          href: "https://github.com/tixel-co-ltd/tixel-sdk",
        },
      ],
      customCss: ["./src/styles/math.css", "./src/styles/sidebar.css", "./src/styles/footnotes.css"],
      head: [
        {
          tag: "script",
          content:
            "try{if(localStorage.getItem('txl-sidebar-collapsed')==='1')document.documentElement.classList.add('txl-sidebar-collapsed')}catch(e){}",
        },
        {
          tag: "script",
          attrs: { src: "/tixel-sdk/txl-sidebar.js", defer: true },
        },
      ],
      plugins:
        versions.length === 0 ? [] : [starlightVersions({ current: { label: "git" }, versions })],
      sidebar,
    }),
  ],
});
