import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "./App";

describe("App", () => {
  it.each(["Connections", "Editor", "Results"])("shows the %s pane", (name) => {
    render(<App />);
    expect(screen.getByRole("region", { name })).toBeInTheDocument();
  });
});
