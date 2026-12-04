import {sb} from 'storybook/test';

import {preview} from '#storybook/preview';

sb.mock(import('../src/reportError.ts'), {spy: true});

export default {...preview};
