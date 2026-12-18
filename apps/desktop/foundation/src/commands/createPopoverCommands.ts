import type {Invoke} from './Invoke';

// The command of the Rust side that changes the size of the popover window.
export type PopoverCommands = {
  resize: (width: number, height: number) => Promise<void>;
};

export function createPopoverCommands(invoke: Invoke): PopoverCommands {
  return {resize: (width, height) => invoke<void>('resize_popover', {width, height})};
}
