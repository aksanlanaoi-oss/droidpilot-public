#!/usr/bin/env slsh
% Uji dasar: pasang, buka, pastikan tidak crash.
% Pakai: slsh tests/smoke.sl app.apk com.contoh.app ["teks yang harus muncul"]
() = evalfile (path_concat (path_dirname (__FILE__), "../lib/droid.sl"));

define slsh_main ()
{
   if (__argc < 3)
     {
        () = fprintf (stderr, "pakai: smoke.sl <apk> <package> [teks]\n");
        exit (2);
     }
   variable apk = __argv[1], pkg = __argv[2];

   step ("bersihkan log");        clear_logs ();
   step ("pasang " + apk);        install (apk);
   step ("buka " + pkg);          launch (pkg);
   if (__argc > 3)
     {
        step ("tunggu teks");     wait_text (__argv[3]);
     }
   else
     sleep (3);
   step ("periksa crash/ANR");    assert_no_crash (pkg);
   step ("SELESAI");
}
