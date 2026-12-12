package controlplane

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestAppendRevisionPromoted(t *testing.T) {
	tests := []struct {
		name   string
		events []RevisionPromoted
		want   string
	}{
		{
			name: "write first event",
			events: []RevisionPromoted{
				NewRevisionPromoted("shop", "production", "revision-a"),
			},
			want: "{\"type\":\"revision_promoted\",\"application\":\"shop\",\"environment\":\"production\",\"revision\":\"revision-a\"}\n",
		},
		{
			name: "append without replacing first event",
			events: []RevisionPromoted{
				NewRevisionPromoted("shop", "production", "revision-a"),
				NewRevisionPromoted("shop", "production", "revision-b"),
			},
			want: "{\"type\":\"revision_promoted\",\"application\":\"shop\",\"environment\":\"production\",\"revision\":\"revision-a\"}\n" +
				"{\"type\":\"revision_promoted\",\"application\":\"shop\",\"environment\":\"production\",\"revision\":\"revision-b\"}\n",
		},
	}

	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			path := filepath.Join(t.TempDir(), "journal.jsonl")

			for _, event := range test.events {
				if err := AppendRevisionPromoted(path, event); err != nil {
					t.Fatalf("append event: %v", err)
				}
			}

			contents, err := os.ReadFile(path)
			if err != nil {
				t.Fatalf("read journal: %v", err)
			}

			if string(contents) != test.want {
				t.Fatalf("journal = %q, want %q", contents, test.want)
			}
		})
	}
}

func TestReplayJournal(t *testing.T) {
	tests := []struct {
		name   string
		events []RevisionPromoted
		want   Environment
	}{
		{
			name: "append without replacing first event",
			events: []RevisionPromoted{
				NewRevisionPromoted("shop", "production", "revision-a"),
				NewRevisionPromoted("shop", "production", "revision-b"),
			},
			want: Environment{
				Application:     "shop",
				Name:            "production",
				DesiredRevision: "revision-b",
			},
		},
	}

	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			path := filepath.Join(t.TempDir(), "journal.jsonl")
			for _, event := range test.events {
				if err := AppendRevisionPromoted(path, event); err != nil {
					t.Fatalf("append event: %v", err)
				}
			}
			environment, error := ReplayJournal(path)

			if error != nil {
				t.Fatalf("replay journal some wrong: %v", error)
			}

			if environment.Application != test.want.Application {
				t.Fatalf(
					"Application = %q, want %q",
					environment.Application,
					test.want.Application,
				)
			}

			if environment.Name != test.want.Name {
				t.Fatalf(
					"name = %q, want %q",
					environment.Name,
					test.want.Name,
				)
			}

			if environment.DesiredRevision != test.want.DesiredRevision {
				t.Fatalf(
					"desired revision = %q, want %q",
					environment.DesiredRevision,
					test.want.DesiredRevision,
				)
			}
		})
	}

}

func TestReplayJournalRejectsMalformedJSON(t *testing.T) {
	tests := []struct {
		name string
		rows []string
	}{
		{
			name: "reject malformed second event",
			rows: []string{
				"{\"type\":\"revision_promoted\",\"application\":\"shop\",\"environment\":\"production\",\"revision\":\"revision-a\"}\n",
				"{\"type\":\"revision_promoted\",\"application\":\"shop\",\"environment\":\"production\",\n",
			},
		},
	}

	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			path := filepath.Join(t.TempDir(), "journal.jsonl")
			contents := ""

			for _, row := range test.rows {
				contents += row
			}

			if err := os.WriteFile(path, []byte(contents), 0600); err != nil {
				t.Fatalf("write file: %v", err)
			}

			_, err := ReplayJournal(path)

			if err == nil {
				t.Fatal("replay malformed journal: expected error")
			}
		})
	}
}

func TestReplayJournalRejectsUnsupportedTypeWithEventNumber(t *testing.T) {
	for _, typ := range []string{"", "future_event"} {
		t.Run(typ, func(t *testing.T) {
			path := filepath.Join(t.TempDir(), "journal.jsonl")
			contents := "{\"type\":\"revision_promoted\",\"application\":\"shop\",\"environment\":\"production\",\"revision\":\"a\"}\n" +
				"{\"type\":" + fmt.Sprintf("%q", typ) + ",\"application\":\"shop\",\"environment\":\"production\",\"revision\":\"b\"}\n"
			if err := os.WriteFile(path, []byte(contents), 0600); err != nil {
				t.Fatal(err)
			}
			_, err := ReplayJournal(path)
			if err == nil || !strings.Contains(err.Error(), "event 2") {
				t.Fatalf("error = %v, want event 2 type error", err)
			}
		})
	}
}

func TestReplayJournalRejectsMixedEnvironment(t *testing.T) {
	tests := []struct {
		name   string
		events []RevisionPromoted
	}{
		{
			name: "write  events with diferent environments",
			events: []RevisionPromoted{
				NewRevisionPromoted("shop", "production", "revision-a"),
				NewRevisionPromoted("shop", "staging", "revision-b"),
			},
		},
		{
			name: "write  events with diferent environments",
			events: []RevisionPromoted{
				NewRevisionPromoted("shop", "production", "revision-a"),
				NewRevisionPromoted("billing", "production", "revision-b"),
			},
		},
	}

	for _, test := range tests {
		t.Run(test.name, func(t *testing.T) {
			path := filepath.Join(t.TempDir(), "journal.jsonl")
			for _, event := range test.events {
				if err := AppendRevisionPromoted(path, event); err != nil {
					t.Fatalf("append event: %v", err)
				}
			}
			_, replayError := ReplayJournal(path)
			if replayError == nil {
				t.Fatalf("replay journal: %v", replayError)
			}
		})

	}
}

func TestPromoteRevision(t *testing.T) {

	t.Run("Call PromotedRevision", func(t *testing.T) {
		env := Environment{
			Application:     "shop",
			Name:            "production",
			DesiredRevision: "revision-a",
		}

		journalPath := filepath.Join(t.TempDir(), "journal.jsonl")
		updated, err := env.PromoteRevision(journalPath, "revision-b")

		if err != nil {
			t.Fatalf("append event: %v", err)
		}

		if updated.DesiredRevision != "revision-b" {
			t.Fatalf(
				"desired revision = %q, want %q",
				updated.DesiredRevision,
				"revision-b",
			)
		}

		event, replayError := ReplayJournal(journalPath)
		if replayError != nil {
			t.Fatalf("replay journal: %v", replayError)
		}

		if event.Application != "shop" {
			t.Fatalf(
				"application = %q, want %q",
				event.Application,
				"shop",
			)
		}
		if event.Name != "production" {
			t.Fatalf(
				"enviroment = %q, want %q",
				event.Name,
				"production",
			)
		}

		if event.DesiredRevision != "revision-b" {
			t.Fatalf(
				"desired revision = %q, want %q",
				event.DesiredRevision,
				"revision-b",
			)
		}

		if env.DesiredRevision != "revision-a" {
			t.Fatalf(
				"source enviroment desired revision = %q, want %q",
				env.DesiredRevision,
				"revision-a",
			)
		}

	})

}
