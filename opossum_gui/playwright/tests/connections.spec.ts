import { test, expect } from '@playwright/test';
import {
  dragElementByOffset,
  connectElements,
  addNode,
  getEdges,
  getVisibleNodes,
  deleteEdge,
} from './helpers/editor_actions';

test.describe('Check 2: Connections', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/');
  });

  test('drag from an output port to an input port, a connection is created', async ({ page }) => {
    const edges = getEdges(page);

    const node_0 = await addNode(page, 'Dummy', 0);
    const node_1 = await addNode(page, 'Dummy', 1);
    await dragElementByOffset(page, node_0, -300, 0);

    await expect(edges).toHaveCount(0);

    await connectElements(
      page,
      node_0.getByTestId('port-output-output_1'),
      node_1.getByTestId('port-input-input_1')
    );

    await expect(page.getByTestId('edge-0')).toBeVisible();
    await expect(edges).toHaveCount(1);
  });

  test('preview snaps near a port, releases when pulled away, and connects on a nearby drop', async ({ page }) => {
    const source = await addNode(page, 'Dummy', 0);
    const target = await addNode(page, 'Dummy', 1);
    await dragElementByOffset(page, source, -300, 0);

    const output = source.getByTestId('port-output-output_1');
    const input = target.getByTestId('port-input-input_1');
    const outputBox = (await output.boundingBox())!;
    const inputBox = (await input.boundingBox())!;
    const x = inputBox.x + inputBox.width / 2;
    const y = inputBox.y + inputBox.height / 2;
    const preview = page.getByTestId('connection-preview');

    await page.mouse.move(outputBox.x + outputBox.width / 2, outputBox.y + outputBox.height / 2);
    await page.mouse.down();
    await page.mouse.move(x, y, { steps: 5 });
    await expect(input).toHaveClass(/connection-target/);
    const snappedPath = (await preview.getAttribute('d'))!;

    // Move outside the port's DOM hit box while the preview is attached.
    const nearX = inputBox.x - 6;
    await page.mouse.move(nearX, y);
    await expect(input).toHaveClass(/connection-target/);
    await expect(preview).toHaveAttribute('d', snappedPath);

    await page.mouse.move(inputBox.x - 40, y);
    await expect(input).not.toHaveClass(/connection-target/);
    await expect(preview).not.toHaveAttribute('d', snappedPath);
    await page.mouse.up();
    await expect(preview).toHaveCount(0);
    await expect(getEdges(page)).toHaveCount(0);

    await page.mouse.move(outputBox.x + outputBox.width / 2, outputBox.y + outputBox.height / 2);
    await page.mouse.down();
    await page.mouse.move(nearX, y, { steps: 5 });
    await expect(input).toHaveClass(/connection-target/);
    await expect(preview).toHaveAttribute('d', snappedPath);
    await page.mouse.up();
    await expect(preview).toHaveCount(0);
    await expect(getEdges(page)).toHaveCount(1);
  });

  test('connect two nodes, undo removes the connection and redo restores it', async ({ page }) => {
    const nodes = getVisibleNodes(page);
    const edges = getEdges(page);

    const node_0 = await addNode(page, 'Dummy', 0);
    const node_1 = await addNode(page, 'Dummy', 1);
    await dragElementByOffset(page, node_0, -300, 0);

    await connectElements(
      page,
      node_0.getByTestId('port-output-output_1'),
      node_1.getByTestId('port-input-input_1')
    );
    await expect(edges).toHaveCount(1);

    await node_0.click();
    await page.keyboard.press('Control+z');
    await expect(edges).toHaveCount(0);
    await expect(nodes).toHaveCount(2);

    await page.keyboard.press('Control+y');
    await expect(edges).toHaveCount(1);
    await expect(nodes).toHaveCount(2);
  });

  test('delete a connection, undo restores it', async ({ page }) => {
    const nodes = getVisibleNodes(page);
    const edges = getEdges(page);

    const node_0 = await addNode(page, 'Dummy', 0);
    const node_1 = await addNode(page, 'Dummy', 1);
    await dragElementByOffset(page, node_0, -300, 0);

    await connectElements(
      page,
      node_0.getByTestId('port-output-output_1'),
      node_1.getByTestId('port-input-input_1')
    );
    const createdEdge = page.getByTestId('edge-0');
    await expect(createdEdge).toBeVisible();

    await deleteEdge(page, createdEdge);
    await expect(edges).toHaveCount(0);

    await node_0.click();
    await page.keyboard.press('Control+z');
    await expect(edges).toHaveCount(1);
    await expect(nodes).toHaveCount(2);
  });
});