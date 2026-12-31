# Reads the terminal's answer to completion request `$1` (protocol:
# lib/term/src/completion.rs) and prints it. Run with `sh` by the fish and
# the nushell integration, whose own `read` and `input` cannot wait for one.
#
# It prints everything up to the request's `pick`, `none` or `find`, keys
# typed meanwhile included. `$2` is how long to wait for the terminal's `ok`,
# in tenths of a second, after which it prints what arrived; without it the
# request was acked before, and the wait takes as long as it takes.

esc=$(printf '\033')
st="$esc\\"
exec </dev/tty
old=$(stty -g)
acked=
if [ -n "$2" ]; then
	stty -echo -icanon min 0 time "$2"
else
	acked=1
	stty -echo -icanon min 1 time 0
fi
buf=
while :; do
	chunk=$(dd bs=1024 count=1 2>/dev/null; echo x)
	chunk=${chunk%x}
	if [ -z "$chunk" ]; then
		[ -n "$acked" ] || break
		continue
	fi
	buf=$buf$chunk
	if [ -z "$acked" ]; then
		case $buf in
			*"${esc}_cmp;ok;$1$st"*) acked=1; stty min 1 time 0 ;;
			*) continue ;;
		esac
	fi
	case $buf in
		*"${esc}_cmp;pick;$1;"*"$st"*|*"${esc}_cmp;none;$1;"*"$st"*|*"${esc}_cmp;find;$1;"*"$st"*) break ;;
	esac
done
stty "$old"
printf '%s' "$buf"
