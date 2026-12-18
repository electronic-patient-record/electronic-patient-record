<script lang="ts">
  // When the page was read, for a page that does not look again by itself (EC-12, H-016): the summary and the emergency
  // sheet. Each look is an audited read, and a sheet somebody is acting on must not change under them, so it says its
  // age, says so louder when it is old or could not be read again, and has a button to read it again.
  import { siteWhenText } from "./access-log.js";
  import { dataAge } from "./data-age.js";
  import { TEXT } from "./i18n.js";

  let {
    lastRead,
    failed,
    zone = "UTC",
    busy = false,
    list = false,
    onagain,
  }: {
    lastRead: Date;
    /** The last try to read it again got no answer. */
    failed: boolean;
    zone?: string;
    busy?: boolean;
    /** It is a list across patients, not one patient's record. */
    list?: boolean;
    onagain: () => void;
  } = $props();

  let now = $state(new Date());
  $effect(() => {
    const tick = () => (now = new Date());
    const timer = setInterval(tick, 15_000);
    // A computer that slept, or a tab in the background, has timers that are late.
    document.addEventListener("visibilitychange", tick);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", tick);
    };
  });
  const stale = $derived(dataAge(lastRead, now, failed)?.stale);
  const say = (words: string) =>
    words.replace("{time}", () => siteWhenText(lastRead.toISOString(), zone));
</script>

{#if stale}
  <p role="alert">
    <strong>
      {say(
        !failed
          ? TEXT.dataReadOld
          : list
            ? TEXT.listMayBeOld
            : TEXT.dataMayBeOld,
      )}
    </strong>
  </p>
{:else}
  <p class="read-at">{say(list ? TEXT.listReadAt : TEXT.dataReadAt)}</p>
{/if}
<p class="no-print">
  <button type="button" disabled={busy} onclick={onagain}>
    {TEXT.dataReadAgain}
  </button>
</p>
