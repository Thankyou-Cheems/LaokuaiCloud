package main

import (
	"bufio"
	"context"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/base64"
	"errors"
	"io"
	"log"
	"net"
	"net/http"
	"os"
	"strconv"
	"strings"
	"sync"
	"time"

	"golang.org/x/time/rate"
	"tailscale.com/derp/derpserver"
	"tailscale.com/types/key"
)

type gate struct {
	mu    sync.Mutex
	key   []byte
	used  map[string]int64
	open  bool
	conns map[net.Conn]bool
}

func (g *gate) permit(v string, now int64) bool {
	if !strings.HasPrefix(v, "Bearer ") || len(v) > 110 {
		return false
	}
	a := strings.Split(v[7:], ".")
	if len(a) != 4 || a[0] != "v1" || len(a[2]) != 22 {
		return false
	}
	t, e := strconv.ParseInt(a[1], 10, 64)
	if e != nil || t < now-90 || t > now+90 {
		return false
	}
	nonce, e := base64.RawURLEncoding.Strict().DecodeString(a[2])
	if e != nil || len(nonce) != 16 {
		return false
	}
	mac := hmac.New(sha256.New, g.key)
	mac.Write([]byte(strings.Join(a[:3], ".")))
	expected := base64.RawURLEncoding.EncodeToString(mac.Sum(nil))
	if !hmac.Equal([]byte(expected), []byte(a[3])) {
		return false
	}
	g.mu.Lock()
	defer g.mu.Unlock()
	for k, until := range g.used {
		if until < now {
			delete(g.used, k)
		}
	}
	if _, dup := g.used[a[2]]; !g.open || dup || len(g.used) >= 1024 || len(g.conns) >= 48 {
		return false
	}
	g.used[a[2]] = t + 90
	return true
}

func (g *gate) refresh(expiry int64, now int64) {
	g.mu.Lock()
	defer g.mu.Unlock()
	g.open = expiry > now && expiry <= now+120
	if !g.open {
		for c := range g.conns {
			c.Close()
		}
	}
}

type tracked struct {
	net.Conn
	gate   *gate
	budget *rate.Limiter
}

func (c *tracked) Close() error {
	err := c.Conn.Close()
	c.gate.mu.Lock()
	delete(c.gate.conns, c.Conn)
	c.gate.mu.Unlock()
	return err
}
func (c *tracked) Write(p []byte) (int, error) {
	ctx, cancel := context.WithTimeout(context.Background(), 2*time.Second)
	defer cancel()
	if err := c.budget.WaitN(ctx, len(p)); err != nil {
		return 0, err
	}
	return c.Conn.Write(p)
}

type upgrade struct {
	http.ResponseWriter
	g      *gate
	budget *rate.Limiter
}

func (u upgrade) Hijack() (net.Conn, *bufio.ReadWriter, error) {
	c, r, err := u.ResponseWriter.(http.Hijacker).Hijack()
	if err != nil {
		return nil, nil, err
	}
	u.g.mu.Lock()
	defer u.g.mu.Unlock()
	if !u.g.open || len(u.g.conns) >= 48 {
		c.Close()
		return nil, nil, errors.New("closed")
	}
	u.g.conns[c] = true
	conn := &tracked{c, u.g, u.budget}
	return conn, bufio.NewReadWriter(r.Reader, bufio.NewWriter(conn)), nil
}
func (g *gate) handler(next http.Handler) http.Handler {
	budget := rate.NewLimiter(128000, 131072)
	attempts := rate.NewLimiter(8, 48)
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if !attempts.Allow() || r.Method != "GET" || r.URL.RequestURI() != "/derp" || !strings.EqualFold(r.Header.Get("Upgrade"), "DERP") || !g.permit(r.Header.Get("Authorization"), time.Now().Unix()) {
			w.WriteHeader(http.StatusForbidden)
			return
		}
		r.Header.Del("Authorization")
		next.ServeHTTP(upgrade{w, g, budget}, r)
	})
}
func main() {
	secret, e := os.ReadFile("/run/derp.key")
	if e != nil || len(secret) != 32 {
		log.Fatal("invalid key")
	}
	g := &gate{key: secret, used: map[string]int64{}, conns: map[net.Conn]bool{}}
	go func() {
		for {
			b, _ := os.ReadFile("/policy/lease")
			expiry, _ := strconv.ParseInt(strings.TrimSpace(string(b)), 10, 64)
			g.refresh(expiry, time.Now().Unix())
			time.Sleep(time.Second)
		}
	}()
	s := derpserver.New(key.NewNode(), func(string, ...any) {})
	srv := http.Server{Addr: ":8080", Handler: g.handler(derpserver.Handler(s)), ReadHeaderTimeout: 5 * time.Second, IdleTimeout: 15 * time.Second, MaxHeaderBytes: 4096, ErrorLog: log.New(io.Discard, "", 0)}
	log.Fatal(srv.ListenAndServe())
}
