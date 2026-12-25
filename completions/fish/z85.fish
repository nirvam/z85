# fish completion for z85

complete -c z85 -s d -l decode -d 'Decode data'
complete -c z85 -s i -l ignore-garbage -d 'When decoding, ignore non-alphabet characters'
complete -c z85 -s p -l padding -d 'Enable strict PKCS#7 padding (encode) and unpadding (decode)'
complete -c z85 -s w -l wrap -r -d 'Wrap encoded lines after COLS characters (default 76)'
complete -c z85 -s h -l help -d 'Display help information'
complete -c z85 -s v -s V -l version -d 'Display version information'
