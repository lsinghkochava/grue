# Loaded by Zed Next in place of ~/.zshenv. Puts the user's own setup back first, then marks each
# prompt with an invisible link that says how the command before it ended. ~/.zshrc is not edited.
if [[ -n "${ZED_NEXT_ZDOTDIR+x}" ]]; then
    'builtin' 'export' ZDOTDIR="$ZED_NEXT_ZDOTDIR"
    'builtin' 'unset' ZED_NEXT_ZDOTDIR
else
    'builtin' 'unset' ZDOTDIR
fi
if [[ -r "${ZDOTDIR-$HOME}/.zshenv" ]]; then
    'builtin' 'source' "${ZDOTDIR-$HOME}/.zshenv"
fi

if [[ -o interactive && -z "${ZED_NEXT_MARKS-}" ]]; then
    typeset -g ZED_NEXT_MARKS=1
    typeset -gi _zed_next_count=0
    typeset -g _zed_next_started= _zed_next_fresh=
    typeset -g _zed_next_open=$'%{\e]8;;zed-next-prompt:' _zed_next_end=$'\a%}'
    typeset -g _zed_next_close=$'%{\e]8;;\a%}'
    'builtin' 'zmodload' zsh/datetime 2>/dev/null

    _zed_next_preexec() {
        _zed_next_started=$EPOCHREALTIME
        [[ "$1" == (clear|reset)(|[[:space:]]*) ]] && _zed_next_fresh=1 || _zed_next_fresh=
    }

    _zed_next_precmd() {
        local exit_status=$? result=
        if [[ -n "$_zed_next_started" ]]; then
            local -F seconds=$(( EPOCHREALTIME - _zed_next_started ))
            result="status=$exit_status&ms=$(( int(seconds * 1000) ))"
            [[ -z "$_zed_next_fresh" ]] && 'builtin' 'print'
        fi
        _zed_next_started=
        _zed_next_count+=1
        # A virtual environment puts its name in front of the mark and brings old marks back.
        while [[ "$PS1" == *"$_zed_next_open"* ]]; do
            PS1="${PS1%%"$_zed_next_open"*}${${PS1#*"$_zed_next_open"}#*"$_zed_next_end"}"
            PS1="${PS1%"$_zed_next_close"*}${PS1##*"$_zed_next_close"}"
        done
        PS1="$_zed_next_open$_zed_next_count?$result$_zed_next_end$PS1$_zed_next_close"
    }

    # Runs at the first prompt, so it comes after everything ~/.zshrc adds.
    _zed_next_install() {
        local exit_status=$?
        precmd_functions=(${precmd_functions:#_zed_next_install} _zed_next_precmd)
        preexec_functions=(_zed_next_preexec $preexec_functions)
        'builtin' 'zmodload' zsh/mathfunc 2>/dev/null
        _zed_next_precmd
        return $exit_status
    }
    typeset -ga precmd_functions preexec_functions
    precmd_functions+=(_zed_next_install)
fi
