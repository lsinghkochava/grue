# Loaded by Grue in place of ~/.zshenv. Puts the user's own setup back first, then marks each
# prompt with an invisible link that says how the command before it ended. ~/.zshrc is not edited.
if [[ -n "${GRUE_ZDOTDIR+x}" ]]; then
    'builtin' 'export' ZDOTDIR="$GRUE_ZDOTDIR"
    'builtin' 'unset' GRUE_ZDOTDIR
else
    'builtin' 'unset' ZDOTDIR
fi
if [[ -r "${ZDOTDIR-$HOME}/.zshenv" ]]; then
    'builtin' 'source' "${ZDOTDIR-$HOME}/.zshenv"
fi

if [[ -o interactive && -z "${GRUE_MARKS-}" ]]; then
    typeset -g GRUE_MARKS=1
    typeset -gi _grue_count=0
    typeset -g _grue_started= _grue_fresh=
    typeset -g _grue_open=$'%{\e]8;;grue-prompt:' _grue_end=$'\a%}'
    typeset -g _grue_close=$'%{\e]8;;\a%}'
    'builtin' 'zmodload' zsh/datetime 2>/dev/null

    _grue_preexec() {
        _grue_started=$EPOCHREALTIME
        [[ "$1" == (clear|reset)(|[[:space:]]*) ]] && _grue_fresh=1 || _grue_fresh=
    }

    _grue_precmd() {
        local exit_status=$? result=
        if [[ -n "$_grue_started" ]]; then
            local -F seconds=$(( EPOCHREALTIME - _grue_started ))
            result="status=$exit_status&ms=$(( int(seconds * 1000) ))"
            [[ -z "$_grue_fresh" ]] && 'builtin' 'print'
        fi
        _grue_started=
        _grue_count+=1
        # A virtual environment puts its name in front of the mark and brings old marks back.
        while [[ "$PS1" == *"$_grue_open"* ]]; do
            PS1="${PS1%%"$_grue_open"*}${${PS1#*"$_grue_open"}#*"$_grue_end"}"
            PS1="${PS1%"$_grue_close"*}${PS1##*"$_grue_close"}"
        done
        PS1="$_grue_open$_grue_count?$result$_grue_end$PS1$_grue_close"
    }

    # Runs at the first prompt, so it comes after everything ~/.zshrc adds.
    _grue_install() {
        local exit_status=$?
        precmd_functions=(${precmd_functions:#_grue_install} _grue_precmd)
        preexec_functions=(_grue_preexec $preexec_functions)
        'builtin' 'zmodload' zsh/mathfunc 2>/dev/null
        _grue_precmd
        return $exit_status
    }
    typeset -ga precmd_functions preexec_functions
    precmd_functions+=(_grue_install)
fi
