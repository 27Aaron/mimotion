import { lazy, startTransition, Suspense, useEffect, useMemo, useState } from "react";
import { Footprints } from "lucide-react";

import { Toaster } from "@/components/providers/toaster";
import { I18nProvider } from "@/platform/i18n";
import { currentLocale, navigate, stripLocale } from "@/platform/navigation";
import { jsonRequest } from "@/lib/api";
import DashboardShell from "@/components/layout/dashboard-shell";

const AdminScreen = lazy(() => import("@/features/admin/screens/admin-screen"));
const InviteScreen = lazy(() => import("@/features/invites/screens/invite-screen"));
const LoginScreen = lazy(() => import("@/features/auth/screens/login-screen"));
const DashboardScreen = lazy(() => import("@/features/dashboard/screens/dashboard-screen"));
const SchedulesScreen = lazy(() => import("@/features/schedules/screens/schedules-screen"));
const SettingsScreen = lazy(() => import("@/features/settings/screens/settings-screen"));
const XiaomiScreen = lazy(() => import("@/features/xiaomi/screens/xiaomi-screen"));

interface SessionUser {
  id: string;
  username: string;
  isAdmin: boolean;
}

function LoadingScreen() {
  return (
    <div className="flex min-h-screen items-center justify-center bg-background" aria-busy="true">
      <div className="flex items-center gap-3 text-sm text-muted-foreground">
        <Footprints className="h-4 w-4 text-primary" />
        MiMotion
      </div>
    </div>
  );
}

export default function App() {
  const [location, setLocation] = useState(() => window.location.pathname);
  const [session, setSession] = useState<{
    path: string;
    user: SessionUser | null;
  }>({ path: "", user: null });
  const locale = currentLocale();
  const pagePath = stripLocale(location);
  // Keep the authenticated shell mounted while checking the next protected route.
  // Login/logout and the first visit still wait for the session check.
  const sessionReady =
    session.path === pagePath ||
    (session.path !== "" &&
      session.path !== "/login" &&
      pagePath !== "/login" &&
      session.user !== null);
  const user = sessionReady ? session.user : null;

  useEffect(() => {
    const update = () => {
      startTransition(() => setLocation(window.location.pathname));
    };
    window.addEventListener("popstate", update);
    return () => window.removeEventListener("popstate", update);
  }, []);

  useEffect(() => {
    const alreadySignedIn =
      session.user !== null &&
      session.path !== "" &&
      session.path !== "/login" &&
      pagePath !== "/login";
    if (alreadySignedIn) return;

    let cancelled = false;
    jsonRequest<{ user?: SessionUser }>("/api/auth/me")
      .then((data) => data.user ?? null)
      .catch(() => null)
      .then((nextUser) => {
        if (cancelled) return;
        setSession({ path: pagePath, user: nextUser });
      });
    return () => {
      cancelled = true;
    };
  }, [pagePath, session.path, session.user]);

  useEffect(() => {
    if (!sessionReady) return;
    if (pagePath === "/" || pagePath === "") {
      navigate(user ? "/dashboard" : "/login", locale, true);
      return;
    }
    if (pagePath === "/login" && user) {
      navigate("/dashboard", locale, true);
      return;
    }
    if (pagePath !== "/login" && !user) {
      navigate("/login", locale, true);
    }
  }, [locale, pagePath, sessionReady, user]);

  const screen = useMemo(() => {
    switch (pagePath) {
      case "/dashboard":
        return <DashboardScreen />;
      case "/xiaomi":
        return <XiaomiScreen />;
      case "/schedules":
        return <SchedulesScreen />;
      case "/settings":
        return <SettingsScreen />;
      case "/invite":
        return <InviteScreen />;
      case "/admin":
        return user?.isAdmin ? <AdminScreen /> : <DashboardScreen />;
      default:
        return <DashboardScreen />;
    }
  }, [pagePath, user?.isAdmin]);

  return (
    <I18nProvider locale={locale}>
      {!sessionReady ? (
        <LoadingScreen />
      ) : pagePath === "/login" ? (
        <Suspense fallback={<LoadingScreen />}>
          <LoginScreen />
        </Suspense>
      ) : user ? (
        <DashboardShell user={user}>
          <Suspense fallback={<div className="min-h-64" aria-busy="true" />}>
            {screen}
          </Suspense>
        </DashboardShell>
      ) : (
        <LoadingScreen />
      )}
      <Toaster />
    </I18nProvider>
  );
}
