// The link with which a guest joins: the page's address with the host's ticket in the fragment,
// as in `https://…/#join=<ticket>`. The fragment is never sent to the web server. The fragment
// is untrusted input: it is read here, once, and the ticket itself is parsed by the bindings when
// the guest joins.

/** The fragment's parameter that holds the ticket. */
const JOIN = "join";

/** The fragment (with its leading `#`) of a link that joins with `ticket`. */
export function joinFragment(ticket: string): string {
  return `#${new URLSearchParams([[JOIN, ticket]]).toString()}`;
}

/** The link that joins with `ticket`, on the page at `page` (its query and fragment dropped). */
export function joinLink(page: string, ticket: string): string {
  const url = new URL(page);
  url.search = "";
  url.hash = joinFragment(ticket);
  return url.toString();
}

/** The ticket in a URL fragment (with or without its leading `#`), if it holds one. */
export function joinTicket(fragment: string): string | undefined {
  const ticket = new URLSearchParams(fragment.replace(/^#/, "")).get(JOIN);
  return ticket === null || ticket === "" ? undefined : ticket;
}
