import { cn } from "@/lib/utils";

export function CenteredMessage({
  message,
  tone = "muted",
}: {
  message: string;
  tone?: "muted" | "danger";
}) {
  return (
    <div
      className={cn(
        "flex min-h-64 items-center justify-center px-6 text-center text-sm",
        tone === "danger" ? "text-destructive" : "text-muted-foreground",
      )}
      role={tone === "danger" ? "alert" : "status"}
    >
      {message}
    </div>
  );
}
