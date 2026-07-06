" Detect .rsts files as the `rsts` filetype so syntax/rsts.vim and the language
" server attach.
autocmd BufRead,BufNewFile *.rsts setfiletype rsts
