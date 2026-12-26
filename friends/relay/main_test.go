package main

import (
	"crypto/hmac"
	"crypto/sha256"
	"encoding/base64"
	"net"
	"net/http"
	"net/http/httptest"
	"strconv"
	"testing"
	"time"
)

func proof(k []byte, stamp int64) string {
	s := "v1." + strconv.FormatInt(stamp, 10) + "." + base64.RawURLEncoding.EncodeToString(make([]byte, 16))
	m := hmac.New(sha256.New, k)
	m.Write([]byte(s))
	return "Bearer " + s + "." + base64.RawURLEncoding.EncodeToString(m.Sum(nil))
}
func TestGate(t *testing.T) {
	now := time.Now().Unix()
	k := make([]byte, 32)
	g := &gate{key: k, used: map[string]int64{}, conns: map[net.Conn]bool{}}
	token := proof(k, now)
	if g.permit(token, now) {
		t.Fatal("closed gate")
	}
	g.refresh(now+75, now)
	if g.permit(proof(k, now-95), now) || g.permit(proof(k, now+100), now) || g.permit(proof([]byte("wrong"), now), now) {
		t.Fatal("invalid proof")
	}
	ok := 0
	h := g.handler(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Header.Get("Authorization") != "" {
			t.Fatal("credential leaked")
		}
		ok++
	}))
	for _, v := range []string{"", token, token} {
		r := httptest.NewRequest("GET", "/derp", nil)
		r.Header.Set("Authorization", v)
		r.Header.Set("Upgrade", "DERP")
		h.ServeHTTP(httptest.NewRecorder(), r)
	}
	if ok != 1 {
		t.Fatal("replay", ok)
	}
	a, b := net.Pipe()
	defer b.Close()
	g.conns[a] = true
	g.refresh(now, now)
	b.SetReadDeadline(time.Now().Add(time.Second))
	if _, e := b.Read(make([]byte, 1)); e == nil || e.Error() != "EOF" {
		t.Fatal("existing link", e)
	}
	g.refresh(now+121, now)
	if g.open {
		t.Fatal("stale lease")
	}
}
