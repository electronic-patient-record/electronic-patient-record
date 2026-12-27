<script lang="ts">
  // What came of the last write (CQ-78, H-018). "Recorded" beside a form that is being filled in again reads as if it were
  // about what is being typed, so it goes at the first change to a field near it. A refusal, or that it is not known
  // whether it was saved, stays until the page says something else.
  import type { WriteMessage } from "./answers.js";

  let { message = $bindable() }: { message: WriteMessage | null } = $props();

  function near(p: HTMLElement) {
    const around = p.closest("section, main") ?? p.parentElement;
    const typing = () => {
      if (message && typeof message !== "string" && message.kind === "saved")
        message = null;
    };
    around?.addEventListener("input", typing);
    return () => around?.removeEventListener("input", typing);
  }
</script>

{#if message}<p role="status" {@attach near}>
    {typeof message === "string" ? message : message.text}
  </p>{/if}
