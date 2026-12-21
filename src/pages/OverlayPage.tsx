import { Message } from '../components/Message';
import { PageHeader } from '../components/PageHeader';

export function OverlayPage() {
  return (
    <>
      <PageHeader title="Performance overlay" />
      <Message title="The overlay isn’t built yet">
        It will show FPS and hardware use while you play.
      </Message>
    </>
  );
}
