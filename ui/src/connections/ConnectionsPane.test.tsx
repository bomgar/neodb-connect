import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { fakeConnectionBackend, pgDetails } from "../test/connectionBackend";
import { fakeTreeBackend, summary } from "../test/treeBackend";
import { ConnectionsPane } from "./ConnectionsPane";

describe("ConnectionsPane", () => {
  it("opens the create dialog from the header and closes it after saving", async () => {
    const conn = fakeConnectionBackend();
    render(
      <ConnectionsPane
        treeBackend={fakeTreeBackend([]).backend}
        connectionBackend={conn.backend}
      />,
    );
    fireEvent.click(screen.getAllByRole("button", { name: "New connection" })[0] as HTMLElement);
    expect(screen.getByRole("dialog", { name: "New connection" })).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText(/Id/), { target: { value: "f" } });
    fireEvent.change(screen.getByLabelText("Engine"), { target: { value: "sqlite" } });
    fireEvent.change(screen.getByLabelText("Database file"), { target: { value: "a.db" } });
    fireEvent.click(screen.getByRole("button", { name: "Create" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("edits and deletes from the context menu", async () => {
    const conn = fakeConnectionBackend(pgDetails);
    const remove = vi.fn().mockResolvedValue(undefined);
    render(
      <ConnectionsPane
        treeBackend={fakeTreeBackend([summary("local")]).backend}
        connectionBackend={conn.backend}
        remove={remove}
      />,
    );
    const row = await screen.findByRole("treeitem", { name: /local/ });
    fireEvent.contextMenu(row);
    fireEvent.click(screen.getByRole("menuitem", { name: "Edit…" }));
    expect(
      await screen.findByRole("dialog", { name: "Edit connection local" }),
    ).toBeInTheDocument();
    await waitFor(() =>
      expect((screen.getByLabelText("Host") as HTMLInputElement).value).toBe("db"),
    );
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

    fireEvent.contextMenu(row);
    fireEvent.click(screen.getByRole("menuitem", { name: "Delete…" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.contextMenu(row);
    fireEvent.click(screen.getByRole("menuitem", { name: "Delete…" }));
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(remove).toHaveBeenCalledWith("local"));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });
});
