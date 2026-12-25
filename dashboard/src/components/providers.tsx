"use client";

import { MotionConfig } from "motion/react";
import { useEffect } from "react";
import { Toaster } from "sonner";

import { useDesktop } from "@/lib/hooks";
import { apply } from "@/lib/theme";

export function Providers({ children }: { children: React.ReactNode }) {
  const desktop = useDesktop();
  useEffect(apply, []);
  return (
    <MotionConfig reducedMotion="user" transition={{ type: "spring", stiffness: 380, damping: 32 }}>
      {children}
      <Toaster
        position={desktop ? "bottom-right" : "top-center"}
        offset={24}
        mobileOffset={{ top: "calc(env(safe-area-inset-top) + 12px)", left: 12, right: 12 }}
        containerAriaLabel="Уведомления"
        toastOptions={{
          unstyled: true,
          classNames: {
            toast: "pop flex w-full items-center gap-3 rounded-2xl px-4 py-3 text-[14px] text-fg sm:w-[356px]",
            title: "font-medium",
            description: "text-muted text-[13px]",
            content: "flex-1 min-w-0",
            icon: "shrink-0 text-ice",
            error: "[&_[data-icon]]:text-danger",
            warning: "[&_[data-icon]]:text-fair",
            success: "[&_[data-icon]]:text-good",
            actionButton: "press shrink-0 h-9 rounded-full bg-fg text-bg px-4 font-medium",
          },
        }}
      />
    </MotionConfig>
  );
}
