<script lang="ts">
  // Upload or remove the patient's photo. It is its own record with its own version: neither touches the identity
  // fields being edited beside it. The page shows this anew for each patient, so nothing picked or typed for one is
  // there for the next (H-016, H-017).
  import { handle, type WriteMessage } from "./answers.js";
  import { sendBytes } from "./api.js";
  import { Busy } from "./busy.svelte.js";
  import { TEXT } from "./i18n.js";
  import { cleanPhoto } from "./photo-metadata.js";
  import Said from "./Said.svelte";

  let {
    patientId,
    shown,
    version,
    onchange,
    onconflict,
  }: {
    patientId: string;
    /** Whether there is a photo to remove. */
    shown: boolean;
    /** The latest photo record's version. Not that of the photo shown: after a withdrawal there is none, and numbering goes on. */
    version: number;
    /** After a write was done: read the photo's version again. */
    onchange: () => void | Promise<void>;
    /** Someone else changed the photo first. */
    onconflict: () => void;
  } = $props();

  const MAX_PHOTO = 512 * 1024;
  // One write at a time: a second click while the first is in flight is ignored, not sent.
  const busy = new Busy();
  let file = $state<File | null>(null);
  let reason = $state("");
  let message = $state<WriteMessage | null>(null);

  /** The picture without the place it was taken, the camera and the rest; or why it cannot be sent. */
  async function cleaned(f: File): Promise<Blob | string> {
    if (f.size > MAX_PHOTO) return TEXT.photoTooBig;
    if (!["image/png", "image/jpeg"].includes(f.type))
      return TEXT.photoWrongType;
    const bytes = cleanPhoto(new Uint8Array(await f.arrayBuffer()), f.type);
    if (!bytes) return TEXT.photoWrongType;
    if (bytes.length > MAX_PHOTO) return TEXT.photoTooBig;
    return new Blob([bytes], { type: f.type });
  }

  async function send(withdraw: boolean) {
    message = null;
    // Taken before anything is awaited: the page may move to another patient while the file is read (H-016, H-017).
    const forId = patientId;
    let body: Blob | null = null;
    if (!withdraw) {
      const made = file ? await cleaned(file) : TEXT.photoPick;
      if (patientId !== forId) return;
      if (typeof made === "string") {
        message = made;
        return;
      }
      body = made;
    }
    // eslint-disable-next-line svelte/prefer-svelte-reactivity -- a query string built once, not state
    const q = new URLSearchParams({ expected_version: String(version) });
    if (reason.trim()) q.set("reason", reason.trim());
    const res = await sendBytes(
      withdraw ? "POST" : "PUT",
      `/api/patients/${forId}/photo${withdraw ? "/withdraw" : ""}?${q}`,
      body,
    );
    if (patientId !== forId) return;
    if (res.status === 409) {
      onconflict();
      return;
    }
    await handle(res, (m) => (message = m), {
      ok: {
        say: withdraw ? TEXT.photoRemoved : TEXT.photoSaved,
        then: async () => {
          file = null;
          reason = "";
          await onchange();
        },
      },
    });
  }
</script>

<section aria-labelledby="photo-h">
  <h2 id="photo-h">{TEXT.photoTitle}</h2>
  <label for="photo-file">{TEXT.photoFile}</label>
  <input
    id="photo-file"
    type="file"
    accept="image/png,image/jpeg"
    onchange={(e) => (file = e.currentTarget.files?.[0] ?? null)}
  />
  <label for="photo-why">{TEXT.photoWhy}</label>
  <input id="photo-why" bind:value={reason} autocomplete="off" />
  <button
    type="button"
    disabled={busy.on}
    onclick={() => void busy.run(() => send(false))}
  >
    {TEXT.photoUpload}
  </button>
  {#if shown}
    <button
      type="button"
      disabled={busy.on}
      onclick={() => void busy.run(() => send(true))}
    >
      {TEXT.photoWithdraw}
    </button>
  {/if}
  <Said bind:message />
</section>
