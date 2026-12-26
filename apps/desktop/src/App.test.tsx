import "@testing-library/jest-dom/vitest";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { App } from "./App";

vi.mock("@/companion/PixiCompanionStage", () => ({
  PixiCompanionStage: ({ state }: { state: string }) => (
    <div data-testid="pixi-stage-mock">Mock Stage: {state}</div>
  ),
}));

describe("App", () => {
  it("renders dashboard, switches sections, and updates character state", async () => {
    render(<App />);
    expect(screen.getByRole("heading", { name: "Dashboard" })).toBeInTheDocument();
    expect(
      await screen.findByText(/Ready to help you focus today!/i)
    ).toBeInTheDocument();
    expect(screen.getByText("IDLE")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Character" }));
    expect(screen.getByRole("heading", { name: "Character" })).toBeInTheDocument();
    expect(screen.getByTestId("pixi-stage-mock")).toHaveTextContent("IDLE");
    expect(screen.getByText("Achievements")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Mint Breeze" }));

    fireEvent.click(screen.getByRole("button", { name: "Warning" }));
    expect(
      await screen.findByText(/Maybe it's time for a break\?/i)
    ).toBeInTheDocument();
    expect(screen.getByTestId("pixi-stage-mock")).toHaveTextContent("WARNING");

    fireEvent.click(screen.getByRole("button", { name: "Hide Companion" }));
    expect(
      await screen.findByRole("button", { name: "Show Companion" })
    ).toBeInTheDocument();
  });

  it("manages desktop applications, websites, focus timer, and monitoring settings", async () => {
    render(<App />);

    fireEvent.click(screen.getByRole("button", { name: "Applications" }));
    expect(
      await screen.findByText("discord.exe", { exact: false })
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Websites" }));
    expect(await screen.findByText("youtube.com")).toBeInTheDocument();
    fireEvent.change(
      screen.getByPlaceholderText(/e\.g\. youtube\.com or reddit\.com/i),
      { target: { value: "https://www.reddit.com/r/rust" } }
    );
    fireEvent.click(screen.getByRole("button", { name: "Save Website Rule" }));
    expect(await screen.findByText("reddit.com")).toBeInTheDocument();

    expect(
      screen.getByText(/Progressive Intervention Policy/i)
    ).toBeInTheDocument();
    fireEvent.click(screen.getAllByRole("button", { name: "Override" })[0]);
    expect(
      await screen.findByText(/emergency_override/i)
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Focus" }));
    expect(screen.getByTestId("focus-clock")).toHaveTextContent("25:00");
    fireEvent.click(screen.getByRole("button", { name: "Start Focus" }));
    expect(await screen.findByRole("button", { name: "Pause" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Pause" }));
    expect(await screen.findByRole("button", { name: "Resume" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "End Session" }));
    expect(
      await screen.findByRole("button", { name: "Start Focus" })
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Activity" }));
    expect(
      await screen.findByText(/Most-Used Applications/i)
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Most-Visited Distracting Websites/i)
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    const toggleBtn = await screen.findByRole("button", {
      name: "Monitoring Enabled",
    });
    fireEvent.click(toggleBtn);
    expect(
      await screen.findByRole("button", { name: "Monitoring Paused" })
    ).toBeInTheDocument();
  });
});
