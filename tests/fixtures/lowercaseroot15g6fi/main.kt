package p

import java.util.Locale.ROOT

fun foo(m: Map<String, Int>, k: String): Int = m.size + k.length

fun v1(m: Map<String, Int>, e: String): Int? = m[e.lowercase(ROOT)]
fun v2(m: Map<String, Int>, e: String): Int = foo(m, e.lowercase(ROOT))
fun v3(e: String): String = e.lowercase(ROOT)
fun v4(m: Map<String, Int>, e: String): Int? = m[e.lowercase()]
