// Svelte compiler options: TypeScript support in .svelte files via vitePreprocess.
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";

export default {
  preprocess: vitePreprocess(),
};
