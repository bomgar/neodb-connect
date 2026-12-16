import type { ReactNode } from "react";

export type PaneProps = {
  /** Shown in the pane header and used as the accessible region name. */
  title: string;
  /** Secondary information shown at the right of the header. */
  detail?: ReactNode;
  children?: ReactNode;
};

/** A titled region of the main window. */
export function Pane({ title, detail, children }: PaneProps) {
  return (
    <section className="pane" aria-label={title}>
      <header className="pane-header">
        <span>{title}</span>
        {detail !== undefined && <span className="pane-detail">{detail}</span>}
      </header>
      <div className="pane-body">{children}</div>
    </section>
  );
}
