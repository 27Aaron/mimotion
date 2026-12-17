import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { requestErrorMessage } from "@/lib/api";

export function useResource<T>(fetcher: () => Promise<T>, fallbackError: string) {
  const [data, setData] = useState<T | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState("");
  const loadedRef = useRef(false);
  const fetcherRef = useRef(fetcher);
  const fallbackRef = useRef(fallbackError);
  fetcherRef.current = fetcher;
  fallbackRef.current = fallbackError;

  const reload = useCallback(async () => {
    setLoading(true);
    try {
      setData(await fetcherRef.current());
      loadedRef.current = true;
      setLoadError("");
    } catch (error) {
      const message = requestErrorMessage(error, fallbackRef.current);
      if (loadedRef.current) toast.error(message);
      else setLoadError(message);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void reload();
  }, [reload]);

  return { data, loading, loadError, reload };
}
