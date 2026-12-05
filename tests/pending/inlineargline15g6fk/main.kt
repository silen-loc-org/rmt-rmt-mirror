package p

fun a(s: String): String = s.replaceFirst("^x".toRegex(), "")

fun b(s: String): String = s.replaceFirst("^x".toRegex(), "").replaceFirst("y".toRegex(), "")
