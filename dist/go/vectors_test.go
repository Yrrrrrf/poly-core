package polycore

import (
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"reflect"
	"sort"
	"testing"
)

type vectorInput struct {
	Port  string          `json:"port"`
	Input json.RawMessage `json:"input"`
}

type vectorExpected struct {
	Status string          `json:"status"`
	Value  json.RawMessage `json:"value"`
	Error  *WireError      `json:"error"`
}

func TestReplayVectors(t *testing.T) {
	bin := os.Getenv("POLY_CORE_BIN")
	if bin == "" {
		t.Fatal("POLY_CORE_BIN must be set to run parity vectors")
	}

	inputs, err := filepath.Glob(filepath.Join("..", "..", "vectors", "input", "*.json"))
	if err != nil {
		t.Fatalf("glob vectors: %v", err)
	}
	sort.Strings(inputs)
	if len(inputs) == 0 {
		t.Fatal("no parity vectors found")
	}

	for _, inputPath := range inputs {
		name := filepath.Base(inputPath)
		t.Run(name, func(t *testing.T) {
			rawIn, err := os.ReadFile(inputPath)
			if err != nil {
				t.Fatalf("read input: %v", err)
			}
			var vec vectorInput
			if err := json.Unmarshal(rawIn, &vec); err != nil {
				t.Fatalf("parse input: %v", err)
			}

			expPath := filepath.Join("..", "..", "vectors", "expected", name)
			rawExp, err := os.ReadFile(expPath)
			if err != nil {
				t.Fatalf("read expected: %v", err)
			}
			var exp vectorExpected
			if err := json.Unmarshal(rawExp, &exp); err != nil {
				t.Fatalf("parse expected: %v", err)
			}

			rawOut, callErr := dispatchVectorPort(vec.Port, vec.Input, bin)
			if exp.Status == "ok" {
				if callErr != nil {
					t.Fatalf("expected ok, got error: %v", callErr)
				}
				var gotVal, wantVal any
				if err := json.Unmarshal(rawOut, &gotVal); err != nil {
					t.Fatalf("unmarshal actual: %v", err)
				}
				if err := json.Unmarshal(exp.Value, &wantVal); err != nil {
					t.Fatalf("unmarshal expected: %v", err)
				}
				if !reflect.DeepEqual(gotVal, wantVal) {
					t.Fatalf("mismatch: got %#v, want %#v", gotVal, wantVal)
				}
			} else {
				var wireErr *WireError
				if !errors.As(callErr, &wireErr) {
					t.Fatalf("expected WireError, got: %v", callErr)
				}
				if wireErr.Code != exp.Error.Code || wireErr.Message != exp.Error.Message {
					t.Fatalf("error mismatch: got %+v, want %+v", wireErr, exp.Error)
				}
			}
		})
	}
}
