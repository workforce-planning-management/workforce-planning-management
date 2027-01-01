<!--
  Emergency contacts: people to reach if something happens to the worker.
  Third-party personal data — only the worker and HR can see or change
  them, so the panel renders nothing for anyone else (the service refuses
  the read with 403).
-->
<script lang="ts">
  import {
    RecordEditor,
    RecordEditorDialog,
    createRecordDraft,
    type RecordDraft,
  } from "@lilydesignsystem/svelte-record-editor";
  import { contactFields, contactValues, type ContactKey } from "#lib/emergency-contact.js";
  import { guardedLoad } from "#lib/loader.svelte.js";
  import { errorText } from "#lib/write.js";
  import ErrorNote from "#lib/components/ErrorNote.svelte";
  import {
    addEmergencyContact,
    listEmergencyContacts,
    myEmergencyContacts,
    removeEmergencyContact,
    updateEmergencyContact,
  } from "#lib/api/wpm.js";
  import { ApiError } from "#lib/api/client.js";
  import type { EmergencyContact } from "#lib/api/types.js";
  import { t, tf } from "#lib/i18n.svelte.js";

  let {
    workerPid,
    mine = false,
  }: {
    workerPid: string;
    /** The panel is the signed-in person's own: read and change it by `/me`, which the policy lets a person do. */
    mine?: boolean;
  } = $props();
  const contactsApi = $derived(
    mine
      ? {
          list: () => myEmergencyContacts.list(workerPid),
          add: (contact: Parameters<typeof addEmergencyContact>[1]) =>
            myEmergencyContacts.add(workerPid, contact),
          update: myEmergencyContacts.update,
          remove: myEmergencyContacts.remove,
        }
      : {
          list: () => listEmergencyContacts(workerPid),
          add: (contact: Parameters<typeof addEmergencyContact>[1]) =>
            addEmergencyContact(workerPid, contact),
          update: updateEmergencyContact,
          remove: removeEmergencyContact,
        },
  );

  let contacts = $state<EmergencyContact[]>([]);
  let allowed = $state(true);
  let pending = $state(false);
  let revision = 0;
  let readError = $state<string | null>(null);
  let error = $state<string | null>(null);
  /** The list has been read: until then, and when it could not be, nothing is said about there being none. */
  let read = $state(false);
  let name = $state("");
  let relationship = $state("");
  let phone = $state("");
  let altPhone = $state("");
  let email = $state("");
  let note = $state("");

  const message = (cause: unknown) => (errorText(cause));

  const load = guardedLoad(
    () => contactsApi.list(),
    (rows) => {
      readError = null;
      read = true;
      contacts = rows;
      allowed = true;
    },
    (cause) => {
      read = false;
      contacts = [];
      // Not the worker or HR: not an error, just not theirs to see.
      if (cause instanceof ApiError && (cause.status === 403 || cause.status === 401)) {
        allowed = false;
      } else {
        readError = message(cause);
      }
    },
  );

  $effect(() => {
    void workerPid;
    void load();
  });

  async function run(action: () => Promise<unknown>) {
    if (pending || saving) return;
    pending = true;
    error = null;
    try {
      await action();
      contacts = [];
      read = false;
      await load();
    } catch (cause) {
      error = message(cause);
    } finally {
      pending = false;
    }
  }

  // Changing a contact (WPM-T756): a draft made when the editor opens, and a save that sends only what changed, so a
  // field the person did not touch is never written back over a newer value.
  let editing = $state.raw<{ pid: string; draft: RecordDraft<ContactKey> } | null>(null);
  let editError = $state<string | null>(null);
  let saving = $state(false);

  function edit(c: EmergencyContact) {
    const fields = contactFields({
      name: t("common.name"),
      relationship: t("contacts.relationship"),
      phone: t("contacts.phone"),
      altPhone: t("contacts.altPhone"),
      email: t("contacts.email"),
      note: t("contacts.note"),
      nameNeeded: t("contacts.nameNeeded"),
      relationshipNeeded: t("contacts.relationshipNeeded"),
      phoneNeeded: t("contacts.phoneNeeded"),
      emailNeeded: t("contacts.emailNeeded"),
    });
    editError = null;
    editing = { pid: c.pid, draft: createRecordDraft(fields, contactValues(c)) };
  }

  async function save(pid: string, patch: Partial<Record<ContactKey, string>>) {
    if (Object.keys(patch).length === 0) {
      editing = null;
      return;
    }
    if (saving || pending) return;
    saving = true;
    error = null;
    editError = null;
    try {
      await contactsApi.update(pid, patch);
      editing = null;
      await load();
    } catch (cause) {
      // The editor stays open with what the person typed, so they can try again.
      editError = message(cause);
    } finally {
      saving = false;
    }
  }
</script>

{#if allowed}
  <section class="panel" data-testid="emergency-contacts">
    <h2>{t("contacts.title")}</h2>
    <p class="muted">{t("contacts.hint")}</p>
    {#if error}<ErrorNote testid="error" message={error} />{/if}
    {#if readError}
      <ErrorNote testid="error" message={readError} />
      <button type="button" onclick={() => void load()}>{t("common.retry")}</button>
    {/if}
    <ol data-testid="contact-list">
      {#each contacts as c (c.pid)}
        <li>
          <strong>{c.name}</strong>
          <span class="muted">— {c.relationship}</span>
          · <a href={`tel:${c.phone.replace(/[^+\d]/g, "")}`}>{c.phone}</a>
          {#if c.alt_phone}· <a href={`tel:${c.alt_phone.replace(/[^+\d]/g, "")}`}>{c.alt_phone}</a>{/if}
          {#if c.email}· <a href={`mailto:${c.email}`}>{c.email}</a>{/if}
          {#if c.note}<span class="muted">— {c.note}</span>{/if}
          <button
            type="button"
            disabled={pending}
            data-testid="contact-edit"
            aria-label={tf("contacts.editNamed", { name: c.name })}
            onclick={() => edit(c)}
          >
            {t("contacts.edit")}
          </button>
          <button type="button" disabled={pending || saving} onclick={() => void run(() => contactsApi.remove(c.pid))}>
            {t("contacts.remove")}
          </button>
        </li>
      {:else}
        {#if read}<li class="muted">{t("contacts.none")}</li>{/if}
      {/each}
    </ol>
    <form
      oninput={() => revision++}
      onsubmit={(event) => {
        event.preventDefault();
        void run(async () => {
          const submitted = revision;
          await contactsApi.add({
            name: name.trim(),
            relationship: relationship.trim(),
            phone: phone.trim(),
            ...(altPhone.trim() ? { alt_phone: altPhone.trim() } : {}),
            ...(email.trim() ? { email: email.trim() } : {}),
            ...(note.trim() ? { note: note.trim() } : {}),
          });
          if (revision === submitted) name = relationship = phone = altPhone = email = note = "";
        });
      }}
    >
      <label>{t("common.name")} <input bind:value={name} required maxlength="200" data-testid="contact-name" /></label>
      <label>{t("contacts.relationship")} <input bind:value={relationship} required maxlength="200" data-testid="contact-relationship" /></label>
      <label>{t("contacts.phone")} <input type="tel" bind:value={phone} required data-testid="contact-phone" /></label>
      <label>{t("contacts.altPhone")} <input type="tel" bind:value={altPhone} /></label>
      <label>{t("contacts.email")} <input type="email" bind:value={email} /></label>
      <label>{t("contacts.note")} <input bind:value={note} maxlength="500" /></label>
      <button type="submit" disabled={!read || pending || saving} data-testid="contact-add">{t("contacts.add")}</button>
    </form>
    {#if editing}
      {const { pid, draft } = $derived(editing)}
      <RecordEditorDialog
        open
        heading={t("contacts.editTitle")}
        closeLabel={t("ovs.close")}
        placement="side"
        busy={saving}
        data-testid="contact-editor"
        onrequestclose={() => (editing = null)}
      >
        {#if editError}<ErrorNote testid="contact-edit-error" message={editError} />{/if}
        <RecordEditor
          {draft}
          label={t("contacts.editTitle")}
          confirmLabel={t("common.save")}
          cancelLabel={t("details.cancel")}
          busy={saving}
          onconfirm={({ patch }) => void save(pid, patch)}
          oncancel={() => (editing = null)}
        />
      </RecordEditorDialog>
    {/if}
  </section>
{/if}
