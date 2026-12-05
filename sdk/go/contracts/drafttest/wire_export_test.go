// Copyright (c) Microsoft. All rights reserved.

package drafttest

import (
	"errors"
	"flag"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"

	"github.com/responsibleai/agent-hooks/sdk/go/contracts/draft"
)

func TestDraftOnlyDraftSuiteGeneratedWireExport(t *testing.T) {
	const variable = "AGENT_HOOKS_WIRE_OUT"
	configured, present := os.LookupEnv(variable)
	if !present {
		run := flag.Lookup("test.run").Value.String()
		if run == t.Name() || run == "^"+t.Name()+"$" {
			t.Fatalf("%s is required when the wire exporter is selected explicitly", variable)
		}
		t.Skip("AGENT_HOOKS_WIRE_OUT is unset; run the explicit generated-wire chain with a fresh harness temp directory")
	}
	dir := trustedWireDirectory(t, configured)

	var request draft.PreToolCallRequest
	request.Timestamp = "2026-10-30T16:00:04Z"
	request.ToolCall.ID = "search-001"
	request.ToolCall.Name = "search_documents"
	request.ToolCall.Args = draft.JsonObject{
		"query":      raw(t, `"document retention policy"`),
		"collection": raw(t, `"internal"`),
	}

	allow := preToolResponse(t, &draft.AllowVerdict{})
	deny := preToolResponse(t, &draft.DenyVerdict{Reason: draft.Some("collection_restricted")})
	transform := preToolResponse(t, &draft.TransformVerdictPreToolHookTransform{
		Transform: draft.PreToolHookTransform{
			Args: draft.JsonObject{"collection": raw(t, `"public"`)},
		},
	})

	// Generate every payload before making any filesystem writes. The trusted
	// harness owns the fresh directory, cleanup and four-file manifest check.
	files := []struct {
		name string
		data []byte
	}{
		{"go-request.json", encode(t, request)},
		{"go-allow.json", encode(t, allow)},
		{"go-deny.json", encode(t, deny)},
		{"go-transform.json", encode(t, transform)},
	}
	for _, file := range files {
		path := filepath.Join(dir, file.name)
		out, err := os.OpenFile(path, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0o600)
		if err != nil {
			t.Fatalf("create %s: %v", file.name, err)
		}
		_, writeErr := out.Write(append(file.data, '\n'))
		if err := errors.Join(writeErr, out.Close()); err != nil {
			t.Fatalf("write %s: %v", file.name, err)
		}
	}
}

func preToolResponse(t *testing.T, variant draft.PreToolHookResponseVerdictVariant) draft.PreToolHookResponse {
	t.Helper()
	verdict, err := draft.NewPreToolHookResponseVerdict(variant)
	if err != nil {
		t.Fatal(err)
	}
	return draft.PreToolHookResponse{Verdict: verdict}
}

// Environment configuration is provided by the test runner, not wire data.
// Check the resolved destination as well as the final component; never create
// the directory, follow a final symlink, or replace a file.
func trustedWireDirectory(t *testing.T, path string) string {
	t.Helper()
	if !filepath.IsAbs(path) {
		t.Fatal("wire output must be an absolute harness temp directory")
	}
	path = filepath.Clean(path)
	info, err := os.Lstat(path)
	if err != nil || !info.IsDir() {
		t.Fatal("wire output must be an existing directory, not a symlink")
	}
	if runtime.GOOS != "windows" && info.Mode().Perm()&0o077 != 0 {
		t.Fatal("wire output must be private to the harness user")
	}
	resolved, err := filepath.EvalSymlinks(path)
	if err != nil {
		t.Fatal("could not resolve wire output directory")
	}
	inTemp := false
	for _, candidate := range []string{os.Getenv("RUNNER_TEMP"), os.TempDir()} {
		if !filepath.IsAbs(candidate) {
			continue
		}
		root, err := filepath.EvalSymlinks(candidate)
		if err != nil {
			continue
		}
		rel, err := filepath.Rel(root, resolved)
		if err == nil && rel != "." && rel != ".." && !strings.HasPrefix(rel, ".."+string(filepath.Separator)) {
			inTemp = true
			break
		}
	}
	if !inTemp {
		t.Fatal("wire output must be inside RUNNER_TEMP or the OS temp directory")
	}
	entries, err := os.ReadDir(resolved)
	if err != nil || len(entries) != 0 {
		t.Fatal("wire output directory must be empty and readable")
	}
	return resolved
}
