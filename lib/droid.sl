% Pustaka S-Lang untuk menulis skrip uji APK di atas droidpilot.

private variable Bin = getenv ("DROIDPILOT_BIN");
if (Bin == NULL) Bin = "droidpilot";

private define shq (s)
{
   return "'" + strreplace (s, "'", "'\\''") + "'";
}

% Jalankan satu perintah droidpilot; lempar error kalau gagal.
define droid (args)
{
   variable cmd = shq (Bin), a;
   foreach a (args)
     cmd += " " + shq (a);

   variable fp = popen (cmd + " 2>&1", "r");
   if (fp == NULL)
     throw RunTimeError, "tidak bisa menjalankan droidpilot";
   variable lines = fgetslines (fp);
   variable status = pclose (fp);
   variable out = "";
   if (length (lines) > 0)
     out = strtrim_end (strjoin (lines, ""));

   if (status != 0)
     throw RunTimeError, sprintf ("%s gagal: %s", args[0], out);
   return out;
}

define step (msg)        { () = fprintf (stdout, "- %s\n", msg); () = fflush (stdout); }
define install (apk)     { () = droid (["install", apk]); }
define launch (pkg)      { () = droid (["launch", pkg]); }
define tap_text (t)      { () = droid (["tap", "--text", t]); }
define tap_id (id)       { () = droid (["tap", "--id", id]); }
define type_text (t)     { () = droid (["type", "--", t]); }
define press (name)      { () = droid (["key", name]); }
define swipe (dir)       { () = droid (["swipe", dir]); }
define wait_text (t)     { () = droid (["wait", "--text", t]); }
define clear_logs ()     { () = droid (["clear_logs"]); }
define assert_no_crash (pkg) { () = droid (["crashes", pkg]); }
define screenshot (path) { () = droid (["screenshot", path]); }
