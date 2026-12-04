package controlplane

import "errors"

var ErrEmptyRevision = errors.New("revision must not be empty")

type Environment struct {
	Application     string
	Name            string
	DesiredRevision string
}

func (e Environment) PromoteRevision(
	journalPath, revision string,
) (Environment, error) {
	copyEnvironment := e

	err := copyEnvironment.SetDesiredRevision(revision)

	if err != nil {
		return e, err
	}

	event := NewRevisionPromoted(copyEnvironment.Application, copyEnvironment.Name, revision)
	err = AppendRevisionPromoted(journalPath, event)

	if err != nil {
		return e, err
	}

	return copyEnvironment, nil
}

func (e *Environment) SetDesiredRevision(revision string) error {
	if revision == "" {
		return ErrEmptyRevision
	}

	e.DesiredRevision = revision

	return nil
}
