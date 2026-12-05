package p

fun enc(s: String): String = s.trim()

fun gen(template: String, m: Map<String, String>): String =
    template.replace(Regex("x")) { r ->
        val v = m[r.value] ?: ""
        if (v.contains("/")) v else enc(v)
    }

fun direct(s: String): CharSequence = if (s.isEmpty()) s else enc(s)

fun pick(s: String, t: CharSequence): CharSequence = if (s.isEmpty()) t else s
