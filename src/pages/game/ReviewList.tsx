import { Icon } from '../../icons/Icon';
import type { Review } from '../../lib/backend';
import { count } from '../../lib/format';
import './ReviewList.css';

/** The most helpful reviews. Icon, words and color all say the same. */
export function ReviewList({ reviews }: { reviews: Review[] }) {
  return (
    <ul className="reviews">
      {reviews.slice(0, 3).map((review, index) => (
        <li key={index} className="review">
          <p className={review.recommended ? 'review-verdict' : 'review-verdict review-negative'}>
            <Icon name={review.recommended ? 'circle-check' : 'circle-x'} size={18} />
            {review.recommended ? 'Recommended' : 'Not recommended'}
          </p>
          <p className="review-text">{review.text}</p>
          <p className="review-hours">
            {review.hours > 0
              ? `After ${count(review.hours, 'hour', 'hours')}`
              : 'After less than an hour'}
          </p>
        </li>
      ))}
    </ul>
  );
}
