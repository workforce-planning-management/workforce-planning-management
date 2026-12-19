// @vitest-environment node
// The emergency contact editor's fields (WPM-T756): what each accepts, and that only what changed is sent.
import { createRecordDraft } from "@lilydesignsystem/svelte-record-editor";
import { describe, expect, it } from "vitest";
import type { EmergencyContact } from "../../src/lib/api/types";
import {
  contactFields,
  contactValues,
  emailOk,
  phoneOk,
} from "../../src/lib/emergency-contact";

const WORDS = {
  name: "Name",
  relationship: "Relationship",
  phone: "Phone",
  altPhone: "Another phone",
  email: "Email",
  note: "Note",
  nameNeeded: "needs a name",
  relationshipNeeded: "needs a relationship",
  phoneNeeded: "needs a phone",
  emailNeeded: "needs an email",
};

const CONTACT: EmergencyContact = {
  pid: "c1",
  name: "Sam Lee",
  relationship: "Partner",
  phone: "+44 7700 900123",
  alt_phone: null,
  email: "sam@example.org",
  priority: 1,
  note: null,
  on_behalf: false,
};

const draft = () =>
  createRecordDraft(contactFields(WORDS), contactValues(CONTACT));

// The same examples as the service's own tests (`rules::emergency`), so the two rules cannot drift apart unseen.
describe("what the service accepts", () => {
  it.each([
    "+44 7700 900123",
    "(020) 7946-0018",
    "12345",
    "+٩٦٦ ٥٠ ١٢٣ ٤٥٦٧",
    "+৮৮০ ১৭১১ ২৩৪৫৬৭",
    "＋８１ ９０-１２３４-５６７８",
  ])("a number that could be dialled: %s", (phone) => {
    expect(phoneOk(phone)).toBe(true);
  });

  it.each(["1234", "+44 7700 900123 4567 89", "call me", "", "١٢٣٤", "²³⁴⁵⁶"])(
    "not a number that could be dialled: %s",
    (phone) => {
      expect(phoneOk(phone)).toBe(false);
    },
  );

  it("an email address has one @, text either side and a dot inside the domain", () => {
    expect(emailOk("sam@example.org")).toBe(true);
    for (const bad of [
      "sam",
      "@example.org",
      "sam@example",
      "sam@@example.org",
      "sam lee@example.org",
      "sam@.org",
      "sam@example.",
    ])
      expect(emailOk(bad), bad).toBe(false);
  });
});

describe("the editor's draft", () => {
  it("returns nothing when nothing changed, absent values included", () => {
    expect(draft().confirm()).toMatchObject({ kind: "done", patch: {} });
  });

  it("returns only what changed, and an empty string for a field that was cleared", () => {
    const d = draft();
    d.change("phone", " +44 7700 900456 ");
    d.change("email", "");
    expect(d.confirm()).toMatchObject({
      kind: "done",
      patch: { phone: "+44 7700 900456", email: "" },
    });
  });

  it("says which fields to correct, and accepts empty optional ones", () => {
    const d = draft();
    d.change("name", " ");
    d.change("relationship", "");
    d.change("phone", "n/a");
    d.change("alt_phone", "12");
    d.change("email", "nope");
    expect(d.confirm()).toMatchObject({
      kind: "invalid",
      first: "name",
      errors: {
        name: "needs a name",
        relationship: "needs a relationship",
        phone: "needs a phone",
        alt_phone: "needs a phone",
        email: "needs an email",
      },
    });
  });
});
