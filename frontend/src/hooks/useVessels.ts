import { useQuery } from '@tanstack/react-query';
import { api } from '../api/client';
import type { Vessel } from '../api/client';

export function useVessels() {
  return useQuery({
    queryKey: ['vessels'],
    queryFn: api.getVessels,
    staleTime: 60_000,
  });
}

export type { Vessel };
