// Copyright (c) Microsoft. All rights reserved.

package drafttest

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"math"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/responsibleai/agent-hooks/sdk/go/contracts/draft"
)

type hookSignatures struct{}

var (
	_           draft.Interceptor      = hookSignatures{}
	_           draft.ApprovalResolver = hookSignatures{}
	errTestHook                        = errors.New("compile-only hook")
)

func (hookSignatures) AgentStartup(context.Context, draft.AgentStartupRequest) (draft.AgentStartupHookResponse, error) {
	return draft.AgentStartupHookResponse{}, errTestHook
}

func (hookSignatures) Input(context.Context, draft.InputRequest) (draft.InputHookResponse, error) {
	return draft.InputHookResponse{}, errTestHook
}

func (hookSignatures) PreModelCall(context.Context, draft.PreModelCallRequest) (draft.PreModelHookResponse, error) {
	return draft.PreModelHookResponse{}, errTestHook
}

func (hookSignatures) PostModelCall(context.Context, draft.PostModelCallRequest) (draft.PostModelHookResponse, error) {
	return draft.PostModelHookResponse{}, errTestHook
}

func (hookSignatures) PreToolCall(context.Context, draft.PreToolCallRequest) (draft.PreToolHookResponse, error) {
	return draft.PreToolHookResponse{}, errTestHook
}

func (hookSignatures) PostToolCall(context.Context, draft.PostToolCallRequest) (draft.PostToolHookResponse, error) {
	return draft.PostToolHookResponse{}, errTestHook
}

func (hookSignatures) Output(context.Context, draft.OutputRequest) (draft.OutputHookResponse, error) {
	return draft.OutputHookResponse{}, errTestHook
}

func (hookSignatures) AgentShutdown(context.Context, draft.AgentShutdownRequest) (draft.AgentShutdownHookResponse, error) {
	return draft.AgentShutdownHookResponse{}, errTestHook
}

func (hookSignatures) Resolve(context.Context, draft.ApprovalRequest) (draft.ApprovalResolution, error) {
	return draft.ApprovalResolution{}, errTestHook
}

func example(t *testing.T, root, name string) []byte {
	t.Helper()
	data, err := os.ReadFile(filepath.Join("..", "..", "..", "..", "spec", "draft", "schema", "examples", root, name+".json"))
	if err != nil {
		t.Fatal(err)
	}
	return data
}

func raw(t *testing.T, input string) draft.RawJSON {
	t.Helper()
	value, err := draft.ParseRawJSON([]byte(input))
	if err != nil {
		t.Fatal(err)
	}
	return value
}

func encode(t *testing.T, value json.Marshaler) []byte {
	t.Helper()
	data, err := json.Marshal(value)
	if err != nil {
		t.Fatalf("encode %T: %v", value, err)
	}
	return data
}

type contract interface {
	json.Marshaler
	json.Unmarshaler
}

func roundTrip(t *testing.T, data []byte, target contract) []byte {
	t.Helper()
	if err := json.Unmarshal(data, target); err != nil {
		t.Fatalf("decode %T: %v", target, err)
	}
	return encode(t, target)
}

func requireSameWire(t *testing.T, input, output []byte) {
	t.Helper()
	normalize := func(data []byte) []byte {
		t.Helper()
		decoder := json.NewDecoder(bytes.NewReader(data))
		decoder.UseNumber()
		var value any
		if err := decoder.Decode(&value); err != nil {
			t.Fatal(err)
		}
		result, err := json.Marshal(value)
		if err != nil {
			t.Fatal(err)
		}
		return result
	}
	if !bytes.Equal(normalize(input), normalize(output)) {
		t.Fatal("wire value changed")
	}
}

func TestDraftOnlyDraftSuitePublicRoots(t *testing.T) {
	roots := []struct {
		target contract
		root   string
		sample string
	}{
		{&draft.AgentContext{}, "AgentContext", "pre-tool-call"},
		{&draft.ApprovalRequest{}, "ApprovalRequest", "collection-access"},
		{&draft.ApprovalResolution{}, "ApprovalResolution", "approve-allow"},
		{&draft.HostDeclaration{}, "HostDeclaration", "document-policy"},
		{&draft.InterceptionRecord{}, "InterceptionRecord", "approved-transform"},
		{&draft.AgentStartupRequest{}, "AgentContext", "agent-startup"},
		{&draft.InputRequest{}, "AgentContext", "input"},
		{&draft.PreModelCallRequest{}, "AgentContext", "pre-model-call"},
		{&draft.PostModelCallRequest{}, "AgentContext", "post-model-call"},
		{&draft.PreToolCallRequest{}, "AgentContext", "pre-tool-call"},
		{&draft.PostToolCallRequest{}, "AgentContext", "post-tool-call"},
		{&draft.OutputRequest{}, "AgentContext", "output"},
		{&draft.AgentShutdownRequest{}, "AgentContext", "agent-shutdown"},
		{&draft.AgentStartupHookResponse{}, "AgentStartupHookResponse", "allow-with-extensions"},
		{&draft.InputHookResponse{}, "InputHookResponse", "transform"},
		{&draft.PreModelHookResponse{}, "PreModelHookResponse", "transform"},
		{&draft.PostModelHookResponse{}, "PostModelHookResponse", "transform"},
		{&draft.PreToolHookResponse{}, "PreToolHookResponse", "transform"},
		{&draft.PostToolHookResponse{}, "PostToolHookResponse", "transform"},
		{&draft.OutputHookResponse{}, "OutputHookResponse", "transform"},
		{&draft.AgentShutdownHookResponse{}, "AgentShutdownHookResponse", "deny"},
	}
	for _, root := range roots {
		t.Run(root.root+"/"+root.sample, func(t *testing.T) {
			input := example(t, root.root, root.sample)
			requireSameWire(t, input, roundTrip(t, input, root.target))
		})
	}
	enums := []struct {
		target contract
		input  string
	}{
		{new(draft.InterceptionPoint), `"pre_tool_call"`},
		{new(draft.DeclarationErrorCode), `"declaration_error:binding_rejected"`},
		{new(draft.HostErrorReason), `"host_error:context_invalid"`},
		{new(draft.HostWarningReason), `"host_warning:control_failed"`},
	}
	for _, e := range enums {
		input := []byte(e.input)
		requireSameWire(t, input, roundTrip(t, input, e.target))
		if err := json.Unmarshal([]byte(`"unknown_enum_value"`), e.target); err == nil {
			t.Fatalf("accepted invalid %T literal", e.target)
		}
	}
}

func TestDraftOnlyDraftSuiteSurface(t *testing.T) {
	cases := []struct {
		name string
		wire string
		ok   bool
	}{
		{"omitted tag", `{}`, true},
		{"explicit true", `{"capabilities":[],"buffered_output":true}`, true},
		{"explicit false", `{"exposure_bound":"first token","buffered_output":false}`, true},
		{"false without bound", `{"buffered_output":false}`, false},
		{"true with bound", `{"buffered_output":true,"exposure_bound":"first token"}`, false},
		{"omitted with bound", `{"exposure_bound":"first token"}`, false},
		{"omitted with null bound", `{"exposure_bound":null}`, false},
		{"null", `{"buffered_output":null}`, false},
		{"string true", `{"buffered_output":"true"}`, false},
		{"number", `{"buffered_output":1}`, false},
		{"extra with true", `{"unknown":0,"buffered_output":true}`, true},
		{"extra with false", `{"unknown":0,"buffered_output":false,"exposure_bound":"first token"}`, true},
		{"extra without tag", `{"unknown":0}`, true},
		{"duplicate tag", `{"buffered_output":true,"buffered_\u006futput":false}`, false},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			input := []byte(`{"spec":"agent-hooks/draft","bindings":[],"surface":` + tc.wire + `}`)
			var declaration draft.HostDeclaration
			if err := json.Unmarshal(input, &declaration); (err == nil) != tc.ok {
				t.Fatalf("unexpected decode result: %v", err)
			}
			if tc.ok {
				requireSameWire(t, input, encode(t, declaration))
			}
		})
	}
}

func TestDraftOnlyDraftSuitePresence(t *testing.T) {
	for _, identity := range []string{`null`, `"sha256:identity"`} {
		request := []byte(`{"context_identity":` + identity + `,"interception_point":"pre_tool_call","verdict":{"decision":"deny","reason":"host_error:interceptor_timeout","approval":{},"future":9007199254740993}}`)
		var approval draft.ApprovalRequest
		requireSameWire(t, request, roundTrip(t, request, &approval))
		if token, ok := approval.Verdict.AdditionalProperties["future"]; !ok || token.String() != "9007199254740993" {
			t.Fatal("host-synthesized deny extension was not retained")
		}
		if approval.ContextIdentity.IsNull() != (identity == "null") {
			t.Fatal("wrong nullable identity state")
		}
		if _, ok := approval.ContextIdentity.Get(); ok != (identity != "null") {
			t.Fatal("wrong non-null identity state")
		}
		response := []byte(`{"context_identity":` + identity + `,"outcome":"unresolved"}`)
		requireSameWire(t, response, roundTrip(t, response, &draft.ApprovalResolution{}))
	}
	bad := []struct {
		target contract
		input  string
	}{
		{&draft.ApprovalRequest{}, `{"interception_point":"pre_tool_call","verdict":{"decision":"deny"}}`},
		{&draft.ApprovalRequest{}, `{"context_identity":false,"interception_point":"pre_tool_call","verdict":{"decision":"deny"}}`},
		{&draft.ApprovalResolution{}, `{"outcome":"unresolved"}`},
		{&draft.ApprovalResolution{}, `{"context_identity":null,"outcome":"unresolved","verdict":null}`},
		{&draft.DenyVerdict{}, `{"decision":"deny","approval":null}`},
	}
	for _, entry := range bad {
		if err := json.Unmarshal([]byte(entry.input), entry.target); err == nil {
			t.Fatalf("accepted malformed %T", entry.target)
		}
	}
	for _, input := range []string{`{"decision":"deny"}`, `{"decision":"deny","approval":{},"message":""}`} {
		var verdict draft.DenyVerdict
		wire := []byte(input)
		requireSameWire(t, wire, roundTrip(t, wire, &verdict))
		if _, ok := verdict.Approval.Get(); ok != strings.Contains(input, "approval") {
			t.Fatal("wrong approval member presence")
		}
	}
	for _, input := range []string{`{}`, `{"max_buffered":null}`, `{"max_buffered":0}`} {
		requireSameWire(t, []byte(input), roundTrip(t, []byte(input), &draft.RecordsConfig{}))
	}
	for _, input := range []string{`{}`, `{"interceptor_ms":null}`, `{"interceptor_ms":1.0e3}`} {
		requireSameWire(t, []byte(input), roundTrip(t, []byte(input), &draft.TimeoutsConfig{}))
	}
	unset := draft.UnresolvedResolution{}
	if _, err := json.Marshal(unset); err == nil {
		t.Fatal("unset required nullable field encoded")
	}
	var unresolved draft.UnresolvedResolution
	roundTrip(t, []byte(`{"context_identity":null,"outcome":"unresolved","future":true}`), &unresolved)
	unresolved.AdditionalProperties["verdict"] = raw(t, "null")
	if _, err := json.Marshal(unresolved); err == nil {
		t.Fatal("unresolved resolution encoded a prohibited verdict")
	}
}

func TestDraftOnlyDraftSuiteOpenValueSets(t *testing.T) {
	requireSameWire(t, []byte(`"future_role"`), roundTrip(t, []byte(`"future_role"`), new(draft.InputRole)))
	request := []byte(`{"context_identity":null,"interception_point":"future_point","verdict":{"decision":"deny"}}`)
	requireSameWire(t, request, roundTrip(t, request, &draft.ApprovalRequest{}))
	for _, input := range []string{`null`, `42`, `true`} {
		if err := json.Unmarshal([]byte(input), new(draft.InputRole)); err == nil {
			t.Fatalf("accepted a non-string input role: %s", input)
		}
	}
}

func TestDraftOnlyDraftSuiteExactObjects(t *testing.T) {
	input := example(t, "AgentContext", "pre-tool-call")
	extra := bytes.Replace(input, []byte(`"name": "search_documents",`),
		[]byte(`"name": "search_documents","unknown":18446744073709551616,`), 1)
	if bytes.Equal(extra, input) {
		t.Fatal("fixture no longer contains tool name")
	}
	var ctx draft.AgentContext
	requireSameWire(t, extra, roundTrip(t, extra, &ctx))
	branch, ok := ctx.Variant().(*draft.PreToolCallContext)
	if !ok {
		t.Fatal("wrong AgentContext discriminator selection")
	}
	if branch.ToolCall.AdditionalProperties["unknown"].String() != "18446744073709551616" {
		t.Fatal("open tool_call extension was not retained exactly")
	}
	requireSameWire(t, extra, roundTrip(t, extra, &draft.PreToolCallRequest{}))
	for _, wire := range []struct {
		target contract
		input  string
	}{
		{&draft.AgentStartupHookResponse{}, `{"verdict":{"decision":"allow","unknown":false}}`},
		{&draft.HostDeclaration{}, `{"spec":"agent-hooks/draft","bindings":[],"unknown":true}`},
	} {
		requireSameWire(t, []byte(wire.input), roundTrip(t, []byte(wire.input), wire.target))
	}
	for _, key := range []string{"name", "content_hash"} {
		branch.ToolCall.AdditionalProperties[key] = raw(t, `"collision"`)
		if _, err := json.Marshal(ctx); err == nil {
			t.Fatal("accepted additional property with known wire name")
		}
		delete(branch.ToolCall.AdditionalProperties, key)
	}
	malformed := []struct {
		target contract
		input  string
	}{
		{&draft.AgentStartupHookResponse{}, `{"verdict":{"decision":"allow","decisio\u006e":"deny"}}`},
		{&draft.AgentStartupHookResponse{}, `{"verdict":{"decision":null}}`},
		{&draft.AgentStartupHookResponse{}, `{"verdict":{"decision":true}}`},
		{&draft.AgentStartupHookResponse{}, `{"verdict":{"decision":"secret-invalid-tag"}}`},
		{&draft.AgentStartupHookResponse{}, `{"verdict":{"decision":"transform","transform":{"args":{}}}}`},
		{&draft.AgentShutdownHookResponse{}, `{"verdict":{"decision":"transform","transform":{"args":{}}}}`},
		{&draft.AllowVerdict{}, `{"decision":"deny"}`},
		{&draft.LiftableDeny{}, `{"decision":"deny","extra":0,"\u0065xtra":1}`},
		{new(draft.JsonObject), `{"key":0,"k\u0065y":1}`},
		{&draft.HostDeclaration{}, `{"spec":"agent-hooks/0.1","bindings":[]}`},
		{&draft.HostDeclaration{}, `{"spec":"agent-hooks/draft","Bindings":[]}`},
		{&draft.HostDeclaration{}, `{"spec":"agent-hooks/draft","bindings":null}`},
	}
	for _, entry := range malformed {
		if err := json.Unmarshal([]byte(entry.input), entry.target); err == nil || strings.Contains(err.Error(), "secret-invalid-tag") {
			t.Fatalf("unexpected malformed %T result: %v", entry.target, err)
		}
	}
	// Dispatch by exact tag even when it follows the replacement, which is an
	// open response model.
	response := []byte(`{"verdict":{"transform":{"response":{"content":null,"tool_calls":[],"finish_reason":"stop","extra":18446744073709551616}},"decision":"transform"}}`)
	requireSameWire(t, response, roundTrip(t, response, &draft.PostModelHookResponse{}))
}

type foreignSurface struct{ draft.BufferedSurface }

func TestDraftOnlyDraftSuiteCheckedUnions(t *testing.T) {
	var typedNil *draft.BufferedSurface
	for _, invalid := range []draft.SurfaceVariant{nil, typedNil, &foreignSurface{}, &draft.BufferedSurface{BufferedOutput: draft.Some(false)}} {
		if _, err := draft.NewSurface(invalid); err == nil {
			t.Fatalf("accepted invalid variant %T", invalid)
		}
	}
	if _, err := json.Marshal(draft.Surface{}); err == nil {
		t.Fatal("zero-valued union encoded")
	}
	if _, err := draft.NewSurface(&draft.BufferedSurface{
		AdditionalProperties: map[string]draft.RawJSON{"exposure_bound": raw(t, "null")},
	}); err == nil {
		t.Fatal("buffered surface encoded a prohibited exposure bound")
	}
	value := &draft.BufferedSurface{BufferedOutput: draft.Some(true)}
	wrapped, err := draft.NewSurface(value)
	if err != nil {
		t.Fatal(err)
	}
	value.BufferedOutput = draft.Some(false)
	if _, err := json.Marshal(wrapped); err == nil {
		t.Fatal("invalid mutated union variant encoded")
	}
	valid := []byte(`{"reason":"","decision":"allow"}`)
	var verdict draft.NonTransformVerdict
	requireSameWire(t, valid, roundTrip(t, valid, &verdict))
	initial := verdict.Variant()
	if err := verdict.UnmarshalJSON([]byte(`{"decision":"deny","approval":null}`)); err == nil {
		t.Fatal("a matched tag with malformed fields decoded")
	}
	if verdict.Variant() != initial {
		t.Fatal("failed decode mutated the existing union")
	}
}

func TestDraftOnlyDraftSuiteNumbersAndUnicode(t *testing.T) {
	valid := []string{
		"0", "-0", "9007199254740993", "18446744073709551616", "1.0", "1e3",
		"-100e-2", "0e-999999999999999999999", "1e999999999999999999999", "9.000E-00",
	}
	for _, input := range valid {
		var value draft.Integer
		if output := roundTrip(t, []byte(input), &value); string(output) != input || value.String() != input {
			t.Fatalf("integer token %q changed", input)
		}
	}
	for _, input := range []string{
		"1e-400", "10e-999999999999999999999", "0.001", "1.01", "-10.0e-2", "01", "1e", "1.", "null", `"1"`, "true",
	} {
		if _, err := draft.ParseInteger(input); err == nil {
			t.Fatalf("non-integer token %q was accepted", input)
		}
	}
	for _, value := range []json.Marshaler{draft.Integer{}, draft.RawJSON{}, draft.TimeoutMs{}} {
		if _, err := json.Marshal(value); err == nil {
			t.Fatalf("unset %T encoded", value)
		}
	}
	result := draft.ToolResult{Value: raw(t, "null"), DurationMs: draft.Some(float64(0))}
	requireSameWire(t, []byte(`{"value":null,"is_error":false,"duration_ms":0}`), encode(t, result))
	for _, number := range []float64{math.Inf(1), math.Inf(-1), math.NaN()} {
		result.DurationMs = draft.Some(number)
		if _, err := json.Marshal(result); err == nil {
			t.Fatal("nonfinite float encoded")
		}
	}
	for _, input := range []string{
		`{"value":0,"is_error":false,"duration_ms":1e9999}`,
		`{"value":0,"is_error":false,"duration_ms":1e-9999}`,
		`{"value":0,"is_error":false,"duration_ms":null}`,
		`{"value":0,"is_error":null}`,
	} {
		if err := json.Unmarshal([]byte(input), &result); err == nil {
			t.Fatal("invalid float or boolean decoded")
		}
	}
	for _, input := range []string{
		`"\uD800"`, `"\uDC00"`, `"\uD800\u1234"`, `"\uD800\\uDC00"`, `"\q"`, `"\uXXXX"`, "\"\xff\"",
	} {
		if _, err := draft.ParseRawJSON([]byte(input)); err == nil {
			t.Fatal("invalid Unicode or escape decoded in raw value")
		}
		message := []byte(`{"decision":"allow","message":` + input + `}`)
		if err := (&draft.AllowVerdict{}).UnmarshalJSON(message); err == nil {
			t.Fatal("invalid Unicode or escape decoded by object entry point")
		}
	}
	for _, input := range []string{`"\uD83D\uDE80"`, `"\\uD800"`, `"�"`} {
		if _, err := draft.ParseRawJSON([]byte(input)); err != nil {
			t.Fatal(err)
		}
	}
	verdict := draft.AllowVerdict{Message: draft.Some("\xff")}
	if _, err := json.Marshal(verdict); err == nil {
		t.Fatal("invalid UTF-8 encoded")
	}
}
