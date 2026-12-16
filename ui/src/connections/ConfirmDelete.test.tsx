import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ConfirmDelete } from "./ConfirmDelete";

describe("ConfirmDelete", () => {
  it("explains that SQL files are kept and deletes on confirm", async () => {
    const remove = vi.fn().mockResolvedValue(undefined);
    const onDeleted = vi.fn();
    render(<ConfirmDelete id="local" remove={remove} onClose={vi.fn()} onDeleted={onDeleted} />);
    expect(screen.getByRole("dialog", { name: "Delete connection local?" })).toHaveTextContent(
      "connections/local/sql/ are kept",
    );
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(onDeleted).toHaveBeenCalled());
    expect(remove).toHaveBeenCalledWith("local");
  });

  it("shows failures and allows retrying", async () => {
    const remove = vi.fn().mockRejectedValueOnce("permission denied").mockResolvedValue(undefined);
    const onDeleted = vi.fn();
    render(<ConfirmDelete id="local" remove={remove} onClose={vi.fn()} onDeleted={onDeleted} />);
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("permission denied");
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(onDeleted).toHaveBeenCalled());
  });
});
