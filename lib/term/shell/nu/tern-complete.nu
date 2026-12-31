# Native completion for Tern (protocol: lib/term/src/completion.rs). The
# terminal has nu read this file after tern-integration.nu when the pane has
# TERN_COMPLETE=1 and nu is 0.116 or later: an older one doesn't say
# where a space goes after a candidate, or cannot parse this file at all.
#
# Tab asks nu for the completions of the line up to the cursor (`commandline
# complete`: its own, custom completers' and the external completer's). One is
# put in the line; several go to the terminal as
#
#   ESC _ cmp;q;<json> ESC \
#
# and the widget waits up to a second for `ESC _ cmp;ok;<id> ESC \`. With it
# the terminal shows the candidates and answers with `cmp;pick;<id>;{"w":…}`
# (the token becomes the pick, as nu would insert it) or
# `cmp;none;<id>;{"q":…}` (the token becomes `q`, the prefix plus what was
# typed while the list was open). A request carries at most 2000 candidates
# (`"more":true` when there are others) and `"find":true`: for one cut short,
# `cmp;find;<id>;{"f":…}` asks for those of all the candidates that the filter
# `f` finds, answered with `ESC _ cmp;found;<json> ESC \` while the wait goes
# on. Whenever the widget stops reading, `ESC _ cmp;end;<id> ESC \` tells the
# terminal so.
#
# A key binding's command cannot open nu's menu. Without the `ok` the widget
# gives Tab back to nu for the rest of the session, so the next Tab opens it.
#
# The answer is read by `sh`, `stty` and `dd` (../complete/read.sh), as nu's
# `input` cannot tell it from keys: Windows keeps nu's menu. So does a
# configuration that binds Tab to anything but nu's completion menu.

do --env {
	if $env.__tern? == null or $nu.os-info.name == "windows" { return }
	if ([TMUX STY ZELLIJ] | any {|name| $env | get -o $name | is-not-empty }) { return }
	let keys = ($env.config.keybindings? | default [])
	let taken = ($keys | any {|key|
		(($key.keycode? | default "" | str lowercase) == "tab"
			and ($key.modifier? | default "none" | str lowercase) == "none"
			and not ($key.event? | to json -r | str contains '"name":"completion_menu"'))
	})
	if $taken { return }

	const reader = (path self "../complete/read.sh")

	# A candidate as the list shows it: `w` its word, without the quotes nu
	# would insert (unless the token has one) and a directory's trailing `/`,
	# `d` its description, `k` its kind.
	let listed = {|candidate, quoted|
		let value = $candidate.value
		let dir = $candidate.kind? == "directory"
		let word = if $quoted { $value } else { $candidate.display_override? | default $value }
		let kind = match $candidate.kind? {
			"directory" => "dir"
			"file" => "file"
			"flag" => "option"
			"variable" => "env"
			"command" => (match $candidate.type? {
				"built-in" | "keyword" => "builtin"
				"alias" => "alias"
				"custom" => "function"
				_ => "command"
			})
			_ => (if ($value starts-with "-") { "option" } else { "other" })
		}
		{
			w: (if $dir { $word | str replace -r '(?<=.)/$' '' } else { $word })
			d: ($candidate.description? | default "" | str replace -ar '[\s\x00-\x1f\x7f]+' ' ')
			k: $kind
			s: (if $dir { "/" })
		}
	}

	# The members groups, items and more for `rows`: at most 2000 and about
	# 200 000 bytes.
	let members = {|rows|
		mut items = ($rows | first 2000)
		while ($items | to json -r | str length) > 199000 {
			$items = ($items | first (($items | length) // 2))
		}
		{groups: [], items: $items, more: (($items | length) < ($rows | length))}
	}

	# Those of `rows` that hold the filter's characters in order, spaces
	# aside and ignoring case, as the list's filter matches them.
	let find = {|rows, filter|
		let holds = '(?is)' + (
			$filter | str replace -a " " "" | split chars
			| each { str replace -r '([^\w\s])' '\$1' } | str join ".*"
		)
		$rows | where {|row| $row.w =~ $holds or $row.d =~ $holds }
	}

	$env.__tern.complete = {||
		let line = (commandline)
		let left = ($line | str substring --grapheme-clusters 0..<(commandline get-cursor))
		let candidates = (try { $left | commandline complete --detailed } catch { [] })
		if ($candidates | is-empty) { return }

		# Puts `text` in place of the bytes `span` of the line.
		let put = {|text, span|
			let head = ($line | str substring 0..<$span.start) + $text
			commandline edit --replace ($head + ($line | str substring $span.end..))
			commandline set-cursor ($head | str length --grapheme-clusters)
		}
		let accept = {|candidate|
			let space = if $candidate.append_whitespace? == true { " " } else { "" }
			do $put ($candidate.value + $space) $candidate.span
		}
		if ($candidates | length) == 1 {
			do $accept $candidates.0
			return
		}

		let span = $candidates.0.span
		let token = ($line | str substring $span.start..<$span.end)
		let quoted = ($token =~ r#'^[`"']'#)
		let rows = ($candidates | each {|candidate| do $listed $candidate $quoted })
		$env.__tern.asked += 1
		let id = $env.__tern.asked
		let request = (
			{v: 1, id: $id, prefix: $token, line: $line, cursor: ($left | str length), find: true}
			| merge (do $members $rows) | to json -r
		)

		# nu leaves the terminal echoing while a command runs: quiet from
		# before the request until the answer is in.
		let modes = (^sh -c 'exec </dev/tty; stty -g; stty -echo -icanon' | complete | get stdout | str trim)
		let read = {|...wait|
			^sh $reader $id ...$wait | complete | get stdout | into binary | decode utf-8
		}
		print -n $"\e_cmp;q;($request)\e\\"
		mut chunk = (try { do $read 10 } catch { "" })
		mut answer = $chunk
		let acked = ($answer | str contains $"\e_cmp;ok;($id)\e\\")
		mut reply: any = null
		while $acked and $reply == null {
			let said = ($chunk | parse -r ('\x1b_cmp;(?<verb>pick|none|find);' + $"($id)" + ';(?<json>[^\x1b]*)\x1b\\'))
			$reply = ($said | where verb != "find" | get 0?)
			if $reply == null {
				if ($said | is-empty) { break }
				let filter = ($said.0.json | from json | get f)
				let found = ({id: $id, f: $filter} | merge (do $members (do $find $rows $filter)) | to json -r)
				print -n $"\e_cmp;found;($found)\e\\"
				$chunk = (try { do $read } catch { "" })
				$answer += $chunk
			}
		}
		print -n $"\e_cmp;end;($id)\e\\"
		^sh -c 'stty "$1" </dev/tty' sh $modes

		if not $acked {
			$env.config.keybindings = ($env.config.keybindings | where name? != "tern_complete")
		} else if $reply != null {
			let said = ($reply.json | from json)
			if $reply.verb == "pick" {
				let at = ($rows | enumerate | where item.w == $said.w | get 0?.index)
				if $at != null { do $accept ($candidates | get $at) }
			} else if $said.q != $token {
				do $put $said.q $span
			}
		}
		# Keys typed before the list opened.
		let typed = ($answer | str replace -ar '\x1b_[^\x1b]*\x1b\\' '' | str replace -ar '\x1b\[[0-9;?]*[A-Za-z~]|[\x00-\x1f\x7f]' '')
		if ($typed | is-not-empty) { commandline edit --insert $typed }
	}
	$env.__tern.asked = 0

	# A menu that is open (nu's history, say) keeps Tab.
	$env.config.keybindings = ($keys | append {
		name: tern_complete
		modifier: none
		keycode: tab
		mode: [emacs vi_insert]
		event: {until: [
			{send: menunext}
			{send: executehostcommand, cmd: $env.__tern.complete_command}
		]}
	})
}
