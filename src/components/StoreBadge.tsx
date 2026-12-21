import { Icon } from '../icons/Icon';
import './StoreBadge.css';

export type StoreId = 'steam' | 'epic' | 'gog' | 'xbox' | 'custom';

export const storeNames: Record<StoreId, string> = {
  steam: 'Steam',
  epic: 'Epic Games',
  gog: 'GOG',
  xbox: 'Xbox',
  custom: 'Added by you',
};

interface StoreBadgeProps {
  store: StoreId;
  /** `logo` is the small square that sits on covers. */
  variant?: 'text' | 'logo';
}

export function StoreBadge({ store, variant = 'text' }: StoreBadgeProps) {
  // Stores show their name until Phase 2 adds logos from their brand kits.
  if (variant === 'logo' && store === 'custom') {
    return (
      <span className="store-badge store-badge-logo" role="img" aria-label={storeNames.custom}>
        <Icon name="file" size={16} />
      </span>
    );
  }
  return <span className="store-badge">{storeNames[store]}</span>;
}
