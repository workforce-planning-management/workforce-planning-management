// Editing an emergency contact (WPM-R40, WPM-T756): the fields of the record editor and what each one accepts. Pure: no
// service call, and every word is the caller's. The service decides (`rules::emergency`); these checks mirror it so that a
// person is told which field to correct, in their language, before anything is sent.

import {
  required,
  type RecordField,
  type RecordValues,
} from "@lilydesignsystem/svelte-record-editor";
import type { EmergencyContact } from "./api/types";

export type ContactKey =
  "name" | "relationship" | "phone" | "alt_phone" | "email" | "note";

/** The words the editor shows: labels, then what to do when a field is not acceptable. */
export interface ContactWords {
  name: string;
  relationship: string;
  phone: string;
  altPhone: string;
  email: string;
  note: string;
  nameNeeded: string;
  relationshipNeeded: string;
  phoneNeeded: string;
  emailNeeded: string;
}

/**
 * Whether a number could be dialled: 5 to 15 digits of any script and `+ - ( ) .` or spaces, with the full-width forms an
 * East Asian keyboard types.
 */
export function phoneOk(phone: string): boolean {
  if (!/^[\p{Nd}+\-(). ＋－（）．\u{3000}]+$/u.test(phone)) return false;
  const digits = phone.match(/\p{Nd}/gu)?.length ?? 0;
  return digits >= 5 && digits <= 15;
}

/** The shape of an email address: one `@`, text either side, a dot inside the domain, no spaces. */
export function emailOk(email: string): boolean {
  const [local, domain, ...rest] = email.split("@");
  if (!local || !domain || rest.length > 0 || /\s/.test(email)) return false;
  return (
    domain.includes(".") && !domain.startsWith(".") && !domain.endsWith(".")
  );
}

/** The editor's fields, in the order the panel asks for them. An optional field left empty is accepted. */
export function contactFields(words: ContactWords): RecordField<ContactKey>[] {
  const optional =
    (ok: (value: string) => boolean, message: string) => (value: string) =>
      value === "" || ok(value) ? undefined : message;
  const text = { maxlength: 200, autocomplete: "off" };
  const tel = { type: "tel", autocomplete: "off" };
  return [
    {
      key: "name",
      kind: "text",
      label: words.name,
      attributes: text,
      validate: [required(words.nameNeeded)],
    },
    {
      key: "relationship",
      kind: "text",
      label: words.relationship,
      attributes: text,
      validate: [required(words.relationshipNeeded)],
    },
    {
      key: "phone",
      kind: "text",
      label: words.phone,
      attributes: tel,
      validate: [(value) => (phoneOk(value) ? undefined : words.phoneNeeded)],
    },
    {
      key: "alt_phone",
      kind: "text",
      label: words.altPhone,
      attributes: tel,
      validate: [optional(phoneOk, words.phoneNeeded)],
    },
    {
      key: "email",
      kind: "text",
      label: words.email,
      attributes: { type: "email", autocomplete: "off" },
      validate: [optional(emailOk, words.emailNeeded)],
    },
    {
      key: "note",
      kind: "text",
      label: words.note,
      attributes: { maxlength: 500, autocomplete: "off" },
    },
  ];
}

/** A contact as the editor holds it: every value a string, an absent one empty. */
export function contactValues(c: EmergencyContact): RecordValues<ContactKey> {
  return {
    name: c.name,
    relationship: c.relationship,
    phone: c.phone,
    alt_phone: c.alt_phone ?? "",
    email: c.email ?? "",
    note: c.note ?? "",
  };
}
