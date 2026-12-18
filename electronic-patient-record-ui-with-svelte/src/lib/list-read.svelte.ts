// When a list across patients was read, and whether to keep it when it is read again (EC-12, H-016). A worklist is not read
// again by itself, since each read is audited, so it says its age (`DataAge.svelte`). A reading that gets no answer
// leaves the list on screen and says it may be old: an empty page could be read as nothing to do.
import { SvelteDate } from "svelte/reactivity";
import { noAnswer } from "./data-age.js";

export class ListRead {
  /** When what is shown was read; null when nothing is shown. */
  at = $state<Date | null>(null);
  /** The last try to read it again got no answer. */
  failed = $state(false);

  /**
   * Told of every answer, and whether a list is shown that this reading was to replace. True when that list stays: the
   * page then changes nothing. An answer that the list may not be shown takes it away.
   */
  keeps(status: number, shown: boolean): boolean {
    if (shown && this.at && noAnswer(status)) {
      this.failed = true;
      return true;
    }
    this.failed = false;
    this.at = status === 200 ? new SvelteDate() : null;
    return false;
  }
}
