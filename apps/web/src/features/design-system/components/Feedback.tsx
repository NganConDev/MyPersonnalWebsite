export function Feedback({
  kind,
  label,
  detail,
}: {
  kind: 'success' | 'warning' | 'error';
  label: string;
  detail: string;
}) {
  return (
    <p className="feedback">
      <strong className={kind}>{label}</strong> {detail}
    </p>
  );
}
