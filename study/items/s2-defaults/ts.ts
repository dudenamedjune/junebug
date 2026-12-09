const ages = new Map<string, number>().set("ana", 31).set("bo", 25);
const ana = ages.get("ana") ?? 0;
const cy = ages.get("cy") ?? 0;
console.log(`${ana + cy}`);
