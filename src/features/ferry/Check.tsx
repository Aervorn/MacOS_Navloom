/** Case à cocher à trois états : rien, une partie, tout. */
export function Check(props: { checked: number; total: number; label: string; onChange: () => void }) {
  const all = props.total > 0 && props.checked === props.total;
  return (
    <input
      type="checkbox"
      aria-label={props.label}
      checked={all}
      // `indeterminate` (le tiret) n'existe pas en HTML : on le pose sur l'élément une fois affiché.
      ref={(input) => {
        if (input) input.indeterminate = !all && props.checked > 0;
      }}
      onChange={props.onChange}
    />
  );
}
