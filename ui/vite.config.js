import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
export default defineConfig({
 plugins:[svelte()],
 resolve:{conditions: process.env.VITEST ? ['browser'] : undefined},
 test:{environment:'jsdom'}
})
