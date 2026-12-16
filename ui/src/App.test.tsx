import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "./App";
import { workspaceInfo } from "./test/fixtures";

const never = () => new Promise<never>(() => {});

describe("App", () => {
  it.each(["Connections", "Editor", "Results"])("shows the %s pane", (name) => {
    render(<App loadWorkspace={never} />);
    expect(screen.getByRole("region", { name })).toBeInTheDocument();
  });

  it("shows the working directory once loaded", async () => {
    const load = () => Promise.resolve(workspaceInfo({ workingDir: "~/dbs" }));
    render(<App loadWorkspace={load} />);
    expect(await screen.findByText("~/dbs")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("shows startup problems", async () => {
    const load = () => Promise.resolve(workspaceInfo({ problems: ["config file is invalid"] }));
    render(<App loadWorkspace={load} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("config file is invalid");
  });

  it("shows when the workspace cannot be loaded", async () => {
    const load = () => Promise.reject("backend gone");
    render(<App loadWorkspace={load} />);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Cannot load workspace: backend gone",
    );
    expect(screen.getByText("Workspace unavailable")).toBeInTheDocument();
  });

  it("ignores results arriving after unmount", async () => {
    let resolve: (info: ReturnType<typeof workspaceInfo>) => void = () => {};
    const load = () =>
      new Promise<ReturnType<typeof workspaceInfo>>((r) => {
        resolve = r;
      });
    const { unmount } = render(<App loadWorkspace={load} />);
    unmount();
    resolve(workspaceInfo());
    await Promise.resolve();
  });
});
