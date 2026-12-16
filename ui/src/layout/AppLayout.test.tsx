import { render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { AppLayout } from "./AppLayout";

function renderLayout() {
  return render(
    <AppLayout
      tree={<div data-testid="tree-content" />}
      editor={<div data-testid="editor-content" />}
      results={<div data-testid="results-content" />}
    />,
  );
}

describe("AppLayout", () => {
  it("renders all three slots", () => {
    renderLayout();
    expect(screen.getByTestId("tree-content")).toBeInTheDocument();
    expect(screen.getByTestId("editor-content")).toBeInTheDocument();
    expect(screen.getByTestId("results-content")).toBeInTheDocument();
  });

  it("separates tree from work area and editor from results", () => {
    renderLayout();
    const separators = screen.getAllByRole("separator");
    expect(separators).toHaveLength(2);
  });

  it("nests editor and results in one vertical group, beside the tree", () => {
    const { container } = renderLayout();
    const work = container.querySelector("#layout-work");
    expect(work).not.toBeNull();
    const workArea = within(work as HTMLElement);
    expect(workArea.getByTestId("editor-content")).toBeInTheDocument();
    expect(workArea.getByTestId("results-content")).toBeInTheDocument();
    expect(workArea.queryByTestId("tree-content")).toBeNull();
  });

  it("makes separators keyboard-focusable for resizing", () => {
    renderLayout();
    for (const separator of screen.getAllByRole("separator")) {
      expect(separator).toHaveAttribute("tabindex", "0");
    }
  });
});
