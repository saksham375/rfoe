import { useMutation, useQueryClient } from '@tanstack/react-query';
import { api } from '../api/client';
import type { OptimizeRouteRequest, OptimizeRouteResponse } from '../api/client';

export function useOptimize() {
  const qc = useQueryClient();
  return useMutation<OptimizeRouteResponse, Error, OptimizeRouteRequest>({
    mutationFn: api.optimizeRoute,
    onMutate: () => qc.invalidateQueries({ queryKey: ['vessels'] }),
  });
}

export type { OptimizeRouteRequest, OptimizeRouteResponse };
