import type {Meta, StoryObj} from '@storybook/react-vite';
import {expect, fn, waitFor, within} from 'storybook/test';

import type {PopoverCommands} from '#commands/createPopoverCommands';

import {PopoverLayout} from './PopoverLayout';

const meta = {
  component: PopoverLayout,
  parameters: {layout: 'fullscreen'},
} satisfies Meta<typeof PopoverLayout>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Sections: Story = {
  play: async ({canvasElement}) => {
    const canvas = within(canvasElement);
    await expect(await canvas.findByText('2接続中 / 4プロファイル')).toBeVisible();
    await expect(await canvas.findByText('接続中', {exact: true})).toBeVisible();
  },
};

const resizePopover = fn<PopoverCommands['resize']>(() => Promise.resolve());

export const ResizesPopover: Story = {
  parameters: {foundationContext: {popoverCommands: {resize: resizePopover}}},
  beforeEach: () => {
    resizePopover.mockClear();
  },
  play: async () => {
    await waitFor(async () => {
      await expect(resizePopover).toHaveBeenCalledWith(expect.any(Number), expect.any(Number));
    });
  },
};
