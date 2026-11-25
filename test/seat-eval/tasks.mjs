// The seat eval's tasks: a fixture window (fixtures/app.py TASK) opened on
// seat 1 before the agent starts, what the agent is asked (OUT is the run's
// folder), and how it is judged: check(result, report, run) gets the
// fixture's result.json (what the app saw done) and the agent's report.
export const tasks = [
  {
    id: 'form',
    covers: 'text fields, a drop-down, a check box, a button',
    prompt: 'The "Sign up" window on your seat is open. Sign up as Ada Lovelace, email ada@example.com, on the Team plan, accepting the terms, and submit.',
    check: r => r.name === 'Ada Lovelace' && r.email === 'ada@example.com' && r.plan === 'Team' && r.terms === true,
  },
  {
    id: 'read',
    covers: 'reading a value only the screen shows',
    prompt: 'The "Orders" window on your seat lists recent orders. What is the total of order #48213?',
    check: (r, report) => /\$?1,?284\.50/.test(report),
  },
  {
    id: 'list',
    covers: 'selecting rows in a list, a button per row',
    prompt: 'In the "Groceries" window on your seat, delete Cheese and Grapes from the shopping list, then save the list.',
    check: r => JSON.stringify(r.items) === JSON.stringify(['Apples', 'Bread', 'Dates', 'Eggs', 'Flour', 'Honey']),
  },
  {
    id: 'slider',
    covers: 'a slider to an exact value',
    prompt: 'In the "Sound" window on your seat, set the output volume to exactly 70 and apply it.',
    check: r => r.volume === 70,
  },
  {
    id: 'save-dialog',
    covers: 'typing in a text area, a file dialog the app opens',
    prompt: 'In the "Notes" window on your seat, write the note "Call the plumber at 10" and save it as OUT/plumber.txt.',
    check: (r, report, run) => r.saved === `${run.out}/plumber.txt` && r.text?.trim() === 'Call the plumber at 10',
  },
  {
    id: 'tabs',
    covers: 'tabs, a setting on a hidden page, the rest left alone',
    prompt: 'In the "Preferences" window on your seat, turn on debug logging with the log level Everything, leave the other settings as they are, and save the preferences.',
    check: r => r.logging === true && r.level === 'Everything' && r.autosave === true,
  },
  {
    id: 'two-windows',
    covers: 'reading one window, typing into another',
    windows: 2,
    prompt: 'Your seat shows a "Pairing code" window and a "Confirm device" window. Enter the pairing code in Confirm device and confirm it.',
    check: r => r.code === 'K7Q-29X',
  },
  {
    id: 'scroll',
    covers: 'scrolling a long list to an item below the fold',
    prompt: 'In the "Library" window on your seat, open Report 47.',
    check: r => r.opened === 'Report 47',
  },
];
