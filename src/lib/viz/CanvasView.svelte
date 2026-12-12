<!--
  Canvas host shared by all three views: handles device pixel ratio, resizing,
  hover/click hit-testing and the 400 ms zoom transition. The chart itself is
  drawn by the `renderer` (sunburst, treemap or icicle).
-->
<script lang="ts">
  import { onMount } from "svelte";
  import type { ColorMode, IcicleOrientation, VizNode } from "../types";
  import type { Shape, ViewRenderer } from "./renderer";
  import { ease, interpolateShapes } from "./tween";

  interface Props {
    renderer: ViewRenderer;
    root: VizNode;
    orientation: IcicleOrientation;
    colorMode: ColorMode;
    dark: boolean;
    /** Theme colours for the canvas (see DrawStyle). */
    palette: { surface: string; track: string; ink: string; muted: string; gap: string; gapW: number };
    hoveredKey: string | null;
    selectedKey: string | null;
    onhover: (shape: Shape | null, x: number, y: number) => void;
    onzoomin: (shape: Shape) => void;
    onzoomout: () => void;
    onselect: (shape: Shape) => void;
    oncontext: (shape: Shape, x: number, y: number) => void;
  }

  let { renderer, root, orientation, colorMode, dark, palette, hoveredKey, selectedKey, onhover, onzoomin, onzoomout, onselect, oncontext }: Props =
    $props();

  let wrap: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let width = $state(0);
  let height = $state(0);

  // Not reactive: drawing state lives outside Svelte to keep 60 fps cheap.
  let target: Shape[] = [];
  let shown: Shape[] = [];
  let lastRoot: VizNode | null = null;
  let anim: { from: Shape[]; start: number } | null = null;
  let frame = 0;
  const DURATION = 400;

  const opts = () => ({ width, height, orientation });

  function requestDraw() {
    if (!frame) frame = requestAnimationFrame(draw);
  }

  function draw(now: number) {
    frame = 0;
    if (!canvas || width === 0 || height === 0) return;
    if (anim) {
      const t = Math.min(1, (now - anim.start) / DURATION);
      shown = interpolateShapes(anim.from, target, ease(t));
      if (t >= 1) {
        anim = null;
        shown = target;
      } else requestDraw();
    }
    const dpr = window.devicePixelRatio || 1;
    const ctx = canvas.getContext("2d")!;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);
    renderer.draw(ctx, shown, opts(), { colorMode, hoveredKey, selectedKey, dark, nowSecs: Date.now() / 1000, ...palette });
  }

  // Re-layout when the data, size or orientation changes; animate zooms.
  $effect(() => {
    const o = { width, height, orientation };
    if (o.width === 0 || o.height === 0) return;
    const next = renderer.layout(root, o);
    const zoomed = lastRoot !== null && lastRoot !== root && shown.length > 0;
    lastRoot = root;
    if (zoomed) anim = { from: shown, start: performance.now() };
    else shown = next;
    target = next;
    requestDraw();
  });

  // Redraw (no re-layout) on hover / colour / theme changes.
  $effect(() => {
    void [hoveredKey, selectedKey, colorMode, dark, palette];
    requestDraw();
  });

  $effect(() => {
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    requestDraw();
  });

  onMount(() => {
    const ro = new ResizeObserver(([e]) => {
      width = Math.floor(e.contentRect.width);
      height = Math.floor(e.contentRect.height);
    });
    ro.observe(wrap);
    return () => {
      ro.disconnect();
      if (frame) cancelAnimationFrame(frame);
    };
  });

  /** The drawing canvas, for image export. */
  export function getCanvas(): HTMLCanvasElement {
    return canvas;
  }

  function point(e: MouseEvent) {
    const r = canvas.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  }

  function hit(e: MouseEvent): Shape | null {
    return renderer.hitTest(target, point(e), opts());
  }

  function onmove(e: MouseEvent) {
    onhover(hit(e), e.clientX, e.clientY);
  }

  function onclick(e: MouseEvent) {
    const s = hit(e);
    if (!s) return;
    if (s.depth === 0) onzoomout();
    else if (s.node.kind === "dir" && s.node.id != null && s.node.hasChildren) onzoomin(s);
    else onselect(s);
  }

  function oncontextmenu(e: MouseEvent) {
    const s = hit(e);
    if (!s || s.node.id == null) return;
    e.preventDefault();
    oncontext(s, e.clientX, e.clientY);
  }
</script>

<div class="wrap" bind:this={wrap}>
  <canvas
    bind:this={canvas}
    style:width="{width}px"
    style:height="{height}px"
    style:cursor={hoveredKey ? "pointer" : "default"}
    onmousemove={onmove}
    onmouseleave={() => onhover(null, 0, 0)}
    {onclick}
    {oncontextmenu}
    aria-label="{renderer.mode} chart of disk usage"
  ></canvas>
</div>

<style>
  .wrap {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }
  canvas {
    display: block;
  }
</style>
