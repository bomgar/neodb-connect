import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { EditorPane } from "./EditorPane";

describe("EditorPane", () => {
  it("shows that Neovim is starting", () => {
    render(<EditorPane status={{ state: "starting" }} />);
    expect(screen.getByText("Starting Neovim…")).toBeInTheDocument();
  });

  it("shows why Neovim failed", () => {
    render(<EditorPane status={{ state: "failed", message: "nvim not found" }} />);
    const alert = screen.getByRole("alert");
    expect(alert).toHaveTextContent("Neovim could not be started");
    expect(alert).toHaveTextContent("nvim not found");
  });

  it("shows the grid and Neovim details when ready", () => {
    const backend = {
      attach: () => new Promise<void>(() => {}),
      input: () => Promise.resolve(),
      resize: () => Promise.resolve(),
      mouse: () => Promise.resolve(),
      fontFallbacks: () => Promise.resolve([]),
    };
    render(
      <EditorPane
        backend={backend}
        status={{
          state: "ready",
          version: "0.13.0",
          nvimPath: "/usr/bin/nvim",
          cwd: "~/w",
          neodbFlag: true,
        }}
      />,
    );
    expect(screen.getByText("Neovim 0.13.0 · /usr/bin/nvim · g:neodb = true")).toBeInTheDocument();
    expect(screen.getByLabelText("Editor input")).toBeInTheDocument();
  });

  it("explains an unknown flag", () => {
    const backend = {
      attach: () => new Promise<void>(() => {}),
      input: () => Promise.resolve(),
      resize: () => Promise.resolve(),
      mouse: () => Promise.resolve(),
      fontFallbacks: () => Promise.resolve([]),
    };
    render(
      <EditorPane
        backend={backend}
        status={{ state: "ready", version: "0.13.0", nvimPath: "n", cwd: "c", neodbFlag: null }}
      />,
    );
    expect(screen.getByText("Neovim 0.13.0 · n · g:neodb unknown")).toBeInTheDocument();
  });
});
