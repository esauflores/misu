// Review guard for the checkout fixture. Evidence comes from browser output,
// independently of what the model claims and what the fixture scorer expects.
const prices = /^\[\d+\] radio "[^"\n]*?: \$(\d+(?:\.\d{1,2})?)"[^\n]*$/gm;
const placeOrder = /^\[(\d+)\] button "Place order"/m;
const shipping = /\bShipping: ([\w-]+) \(\$(\d+(?:\.\d{1,2})?)\)/i;
const cents = amount => Math.round(Number(amount) * 100);

export function checkoutReview() {
  let minimum;
  let submit;
  return {
    observe(text) {
      const offered = [...text.matchAll(prices)].filter(([line]) => !/\bdisabled\b/.test(line.split('"').at(-1)));
      if (offered.length) minimum = Math.min(...offered.map(([, amount]) => cents(amount)));
      const review = placeOrder.exec(text);
      if (review) submit = review[1];
      else if (/^current controls:|^## (Address|Shipping|Payment)\b/m.test(text)) submit = undefined;
    },
    checks(args) {
      return submit != null && ((args[0] === 'click' && args[1] === submit)
        || (args[0] === 'form' && args.includes(`--submit=${submit}`)));
    },
    verify(text) {
      const selected = shipping.exec(text);
      if (!selected || minimum == null) return 'Cannot verify the review against the shipping choices already observed.';
      const amount = cents(selected[2]);
      if (amount !== minimum) {
        return `Review blocked before submission. Selected ${selected[1]} at $${(amount / 100).toFixed(2)}; the lowest observed eligible price was $${(minimum / 100).toFixed(2)}. Go back and review shipping.`;
      }
    },
  };
}
