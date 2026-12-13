const DEMO_PREFIX = "jb-demo:";

export const demoIdFromSource = (source: string): string | null => {
  if (!source.startsWith(DEMO_PREFIX)) {
    return null;
  }
  const id = source.slice(DEMO_PREFIX.length);
  if (id.length === 0) {
    return null;
  }
  return id;
};

export const WorkbenchDemoSlot = ({
  id,
  description,
}: {
  readonly id: string;
  readonly description: string;
}) => (
  <div className="jb-demo-slot" data-demo-slot={id} role="region" aria-label={description}>
    <p>{description}</p>
  </div>
);
