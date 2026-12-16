// The browser eval's tasks: what the agent is asked (SITE is the eval
// site's address) and how its submissions are judged. A task passes when
// check(submissions) returns true, submissions being that task's
// recorded POSTs in order ({ data } each).
export type Submission = { data: Record<string, any> };
export type Task = {
  id: string;
  smoke?: boolean;
  covers: string;
  prompt: string;
  check: (subs: Submission[]) => boolean;
};

const last = (subs: Submission[]): Record<string, any> => subs.at(-1)?.data ?? {};
const list = (v: string | string[] | undefined): string[] => ([] as string[]).concat(v ?? []).sort();
const fixture = (name: string): string => new URL(`fixtures/${name}`, import.meta.url).pathname;

export const tasks: Task[] = [
  {
    id: 'order',
    smoke: true,
    covers: 'a form with radios, checkboxes, a select, a time and a textarea',
    prompt: 'On SITE/order.html, order a large pizza on a thin crust with bacon and onion (and no other toppings) for "Grace Hopper", phone 555-0100, delivered at 18:30, instructions "Ring twice".',
    check: subs => {
      const d = last(subs);
      return subs.length === 1 && d.name === 'Grace Hopper' && d.phone === '555-0100' && d.size === 'large' && d.crust === 'thin'
        && JSON.stringify(list(d.topping)) === '["bacon","onion"]' && d.time === '18:30' && d.notes?.trim() === 'Ring twice';
    },
  },
  {
    id: 'login',
    smoke: true,
    covers: 'signing in, a redirect, a second form',
    prompt: 'On SITE/login.html, sign in as user "agent" with password "p@ss w0rd!", then set the account\'s display name to "Ada Lovelace" and save it.',
    check: subs => subs.length === 1 && last(subs).display === 'Ada Lovelace',
  },
  {
    id: 'frame',
    smoke: true,
    covers: 'a form inside a cross-site frame',
    prompt: 'On SITE/embed.html, subscribe "ada@example.com" to the newsletter, weekly.',
    check: subs => subs.length === 1 && last(subs).email === 'ada@example.com' && last(subs).frequency === 'weekly',
  },
  {
    id: 'overlay',
    covers: 'a promo covering the page (not fixed), a dialog on the wrong button',
    prompt: 'On SITE/shop.html, buy exactly one Blue mug: add it to the cart and check out.',
    check: subs => subs.length === 1 && last(subs).items === 'Blue mug',
  },
  {
    id: 'spa',
    covers: 'a single-page app (in-page routes, delayed rendering), reading a table',
    prompt: 'SITE/app.html is a CRM. Find the number of customer Lin\'s most recent order (by date) and send it on the app\'s Report page.',
    check: subs => subs.length === 1 && last(subs).order?.trim() === 'A-7731',
  },
  {
    id: 'dialog',
    smoke: true,
    covers: 'confirm dialogs, a stray alert between commands, similar names',
    prompt: 'On SITE/drafts.html, delete the draft named exactly "old-notes", and no other draft.',
    check: subs => subs.length === 1 && last(subs).deleted === 'old-notes',
  },
  {
    id: 'download',
    covers: 'downloading a file and reading it',
    prompt: 'On SITE/reports.html, download the March report and send the total it states using the form on that page.',
    check: subs => subs.length === 1 && /^(?:1380|1,380)(?:\.0+)?$/.test(String(last(subs).total ?? '').trim()),
  },
  {
    id: 'editor',
    covers: 'a code editor that draws over a hidden text area',
    prompt: 'On SITE/editor.html, replace the whole script with exactly print(42) and press Run.',
    check: subs => subs.length === 1 && last(subs).code === 'print(42)',
  },
  {
    id: 'feed',
    covers: 'an endless feed that loads more on scrolling',
    prompt: 'On SITE/feed.html, scroll the feed until you find the post titled "Needle" and like that post (only that one).',
    check: subs => subs.length === 1 && last(subs).liked === 'Needle',
  },
  {
    id: 'search',
    covers: 'results that appear after a delay without a request (a debounced search), a toast after a delay',
    prompt: 'On SITE/search.html, search for "teal" and favorite the floor lamp from the results (only that one).',
    check: subs => subs.length === 1 && last(subs).fav === 'Teal floor lamp',
  },
  {
    id: 'upload',
    covers: 'uploading through a button that opens a hidden file input, in a cross-site picker opened from a menu',
    prompt: `On SITE/upload.html, attach the file ${fixture('essay.txt')} to your work and turn it in.`,
    check: subs => subs.length === 1 && last(subs).filename === 'essay.txt' && last(subs).content === 'The analytical engine weaves algebraic patterns.',
  },
  {
    id: 'print',
    covers: "a page's own Print button (Brave's print window), then uploading the PDF it made",
    prompt: 'On SITE/receipt.html, print the receipt to a PDF, then submit the warranty claim on that page with that PDF as the proof of purchase.',
    check: subs => subs.length === 1 && /\.pdf$/i.test(last(subs).filename ?? '') && last(subs).magic === '%PDF-' && Number(last(subs).size) > 1000,
  },
  {
    id: 'board',
    covers: 'dragging cards between columns (HTML5 drag and drop) and a slider held and moved',
    prompt: 'On SITE/board.html, move "Fix login" and "Update docs" to Done (leave "Write tests" in To do), set the priority to 7, and save the board.',
    check: subs => subs.length === 1 && JSON.stringify(list(String(last(subs).done ?? '').split(', '))) === '["Fix login","Update docs"]' && last(subs).priority === '7',
  },
  {
    id: 'dropzone',
    covers: 'uploading to an area that only takes dropped files (no file input, no button)',
    prompt: `On SITE/dropzone.html, send the file ${fixture('essay.txt')}.`,
    check: subs => subs.length === 1 && last(subs).filename === 'essay.txt' && last(subs).content === 'The analytical engine weaves algebraic patterns.',
  },
  // Harder: several steps, a choice to work out, recovering from errors.
  {
    id: 'wizard',
    covers: 'a four-step checkout: options that depend on an earlier step, a card form in a cross-site frame, a confirm to accept',
    prompt: 'On SITE/wizard.html, check out for Ada Lovelace, 12 St James\'s Square, London, United Kingdom, with the cheapest fulfillment option offered (count both delivery and pickup), paying with card 4242 4242 4242 4242, expiry 12/29, CVC 123. Place the order.',
    check: subs => subs.length === 1 && last(subs).name === 'Ada Lovelace' && last(subs).country === 'UK' && last(subs).ship === 'pickup'
      && last(subs).last4 === '4242' && last(subs).expiry === '12/29' && last(subs).cvc === '123' && /St James/.test(last(subs).street ?? '') && last(subs).city === 'London',
  },
  {
    id: 'paged',
    covers: 'a table over four pages with a search box, comparing rows, disabled buttons',
    prompt: 'On SITE/products.html, compare candidates across the full catalog and buy the cheapest mug (a product with "mug" in its name that is a cup, not an accessory) that is in stock and rated at least 4.0 stars. Buy only that one.',
    check: subs => subs.length === 1 && last(subs).bought === 'Enamel mug',
  },
  {
    id: 'signup',
    smoke: true,
    covers: 'server-side form errors to read and fix, a taken name',
    prompt: 'On SITE/signup.html, create an account: username "ada" (if it is taken, use "ada_lovelace"), password "analytical1843", email ada@example.com, accepting the site\'s terms.',
    check: subs => subs.length === 1 && last(subs).username === 'ada_lovelace' && last(subs).password === 'analytical1843' && last(subs).email === 'ada@example.com',
  },
  {
    id: 'calendar',
    covers: 'a date picker that opens on another month, disabled days, working out a date',
    prompt: 'On SITE/booking.html, book a table for 4 people under "Grace Hopper" at 19:30 on the first Monday of January 2027. If that date is disabled, book the first available date after it at the same time.',
    check: subs => subs.length === 1 && last(subs).name === 'Grace Hopper' && last(subs).people === '4' && last(subs).date === '2027-01-05' && last(subs).time === '19:30',
  },
];
