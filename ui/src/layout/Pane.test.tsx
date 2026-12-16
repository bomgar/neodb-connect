import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Pane } from "./Pane";

describe("Pane", () => {
  it("is a region named by its title", () => {
    render(<Pane title="Results">content</Pane>);
    const region = screen.getByRole("region", { name: "Results" });
    expect(region).toHaveTextContent("Results");
    expect(region).toHaveTextContent("content");
  });

  it("renders without children", () => {
    render(<Pane title="Empty" />);
    expect(screen.getByRole("region", { name: "Empty" })).toBeInTheDocument();
  });
});
