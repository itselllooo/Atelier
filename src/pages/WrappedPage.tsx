import { Message } from '../components/Message';
import { PageHeader } from '../components/PageHeader';

export function WrappedPage() {
  return (
    <>
      <PageHeader title="Wrapped" />
      <Message title="Wrapped isn’t built yet">
        It will add up your year in games, on this PC.
      </Message>
    </>
  );
}
