# Executed as a command argument, never sent to the terminal's stdin.
zzclawterm_dir=$1
zzclawterm_namespace=$2
zzclawterm_shell=$3
shift 3
if [ -z "$zzclawterm_shell" ]; then
    zzclawterm_shell=$(getent passwd "$(id -u)" 2>/dev/null | cut -d: -f7)
    [ -n "$zzclawterm_shell" ] || zzclawterm_shell=${SHELL:-/bin/sh}
    set -- -l -i
fi
case "${zzclawterm_shell##*/}" in
    bash|bash.exe|zsh|zsh.exe|fish|fish.exe) ;;
    *) exec "$zzclawterm_shell" "$@" ;;
esac

# Rust owns this directory and removes it after the PTY and processes close.
# WSL must resolve the host path in the selected distribution; no guest /tmp
# directory or EXIT trap is needed, including when startup blocks in an rc file.
case $zzclawterm_namespace in
    wsl) zzclawterm_dir=$(wslpath -u "$zzclawterm_dir") || exec "$zzclawterm_shell" "$@" ;;
    native)
        case $zzclawterm_dir in
            [a-zA-Z]:/*) zzclawterm_dir=$(cygpath -u "$zzclawterm_dir") || exec "$zzclawterm_shell" "$@" ;;
        esac
        ;;
esac
# The bootstrap observes the actual guest shell and user, including WSL defaults.
# Emission waits for installed command hooks; names are encoded only for framing.
zzclawterm_program_b64=$(printf '%s' "$zzclawterm_shell" | base64 | tr -d '\r\n')
zzclawterm_user=$(id -un)
zzclawterm_user_b64=$(printf '%s' "$zzclawterm_user" | base64 | tr -d '\r\n')
NYATERM_LOCAL_IDENTITY=$zzclawterm_program_b64:$zzclawterm_user_b64
export NYATERM_LOCAL_IDENTITY
NYATERM_LOCAL_DIR=$zzclawterm_dir
export NYATERM_LOCAL_DIR

cat > "$zzclawterm_dir/bash" <<'NYATERM_BASH_EOF' || exec "$zzclawterm_shell" "$@"
# Remove only our loader, preserving string and array PROMPT_COMMAND hooks.
if [[ $(declare -p PROMPT_COMMAND 2>/dev/null) =~ ^declare\ -[^[:space:]]*r ]]; then
    unset NYATERM_LOCAL_DIR
    return 0
fi
__zzclawterm_loader='if [ -n "${NYATERM_LOCAL_DIR:-}" ]; then . "$NYATERM_LOCAL_DIR/bash"; fi'
for __zzclawterm_index in "${!PROMPT_COMMAND[@]}"; do
    PROMPT_COMMAND[$__zzclawterm_index]=${PROMPT_COMMAND[$__zzclawterm_index]//"$__zzclawterm_loader"/:}
done
unset __zzclawterm_loader __zzclawterm_index
__NYATERM_BASH_FULL__
__zzclawterm_install_prompt full || true
__zzclawterm_local_cwd() {
    local ret=$?
    if [ -n "${NYATERM_BASH_HOOKS_READY:-}" ] && [ -n "${NYATERM_LOCAL_IDENTITY:-}" ]; then
        printf '\033]7777;ZzClawTermShell:%s\007' "$NYATERM_LOCAL_IDENTITY"
        unset NYATERM_LOCAL_IDENTITY
    fi
    local path=$PWD
    # MSYS mounts such as /tmp need not be drive-letter aliases. Emit the
    # actual Windows URI rather than guessing their host mapping.
    case $OSTYPE in
        msys*|cygwin*) path=$(pwd -W 2>/dev/null) || path=$(cygpath -m "$PWD" 2>/dev/null) || path=$PWD ;;
    esac
    case $path in
        [a-zA-Z]:/*) path=/$path ;;
    esac
    printf '\033]7;file://localhost%s\007' "${path//%/%25}"
    return "$ret"
}
if [[ $(declare -p PROMPT_COMMAND 2>/dev/null) == 'declare -a '* ]]; then
    PROMPT_COMMAND+=(__zzclawterm_local_cwd)
else
    PROMPT_COMMAND="${PROMPT_COMMAND:+$PROMPT_COMMAND
}__zzclawterm_local_cwd"
fi
export -n PROMPT_COMMAND
# The loader already runs at the first prompt, after the user's rc file.
# Complete SSH's deferred installer here so the first submitted command is observed.
if [ -n "${NYATERM_BASH_INSTALL_PENDING:-}" ]; then
    eval "${__nya_bp_install_payload-:}"
fi
unset NYATERM_LOCAL_DIR
__zzclawterm_local_cwd
if [ -n "${NYATERM_BASH_HOOKS_READY:-}" ]; then __nya_bp_interactive_mode; fi
NYATERM_BASH_EOF

cat > "$zzclawterm_dir/fish" <<'NYATERM_FISH_EOF' || exec "$zzclawterm_shell" "$@"
__NYATERM_FISH_FULL__
function __zzclawterm_local_cwd --on-event fish_prompt
    if set -q NYATERM_FISH_HOOKS_READY; and set -q NYATERM_LOCAL_IDENTITY
        printf '\033]7777;ZzClawTermShell:%s\007' "$NYATERM_LOCAL_IDENTITY"
        set -e NYATERM_LOCAL_IDENTITY
    end
    printf '\033]7;file://localhost%s\007' (string replace -a -- '%' '%25' $PWD)
end
__zzclawterm_install_prompt full
set -e NYATERM_LOCAL_DIR
NYATERM_FISH_EOF

cat > "$zzclawterm_dir/.zshenv" <<'NYATERM_ZSHENV_EOF' || exec "$zzclawterm_shell" "$@"
if [[ $NYATERM_LOCAL_USER_ZDOTDIR_SET = x ]]; then
    ZDOTDIR=$NYATERM_LOCAL_USER_ZDOTDIR
else
    unset ZDOTDIR
fi
[[ ! -r "${ZDOTDIR:-$HOME}/.zshenv" ]] || source "${ZDOTDIR:-$HOME}/.zshenv"
NYATERM_LOCAL_USER_ZDOTDIR=${ZDOTDIR:-$HOME}
NYATERM_LOCAL_USER_ZDOTDIR_SET=${ZDOTDIR+x}
if [[ -o rcs ]]; then
    ZDOTDIR=$NYATERM_LOCAL_DIR
else
    unset NYATERM_LOCAL_DIR NYATERM_LOCAL_USER_ZDOTDIR NYATERM_LOCAL_USER_ZDOTDIR_SET
fi
NYATERM_ZSHENV_EOF

cat > "$zzclawterm_dir/.zprofile" <<'NYATERM_ZPROFILE_EOF' || exec "$zzclawterm_shell" "$@"
if [[ $NYATERM_LOCAL_USER_ZDOTDIR_SET = x ]]; then
    ZDOTDIR=$NYATERM_LOCAL_USER_ZDOTDIR
else
    unset ZDOTDIR
fi
[[ ! -r "${ZDOTDIR:-$HOME}/.zprofile" ]] || source "${ZDOTDIR:-$HOME}/.zprofile"
NYATERM_LOCAL_USER_ZDOTDIR=${ZDOTDIR:-$HOME}
NYATERM_LOCAL_USER_ZDOTDIR_SET=${ZDOTDIR+x}
if [[ -o rcs ]]; then
    ZDOTDIR=$NYATERM_LOCAL_DIR
else
    unset NYATERM_LOCAL_DIR NYATERM_LOCAL_USER_ZDOTDIR NYATERM_LOCAL_USER_ZDOTDIR_SET
fi
NYATERM_ZPROFILE_EOF

cat > "$zzclawterm_dir/.zshrc" <<'NYATERM_ZSHRC_EOF' || exec "$zzclawterm_shell" "$@"
if [[ $NYATERM_LOCAL_USER_ZDOTDIR_SET = x ]]; then
    ZDOTDIR=$NYATERM_LOCAL_USER_ZDOTDIR
else
    unset ZDOTDIR
fi
if [[ -n $NYATERM_LOCAL_DIR && $HISTFILE == "$NYATERM_LOCAL_DIR/.zsh_history" ]]; then
    HISTFILE=${ZDOTDIR:-$HOME}/.zsh_history
fi
[[ ! -r "${ZDOTDIR:-$HOME}/.zshrc" ]] || source "${ZDOTDIR:-$HOME}/.zshrc"
__NYATERM_ZSH_FULL__
__zzclawterm_install_prompt full || true
__zzclawterm_local_cwd() {
    if [[ -n ${NYATERM_ZSH_HOOKS_READY:-} && -n ${NYATERM_LOCAL_IDENTITY:-} ]]; then
        printf '\033]7777;ZzClawTermShell:%s\007' "$NYATERM_LOCAL_IDENTITY"
        unset NYATERM_LOCAL_IDENTITY
    fi
    printf '\033]7;file://localhost%s\007' "${PWD//%/%25}"
}
autoload -Uz add-zsh-hook
add-zsh-hook precmd __zzclawterm_local_cwd
if [[ -o login && -o rcs ]]; then
    NYATERM_LOCAL_USER_ZDOTDIR=${ZDOTDIR:-$HOME}
    NYATERM_LOCAL_USER_ZDOTDIR_SET=${ZDOTDIR+x}
    ZDOTDIR=$NYATERM_LOCAL_DIR
else
    unset NYATERM_LOCAL_DIR NYATERM_LOCAL_USER_ZDOTDIR NYATERM_LOCAL_USER_ZDOTDIR_SET
fi
NYATERM_ZSHRC_EOF

cat > "$zzclawterm_dir/.zlogin" <<'NYATERM_ZLOGIN_EOF' || exec "$zzclawterm_shell" "$@"
if [[ $NYATERM_LOCAL_USER_ZDOTDIR_SET = x ]]; then
    ZDOTDIR=$NYATERM_LOCAL_USER_ZDOTDIR
else
    unset ZDOTDIR
fi
[[ ! -r "${ZDOTDIR:-$HOME}/.zlogin" ]] || source "${ZDOTDIR:-$HOME}/.zlogin"
unset NYATERM_LOCAL_DIR NYATERM_LOCAL_USER_ZDOTDIR NYATERM_LOCAL_USER_ZDOTDIR_SET
NYATERM_ZLOGIN_EOF

case "${zzclawterm_shell##*/}" in
    bash|bash.exe)
        # Profiles retain control: if they replace PROMPT_COMMAND, integration
        # is skipped rather than overriding user startup behavior.
        PROMPT_COMMAND='if [ -n "${NYATERM_LOCAL_DIR:-}" ]; then . "$NYATERM_LOCAL_DIR/bash"; fi'${PROMPT_COMMAND:+"; $PROMPT_COMMAND"}
        export PROMPT_COMMAND
        exec "$zzclawterm_shell" "$@"
        ;;
    zsh|zsh.exe)
        NYATERM_LOCAL_USER_ZDOTDIR=${ZDOTDIR:-$HOME}
        NYATERM_LOCAL_USER_ZDOTDIR_SET=${ZDOTDIR+x}
        ZDOTDIR=$zzclawterm_dir
        export NYATERM_LOCAL_USER_ZDOTDIR NYATERM_LOCAL_USER_ZDOTDIR_SET ZDOTDIR
        exec "$zzclawterm_shell" "$@"
        ;;
    fish|fish.exe)
        exec "$zzclawterm_shell" --init-command 'source "$NYATERM_LOCAL_DIR/fish"' "$@"
        ;;
esac
