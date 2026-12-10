f=$(ls .flow/plans/*/*overdue-report*.md | head -1)
sed -i.bak -e 's/- \[ \] \*\*T2\*\*/- [x] **T2**/' -e 's/- \[ \] \*\*T3\*\*/- [x] **T3**/' "$f" && rm -f "$f.bak"
