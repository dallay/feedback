import {expect, test} from '@playwright/test';

const enabled = process.env.WORKSPACE_INVITATIONS_ENABLED === 'true';
const evidence = '.tmp/invitation-evidence';
test.use(
    {viewport: {width: 1280, height: 900}, trace: 'off', screenshot: 'off'});

test('invitations remain hidden when disabled', async ({page}) => {
  test.skip(enabled, 'This assertion is for the default-off run.');
  const response = await page.goto('/invitations/accept');
  expect(response?.status()).toBe(404);
  await expect(
      page.getByRole('button', {name: 'Accept invitation'})).toHaveCount(0);
  await page.screenshot({path: `${evidence}/before-disabled.png`});
});

test(
    'owner can see a pending invite and a recipient can join without putting the token in a request URL',
    async ({
      page,
      browser,
    }) => {
      test.skip(!enabled,
          'Enabled test uses an isolated synthetic invitation.');
      const token = process.env.E2E_INVITATION_TOKEN;
      expect(token).toMatch(/^[a-f0-9]{64}$/);
      await page.goto('/login');
      await page.getByLabel('Email').fill('ci-owner@example.com');
      await page.getByLabel('Password').fill('ci-e2e-password');
      await page.getByRole('button', {name: 'Sign in'}).click();
      await expect(page).toHaveURL(/\/dashboard$/);
      await page.goto('/workspaces');
      await page.getByRole('link', {name: 'Manage invitations'}).click();
      await expect(page.getByText('ci-invitee@example.com')).toBeVisible();
      await expect(page.getByText('Pending', {exact: true})).toBeVisible();
      await page.getByLabel('Email').fill('ci-queued@example.com');
      await page.getByRole('button', {name: 'Send invitation'}).click();
      await expect(page.getByRole('status')).toHaveText(
          'Invitation request queued.');
      const queued = page.getByRole('listitem').filter(
          {hasText: 'ci-queued@example.com'});
      await expect(queued).toContainText('Queued');
      await page.screenshot({path: `${evidence}/after-owner.png`});

      const guest = await browser.newContext(
          {viewport: {width: 390, height: 844}});
      try {
        const recipient = await guest.newPage();
        await recipient.goto('/invitations/accept');
        await expect(recipient).toHaveTitle('Join a workspace');
        await expect(recipient.getByRole('status')).toHaveText(
            'Open the link from your invitation email.');
        await recipient.goto('about:blank');
        const opened = await recipient.goto(`/invitations/accept#${token}`);
        expect(new URL(opened.url()).hash).toBe('');
        await expect(recipient.getByLabel('Your name')).toBeVisible();
        expect(new URL(recipient.url()).hash).toBe('');
        await recipient.screenshot(
            {path: `${evidence}/after-recipient-mobile.png`});
        await recipient.getByLabel('Your name').fill('Invited browser member');
        await recipient.getByLabel('Password').fill('ci-invitee-password-123');
        const submission = recipient.waitForRequest(
            (request) => request.method() === 'POST' && request.url().endsWith(
                '/invitations/accept'),
        );
        await recipient.getByRole('button',
            {name: 'Accept invitation'}).click();
        expect(new URL((await submission).url()).hash).toBe('');
        await expect(recipient).toHaveURL(/\/login$/);
        await recipient.getByLabel('Email').fill('ci-invitee@example.com');
        await recipient.getByLabel('Password').fill('ci-invitee-password-123');
        await recipient.getByRole('button', {name: 'Sign in'}).click();
        await expect(recipient).toHaveURL(/\/dashboard$/);
        await recipient.goto('/workspaces');
        await expect(recipient.getByRole('link',
            {name: 'Manage invitations'})).toHaveCount(0);
      } finally {
        await guest.close();
      }
    });
