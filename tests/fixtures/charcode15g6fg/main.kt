package p

fun a(s: String): String = "%%%02X".format(s[0].code)

fun b(s: String): String = s.replace(Regex("x")) { "%%%02X".format(it.value[0].code) }

fun c(s: String): String = s.replace(Regex("x")) { "%%%02X".format(it.value.length) }
