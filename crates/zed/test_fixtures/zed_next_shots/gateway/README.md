# Gateway

Every request passes through **one** token bucket per caller.

## Limits

1. Bursts of up to `20` calls
2. A steady rate of *10 per second*
3. A `429` once the bucket is empty

```go
limiter := ratelimit.New(10, 20)
```

See [the design](https://example.com/design) for the reasoning.
