# Version 0.10.0 training notes

**Use synthetic data only. Not for clinical use.** Written from the changelog: the changed screens were not each opened and no trainer has tried these notes.

**Before anyone uses it:** teach that initials and numbered newborns go to a person, and that sign-out and Back behave differently.

## Role and workflow changes

| Role | What changed | Previous behaviour | Now |
|---|---|---|---|
| Receptionist, clinical administrator | Matching and registration | Initials such as J.P., or Twin 1 and Twin 2, could link under one number; "Register anyway" sent the first details | A person decides. Corrected details are checked again, and the button may need a second press. A future birth date is refused. |
| Clinician, nurse, allied health professional, on-duty clinician | Saving, printing, results, observations | A save with an unreadable answer looked done | The page says it is not known: read the record before entering it again. The emergency sheet prints within about two seconds and may say the print was not recorded as known. A critical limit inside the reference range is refused. |
| Pharmacist, vaccinator | Saving entries | As above | As above, where they record entries. |
| Auditor, safety officers | Audit and disputes | One judge was a set of words | One judge is a signed-in author with the same words, so more is listed as disputed. Disclosures entered in error are not counted. |
| Patient and proxy | My record | An outage could say no record is linked | The page says that the request failed. |

## Looks the same and behaves differently

Pressing Back after sign-out, or after leaving the site, loads the page again, and typed text that was not saved is gone. Signing out in one tab takes the others to the home page.

## Known defects, and what to do instead

Letters written together (JP) are still read as a name, and opposite recorded sex raises no conflict: check such pairs by hand. A session that ends by itself does not tell other tabs. Both JWT dependency alerts remain open.

## Words on screen

New messages about sign-in being unavailable, a sign-off that was recorded but could not be read again, and a future birth date. All translations are machine-written and unreviewed.
