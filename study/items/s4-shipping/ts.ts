type Order = { items: number; rush: boolean };

function shipping(order: Order): string {
  if (order.items === 0) return "nothing to ship";
  if (order.items > 10) return "freight";
  return order.rush ? "express" : "standard";
}

for (const order of [{ items: 0, rush: true }, { items: 12, rush: false }, { items: 3, rush: true }]) {
  console.log(shipping(order));
}
