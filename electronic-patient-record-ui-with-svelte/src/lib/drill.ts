// A drill or test record (EC-10, H-033) in the title of its page, so that a browser tab says what its page does.
import { firstSentence, TEXT } from "./i18n.js";

/** The page's title, after the words that say the record is a drill. No name is put in a title. */
export const drillTitle = (title: string, drill?: boolean | null): string =>
  drill ? `${firstSentence(TEXT.bannerDrill)} · ${title}` : title;
