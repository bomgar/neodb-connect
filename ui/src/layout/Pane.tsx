import type { ReactNode } from "react";

export type PaneProps = {
  /** Shown in the pane header and used as the accessible region name. */
  title: string;
  children?: ReactNode;
};

/** A titled region of the main window. */
export function Pane({ title, children }: PaneProps) {
  return (
    <section className="pane" aria-label={title}>
      <header className="pane-header">{title}</header>
      <div className="pane-body">{children}</div>
    </section>
  );
}
