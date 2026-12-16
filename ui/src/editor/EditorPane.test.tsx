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

  it("shows version, executable, cwd and flag when ready", () => {
    render(
      <EditorPane
        status={{
          state: "ready",
          version: "0.13.0",
          nvimPath: "/usr/bin/nvim",
          cwd: "~/.local/share/neodb-connect",
          neodbFlag: true,
        }}
      />,
    );
    for (const text of ["0.13.0", "/usr/bin/nvim", "~/.local/share/neodb-connect", "true"]) {
      expect(screen.getByText(text)).toBeInTheDocument();
    }
  });

  it("explains an unknown flag", () => {
    render(
      <EditorPane
        status={{ state: "ready", version: "0.13.0", nvimPath: "n", cwd: "c", neodbFlag: null }}
      />,
    );
    expect(screen.getByText("unknown (Neovim did not answer)")).toBeInTheDocument();
  });
});
