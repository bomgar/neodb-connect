import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ProblemsBanner } from "./ProblemsBanner";

describe("ProblemsBanner", () => {
  it("renders nothing without problems", () => {
    const { container } = render(<ProblemsBanner problems={[]} />);
    expect(container).toBeEmptyDOMElement();
  });

  it("lists each problem in an alert", () => {
    render(<ProblemsBanner problems={["first", "second"]} />);
    const alert = screen.getByRole("alert");
    expect(screen.getAllByRole("listitem").map((li) => li.textContent)).toEqual([
      "first",
      "second",
    ]);
    expect(alert).toBeInTheDocument();
  });
});
