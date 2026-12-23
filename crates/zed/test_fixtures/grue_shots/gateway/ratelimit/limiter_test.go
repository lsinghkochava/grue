package ratelimit

import (
	"testing"
	"time"
)

func TestBurst(t *testing.T) {
	l := New(1, 3)
	for i := 0; i < 3; i++ {
		if !l.Allow() {
			t.Fatalf("call %d was denied inside the burst", i)
		}
	}
	if l.Allow() {
		t.Fatal("fourth call should be denied")
	}
}

func TestRefillStopsAtBurst(t *testing.T) {
	l := New(10, 3)
	l.refill(l.last.Add(time.Hour))
	if l.tokens > l.burst {
		t.Fatalf("tokens = %v, want at most %v", l.tokens, l.burst)
	}
}
