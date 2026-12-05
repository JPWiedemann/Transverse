import { expect, test, type Page } from '@playwright/test';

// The built site in a real browser: wasm module, Web Worker, form, all tabs. The numbers are the
// reference values of the project (default stack-up: Z0 = 35.001 ohm, synthesis 35 ohm -> w = 0.3605 mm, from
// the grid solver; the finite elements of the app give 34.98 ohm).

/** Fail a test on errors in the page (uncaught exceptions, console errors). */
function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  return errors;
}

const status = (page: Page) => page.getByRole('status');
const tab = (page: Page, name: string) => page.getByRole('tab', { name, exact: true });

async function analyze(page: Page) {
  await page.getByRole('button', { name: 'Analyze', exact: true }).click();
  await expect(status(page)).toContainText('Done in', { timeout: 60_000 });
}

test.beforeEach(async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Analyze', exact: true })).toBeVisible({ timeout: 30_000 });
});

test('starts on the cross-section, with the tabs in the order of the desktop app', async ({ page }) => {
  await expect(page.getByRole('tab')).toHaveText(['Cross-section', 'Results', 'Field', 'Return current', 'Loss vs f']);
  await expect(tab(page, 'Cross-section')).toHaveAttribute('aria-selected', 'true');
  // a run leads from the sketch to the results, any other tab stays
  await analyze(page);
  await expect(tab(page, 'Results')).toHaveAttribute('aria-selected', 'true');
  await tab(page, 'Loss vs f').click();
  await analyze(page);
  await expect(tab(page, 'Loss vs f')).toHaveAttribute('aria-selected', 'true');
});

test('analyzes the default stack-up', async ({ page }) => {
  const errors = watchErrors(page);
  await analyze(page);
  await expect(status(page)).toContainText(/Z0 = 34\.98/);
  await expect(page.locator('.card', { hasText: 'Z0' }).first()).toContainText('34.98');
  await expect(page.locator('.report')).toContainText('Ground split');
  await expect(page.locator('.sheet-table', { hasText: 'Ground split' })).toContainText('Ground plane 1');
  await expect(page.locator('.sheet-table', { hasText: 'At 1 GHz' })).toContainText('dB/mm');
  // the tables follow the unit system
  await page.getByLabel('Units').selectOption('imperial');
  await expect(page.locator('.sheet-table', { hasText: 'At 1 GHz' })).toContainText('dB/in');
  await page.getByLabel('Units').selectOption('metric');
  expect(errors).toEqual([]);
});

test('every tab shows its view', async ({ page }) => {
  const errors = watchErrors(page);
  await analyze(page);

  await tab(page, 'Cross-section').click();
  await expect(page.getByRole('img', { name: /Cross-section of the line/ })).toBeVisible();

  await tab(page, 'Return current').click();
  await expect(page.getByRole('img', { name: /Return current density/ })).toBeVisible();
  await expect(page.locator('table.split')).toContainText('Ground plane 1');

  await tab(page, 'Loss vs f').click();
  const loss = page.getByRole('img', { name: /loss versus frequency/ });
  await expect(loss).toBeVisible();
  await expect(loss.locator('path.total')).toHaveAttribute('d', /^M/);
  // the readout at the cursor comes from the module
  const box = (await loss.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await expect(page.locator('.readout')).toContainText('Total:');
  // a logarithmic frequency axis from f min (1 MHz unless changed), labelled with units
  const fmin = page.getByLabel('f min', { exact: true });
  await expect(fmin).toHaveCount(0);
  await page.getByLabel('Log f').check();
  await expect(fmin).toHaveValue('1');
  await expect(page.getByLabel('f min unit')).toHaveValue('MHz');
  await expect(loss).toContainText('1 MHz');
  await expect(loss).not.toContainText('1 kHz');
  await expect(loss).toContainText('1 GHz');
  await fmin.fill('1');
  await page.getByLabel('f min unit').selectOption('kHz');
  await expect(loss).toContainText('1 kHz');
  await fmin.fill('0');
  await expect(fmin).toHaveClass(/invalid/);
  await expect(loss).toContainText('1 MHz');
  await expect(loss.locator('path.total')).toHaveAttribute('d', /^M/);
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await expect(page.locator('.readout')).toContainText('Total:');
  await page.getByLabel('Log f').uncheck();
  await expect(fmin).toHaveCount(0);
  await expect(loss).not.toContainText('1 MHz');

  await tab(page, 'Field').click();
  await expect(page.getByRole('img', { name: 'Field in the cross-section' })).toBeVisible();
  // the colour bar appears once the image is rendered
  await expect(page.locator('.bar canvas')).toBeVisible({ timeout: 20_000 });
  for (const mode of ['potential', 'permittivity', 'mesh', 'e_linear']) {
    await page.getByLabel('Field view').selectOption(mode);
  }
  await page.getByLabel('Field view').selectOption('e_db_lines');
  const field = page.getByRole('img', { name: 'Field in the cross-section' });
  const fbox = (await field.boundingBox())!;
  await page.mouse.move(fbox.x + fbox.width / 2, fbox.y + fbox.height / 2);
  await expect(page.locator('.readout')).toContainText('V =');
  expect(errors).toEqual([]);
});

test('synthesizes the trace width for 35 ohm', async ({ page }) => {
  await page.locator('#p-w').fill('0.5');
  await page.getByLabel('Target Z0').fill('35');
  await page.getByRole('button', { name: 'Synthesize', exact: true }).click();
  await expect(status(page)).toContainText('Done in', { timeout: 60_000 });
  const w = Number(await page.locator('#p-w').inputValue());
  expect(Math.abs(w / 0.3605 - 1)).toBeLessThan(3e-3);
});

test('synthesis with a phase also sets the line length', async ({ page }) => {
  await page.getByLabel('Frequency', { exact: true }).fill('2.4');
  await page.getByLabel('Target Z0').fill('35');
  // empty phase keeps the length
  await page.getByRole('button', { name: 'Synthesize', exact: true }).click();
  await expect(status(page)).toContainText('Done in', { timeout: 60_000 });
  await expect(page.locator('#p-length')).toHaveValue('100');
  // with a phase the length follows: a quarter wavelength, 66.004 / 4 mm for this stack-up at 2.4 GHz
  await page.getByLabel('Target phase').fill('90');
  await page.getByRole('button', { name: 'Synthesize', exact: true }).click();
  await expect(status(page)).toContainText('Done in', { timeout: 60_000 });
  const length = Number(await page.locator('#p-length').inputValue());
  expect(Math.abs(length / (66.0036 / 4) - 1)).toBeLessThan(1e-3);
  await expect(page.locator('.card', { hasText: 'Electrical length' })).toContainText('90.00');
  await expect(page.locator('.card', { hasText: 'Wavelength' })).toContainText('66.0');
  // an analysis keeps the length and calculates the phase
  await page.getByRole('button', { name: 'Analyze', exact: true }).click();
  await expect(status(page)).toContainText('Done in', { timeout: 60_000 });
  await expect(page.locator('.card', { hasText: 'Electrical length' })).toContainText('90.00');
  // a bad phase is reported and nothing runs
  await page.getByLabel('Target phase').fill('abc');
  await page.getByRole('button', { name: 'Synthesize', exact: true }).click();
  await expect(status(page)).toContainText('Target phase');
});

test('cancel stops a long solve and the page keeps working', async ({ page }) => {
  await page.locator('#p-tol').fill('0.0001'); // a very tight target error makes the solve long
  await page.getByRole('button', { name: 'Analyze', exact: true }).click();
  await expect(status(page)).toContainText(/Refinement|Meshing/, { timeout: 30_000 });
  await page.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(status(page)).toContainText('Cancelled after');
  await page.locator('#p-tol').fill('0.5');
  await analyze(page);
  await expect(status(page)).toContainText(/Z0 = 34\.98/);
  // the cancel threw the old result away only until the new analysis finished
  await tab(page, 'Loss vs f').click();
  await expect(page.getByRole('img', { name: /loss versus frequency/ })).toBeVisible();
});

test('shows invalid input at the field and does not start', async ({ page }) => {
  await page.locator('#p-w').fill('abc');
  await page.getByRole('button', { name: 'Analyze', exact: true }).click();
  await expect(status(page)).toContainText("Trace width w: 'abc' is not a number");
  await expect(page.locator('#p-w')).toHaveClass(/invalid/);
});

test('remembers the form, unit and theme after a reload, but not the tab', async ({ page }) => {
  await page.locator('#p-w').fill('0.42');
  await page.getByLabel('Trace width w unit').selectOption('mil');
  await tab(page, 'Loss vs f').click();
  await page.getByLabel('Theme').selectOption('dark');
  await page.reload();
  await expect(page.getByRole('button', { name: 'Analyze', exact: true })).toBeVisible({ timeout: 30_000 });
  await expect(page.getByLabel('Trace width w unit')).toHaveValue('mil');
  expect(Number(await page.locator('#p-w').inputValue())).toBeGreaterThan(0);
  await expect(tab(page, 'Cross-section')).toHaveAttribute('aria-selected', 'true');
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
});

test('the actions stay below the form, and folded groups are remembered', async ({ page }) => {
  const form = (await page.getByRole('region', { name: 'Parameters' }).boundingBox())!;
  const button = page.getByRole('button', { name: 'Analyze', exact: true });
  expect((await button.boundingBox())!.y).toBeGreaterThanOrEqual(form.y + form.height);
  await expect(button).toBeInViewport();

  const geometry = page.getByText('Geometry', { exact: true });
  await geometry.click();
  await expect(page.locator('#p-w')).toBeHidden();
  await page.reload();
  await expect(button).toBeVisible({ timeout: 30_000 });
  await expect(page.locator('#p-w')).toBeHidden();
  // a bad value in a folded group opens it
  await geometry.click();
  await page.locator('#p-w').fill('abc');
  await geometry.click();
  await expect(page.locator('#p-w')).toBeHidden();
  await button.click();
  await expect(page.locator('#p-w')).toBeVisible();
});

test('fields that do not apply are hidden', async ({ page }) => {
  await expect(page.locator('#p-dmin')).toHaveCount(0);
  await page.getByLabel('Mode', { exact: true }).selectOption({ label: 'Manual' });
  await expect(page.locator('#p-dmin')).toBeVisible();

  // a hidden field with a broken value cannot block the analysis, and gets its text back when it returns
  await page.locator('#p-s').fill('abc');
  await page.getByRole('button', { name: 'Analyze', exact: true }).click();
  await expect(status(page)).toContainText("Gap s: 'abc' is not a number");
  await page.getByLabel('Mode', { exact: true }).selectOption({ label: 'Auto (target error)' });
  await page.getByLabel('Coplanar ground').uncheck();
  await expect(page.locator('#p-s')).toHaveCount(0);
  await analyze(page);
  await expect(page.locator('.report')).toContainText('stripline');
  // the gap cannot be synthesised without a coplanar ground
  await expect(page.getByLabel('Vary').locator('option')).toHaveText(['w']);
  await page.getByLabel('Coplanar ground').check();
  await expect(page.locator('#p-s')).toHaveValue('abc');

  await page.getByLabel('Upper half (else air above)').uncheck();
  await expect(page.locator('#p-h1')).toHaveCount(0);
  await expect(page.getByText('Upper half', { exact: true })).toHaveCount(0);
});

test('etched flanks: fields follow the choice and zero thickness, and the analysis uses them', async ({ page }) => {
  const errors = watchErrors(page);
  const etch = page.getByLabel('Etched flanks', { exact: true });
  await expect(page.locator('#p-etch_factor')).toHaveCount(0);
  await expect(page.locator('#p-etch_delta')).toHaveCount(0);
  await etch.selectOption({ label: 'Etch factor' });
  await expect(page.locator('#p-etch_factor')).toBeVisible();
  await expect(page.getByLabel('Wide side (w, s, g are there)')).toBeVisible();
  // copper without thickness has no flanks
  await page.locator('#p-t').fill('0');
  await expect(etch).toHaveCount(0);
  await expect(page.locator('#p-etch_factor')).toHaveCount(0);
  await page.locator('#p-t').fill('35');
  await expect(page.locator('#p-etch_factor')).toBeVisible();

  await analyze(page);
  await expect(page.locator('.report')).toContainText('narrow width 325.50 um');
  await expect(page.locator('.report')).toContainText('flank angle 63.4 deg');
  await tab(page, 'Cross-section').click();
  await expect(page.locator('svg.sketch polygon[fill="var(--sk-signal)"]')).toHaveCount(1);
  await tab(page, 'Field').click();
  await expect(page.locator('.bar canvas')).toBeVisible({ timeout: 20_000 });

  await etch.selectOption({ label: 'Width difference' });
  await expect(page.locator('#p-etch_delta')).toBeVisible();
  await expect(page.locator('#p-etch_factor')).toHaveCount(0);
  await analyze(page);
  await tab(page, 'Results').click();
  await expect(page.locator('.report')).toContainText('width difference 20.00 um');
  expect(errors).toEqual([]);
});

test('a solder mask on an outer layer: its fields, the sketch and the report', async ({ page }) => {
  const errors = watchErrors(page);
  // only an outer layer has one
  const mask = page.getByLabel('With solder mask', { exact: true });
  await expect(mask).toHaveCount(0);
  await page.getByRole('group', { name: 'Presets' }).getByRole('button', { name: 'Microstrip', exact: true }).click();
  // the group is there on an outer layer, with only the switch until the mask is on
  await expect(page.locator('details', { hasText: 'Solder mask' })).toBeVisible();
  await expect(mask).toBeVisible();
  await expect(page.locator('#p-mask_t')).toHaveCount(0);
  await mask.check();
  await expect(page.locator('#p-mask_t')).toHaveValue('20');
  await expect(page.locator('#p-er_mask')).toHaveValue('3.8');
  await page.locator('#p-mask_open').fill('100');

  await analyze(page);
  await expect(page.locator('.report')).toContainText(
    'solder mask 20.00 um, conformal, cutout 100.00 um from each signal centre',
  );
  await tab(page, 'Cross-section').click();
  await expect(page.locator('svg.sketch rect[fill="var(--sk-mask)"]').first()).toBeVisible();
  await expect(page.locator('svg.sketch')).toContainText('cutout');
  await expect(page.locator('svg.sketch')).toContainText('solder mask');

  // an upper half takes the mask away again
  await page.getByLabel('Upper half (else air above)').check();
  await expect(mask).toHaveCount(0);
  await expect(page.locator('#p-mask_t')).toHaveCount(0);
  await expect(page.locator('svg.sketch rect[fill="var(--sk-mask)"]')).toHaveCount(0);
  expect(errors).toEqual([]);
});

test('a surface finish on exposed copper: the field, the sketch, the loss split and the nickel', async ({ page }) => {
  const errors = watchErrors(page);
  const finish = page.locator('#p-finish');
  // an inner layer has no exposed copper
  await expect(finish).toHaveCount(0);
  await page.getByRole('group', { name: 'Presets' }).getByRole('button', { name: 'Microstrip', exact: true }).click();
  await expect(finish).toBeVisible();
  await finish.selectOption({ label: 'ENIG' });
  await tab(page, 'Cross-section').click();
  await expect(page.locator('svg.sketch [fill="var(--sk-finish)"]').first()).toBeVisible();
  await expect(page.locator('svg.sketch')).toContainText('surface finish');
  // a mask without cutout covers all of it: the field goes, and comes back with a cutout
  await page.getByLabel('With solder mask', { exact: true }).check();
  await expect(finish).toHaveCount(0);
  await page.locator('#p-mask_open').fill('50');
  await expect(finish).toBeVisible();
  // plated before the mask, the finish lies under it too: also without a cutout
  await page.locator('#p-mask_open').fill('0');
  await expect(finish).toHaveCount(0);
  await page.getByLabel('Finish under the mask too').check();
  await expect(finish).toBeVisible();
  await page.getByLabel('Finish under the mask too').uncheck();
  await page.getByLabel('With solder mask', { exact: true }).uncheck();

  await page.locator('#p-f').fill('10');
  await analyze(page);
  await expect(page.locator('.description')).toContainText('finish ENIG');
  await tab(page, 'Results').click();
  await expect(page.getByText('on finished faces', { exact: true })).toBeVisible();
  await tab(page, 'Loss vs f').click();
  await expect(page.locator('path.line.finish')).toBeVisible();
  await expect(page.locator('.legend')).toContainText('on finished faces');

  // the nickel's permeability is shown; an own metal takes a constant one
  await page.getByRole('button', { name: 'Materials…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Materials' });
  await dialog.getByRole('tab', { name: 'Metals' }).click();
  await dialog.getByRole('option', { name: 'Electroless nickel (Ni-P, ENIG)' }).click();
  await expect(dialog).toContainText('5.7 below 2.5 GHz, 1.4 above');
  await dialog.getByRole('button', { name: 'New metal' }).click();
  await dialog.getByLabel('Permeability').fill('0.5');
  await dialog.getByLabel('Name').fill('Magnetic thing');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog.getByText('the permeability mu_r must be at least 1')).toBeVisible();
  await dialog.getByLabel('Permeability').fill('3');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog.getByText("Saved 'Magnetic thing'.")).toBeVisible();
  expect(errors).toEqual([]);
});

test('presets set the structure and keep the dimensions', async ({ page }) => {
  const errors = watchErrors(page);
  await page.locator('#p-w').fill('0.5');
  const presets = page.getByRole('group', { name: 'Presets' });
  for (const [button, name] of [
    ['CPWG, outer layer', 'grounded coplanar waveguide'],
    ['CPW, no planes', 'coplanar waveguide'],
    ['Stripline', 'stripline'],
    ['Microstrip', 'microstrip'],
    ['CPWG, inner layer', 'grounded coplanar waveguide'],
  ] as const) {
    await presets.getByRole('button', { name: button, exact: true }).click();
    await expect(page.locator('#p-w')).toHaveValue('0.5');
    await analyze(page);
    await expect(page.locator('.report')).toContainText(name);
    await tab(page, 'Cross-section').click();
    await expect(page.getByRole('img', { name: /Cross-section of the line/ })).toBeVisible();
    await tab(page, 'Return current').click();
    await expect(page.getByRole('img', { name: /Return current density/ })).toBeVisible();
    await tab(page, 'Field').click();
    await expect(page.locator('.bar canvas')).toBeVisible({ timeout: 20_000 });
    await tab(page, 'Results').click();
  }
  expect(errors).toEqual([]);
});

test('the field views draw the triangle mesh', async ({ page }) => {
  const errors = watchErrors(page);
  await expect(page.getByLabel('Solver', { exact: true })).toHaveCount(0);
  await analyze(page);
  await expect(page.locator('.report')).toContainText('finite elements');
  await tab(page, 'Field').click();
  await expect(page.locator('.bar canvas')).toBeVisible({ timeout: 20_000 });
  await page.getByLabel('Mesh overlay').check();
  await expect(page.locator('path.tri')).toHaveAttribute('d', /^M/, { timeout: 20_000 });
  await expect(page.locator('p.title')).toContainText('finite elements');
  // the image, the readout and the grid-less views still work on the mesh
  const field = page.getByRole('img', { name: 'Field in the cross-section' });
  const box = (await field.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await expect(page.locator('.readout')).toContainText('V =');
  await page.getByLabel('Field view').selectOption('mesh');
  await expect(page.locator('path.tri')).toHaveAttribute('d', /^M/);
  expect(errors).toEqual([]);
});

test('a differential pair shows both modes and is synthesized for Zdiff', async ({ page }) => {
  const errors = watchErrors(page);
  await page.locator('#p-signals').selectOption({ label: 'Differential pair' });
  await page.locator('#p-w').fill('0.2');
  await page.locator('#p-s').fill('0.2');
  await analyze(page);
  await expect(status(page)).toContainText(/Zdiff = 92\.4\d* Ohm, Zcomm = 28\.5\d* Ohm, \d+ nodes/);
  await expect(page.locator('.card', { hasText: 'Zdiff' })).toContainText('92.4');
  await expect(page.locator('.card', { hasText: 'Zcomm' })).toContainText('28.5');
  await expect(page.locator('.report')).toContainText('Even mode (common)');

  // one ground split per mode
  await tab(page, 'Return current').click();
  await expect(page.getByRole('img', { name: /Return current density/ })).toBeVisible();
  const table = page.locator('table.split');
  const odd = await table.innerText();
  await page.getByLabel('Shown mode').selectOption({ label: 'Even (common)' });
  await expect.poll(() => table.innerText()).not.toBe(odd);

  // the loss tab shows the mode chosen there or in the return-current tab, each with its own losses
  await tab(page, 'Loss vs f').click();
  await expect(page.getByText(/Loss vs frequency \(Zeven \(per trace\)/)).toBeVisible();
  const plot = page.getByRole('img', { name: /loss versus frequency/ });
  await expect(plot.locator('path.total')).toHaveAttribute('d', /^M/);
  const readLoss = async () => {
    const box = (await plot.boundingBox())!;
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await expect(page.locator('.readout')).toContainText('Total:');
    return page.locator('.readout').innerText();
  };
  const evenLoss = await readLoss();
  await page.getByLabel('Shown mode').selectOption({ label: 'Odd (differential)' });
  await expect(page.getByText(/Loss vs frequency \(Zodd \(per trace\)/)).toBeVisible();
  await expect.poll(readLoss).not.toBe(evenLoss);

  // the field of the differential excitation
  await tab(page, 'Field').click();
  await expect(page.locator('.bar canvas')).toBeVisible({ timeout: 20_000 });
  await expect(page.getByText(/\+1 V \/ -1 V on the pair/)).toBeVisible();
  await page.getByLabel('Field view').selectOption('potential');
  // the other excitations: the title, the potential under the cursor and the colour scale follow
  const field = page.getByRole('img', { name: 'Field in the cross-section' });
  const drive = page.getByLabel('Drive');
  await expect(drive.locator('option')).toHaveText(['Differential', 'Common', 'Trace 1 (left)', 'Trace 2 (right)']);
  const image = () => page.locator('.box canvas').evaluate((c: HTMLCanvasElement) => c.toDataURL());
  let before = await image();
  for (const [label, title] of [
    ['Common', /even mode\), Zcomm = 28\.5/],
    ['Trace 1 (left)', /\+1 V on trace 1, trace 2 at 0 V/],
    ['Trace 2 (right)', /\+1 V on trace 2, trace 1 at 0 V/],
    ['Differential', /odd mode\), Zdiff = 92\.4/],
  ] as const) {
    await drive.selectOption({ label });
    await expect(page.getByText(title)).toBeVisible();
    await expect.poll(image).not.toBe(before);
    before = await image();
  }
  // the choice stays when the tab is left, and the view is not moved by a change of drive
  await drive.selectOption({ label: 'Common' });
  await tab(page, 'Results').click();
  await tab(page, 'Field').click();
  await expect(drive).toHaveValue('1');
  await expect(field).toBeVisible();

  // the target is the differential impedance, and the pair gap can be varied
  await page.getByLabel('Vary').selectOption({ label: 'pair gap d (w fixed)' });
  await page.getByLabel('Target Zdiff').fill('90');
  await page.getByRole('button', { name: 'Synthesize', exact: true }).click();
  await expect(status(page)).toContainText('Done in', { timeout: 60_000 });
  await expect(status(page)).toContainText(/Zdiff = (89\.\d|90\.\d)/);
  expect(Number(await page.locator('#p-d').inputValue())).toBeLessThan(0.2);

  // back to one trace the target is Z0 again
  await page.locator('#p-signals').selectOption({ label: 'Single' });
  await expect(page.getByLabel('Target Z0')).toBeVisible();
  expect(errors).toEqual([]);
});

test('a stripline pair is synthesized by the gap, and by width and gap for Zdiff and Zcomm', async ({ page }) => {
  const errors = watchErrors(page);
  await page.locator('#p-signals').selectOption({ label: 'Differential pair' });
  await page.getByLabel('Coplanar ground').uncheck();
  await page.locator('#p-w').fill('0.15');
  // the pair gap can be varied without a coplanar ground
  await page.getByLabel('Vary').selectOption({ label: 'pair gap d (w fixed)' });
  await page.getByLabel('Target Zdiff').fill('100');
  await expect(page.getByLabel('Target Zcomm')).toHaveCount(0);
  await page.getByRole('button', { name: 'Synthesize', exact: true }).click();
  await expect(status(page)).toContainText('Done in', { timeout: 60_000 });
  await expect(status(page)).toContainText(/Zdiff = (99\.[89]|100\.[01])/);

  await page.getByLabel('Vary').selectOption({ label: 'w and d (Zdiff + Zcomm)' });
  await page.getByLabel('Target Zcomm').fill('abc');
  await page.getByRole('button', { name: 'Synthesize', exact: true }).click();
  await expect(status(page)).toContainText('Target Zcomm');
  await page.getByLabel('Target Zcomm').fill('33');
  await page.getByRole('button', { name: 'Synthesize', exact: true }).click();
  await expect(status(page)).toContainText('Done in', { timeout: 90_000 });
  await expect(page.locator('.card', { hasText: 'Zdiff' })).toContainText(/(99\.[89]|100\.[01])/);
  await expect(page.locator('.card', { hasText: 'Zcomm' })).toContainText(/(32\.9|33\.0)/);
  // targets no pair can have are explained
  await page.getByLabel('Target Zcomm').fill('20');
  await page.getByRole('button', { name: 'Synthesize', exact: true }).click();
  await expect(status(page)).toContainText('Zcomm must be above Zdiff / 4');
  await page.getByLabel('Target Zcomm').fill('25.01');
  await page.getByRole('button', { name: 'Synthesize', exact: true }).click();
  await expect(status(page)).toContainText('too weak to fix the gap');
  expect(errors).toEqual([]);
});


test('a change made while the field image is still rendering is not lost', async ({ page }) => {
  await page.locator('#p-signals').selectOption({ label: 'Differential pair' });
  await analyze(page);
  await tab(page, 'Field').click();
  await expect(page.locator('.bar')).toContainText('dBV/m', { timeout: 20_000 });
  // drive and view changed in one go: the second change arrives while the image of the first is being made
  for (const [drive, view, unit] of [
    ['Common', 'potential', 'V [V]'],
    ['Differential', 'e_db', 'dBV/m'],
    ['Trace 1 (left)', 'permittivity', 'er'],
  ] as const) {
    await page.getByLabel('Drive').selectOption({ label: drive });
    await page.getByLabel('Field view').selectOption(view);
    await expect(page.locator('.bar')).toContainText(unit);
  }
});

test('Z0 and Zdiff have target values of their own, also after a reload', async ({ page }) => {
  const signals = page.locator('#p-signals');
  await page.getByLabel('Target Z0').fill('47');
  await page.getByLabel('Target Z0').blur();
  await signals.selectOption({ label: 'Differential pair' });
  await expect(page.getByLabel('Target Zdiff')).toHaveValue('100');
  await page.getByLabel('Target Zdiff').fill('93');
  await page.getByLabel('Target Zdiff').blur();
  await signals.selectOption({ label: 'Single' });
  await expect(page.getByLabel('Target Z0')).toHaveValue('47');
  await signals.selectOption({ label: 'Differential pair' });
  await expect(page.getByLabel('Target Zdiff')).toHaveValue('93');
  // every search of a pair that solves for Zdiff shows that one value
  await page.getByLabel('Vary').selectOption({ label: 'w and d (Zdiff + Zcomm)' });
  await expect(page.getByLabel('Target Zdiff')).toHaveValue('93');
  await expect(page.getByLabel('Target Zcomm')).toHaveValue('30');
  await page.reload();
  await expect(page.getByLabel('Target Zdiff')).toHaveValue('93', { timeout: 30_000 });
  await signals.selectOption({ label: 'Single' });
  await expect(page.getByLabel('Target Z0')).toHaveValue('47');
});


test('a library material fills and locks its fields, and custom keeps the values', async ({ page }) => {
  const errors = watchErrors(page);
  const er2 = page.locator('#p-er2');
  const mat2 = page.locator('#p-mat2');
  const listed = page.getByRole('listbox', { name: 'Materials' }).getByRole('option');
  await expect(er2).toBeEnabled();
  await expect(mat2).toHaveValue('Custom');
  // typing filters the list (fuzzy), Enter picks the best match
  await mat2.click();
  await expect(page.getByRole('listbox', { name: 'Materials' })).toBeVisible();
  // Custom, then the materials by name; built-in ones are tagged
  await expect(listed.first()).toHaveText('Custom');
  expect((await listed.allTextContents()).slice(1, 3)).toEqual(['AGC fastRise FR-27-0040-43F (prepreg)built-in', 'AGC fastRise FR-28-0040-50 (prepreg)built-in']);
  await mat2.fill('4003');
  await expect(listed).toHaveText(['Rogers RO4003Cbuilt-in', 'Save as material…', 'Manage materials…']);
  await mat2.press('Enter');
  await expect(page.getByRole('listbox', { name: 'Materials' })).toHaveCount(0);
  await expect(mat2).toHaveValue('Rogers RO4003C');
  await expect(er2).toBeDisabled();
  // the values at the frequency of the analysis (1 GHz), named next to them; the data sheet's at 10 GHz
  const lower = page.locator('details', { hasText: 'Lower half' });
  await expect(er2).toHaveValue('3.56');
  await expect(lower.getByText('@ 1 GHz')).toHaveCount(2);
  await page.getByLabel('Frequency', { exact: true }).fill('10');
  await expect(er2).toHaveValue('3.55');
  await expect(page.locator('#p-tand2')).toHaveValue('0.00270');
  await expect(lower.getByText('@ 10 GHz')).toHaveCount(2);
  // a click on an option picks it; the list has only the field's class
  await page.locator('#p-mat_cond').click();
  await expect(listed.filter({ hasText: 'Rogers' })).toHaveCount(0);
  await listed.filter({ hasText: 'Gold' }).click();
  await expect(page.locator('#p-sigma')).toHaveValue('41');
  await expect(page.locator('details', { hasText: 'Conductor' }).getByText(/^@/)).toHaveCount(0);
  // no match, and Escape keeps the material
  await mat2.click();
  await mat2.fill('zzz');
  await expect(page.getByRole('listbox', { name: 'Materials' })).toContainText('No match');
  await mat2.press('Escape');
  await expect(mat2).toHaveValue('Rogers RO4003C');
  await analyze(page);
  await expect(page.locator('.description')).toContainText('Rogers RO4003C (er 3.55, tan d 0.0027)');
  await expect(page.locator('.description')).toContainText('Gold (41 MS/m)');
  // kept after a reload
  await page.reload();
  await expect(mat2).toHaveValue('Rogers RO4003C', { timeout: 30_000 });
  await expect(er2).toBeDisabled();
  // custom (with the arrow keys) unlocks and keeps the values of the material
  await mat2.click();
  await mat2.fill('cust');
  await mat2.press('ArrowDown');
  await mat2.press('ArrowUp');
  await mat2.press('Enter');
  await expect(mat2).toHaveValue('Custom');
  await expect(er2).toBeEnabled();
  await expect(er2).toHaveValue('3.55');
  await expect(lower.getByText(/^@/)).toHaveCount(0);
  // a screenshot of the open list, to look at
  await mat2.click();
  await mat2.fill('rogers');
  await mat2.press('Enter');
  await page.getByLabel('Frequency', { exact: true }).fill('2.45');
  await page.screenshot({ path: test.info().outputPath('material-picker.png') });
  expect(errors).toEqual([]);
});

test('own materials are made, picked, kept, exported and deleted in the material dialog', async ({ page }) => {
  const errors = watchErrors(page);
  const mat2 = page.locator('#p-mat2');
  const er2 = page.locator('#p-er2');
  const dialog = page.getByRole('dialog', { name: 'Materials' });
  // "Save as material…" takes the typed values
  await er2.fill('3.4');
  await mat2.click();
  // the entries below the materials: ArrowUp wraps to the last ones
  await mat2.press('ArrowUp');
  await mat2.press('ArrowUp');
  await expect(page.locator('li.active')).toHaveText('Save as material…');
  await mat2.press('Enter');
  await expect(dialog).toBeVisible();
  await expect(dialog.getByLabel('er', { exact: true })).toHaveValue('3.4');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog.getByText('the material needs a name')).toBeVisible();
  await dialog.getByLabel('Name').fill('Rogers RO4350B');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog.getByText('is the name of a built-in material')).toBeVisible();
  await dialog.getByLabel('Name').fill('House prepreg');
  // a laminate: Djordjevic-Sarkar through er and tan d at 1 GHz
  await dialog.getByLabel('Model').selectOption('Wideband');
  await expect(dialog.getByLabel('At', { exact: true })).toHaveValue('1');
  await expect(dialog.getByRole('img', { name: 'er over frequency' })).toBeVisible();
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog.getByText("Saved 'House prepreg'.")).toBeVisible();
  // own and built-in materials in one list, by name; only the built-in ones are marked
  const names = await dialog.getByRole('listbox', { name: 'All materials' }).getByRole('option').allTextContents();
  expect(names.slice(0, 2)).toEqual(['AGC fastRise FR-27-0040-43F (prepreg)built-in', 'AGC fastRise FR-28-0040-50 (prepreg)built-in']);
  expect(names).toContain('House prepreg');
  expect(names.indexOf('House prepreg')).toBe(names.indexOf('Generic LPI solder maskbuilt-in') + 1);
  // export downloads the own materials
  const download = page.waitForEvent('download');
  await dialog.getByRole('button', { name: 'Export…' }).click();
  expect((await download).suggestedFilename()).toBe('materials.json');
  // an unsaved edit asks before closing
  await dialog.getByLabel('er', { exact: true }).fill('3.3');
  await dialog.getByRole('button', { name: 'Close' }).click();
  await page.getByRole('dialog', { name: 'Discard changes?' }).getByRole('button', { name: 'Discard' }).click();
  await expect(dialog).toHaveCount(0);
  // the field picked it and shows its values at the analysis frequency
  await expect(mat2).toHaveValue('House prepreg');
  await expect(er2).toBeDisabled();
  await expect(er2).toHaveValue('3.40');
  // the solver gets it inline
  await analyze(page);
  await expect(page.locator('.description')).toContainText('House prepreg (er 3.4');
  // kept after a reload, and searchable among the others
  await page.reload();
  await expect(mat2).toHaveValue('House prepreg', { timeout: 30_000 });
  await page.locator('#p-mat1').click();
  await page.locator('#p-mat1').fill('house');
  await expect(page.getByRole('listbox', { name: 'Materials' }).getByRole('option').first()).toHaveText('House prepreg');
  await page.locator('#p-mat1').press('Escape');
  // deleted from the toolbar's dialog: the field becomes Custom and keeps the values
  await page.getByRole('button', { name: 'Materials…' }).click();
  // dielectrics and metals on two tabs
  const entries = dialog.getByRole('listbox', { name: 'All materials' });
  await expect(dialog.getByRole('tab', { name: 'Dielectrics' })).toHaveAttribute('aria-selected', 'true');
  await expect(entries.getByRole('option', { name: 'Copper' })).toHaveCount(0);
  await dialog.getByRole('tab', { name: 'Metals' }).click();
  await expect(entries.getByRole('option', { name: 'Copper' })).toBeVisible();
  await expect(entries.getByRole('option', { name: 'House prepreg' })).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: 'New metal' })).toBeVisible();
  await dialog.getByRole('tab', { name: 'Dielectrics' }).click();
  await dialog.getByRole('option', { name: 'House prepreg' }).click();
  await page.screenshot({ path: test.info().outputPath('materials-dialog-edit.png') });
  // the question is a small dialog on top: the material dialog itself stays as it is
  const box = await dialog.boundingBox();
  await dialog.getByRole('button', { name: 'Delete' }).click();
  const ask = page.getByRole('dialog', { name: 'Delete material?' });
  await expect(ask).toContainText('It is used by Material (lower half).');
  expect(await dialog.boundingBox()).toEqual(box);
  await page.screenshot({ path: test.info().outputPath('materials-delete.png') });
  // Escape cancels, a second try deletes
  await page.keyboard.press('Escape');
  await expect(ask).toHaveCount(0);
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: 'Delete' }).click();
  await ask.getByRole('button', { name: 'Delete' }).click();
  await expect(entries.getByRole('option', { name: 'House prepreg' })).toHaveCount(0);
  await page.screenshot({ path: test.info().outputPath('materials-dialog.png') });
  await dialog.getByRole('button', { name: 'Close' }).click();
  await expect(mat2).toHaveValue('Custom');
  await expect(er2).toBeEnabled();
  await expect(er2).toHaveValue('3.40');
  expect(errors).toEqual([]);
});

test('a measured table is pasted into a new dielectric, previewed, and swept in the loss plot', async ({ page }) => {
  const errors = watchErrors(page);
  const dialog = page.getByRole('dialog', { name: 'Materials' });
  await page.getByRole('button', { name: 'Materials…' }).click();
  await dialog.getByRole('button', { name: 'New dielectric' }).click();
  await dialog.getByLabel('Name').fill('Measured core');
  await dialog.getByLabel('Model').selectOption('Table');
  await dialog.getByRole('button', { name: 'Paste rows…' }).click();
  await dialog.getByLabel('Pasted rows').fill('f\tDk\tDf\n0,1\t3,7\t0,01\n1\t3,6\t0,012\nbad line\n10\t3,5\t0,015');
  await dialog.getByRole('button', { name: 'Take rows' }).click();
  await expect(dialog.getByText('Pasted 3 rows (header skipped); skipped line 4')).toBeVisible();
  await expect(dialog.getByLabel('Dk of row 2')).toHaveValue('3.6');
  // the preview, with the values at the analysis frequency (1 GHz: a row)
  await expect(dialog.getByRole('img', { name: 'tan d over frequency' })).toBeVisible();
  await expect(dialog.getByText('At the analysis frequency (1 GHz): er 3.6, tan d 0.012')).toBeVisible();
  // the pointer over a plot reads its value off at that frequency
  await dialog.getByRole('img', { name: 'tan d over frequency' }).hover();
  await expect(dialog.getByText(/^At the hovered frequency \([\d.]+ [kMGT]?Hz\): er [\d.]+, tan d [\d.]+$/)).toBeVisible();
  await dialog.getByRole('img', { name: 'er over frequency' }).hover({ position: { x: 5, y: 5 } });
  await expect(dialog.getByText('Point at a plot to read off its values.')).toBeVisible();
  // a row out of order is sorted on save; a bad cell names its row
  await dialog.getByLabel('Df of row 3').fill('x');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog.getByText("row 3: 'x' is not a number")).toBeVisible();
  await dialog.getByLabel('Df of row 3').fill('0.015');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog.getByText("Saved 'Measured core'.")).toBeVisible();
  await page.screenshot({ path: test.info().outputPath('materials-table.png') });
  await dialog.getByRole('button', { name: 'Close' }).click();
  // picked for the lower half (the upper half the same)
  const mat2 = page.locator('#p-mat2');
  await mat2.click();
  await mat2.fill('measured');
  await mat2.press('Enter');
  await expect(mat2).toHaveValue('Measured core');
  await expect(page.locator('#p-er2')).toHaveValue('3.60');
  await analyze(page);
  await tab(page, 'Loss vs f').click();
  await expect(page.getByText(/er, tan d of the materials at each frequency/)).toBeVisible();
  // the default plot runs to 20 GHz, past the table
  await expect(page.getByText('Outside 0.1 to 10 GHz a material table holds its end values.')).toBeVisible();
  expect(errors).toEqual([]);
});
