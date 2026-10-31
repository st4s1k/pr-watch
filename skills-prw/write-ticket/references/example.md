# SHOP-120 · Refund a cancelled order

## User story

**As a** shop clerk  
**I want** a cancelled order refunded in one step  
**So that** the customer gets the money back without a second request

**Words used here**
- *Cancelled order:* an order the customer cancelled after paying and before it was packed.
- *Refund:* the money sent back to the card the order was paid with.

## Context

A cancelled order is marked cancelled, but the payment stays. The clerk refunds it by hand in the payment screen.
On the test shop:

- Order 1042 was paid 58.50 and cancelled, and still shows a payment of 58.50.
- Order 1043 was paid 18.50 in 2 parts (10.00 and 8.50) and cancelled, and still shows both parts.

The clerk must find each part and refund it alone.

## Behaviour

| Order | Cancel | Refund |
|---|---|---|
| Not paid | 200, cancelled | none |
| Paid in 1 part | 200, cancelled | the part, in full |
| Paid in several parts | 200, cancelled | each part, in full |
| Already packed | 409 `ORDER_PACKED` | none |
| Already cancelled | 200, nothing changes | none |

- **Refund total** is the sum of the parts paid, never more.
- **Refund fails:** the order stays cancelled and the refund is tried 3 times, 10 minutes apart, then the clerk
  is told.

## API change

Cancel now answers **200 with the refund** (`refundedAmount`, `refundedParts`) instead of **204 with no body**. It
can also answer **409 `ORDER_PACKED`**. Anyone calling it must accept the new responses.

## Acceptance criteria

1. **Cancel an order that was never paid**  
   **Given** an order that was never paid  
   **When** it is cancelled  
   **Then** the response is 200, with `refundedAmount` 0.00 and `refundedParts` 0  
   **And** no refund is requested

2. **Cancel an order paid in one part**  
   **Given** order 1042, paid 58.50 in 1 part  
   **When** it is cancelled  
   **Then** the response is 200, with `refundedAmount` 58.50 and `refundedParts` 1  
   **And** one refund of 58.50 is requested

3. **Cancel an order paid in several parts**  
   **Given** order 1043, paid 10.00 and 8.50  
   **When** it is cancelled  
   **Then** the response is 200, with `refundedAmount` 18.50 and `refundedParts` 2  
   **And** two refunds are requested, 10.00 and 8.50

4. **Cancel a packed order**  
   **Given** an order paid 58.50 and already packed  
   **When** it is cancelled  
   **Then** the response is 409 `ORDER_PACKED`  
   **And** nothing changes

5. **Cancel twice**  
   **Given** order 1042, already cancelled and refunded 58.50  
   **When** it is cancelled again  
   **Then** the response is 200, with `refundedAmount` 58.50 and `refundedParts` 1  
   **And** no second refund is requested

6. **The card refuses the refund**  
   **Given** order 1042, paid 58.50, and a card that refuses the refund  
   **When** it is cancelled  
   **Then** the response is 200, with `refundedAmount` 0.00  
   **And** the order is cancelled  
   **And** the refund is tried again after 10 minutes

7. **The refund keeps failing**  
   **Given** order 1042, with 2 refused refund tries  
   **When** the third try is refused  
   **Then** the clerk sees "Refund of order 1042 failed 3 times"  
   **And** no further try is made

8. **Cancel needs the clerk**  
   **Given** no `X-Clerk-Id` header  
   **When** an order is cancelled  
   **Then** the response is 400  
   **And** nothing changes

The API description shows both responses as above. Request and response examples are attached.

## Dependencies

- **Related:** [SHOP-98](https://shop.example.com/browse/SHOP-98), which added the cancel endpoint.
- **Payments team:** a matching ticket for the refund call and its retry.
- **QA:** retest [SHOP-98](https://shop.example.com/browse/SHOP-98) against the new cancel response.
