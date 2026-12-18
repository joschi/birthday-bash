import type {
  PlaywrightTestArgs,
  PlaywrightTestOptions,
  PlaywrightWorkerArgs,
  PlaywrightWorkerOptions,
  TestType,
} from '@playwright/test';

interface StageFixtures {
  stagePin: boolean;
  stagePoseModel: boolean;
  stage: { url: string; pin?: string };
}

export const test: TestType<
  PlaywrightTestArgs & PlaywrightTestOptions & StageFixtures,
  PlaywrightWorkerArgs & PlaywrightWorkerOptions
>;
export { expect } from '@playwright/test';
